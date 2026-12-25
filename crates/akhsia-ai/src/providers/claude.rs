//! Claude, over the Messages API.

use async_trait::async_trait;
use base64::Engine;
use serde_json::{Map, Value, json};

use crate::connection::Secret;
use crate::error::{ErrorKind, ProviderError};
use crate::http::{self, Lines};
use crate::model::{Block, Message, ReasoningLevel, Role, StopReason, ToolCall, Usage};
use crate::provider::{EventSink, ModelInfo, Provider, Request, Response, StreamEvent};

const DEFAULT_URL: &str = "https://api.anthropic.com";
const API_VERSION: &str = "2026-10-21";

/// The most a response may be when the model's own limit is higher or unknown.
const MAX_TOKENS: u64 = 32_000;

pub struct Claude {
    url: String,
    key: Secret,
}

impl Claude {
    pub fn new(url: Option<&str>, key: Secret) -> Self {
        Self { url: super::base(url, DEFAULT_URL), key }
    }

    fn request(&self, method: reqwest::Method, path: &str) -> Result<reqwest::RequestBuilder, ProviderError> {
        Ok(http::client()?
            .request(method, format!("{}{path}", self.url))
            .header("x-api-key", self.key.expose())
            .header("anthropic-version", API_VERSION)
            .header("content-type", "application/json"))
    }

    /// Marks the data of one model. Thinking blocks can only be sent back to the model that wrote them.
    fn origin_of(&self, model: &str) -> String {
        format!("claude:{model}")
    }
}

fn supported(capabilities: &Value, path: &[&str]) -> bool {
    path.iter().fold(capabilities, |value, key| &value[*key])["supported"].as_bool().unwrap_or(false)
}

fn model_info(model: &Value) -> Option<ModelInfo> {
    let id = model["id"].as_str()?;
    let capabilities = &model["capabilities"];
    let reasoning_levels = [
        (ReasoningLevel::Low, "low"),
        (ReasoningLevel::Medium, "medium"),
        (ReasoningLevel::High, "high"),
        (ReasoningLevel::ExtraHigh, "xhigh"),
        (ReasoningLevel::Max, "max"),
    ]
    .into_iter()
    .filter(|(_, name)| supported(capabilities, &["effort", name]))
    .map(|(level, _)| level)
    .collect();
    Some(ModelInfo {
        id: id.to_owned(),
        name: model["display_name"].as_str().unwrap_or(id).to_owned(),
        supports_tools: Some(true),
        supports_images: capabilities.get("image_input").map(|_| supported(capabilities, &["image_input"])),
        reasoning_levels,
        context_window: model["max_input_tokens"].as_u64(),
        max_output: model["max_tokens"].as_u64(),
    })
}

fn picture(png: &[u8]) -> Value {
    json!({"type": "image", "source": {
        "type": "base64",
        "media_type": "image/png",
        "data": base64::engine::general_purpose::STANDARD.encode(png),
    }})
}

fn content(message: &Message, origin: &str) -> Vec<Value> {
    // A response of this model goes back exactly as it came.
    if let Some(data) = message.blocks.iter().find_map(|block| match block {
        Block::Opaque { origin: written_by, data } if written_by == origin => data.as_array(),
        _ => None,
    }) {
        return data.clone();
    }
    message
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Text { text } if !text.is_empty() => Some(json!({"type": "text", "text": text})),
            Block::Picture(attached) => Some(picture(&attached.png)),
            Block::ToolCall(call) => {
                Some(json!({"type": "tool_use", "id": call.id, "name": call.name, "input": call.input}))
            }
            Block::ToolResult(result) => {
                let mut parts = vec![json!({"type": "text", "text": result.content})];
                parts.extend(result.images.iter().map(|image| picture(image)));
                Some(json!({"type": "tool_result", "tool_use_id": result.call_id, "content": parts, "is_error": result.is_error}))
            }
            Block::Text { .. } | Block::Thinking { .. } | Block::Opaque { .. } => None,
        })
        .collect()
}

fn body(request: &Request, origin: &str) -> Value {
    let info = request.model_info.as_ref();
    let max_tokens = info.and_then(|info| info.max_output).map_or(MAX_TOKENS, |most| most.min(MAX_TOKENS));
    let messages: Vec<Value> = request
        .messages
        .iter()
        .filter_map(|message| {
            let content = content(message, origin);
            let role = if message.role == Role::User { "user" } else { "assistant" };
            (!content.is_empty()).then(|| json!({"role": role, "content": content}))
        })
        .collect();
    let tools: Vec<Value> = request
        .tools
        .iter()
        .map(|tool| json!({"name": tool.name, "description": tool.description, "input_schema": tool.input_schema}))
        .collect();
    let mut body = json!({
        "model": request.model,
        "max_tokens": max_tokens,
        "stream": true,
        "system": request.system,
        "messages": messages,
        "cache_control": {"type": "ephemeral"},
    });
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
        // One tool call per response: the model hears the result before it asks for another.
        body["tool_choice"] = json!({"type": "auto", "disable_parallel_tool_use": true});
    }
    // Only models that list effort levels are sent thinking settings; older ones would reject them.
    if info.is_some_and(|info| !info.reasoning_levels.is_empty()) {
        let display = if request.show_thinking { "summarized" } else { "omitted" };
        body["thinking"] = json!({"type": "adaptive", "display": display});
        if let Some(level) = request.reasoning.filter(|level| info.is_some_and(|info| info.reasoning_levels.contains(level))) {
            body["output_config"] = json!({"effort": level.id()});
        }
    }
    body
}

/// Puts the pieces of a streamed response together.
#[derive(Default)]
struct Assembly {
    /// The content blocks as the API would give them whole.
    blocks: Vec<Value>,
    /// The arguments of tool calls arrive as pieces of JSON text.
    arguments: Map<String, Value>,
    usage: Usage,
    stop: Option<StopReason>,
    ended: bool,
}

fn append(block: &mut Value, field: &str, piece: &str) {
    let mut text = block[field].as_str().unwrap_or_default().to_owned();
    text.push_str(piece);
    block[field] = Value::String(text);
}

impl Assembly {
    fn count(&mut self, usage: &Value) {
        let set = |field: &mut u64, name: &str| {
            if let Some(value) = usage[name].as_u64() {
                *field = value;
            }
        };
        set(&mut self.usage.input, "input_tokens");
        set(&mut self.usage.output, "output_tokens");
        set(&mut self.usage.cache_read, "cache_read_input_tokens");
        set(&mut self.usage.cache_write, "cache_creation_input_tokens");
    }

    fn apply(&mut self, event: &Value, events: &mut EventSink<'_>, secrets: &[&str]) -> Result<(), ProviderError> {
        let index = event["index"].as_u64().and_then(|index| usize::try_from(index).ok()).unwrap_or(0);
        match event["type"].as_str().unwrap_or_default() {
            "message_start" => self.count(&event["message"]["usage"]),
            "content_block_start" => {
                let block = event["content_block"].clone();
                if block["type"] == "tool_use" {
                    events(StreamEvent::ToolCallStarted { name: block["name"].as_str().unwrap_or_default().to_owned() });
                }
                if index != self.blocks.len() {
                    return Err(ProviderError::protocol("Content blocks arrived out of order"));
                }
                self.blocks.push(block);
            }
            "content_block_delta" => {
                let Some(block) = self.blocks.get_mut(index) else {
                    return Err(ProviderError::protocol("A piece arrived for a block that was not started"));
                };
                let delta = &event["delta"];
                let piece = |name: &str| delta[name].as_str().unwrap_or_default().to_owned();
                match delta["type"].as_str().unwrap_or_default() {
                    "text_delta" => {
                        append(block, "text", &piece("text"));
                        events(StreamEvent::Text(piece("text")));
                    }
                    "thinking_delta" => {
                        append(block, "thinking", &piece("thinking"));
                        events(StreamEvent::Thinking(piece("thinking")));
                    }
                    "signature_delta" => append(block, "signature", &piece("signature")),
                    "input_json_delta" => {
                        let key = index.to_string();
                        let mut text = self.arguments.get(&key).and_then(Value::as_str).unwrap_or_default().to_owned();
                        text.push_str(&piece("partial_json"));
                        self.arguments.insert(key, Value::String(text));
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                if let Some(Value::String(text)) = self.arguments.remove(&index.to_string())
                    && let Some(block) = self.blocks.get_mut(index)
                    && !text.is_empty()
                {
                    // Arguments that are not valid JSON are left as text, which the turn loop refuses to run.
                    block["input"] = serde_json::from_str(&text).unwrap_or(Value::String(text));
                }
            }
            "message_delta" => {
                self.count(&event["usage"]);
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    self.stop = Some(match reason {
                        "tool_use" => StopReason::ToolUse,
                        "max_tokens" | "model_context_window_exceeded" => StopReason::MaxTokens,
                        "refusal" => StopReason::Refused,
                        "pause_turn" => StopReason::Paused,
                        _ => StopReason::Finished,
                    });
                }
            }
            "message_stop" => self.ended = true,
            "error" => {
                let kind = match event["error"]["type"].as_str() {
                    Some("overloaded_error" | "api_error") => ErrorKind::ServiceDown,
                    Some("rate_limit_error") => ErrorKind::RateLimited,
                    Some("authentication_error" | "permission_error") => ErrorKind::Authentication,
                    _ => ErrorKind::Rejected,
                };
                return Err(ProviderError::new(kind, event["error"]["message"].as_str().unwrap_or_default(), secrets));
            }
            _ => {}
        }
        Ok(())
    }

    fn finish(self, origin: String) -> Result<Response, ProviderError> {
        if !self.ended {
            return Err(ProviderError::new(ErrorKind::Unreachable, "The connection closed before the answer ended", &[]));
        }
        let mut blocks: Vec<Block> = self
            .blocks
            .iter()
            .filter_map(|block| {
                let text = |name: &str| block[name].as_str().unwrap_or_default().to_owned();
                match block["type"].as_str()? {
                    "text" => Some(Block::Text { text: text("text") }),
                    "thinking" => Some(Block::Thinking { text: text("thinking") }).filter(|_| !text("thinking").is_empty()),
                    "tool_use" => Some(Block::ToolCall(ToolCall { id: text("id"), name: text("name"), input: block["input"].clone() })),
                    _ => None,
                }
            })
            .collect();
        let stop = self.stop.unwrap_or(StopReason::Finished);
        // A refused or cut off response is not sent back as it was.
        let whole = !matches!(stop, StopReason::Refused | StopReason::MaxTokens);
        if whole && self.blocks.iter().any(|block| block["type"] == "thinking" || block["type"] == "redacted_thinking") {
            blocks.push(Block::Opaque { origin, data: Value::Array(self.blocks) });
        }
        Ok(Response { blocks, usage: self.usage, stop })
    }
}

#[async_trait]
impl Provider for Claude {
    fn origin(&self) -> String {
        "claude".to_owned()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        let secrets = [self.key.expose()];
        let list = http::json(self.request(reqwest::Method::GET, "/v1/models?limit=1000")?, &secrets).await?;
        let data = list["data"].as_array().ok_or_else(|| ProviderError::protocol("The model list is missing"))?;
        Ok(data.iter().filter_map(model_info).collect())
    }

    async fn stream(&self, request: Request, events: &mut EventSink<'_>) -> Result<Response, ProviderError> {
        let secrets = [self.key.expose()];
        let origin = self.origin_of(&request.model);
        let call = self.request(reqwest::Method::POST, "/v1/messages")?.body(body(&request, &origin).to_string());
        let mut lines = Lines::new(http::send(call, &secrets).await?);
        let mut assembly = Assembly::default();
        while !assembly.ended {
            let Some(event) = lines.next_event(&secrets).await? else { break };
            assembly.apply(&event, events, &secrets)?;
        }
        assembly.finish(origin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::ToolDefinition;
    use crate::providers::fake_server::{Answer, FakeServer};

    #[test]
    fn a_picture_the_user_attached_follows_the_text_of_the_message() {
        let message = Message::user_with("what is this?", vec![crate::model::Picture { id: "p1".into(), png: vec![1, 2, 3] }]);
        assert_eq!(content(&message, "x"), [json!({"type": "text", "text": "what is this?"}), json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "AQID"}})]);
    }

    #[tokio::test]
    async fn a_response_with_thinking_text_and_a_tool_call() {
        let server = FakeServer::start(vec![Answer::events(&[
            json!({"type": "message_start", "message": {"usage": {"input_tokens": 12, "cache_read_input_tokens": 3, "output_tokens": 1}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "hmm"}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "sig"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "Looking"}}),
            json!({"type": "content_block_stop", "index": 1}),
            json!({"type": "content_block_start", "index": 2, "content_block": {"type": "tool_use", "id": "t1", "name": "get_query", "input": {}}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "{\"name\":"}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "\"Q1\"}"}}),
            json!({"type": "content_block_stop", "index": 2}),
            json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 40}}),
            json!({"type": "message_stop"}),
        ])])
        .await;
        let provider = Claude::new(Some(&server.url), Secret::new("key-value"));
        let mut info = ModelInfo::named("claude-x");
        info.reasoning_levels = vec![ReasoningLevel::High];
        let request = Request {
            model: "claude-x".into(),
            system: "sys".into(),
            messages: vec![Message::user("hi")],
            tools: vec![ToolDefinition { name: "get_query".into(), description: "d".into(), input_schema: json!({"type": "object"}) }],
            reasoning: Some(ReasoningLevel::High),
            show_thinking: true,
            model_info: Some(info),
        };
        let mut seen = Vec::new();
        let response = provider.stream(request.clone(), &mut |event| seen.push(event)).await.unwrap();
        assert_eq!(response.stop, StopReason::ToolUse);
        assert_eq!(response.usage, Usage { input: 12, output: 40, cache_read: 3, cache_write: 0 });
        // One tool call per response.
        let sent = &server.received()[0].body;
        assert_eq!(sent["tool_choice"]["disable_parallel_tool_use"], true);
        assert!(seen.contains(&StreamEvent::Text("Looking".into())));
        let call = Message::assistant(response.blocks.clone()).tool_calls().next().cloned().unwrap();
        assert_eq!(call.input, json!({"name": "Q1"}));

        let sent = &server.received()[0];
        assert!(sent.head.contains("x-api-key: key-value"));
        assert_eq!(sent.body["thinking"], json!({"type": "adaptive", "display": "summarized"}));
        assert_eq!(sent.body["output_config"]["effort"], "high");

        // The thinking block goes back with its signature to the same model, and not to another.
        let message = Message::assistant(response.blocks);
        assert_eq!(content(&message, "claude:claude-x")[0]["signature"], "sig");
        assert!(content(&message, "claude:other").iter().all(|block| block["type"] != "thinking"));
    }

    #[tokio::test]
    async fn a_rejected_key_is_an_authentication_failure_without_the_key() {
        let server = FakeServer::start(vec![Answer {
            status: 401,
            body: json!({"type": "error", "error": {"type": "authentication_error", "message": "bad key key-value"}}).to_string(),
        }])
        .await;
        let error = Claude::new(Some(&server.url), Secret::new("key-value")).list_models().await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Authentication);
        assert!(!error.full_message().contains("key-value"));
    }

    #[tokio::test]
    async fn an_answer_that_stops_early_is_a_failure() {
        let server = FakeServer::start(vec![Answer::events(&[json!({"type": "message_start", "message": {}})])]).await;
        let provider = Claude::new(Some(&server.url), Secret::new("k"));
        let request = Request {
            model: "m".into(),
            system: String::new(),
            messages: vec![Message::user("hi")],
            tools: Vec::new(),
            reasoning: None,
            show_thinking: false,
            model_info: None,
        };
        assert_eq!(provider.stream(request, &mut |_| {}).await.unwrap_err().kind, ErrorKind::Unreachable);
    }

    /// A message written during a turn follows the results it travels with.
    #[test]
    fn a_message_written_during_a_turn_follows_the_results() {
        let message = Message {
            role: Role::User,
            blocks: vec![
                Block::ToolResult(crate::model::ToolResult { call_id: "c1".into(), name: "list_queries".into(), content: "cancelled".into(), is_error: false, images: Vec::new() }),
                Block::Text { text: "wait".into() },
            ],
        };
        let sent = content(&message, "claude:m");
        let sent = serde_json::to_string(&sent).unwrap();
        assert!(sent.find("cancelled").unwrap() < sent.find("wait").unwrap(), "{sent}");
    }
}
