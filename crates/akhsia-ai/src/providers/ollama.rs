//! Ollama, over its own chat API. Answers arrive as one JSON object on each line.

use async_trait::async_trait;
use base64::Engine;
use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::connection::Secret;
use crate::error::{ErrorKind, ProviderError};
use crate::http::{self, Lines};
use crate::model::{Block, ReasoningLevel, Role, StopReason, ToolCall, Usage};
use crate::provider::{EventSink, ModelInfo, Provider, Request, Response, StreamEvent};

/// The most context asked for. Ollama's own default is too small for tools, and a model's full context can need more
/// memory than the computer has.
const MAX_CONTEXT: u64 = 32_768;

pub struct Ollama {
    url: String,
    /// Sent as a bearer token when set: a server behind a proxy or a gateway may ask for one.
    token: Secret,
}

impl Ollama {
    pub fn new(url: &str, token: Secret) -> Self {
        Self { url: super::base(Some(url), crate::connection::DEFAULT_OLLAMA_URL), token }
    }

    /// The token as it is redacted from anything that may be shown.
    fn secrets(&self) -> Vec<&str> {
        if self.token.is_empty() { Vec::new() } else { vec![self.token.expose()] }
    }

    fn authorized(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.token.is_empty() { request } else { request.bearer_auth(self.token.expose()) }
    }

    fn post(&self, path: &str, body: &Value) -> Result<reqwest::RequestBuilder, ProviderError> {
        let request = http::client()?.post(format!("{}{path}", self.url)).header("content-type", "application/json").body(body.to_string());
        Ok(self.authorized(request))
    }

    /// What a model can do. A model whose details cannot be read is still listed.
    async fn describe(&self, name: String) -> ModelInfo {
        let mut info = ModelInfo::named(name);
        let Ok(request) = self.post("/api/show", &json!({"model": info.id})) else { return info };
        let Ok(details) = http::json(request, &self.secrets()).await else { return info };
        if let Some(capabilities) = details["capabilities"].as_array() {
            let has = |wanted: &str| capabilities.iter().any(|capability| capability == wanted);
            info.supports_tools = Some(has("tools"));
            info.supports_images = Some(has("vision"));
            if has("thinking") {
                info.reasoning_levels = vec![ReasoningLevel::Off, ReasoningLevel::Medium];
            }
        }
        info.context_window = details["model_info"]
            .as_object()
            .and_then(|fields| fields.iter().find(|(key, _)| key.ends_with(".context_length")))
            .and_then(|(_, value)| value.as_u64())
            .map(|length| length.min(MAX_CONTEXT));
        info
    }
}

fn encoded(png: &[u8]) -> Value {
    Value::String(base64::engine::general_purpose::STANDARD.encode(png))
}

fn messages(request: &Request) -> Vec<Value> {
    let mut messages = vec![json!({"role": "system", "content": request.system})];
    for message in &request.messages {
        for block in &message.blocks {
            if let Block::ToolResult(result) = block {
                let mut entry = json!({"role": "tool", "tool_name": result.name, "content": result.content});
                if !result.images.is_empty() {
                    entry["images"] = result.images.iter().map(|image| encoded(image)).collect();
                }
                messages.push(entry);
            }
        }
        let text = message.text();
        let calls: Vec<Value> = message
            .tool_calls()
            .map(|call| json!({"function": {"name": call.name, "arguments": call.input}}))
            .collect();
        let pictures: Vec<Value> = message.pictures().map(|picture| encoded(&picture.png)).collect();
        if text.is_empty() && calls.is_empty() && pictures.is_empty() {
            continue;
        }
        let role = if message.role == Role::User { "user" } else { "assistant" };
        let mut entry = json!({"role": role, "content": text});
        if !calls.is_empty() {
            entry["tool_calls"] = Value::Array(calls);
        }
        if !pictures.is_empty() {
            entry["images"] = Value::Array(pictures);
        }
        messages.push(entry);
    }
    messages
}

fn body(request: &Request) -> Value {
    let info = request.model_info.as_ref();
    let mut body = json!({"model": request.model, "messages": messages(request), "stream": true});
    if !request.tools.is_empty() {
        body["tools"] = request
            .tools
            .iter()
            .map(|tool| {
                json!({"type": "function", "function": {
                    "name": tool.name, "description": tool.description, "parameters": tool.input_schema,
                }})
            })
            .collect();
    }
    if info.is_some_and(|info| !info.reasoning_levels.is_empty())
        && let Some(level) = request.reasoning
    {
        body["think"] = Value::Bool(level != ReasoningLevel::Off);
    }
    if let Some(context) = info.and_then(|info| info.context_window) {
        body["options"] = json!({"num_ctx": context});
    }
    body
}

#[async_trait]
impl Provider for Ollama {
    fn origin(&self) -> String {
        "ollama".to_owned()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        let list = http::json(self.authorized(http::client()?.get(format!("{}/api/tags", self.url))), &self.secrets()).await?;
        let models = list["models"].as_array().ok_or_else(|| ProviderError::protocol("The model list is missing"))?;
        let names = models.iter().filter_map(|model| model["name"].as_str().map(str::to_owned));
        Ok(join_all(names.map(|name| self.describe(name))).await)
    }

    async fn stream(&self, request: Request, events: &mut EventSink<'_>) -> Result<Response, ProviderError> {
        let call = self.post("/api/chat", &body(&request))?;
        let secrets = self.secrets();
        let mut lines = Lines::new(http::send(call, &secrets).await?);
        let (mut text, mut thinking, mut calls) = (String::new(), String::new(), Vec::new());
        while let Some(line) = lines.next(&secrets).await? {
            if line.trim().is_empty() {
                continue;
            }
            let part: Value = serde_json::from_str(&line)
                .map_err(|error| ProviderError::protocol(format!("A line is not valid JSON: {error}")))?;
            if let Some(error) = part["error"].as_str() {
                return Err(ProviderError::new(ErrorKind::Rejected, error, &secrets));
            }
            let message = &part["message"];
            if let Some(piece) = message["thinking"].as_str().filter(|piece| !piece.is_empty()) {
                thinking.push_str(piece);
                events(StreamEvent::Thinking(piece.to_owned()));
            }
            if let Some(piece) = message["content"].as_str().filter(|piece| !piece.is_empty()) {
                text.push_str(piece);
                events(StreamEvent::Text(piece.to_owned()));
            }
            for asked in message["tool_calls"].as_array().into_iter().flatten() {
                let name = asked["function"]["name"].as_str().unwrap_or_default().to_owned();
                events(StreamEvent::ToolCallStarted { name: name.clone() });
                // Ollama gives calls no identifier, so one is made that is unique within the conversation.
                let id = format!("call_{}_{}", request.messages.len(), calls.len());
                calls.push(ToolCall { id, name, input: asked["function"]["arguments"].clone() });
            }
            if part["done"].as_bool() == Some(true) {
                let usage = Usage {
                    input: part["prompt_eval_count"].as_u64().unwrap_or(0),
                    output: part["eval_count"].as_u64().unwrap_or(0),
                    ..Usage::default()
                };
                let stop = if part["done_reason"] == "length" {
                    StopReason::MaxTokens
                } else if calls.is_empty() {
                    StopReason::Finished
                } else {
                    StopReason::ToolUse
                };
                let mut blocks = Vec::new();
                if !thinking.is_empty() {
                    blocks.push(Block::Thinking { text: thinking });
                }
                if !text.is_empty() {
                    blocks.push(Block::Text { text });
                }
                blocks.extend(calls.into_iter().map(Block::ToolCall));
                return Ok(Response { blocks, usage, stop });
            }
        }
        Err(ProviderError::new(ErrorKind::Unreachable, "The connection closed before the answer ended", &[]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Message, ToolResult};
    use crate::providers::fake_server::{Answer, FakeServer};

    #[test]
    fn a_picture_the_user_attached_follows_the_text_of_the_message() {
        let message = Message::user_with("what is this?", vec![crate::model::Picture { id: "p1".into(), png: vec![1, 2, 3] }]);
        let request = Request { model: "m".into(), system: String::new(), messages: vec![message], tools: Vec::new(), reasoning: None, show_thinking: false, model_info: None };
        assert_eq!(messages(&request)[1], json!({"role": "user", "content": "what is this?", "images": ["AQID"]}));
    }

    #[tokio::test]
    async fn models_are_listed_with_what_they_can_do() {
        let server = FakeServer::start(vec![
            Answer::ok(json!({"models": [{"name": "small"}]}).to_string()),
            Answer::ok(json!({"capabilities": ["completion", "tools", "thinking"], "model_info": {"x.context_length": 200_000}}).to_string()),
        ])
        .await;
        let models = Ollama::new(&server.url, Secret::default()).list_models().await.unwrap();
        assert_eq!(models[0].supports_tools, Some(true));
        assert_eq!(models[0].supports_images, Some(false));
        assert_eq!(models[0].context_window, Some(MAX_CONTEXT));
    }

    #[tokio::test]
    async fn a_streamed_answer_with_a_tool_call_and_its_tokens() {
        let server = FakeServer::start(vec![Answer::lines(&[
            json!({"message": {"role": "assistant", "content": "", "thinking": "hm"}, "done": false}),
            json!({"message": {"role": "assistant", "content": "One "}, "done": false}),
            json!({"message": {"role": "assistant", "content": "moment", "tool_calls": [{"function": {"name": "list_queries", "arguments": {}}}]}, "done": false}),
            json!({"message": {"role": "assistant", "content": ""}, "done": true, "done_reason": "stop", "prompt_eval_count": 20, "eval_count": 7}),
        ])])
        .await;
        let history = vec![
            Message::user("hi"),
            Message { role: Role::User, blocks: vec![Block::ToolResult(ToolResult { call_id: "c".into(), name: "list_queries".into(), content: "none".into(), is_error: false, images: Vec::new() })] },
        ];
        let request = Request { model: "small".into(), system: "sys".into(), messages: history, tools: Vec::new(), reasoning: None, show_thinking: false, model_info: None };
        let response = Ollama::new(&server.url, Secret::default()).stream(request, &mut |_| {}).await.unwrap();
        assert_eq!(response.stop, StopReason::ToolUse);
        assert_eq!(response.usage.total(), 27);
        assert_eq!(Message::assistant(response.blocks).text(), "One moment");
        let sent = server.received()[0].body["messages"].clone();
        assert_eq!(sent[0]["role"], "system");
        assert_eq!(sent[2]["role"], "tool");
    }

    /// The token is sent as a bearer token when there is one, and not when there is none.
    #[tokio::test]
    async fn an_optional_token_is_sent_as_a_bearer_token() {
        let server = FakeServer::start(vec![
            Answer::ok(json!({"models": []}).to_string()),
            Answer::ok(json!({"models": []}).to_string()),
        ])
        .await;
        Ollama::new(&server.url, Secret::new("ollama-token")).list_models().await.unwrap();
        Ollama::new(&server.url, Secret::default()).list_models().await.unwrap();
        let sent = server.received();
        assert!(sent[0].head.to_lowercase().contains("authorization: bearer ollama-token"), "{}", sent[0].head);
        assert!(!sent[1].head.to_lowercase().contains("authorization"), "{}", sent[1].head);
    }

    #[tokio::test]
    async fn a_server_that_is_not_there_is_unreachable() {
        // A port that was just free, with nothing listening.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let error = Ollama::new(&format!("http://127.0.0.1:{port}"), Secret::default()).list_models().await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Unreachable);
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
        let sent = messages(&Request { model: "m".into(), system: String::new(), messages: vec![message], tools: Vec::new(), reasoning: None, show_thinking: false, model_info: None });
        let sent = serde_json::to_string(&sent).unwrap();
        assert!(sent.find("cancelled").unwrap() < sent.find("wait").unwrap(), "{sent}");
    }
}
