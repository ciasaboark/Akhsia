//! OpenAI, over the Responses API, for both an API key and a ChatGPT sign-in. Nothing is stored on OpenAI's side: the
//! whole conversation is sent each time.

use async_trait::async_trait;
use base64::Engine;
use serde_json::{Value, json};

use crate::connection::Secret;
use crate::error::{ErrorKind, ProviderError};
use crate::http::{self, Lines};
use crate::model::{Block, Message, ReasoningLevel, Role, StopReason, ToolCall, Usage};
use crate::provider::{EventSink, ModelInfo, Provider, Request, Response, StreamEvent};

const DEFAULT_URL: &str = "https://api.openai.com";

/// The group the tools are put in for a ChatGPT sign-in, which only accepts grouped tools.
const NAMESPACE: &str = "akhsia";

/// Parts of the names of models that cannot hold this kind of conversation.
const NOT_CHAT: [&str; 9] = ["audio", "realtime", "image", "tts", "transcribe", "embedding", "moderation", "search", "instruct"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth {
    ApiKey,
    SignIn,
    /// An Azure OpenAI resource: the same Responses API, with the key sent in an `api-key` header. Azure's
    /// documentation for it does not mention `parallel_tool_calls`, so that is not sent.
    AzureKey,
}

pub struct OpenAi {
    url: String,
    token: Secret,
    auth: Auth,
}

impl OpenAi {
    pub fn new(url: Option<&str>, token: Secret, auth: Auth) -> Self {
        Self { url: super::base(url, DEFAULT_URL), token, auth }
    }

    fn request(&self, method: reqwest::Method, path: &str) -> Result<reqwest::RequestBuilder, ProviderError> {
        Ok(http::client()?
            .request(method, format!("{}{path}", self.url))
            .bearer_auth(self.token.expose())
            .header("content-type", "application/json"))
    }

    fn origin_of(&self, model: &str) -> String {
        format!("openai:{model}")
    }
}

/// What is known from a model's name; the model list says nothing about abilities.
pub(super) fn model_info(id: &str, name: &str) -> ModelInfo {
    let reasons = id.starts_with("gpt-5") || id.starts_with("gpt-6") || (id.starts_with('o') && id[1..].starts_with(|c: char| c.is_ascii_digit()));
    ModelInfo {
        id: id.to_owned(),
        name: name.to_owned(),
        reasoning_levels: if reasons { vec![ReasoningLevel::Low, ReasoningLevel::Medium, ReasoningLevel::High] } else { Vec::new() },
        supports_images: reasons.then_some(true),
        ..ModelInfo::default()
    }
}

fn is_chat_model(id: &str) -> bool {
    let known = id.starts_with("gpt-") || (id.starts_with('o') && id[1..].starts_with(|c: char| c.is_ascii_digit()));
    known && !NOT_CHAT.iter().any(|part| id.contains(part))
}

fn picture(png: &[u8]) -> Value {
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    json!({"type": "input_image", "image_url": format!("data:image/png;base64,{data}")})
}

pub(super) fn input(messages: &[Message], origin: &str, auth: Auth) -> Vec<Value> {
    let mut input = Vec::new();
    for message in messages {
        // A response of this model goes back exactly as it came, reasoning included.
        if let Some(items) = message.blocks.iter().find_map(|block| match block {
            Block::Opaque { origin: written_by, data } if written_by == origin => data.as_array(),
            _ => None,
        }) {
            input.extend(items.iter().cloned());
            continue;
        }
        // Pictures go in one message with the text they follow.
        let mut parts = Vec::new();
        let with_pictures = message.pictures().next().is_some();
        for block in &message.blocks {
            match block {
                Block::Text { text } if with_pictures && !text.is_empty() => parts.push(json!({"type": "input_text", "text": text})),
                Block::Picture(attached) => parts.push(picture(&attached.png)),
                Block::Text { text } if !text.is_empty() => {
                    let role = if message.role == Role::User { "user" } else { "assistant" };
                    input.push(json!({"role": role, "content": text}));
                }
                Block::ToolCall(call) => {
                    let mut item = json!({"type": "function_call", "call_id": call.id, "name": call.name, "arguments": call.input.to_string()});
                    if auth == Auth::SignIn {
                        item["namespace"] = Value::String(NAMESPACE.to_owned());
                    }
                    input.push(item);
                }
                Block::ToolResult(result) => {
                    let output = if result.images.is_empty() {
                        Value::String(result.content.clone())
                    } else {
                        let mut parts = vec![json!({"type": "input_text", "text": result.content})];
                        parts.extend(result.images.iter().map(|image| picture(image)));
                        Value::Array(parts)
                    };
                    input.push(json!({"type": "function_call_output", "call_id": result.call_id, "output": output}));
                }
                Block::Text { .. } | Block::Thinking { .. } | Block::Opaque { .. } => {}
            }
        }
        if !parts.is_empty() {
            input.push(json!({"role": "user", "content": parts}));
        }
    }
    input
}

pub(super) fn body(request: &Request, origin: &str, auth: Auth) -> Value {
    let mut body = json!({
        "model": request.model,
        "instructions": request.system,
        "input": input(&request.messages, origin, auth),
        "store": false,
        "stream": true,
    });
    if !request.tools.is_empty() {
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                json!({"type": "function", "name": tool.name, "description": tool.description,
                       "parameters": tool.input_schema, "strict": false})
            })
            .collect();
        body["tools"] = match auth {
            Auth::ApiKey | Auth::AzureKey => Value::Array(tools),
            Auth::SignIn => json!([{"type": "namespace", "name": NAMESPACE, "description": "Tools of the Akhsia application.", "tools": tools}]),
        };
        // One tool call per response, as the agent carries them out one at a time. The sign-in service takes no such setting.
        if auth == Auth::ApiKey {
            body["parallel_tool_calls"] = Value::Bool(false);
        }
    }
    let reasons = request.model_info.as_ref().is_some_and(|info| !info.reasoning_levels.is_empty());
    if reasons {
        let mut reasoning = json!({});
        if let Some(level) = request.reasoning {
            reasoning["effort"] = Value::String(if level == ReasoningLevel::Off { "none".to_owned() } else { level.id().to_owned() });
        }
        if request.show_thinking {
            reasoning["summary"] = Value::String("auto".to_owned());
        }
        body["reasoning"] = reasoning;
        // Needed to send reasoning back when nothing is stored.
        body["include"] = json!(["reasoning.encrypted_content"]);
    }
    body
}

pub(super) fn usage(response: &Value) -> Usage {
    let usage = &response["usage"];
    let cached = usage["input_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0);
    Usage {
        input: usage["input_tokens"].as_u64().unwrap_or(0).saturating_sub(cached),
        output: usage["output_tokens"].as_u64().unwrap_or(0),
        cache_read: cached,
        cache_write: 0,
    }
}

pub(super) fn failure(error: &Value, secrets: &[&str]) -> ProviderError {
    let code = error["code"].as_str().unwrap_or_default();
    let kind = match code {
        "subscription_sharing_usage_limit_exceeded" | "rate_limit_exceeded" | "insufficient_quota" => ErrorKind::RateLimited,
        "subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable" | "server_error" => ErrorKind::ServiceDown,
        _ => ErrorKind::Rejected,
    };
    let message = error["message"].as_str().unwrap_or_default();
    ProviderError::new(kind, format!("{code} {message}"), secrets)
}

/// Builds the response from the finished output items.
pub(super) fn response(items: Vec<Value>, usage: Usage, cut: Option<StopReason>, origin: String) -> Response {
    let mut blocks = Vec::new();
    let mut refused = false;
    for item in &items {
        let text = |name: &str| item[name].as_str().unwrap_or_default().to_owned();
        match item["type"].as_str().unwrap_or_default() {
            "message" => {
                for part in item["content"].as_array().into_iter().flatten() {
                    refused |= part["type"] == "refusal";
                    if let Some(said) = part["text"].as_str().or_else(|| part["refusal"].as_str()) {
                        blocks.push(Block::Text { text: said.to_owned() });
                    }
                }
            }
            "reasoning" => {
                for part in item["summary"].as_array().into_iter().flatten() {
                    if let Some(summary) = part["text"].as_str() {
                        blocks.push(Block::Thinking { text: summary.to_owned() });
                    }
                }
            }
            "function_call" => {
                let arguments = text("arguments");
                let input = serde_json::from_str(&arguments).unwrap_or(Value::String(arguments));
                blocks.push(Block::ToolCall(ToolCall { id: text("call_id"), name: text("name"), input }));
            }
            _ => {}
        }
    }
    let calls = blocks.iter().any(|block| matches!(block, Block::ToolCall(_)));
    let stop = cut.unwrap_or(if refused {
        StopReason::Refused
    } else if calls {
        StopReason::ToolUse
    } else {
        StopReason::Finished
    });
    if !matches!(stop, StopReason::Refused | StopReason::MaxTokens) && items.iter().any(|item| item["type"] == "reasoning") {
        blocks.push(Block::Opaque { origin, data: Value::Array(items) });
    }
    Response { blocks, usage, stop }
}

#[async_trait]
impl Provider for OpenAi {
    fn origin(&self) -> String {
        "openai".to_owned()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        let secrets = [self.token.expose()];
        let list = http::json(self.request(reqwest::Method::GET, "/v1/models")?, &secrets).await?;
        let missing = || ProviderError::protocol("The model list is missing");
        match self.auth {
            Auth::ApiKey | Auth::AzureKey => {
                let data = list["data"].as_array().ok_or_else(missing)?;
                let mut ids: Vec<&str> = data.iter().filter_map(|model| model["id"].as_str()).filter(|id| is_chat_model(id)).collect();
                ids.sort_unstable();
                Ok(ids.into_iter().map(|id| model_info(id, id)).collect())
            }
            // The list for a sign-in is in the order to be shown, with some entries not meant to be.
            Auth::SignIn => Ok(list["models"]
                .as_array()
                .ok_or_else(missing)?
                .iter()
                .filter(|model| model["visibility"] == "list")
                .filter_map(|model| {
                    let slug = model["slug"].as_str()?;
                    Some(model_info(slug, model["display_name"].as_str().unwrap_or(slug)))
                })
                .collect()),
        }
    }

    async fn stream(&self, request: Request, events: &mut EventSink<'_>) -> Result<Response, ProviderError> {
        let secrets = [self.token.expose()];
        let origin = self.origin_of(&request.model);
        let call = self.request(reqwest::Method::POST, "/v1/responses")?.body(body(&request, &origin, self.auth).to_string());
        let lines = Lines::new(http::send(call, &secrets).await?);
        answer(lines, origin, &secrets, events).await
    }
}

/// Reads the events of one response, as OpenAI and Azure OpenAI both send them, into the whole response.
pub(super) async fn answer(mut lines: Lines, origin: String, secrets: &[&str], events: &mut EventSink<'_>) -> Result<Response, ProviderError> {
    {
        let mut items = Vec::new();
        while let Some(event) = lines.next_event(secrets).await? {
            let delta = || event["delta"].as_str().unwrap_or_default().to_owned();
            match event["type"].as_str().unwrap_or_default() {
                "response.output_text.delta" | "response.refusal.delta" => events(StreamEvent::Text(delta())),
                "response.reasoning_summary_text.delta" => events(StreamEvent::Thinking(delta())),
                "response.output_item.added" if event["item"]["type"] == "function_call" => {
                    events(StreamEvent::ToolCallStarted { name: event["item"]["name"].as_str().unwrap_or_default().to_owned() });
                }
                "response.output_item.done" => items.push(event["item"].clone()),
                "response.completed" => return Ok(response(items, usage(&event["response"]), None, origin)),
                "response.incomplete" => {
                    let cut = if event["response"]["incomplete_details"]["reason"] == "content_filter" {
                        StopReason::Refused
                    } else {
                        StopReason::MaxTokens
                    };
                    return Ok(response(items, usage(&event["response"]), Some(cut), origin));
                }
                "response.failed" => return Err(failure(&event["response"]["error"], secrets)),
                "error" => return Err(failure(event.get("error").unwrap_or(&event), secrets)),
                _ => {}
            }
        }
        Err(ProviderError::new(ErrorKind::Unreachable, "The connection closed before the answer ended", secrets))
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
        let sent = input(&[message], "x", Auth::ApiKey);
        assert_eq!(sent, [json!({"role": "user", "content": [{"type": "input_text", "text": "what is this?"}, {"type": "input_image", "image_url": "data:image/png;base64,AQID"}]})]);
    }

    fn request() -> Request {
        Request {
            model: "gpt-5-x".into(),
            system: "sys".into(),
            messages: vec![Message::user("hi")],
            tools: vec![ToolDefinition { name: "list_queries".into(), description: "d".into(), input_schema: json!({"type": "object"}) }],
            reasoning: Some(ReasoningLevel::Low),
            show_thinking: false,
            model_info: Some(model_info("gpt-5-x", "x")),
        }
    }

    #[tokio::test]
    async fn a_streamed_response_with_reasoning_and_a_call() {
        let server = FakeServer::start(vec![Answer::events(&[
            json!({"type": "response.output_item.done", "item": {"type": "reasoning", "id": "rs", "summary": [], "encrypted_content": "x"}}),
            json!({"type": "response.output_text.delta", "delta": "Sure"}),
            json!({"type": "response.output_item.done", "item": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Sure"}]}}),
            json!({"type": "response.output_item.done", "item": {"type": "function_call", "call_id": "c1", "name": "list_queries", "arguments": "{}"}}),
            json!({"type": "response.completed", "response": {"usage": {"input_tokens": 100, "input_tokens_details": {"cached_tokens": 40}, "output_tokens": 9}}}),
        ])])
        .await;
        let provider = OpenAi::new(Some(&server.url), Secret::new("token-value"), Auth::ApiKey);
        let response = provider.stream(request(), &mut |_| {}).await.unwrap();
        assert_eq!(response.stop, StopReason::ToolUse);
        assert_eq!(response.usage, Usage { input: 60, output: 9, cache_read: 40, cache_write: 0 });
        let body = &server.received()[0].body;
        assert_eq!(body["store"], false);
        assert_eq!(body["tools"][0]["type"], "function");
        assert_eq!(body["parallel_tool_calls"], false);
        // Everything goes back as it came to the same model.
        let message = Message::assistant(response.blocks);
        assert_eq!(input(std::slice::from_ref(&message), "openai:gpt-5-x", Auth::ApiKey)[0]["encrypted_content"], "x");
        assert_eq!(input(std::slice::from_ref(&message), "openai:other", Auth::ApiKey).len(), 2);
    }

    #[test]
    fn a_sign_in_groups_its_tools_and_sends_no_limits() {
        let body = body(&request(), "openai:gpt-5-x", Auth::SignIn);
        assert_eq!(body["tools"][0]["type"], "namespace");
        assert_eq!(body["tools"][0]["tools"][0]["name"], "list_queries");
        for unsupported in ["max_output_tokens", "temperature", "previous_response_id", "truncation", "user", "metadata"] {
            assert!(body.get(unsupported).is_none(), "{unsupported}");
        }
    }

    #[tokio::test]
    async fn a_used_up_plan_is_a_rate_limit() {
        let server = FakeServer::start(vec![Answer::events(&[json!({"type": "response.failed", "response": {"error": {"code": "subscription_sharing_usage_limit_exceeded", "message": "limit"}}})])]).await;
        let provider = OpenAi::new(Some(&server.url), Secret::new("t"), Auth::SignIn);
        assert_eq!(provider.stream(request(), &mut |_| {}).await.unwrap_err().kind, ErrorKind::RateLimited);
    }

    #[test]
    fn only_conversation_models_are_offered() {
        assert!(is_chat_model("gpt-5.1"));
        assert!(is_chat_model("o4-mini"));
        for id in ["gpt-realtime", "text-embedding-3", "omni-moderation", "whisper-1", "gpt-image-1"] {
            assert!(!is_chat_model(id), "{id}");
        }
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
        let sent = input(std::slice::from_ref(&message), "openai:m", Auth::ApiKey);
        let sent = serde_json::to_string(&sent).unwrap();
        assert!(sent.find("cancelled").unwrap() < sent.find("wait").unwrap(), "{sent}");
    }
}
