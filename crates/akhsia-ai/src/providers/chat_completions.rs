//! Servers that speak the OpenAI chat completions API: model servers on the user's network, and services that copy that
//! API. The user gives the address the API is at, such as `http://10.0.0.5:8000/v1`, and may give a token.

use std::collections::BTreeMap;

use async_trait::async_trait;
use base64::Engine;
use serde_json::{Value, json};

use crate::connection::Secret;
use crate::error::{ErrorKind, ProviderError};
use crate::http::{self, Lines};
use crate::model::{Block, ReasoningLevel, Role, StopReason, ToolCall, Usage};
use crate::provider::{EventSink, ModelInfo, Provider, Request, Response, StreamEvent};

pub struct ChatCompletions {
    /// The address the API is at, without a trailing slash.
    url: String,
    /// Sent as a bearer token when set.
    token: Secret,
}

impl ChatCompletions {
    pub fn new(url: &str, token: Secret) -> Self {
        Self { url: super::base(Some(url), ""), token }
    }

    fn secrets(&self) -> Vec<&str> {
        if self.token.is_empty() { Vec::new() } else { vec![self.token.expose()] }
    }

    /// A GET that answers with JSON, or `None` when the server does not give that.
    async fn get_json(&self, url: &str) -> Option<Value> {
        let secrets = self.secrets();
        let request = http::client().ok()?.get(url);
        let request = if self.token.is_empty() { request } else { request.bearer_auth(self.token.expose()) };
        http::json(request, &secrets).await.ok()
    }

    fn request(&self, method: reqwest::Method, path: &str) -> Result<reqwest::RequestBuilder, ProviderError> {
        let request = http::client()?.request(method, format!("{}{path}", self.url)).header("content-type", "application/json");
        Ok(if self.token.is_empty() { request } else { request.bearer_auth(self.token.expose()) })
    }
}

/// The entry for `model` in a list of models: a bare list, a `data` list, or an object keyed by the model's name.
fn entry_for<'a>(list: &'a Value, model: &str) -> Option<&'a Value> {
    let entries = list.as_array().or_else(|| list["data"].as_array());
    entries
        .and_then(|entries| entries.iter().find(|entry| entry["id"].as_str() == Some(model) || entry["name"].as_str() == Some(model)))
        .or_else(|| list.get(model))
}

/// The levels offered for a model the server says can think, as `reasoning_effort` takes them. A model it does not say
/// that of gets none, so that `reasoning_effort` is never sent to it: some servers fail a request that has it for a
/// model that cannot think.
const REASONING_LEVELS: [ReasoningLevel; 3] = [ReasoningLevel::Low, ReasoningLevel::Medium, ReasoningLevel::High];

/// Whether an entry of a server's own model details says that the model can think. LocalAI lists `thinking` among the
/// capabilities of each model.
fn thinks(entry: &Value) -> bool {
    entry["capabilities"]
        .as_array()
        .is_some_and(|capabilities| capabilities.iter().any(|capability| matches!(capability.as_str(), Some("thinking" | "reasoning"))))
}

/// Whether an entry of a server's model details says that the model takes pictures, or `None` when it does not say.
/// A list of what the model reads settles it either way. A list of capabilities only counts when it names pictures:
/// servers do not all list everything there.
fn sees(entry: &Value) -> Option<bool> {
    let names = |list: &Value, wanted: &[&str]| {
        list.as_array().map(|items| items.iter().filter_map(Value::as_str).any(|item| wanted.contains(&item)))
    };
    if names(&entry["capabilities"], &["vision", "multimodal"]) == Some(true) {
        return Some(true);
    }
    names(&entry["input_modalities"], &["image"]).or_else(|| names(&entry["architecture"]["input_modalities"], &["image"]))
}

/// The keys servers use for the size of the context a model reads, in the order they are preferred. The training
/// context is left out: a model may read less than it was trained on, when the server is set up that way.
const SIZE_KEYS: [&str; 7] =
    ["loaded_context_length", "n_ctx", "context_size", "context_window", "max_context_length", "max_model_len", "context_length"];

/// The context size named in an entry, wherever in it the server puts it.
fn size_in(value: &Value) -> Option<u64> {
    match value {
        Value::Object(map) => SIZE_KEYS
            .iter()
            .find_map(|key| map.get(*key).and_then(Value::as_u64))
            .or_else(|| map.values().find_map(size_in)),
        Value::Array(items) => items.iter().find_map(size_in),
        _ => None,
    }
}

fn picture(png: &[u8]) -> Value {
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    json!({"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{data}")}})
}

/// The pictures of the tool results in a message, each under a line saying which call it belongs to.
fn pictures(blocks: &[Block]) -> Vec<Value> {
    let mut parts = Vec::new();
    for block in blocks {
        let Block::ToolResult(result) = block else { continue };
        if result.images.is_empty() {
            continue;
        }
        // Some servers drop pictures without an error when the model cannot see, which only the model can notice.
        let label = format!(
            "[Sent by the application, not written by the user: the picture returned by {}, call {}. If you cannot see a picture here, say so and do not describe it.]",
            result.name, result.call_id
        );
        parts.push(json!({"type": "text", "text": label}));
        parts.extend(result.images.iter().map(|image| picture(image)));
    }
    parts
}

/// The conversation in the form the API takes. Thinking and data kept for other providers are not sent back. The API
/// takes no pictures in tool results, so they follow in a user message, after all the results they came with.
fn messages(request: &Request) -> Vec<Value> {
    let mut messages = vec![json!({"role": "system", "content": request.system})];
    for message in &request.messages {
        for block in &message.blocks {
            if let Block::ToolResult(result) = block {
                messages.push(json!({"role": "tool", "tool_call_id": result.call_id, "content": result.content}));
            }
        }
        let text = message.text();
        let calls: Vec<Value> = message
            .tool_calls()
            .map(|call| json!({"id": call.id, "type": "function", "function": {"name": call.name, "arguments": call.input.to_string()}}))
            .collect();
        let mut parts = pictures(&message.blocks);
        if text.is_empty() && calls.is_empty() && parts.is_empty() {
            continue;
        }
        if message.role == Role::User {
            let attached: Vec<Value> = message.pictures().map(|attached| picture(&attached.png)).collect();
            if !parts.is_empty() || !attached.is_empty() {
                if !text.is_empty() {
                    parts.push(json!({"type": "text", "text": text}));
                }
                parts.extend(attached);
                messages.push(json!({"role": "user", "content": parts}));
            } else if !text.is_empty() {
                messages.push(json!({"role": "user", "content": text}));
            }
            continue;
        }
        let mut entry = json!({"role": "assistant", "content": if text.is_empty() { Value::Null } else { Value::String(text) }});
        if !calls.is_empty() {
            entry["tool_calls"] = Value::Array(calls);
        }
        messages.push(entry);
    }
    messages
}

fn body(request: &Request) -> Value {
    let mut body = json!({
        "model": request.model,
        "messages": messages(request),
        "stream": true,
        "stream_options": {"include_usage": true},
    });
    if !request.tools.is_empty() {
        body["tools"] = request
            .tools
            .iter()
            .map(|tool| json!({"type": "function", "function": {"name": tool.name, "description": tool.description, "parameters": tool.input_schema}}))
            .collect();
    }
    // Only a level the model was found to take is sent; the model's default sends nothing.
    if let Some(level) = request.reasoning
        && request.model_info.as_ref().is_some_and(|info| info.reasoning_levels.contains(&level))
    {
        body["reasoning_effort"] = Value::String(level.id().to_owned());
    }
    body
}

/// A call as it is built up from its pieces, which arrive in order under the same index.
#[derive(Default)]
struct Pending {
    id: String,
    name: String,
    arguments: String,
}

fn usage(value: &Value) -> Usage {
    let cached = value["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0);
    Usage {
        input: value["prompt_tokens"].as_u64().unwrap_or(0).saturating_sub(cached),
        output: value["completion_tokens"].as_u64().unwrap_or(0),
        cache_read: cached,
        cache_write: 0,
    }
}

#[async_trait]
impl Provider for ChatCompletions {
    fn origin(&self) -> String {
        "openai_compatible".to_owned()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        let secrets = self.secrets();
        let list = http::json(self.request(reqwest::Method::GET, "/models")?, &secrets).await?;
        let models = list["data"].as_array().ok_or_else(|| ProviderError::protocol("The model list is missing"))?;
        // The standard list says nothing of thinking or pictures. LocalAI says it in its own details of each model; a
        // server without them leaves every model without levels. Some servers add what a model reads to the list.
        let details = self.get_json(&format!("{}/models/capabilities", self.url)).await;
        Ok(models
            .iter()
            .filter_map(|model| Some((model, model["id"].as_str()?)))
            .map(|(model, id)| {
                let mut info = ModelInfo::named(id);
                let entry = details.as_ref().and_then(|details| entry_for(details, id));
                if entry.is_some_and(thinks) {
                    info.reasoning_levels = REASONING_LEVELS.to_vec();
                }
                info.supports_images = entry.and_then(sees).or_else(|| sees(model));
                info
            })
            .collect())
    }

    /// Asks the places servers report the size in, in turn, and takes the first answer for the model. Each place is
    /// one that a known server offers, so a server that offers none answers `None`, as does one that fails to say.
    async fn context_window(&self, model: &str) -> Option<u64> {
        let base = self.url.as_str();
        // The servers' own addresses sit beside the API's, which is usually at a `/v1` path.
        let root = base.strip_suffix("/v1").unwrap_or(base);
        // LocalAI: the capabilities of each model, which include the context it reads.
        if let Some(list) = self.get_json(&format!("{base}/models/capabilities")).await
            && let Some(size) = entry_for(&list, model).and_then(size_in)
        {
            return Some(size);
        }
        // llama.cpp's server: its own settings, for the model it is running.
        if let Some(props) = self.get_json(&format!("{root}/props")).await
            && let Some(size) = props["default_generation_settings"]["n_ctx"].as_u64().or_else(|| props["n_ctx"].as_u64())
        {
            return Some(size);
        }
        // vLLM and other servers that give the length in the standard model list.
        if let Some(list) = self.get_json(&format!("{base}/models")).await
            && let Some(size) = entry_for(&list, model).and_then(size_in)
        {
            return Some(size);
        }
        // LM Studio: its own listing, which says how much each loaded model reads.
        if let Some(list) = self.get_json(&format!("{root}/api/v0/models")).await
            && let Some(size) = entry_for(&list, model).and_then(size_in)
        {
            return Some(size);
        }
        None
    }

    async fn stream(&self, request: Request, events: &mut EventSink<'_>) -> Result<Response, ProviderError> {
        let secrets = self.secrets();
        let call = self.request(reqwest::Method::POST, "/chat/completions")?.body(body(&request).to_string());
        let mut answer = Lines::new(http::send(call, &secrets).await?);
        let (mut text, mut thinking) = (String::new(), String::new());
        let mut pending: BTreeMap<u64, Pending> = BTreeMap::new();
        let mut finish: Option<String> = None;
        let mut used = Usage::default();
        while let Some(part) = answer.next_event(&secrets).await? {
            if let Some(error) = part["error"]["message"].as_str().or_else(|| part["error"].as_str()) {
                // Some servers report a request that is too large as an event in the stream, not as a failed request.
                if let Some(limit) = crate::error::context_overflow(error) {
                    return Err(ProviderError::context_full(error, limit, &secrets));
                }
                return Err(ProviderError::new(ErrorKind::Rejected, error, &secrets));
            }
            if part["usage"].is_object() {
                used = usage(&part["usage"]);
            }
            for choice in part["choices"].as_array().into_iter().flatten() {
                if let Some(reason) = choice["finish_reason"].as_str() {
                    finish = Some(reason.to_owned());
                }
                let delta = &choice["delta"];
                // The model's thinking, which servers name `reasoning` (Ollama, LocalAI, OpenRouter) or
                // `reasoning_content` (llama.cpp, vLLM, LM Studio, DeepSeek).
                if let Some(piece) = delta["reasoning"].as_str().or_else(|| delta["reasoning_content"].as_str()).filter(|piece| !piece.is_empty()) {
                    thinking.push_str(piece);
                    events(StreamEvent::Thinking(piece.to_owned()));
                }
                if let Some(piece) = delta["content"].as_str().filter(|piece| !piece.is_empty()) {
                    text.push_str(piece);
                    events(StreamEvent::Text(piece.to_owned()));
                }
                for asked in delta["tool_calls"].as_array().into_iter().flatten() {
                    let index = asked["index"].as_u64().unwrap_or(0);
                    let call = pending.entry(index).or_default();
                    if let Some(id) = asked["id"].as_str().filter(|id| !id.is_empty()) {
                        call.id = id.to_owned();
                    }
                    if let Some(name) = asked["function"]["name"].as_str().filter(|name| !name.is_empty()) {
                        if call.name.is_empty() {
                            events(StreamEvent::ToolCallStarted { name: name.to_owned() });
                        }
                        call.name.push_str(name);
                    }
                    if let Some(piece) = asked["function"]["arguments"].as_str() {
                        call.arguments.push_str(piece);
                    }
                }
            }
        }
        let mut blocks = Vec::new();
        if !thinking.is_empty() {
            blocks.push(Block::Thinking { text: thinking });
        }
        if !text.is_empty() {
            blocks.push(Block::Text { text });
        }
        for (index, call) in pending {
            // A call without an identifier gets one that is unique within the response.
            let id = if call.id.is_empty() { format!("call_{index}") } else { call.id };
            let input = if call.arguments.trim().is_empty() {
                json!({})
            } else {
                serde_json::from_str(&call.arguments).unwrap_or(Value::String(call.arguments))
            };
            blocks.push(Block::ToolCall(ToolCall { id, name: call.name, input }));
        }
        let has_calls = blocks.iter().any(|block| matches!(block, Block::ToolCall(_)));
        let stop = match finish.as_deref() {
            Some("length") => StopReason::MaxTokens,
            Some("content_filter") => StopReason::Refused,
            _ if has_calls => StopReason::ToolUse,
            _ => StopReason::Finished,
        };
        Ok(Response { blocks, usage: used, stop })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Message, ToolResult};
    use crate::provider::ToolDefinition;
    use crate::providers::fake_server::{Answer, FakeServer};

    #[test]
    fn a_picture_the_user_attached_follows_the_text_of_the_message() {
        let message = Message::user_with("what is this?", vec![crate::model::Picture { id: "p1".into(), png: vec![1, 2, 3] }]);
        assert_eq!(messages(&request(vec![message]))[1], json!({"role": "user", "content": [{"type": "text", "text": "what is this?"}, {"type": "image_url", "image_url": {"url": "data:image/png;base64,AQID"}}]}));
    }

    fn request(messages: Vec<Message>) -> Request {
        Request {
            model: "local-model".into(),
            system: "sys".into(),
            messages,
            tools: vec![ToolDefinition { name: "list_queries".into(), description: "d".into(), input_schema: json!({"type": "object"}) }],
            reasoning: None,
            show_thinking: false,
            model_info: None,
        }
    }

    #[tokio::test]
    async fn models_come_from_the_list_at_the_address_with_the_token() {
        let server = FakeServer::start(vec![
            Answer::ok(json!({"object": "list", "data": [{"id": "a"}, {"id": "b"}]}).to_string()),
            Answer { status: 404, body: String::new() },
        ])
        .await;
        let provider = ChatCompletions::new(&format!("{}/v1/", server.url), Secret::new("lab-token"));
        let models = provider.list_models().await.unwrap();
        assert_eq!(models.iter().map(|model| model.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(models.iter().all(|model| model.reasoning_levels.is_empty()), "a server that does not say which models think gives no levels");
        let sent = &server.received()[0];
        assert!(sent.head.starts_with("GET /v1/models "), "{}", sent.head);
        assert!(sent.head.to_lowercase().contains("authorization: bearer lab-token"), "{}", sent.head);
    }

    #[tokio::test]
    async fn no_token_means_no_authorization_header() {
        let server = FakeServer::start(vec![Answer::ok(json!({"data": []}).to_string())]).await;
        ChatCompletions::new(&format!("{}/v1", server.url), Secret::default()).list_models().await.unwrap();
        assert!(!server.received()[0].head.to_lowercase().contains("authorization"));
    }

    #[tokio::test]
    async fn a_streamed_answer_with_text_a_split_tool_call_and_usage() {
        let server = FakeServer::start(vec![Answer::events(&[
            json!({"choices": [{"index": 0, "delta": {"role": "assistant", "content": "Let me "}, "finish_reason": null}]}),
            json!({"choices": [{"index": 0, "delta": {"content": "look."}, "finish_reason": null}]}),
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "id": "call_1", "type": "function", "function": {"name": "list_q", "arguments": ""}}]}, "finish_reason": null}]}),
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "function": {"name": "ueries", "arguments": "{\"na"}}]}, "finish_reason": null}]}),
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "function": {"arguments": "me\":\"Q1\"}"}}]}, "finish_reason": null}]}),
            json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls"}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 30, "completion_tokens": 9, "prompt_tokens_details": {"cached_tokens": 10}}}),
        ])])
        .await;
        let provider = ChatCompletions::new(&server.url, Secret::new("t"));
        let mut seen = Vec::new();
        let response = provider.stream(request(vec![Message::user("hi")]), &mut |event| seen.push(event)).await.unwrap();
        assert_eq!(response.stop, StopReason::ToolUse);
        assert_eq!(response.usage, Usage { input: 20, output: 9, cache_read: 10, cache_write: 0 });
        assert_eq!(Message::assistant(response.blocks.clone()).text(), "Let me look.");
        let calls: Vec<&ToolCall> = response.blocks.iter().filter_map(|block| match block { Block::ToolCall(call) => Some(call), _ => None }).collect();
        assert_eq!(calls.len(), 1);
        assert_eq!((calls[0].id.as_str(), calls[0].name.as_str()), ("call_1", "list_queries"));
        assert_eq!(calls[0].input, json!({"name": "Q1"}));
        assert!(seen.contains(&StreamEvent::ToolCallStarted { name: "list_q".into() }));
        let sent = &server.received()[0].body;
        assert_eq!(sent["stream_options"]["include_usage"], true);
        assert_eq!(sent["tools"][0]["function"]["name"], "list_queries");
        assert_eq!(sent["messages"][0]["role"], "system");
    }

    #[tokio::test]
    async fn models_the_server_says_can_think_get_reasoning_levels() {
        let server = FakeServer::start(vec![
            Answer::ok(json!({"object": "list", "data": [{"id": "thinker"}, {"id": "plain"}]}).to_string()),
            Answer::ok(json!({"data": [{"id": "thinker", "capabilities": ["chat", "thinking"]}, {"id": "plain", "capabilities": ["chat"]}]}).to_string()),
        ])
        .await;
        let models = ChatCompletions::new(&format!("{}/v1", server.url), Secret::default()).list_models().await.unwrap();
        assert_eq!(models[0].reasoning_levels, REASONING_LEVELS.to_vec());
        assert!(models[1].reasoning_levels.is_empty());
        assert!(server.received()[1].head.starts_with("GET /v1/models/capabilities "), "{}", server.received()[1].head);
    }

    #[tokio::test]
    async fn thinking_in_the_stream_is_shown_and_kept_before_the_answer() {
        for key in ["reasoning", "reasoning_content"] {
            let server = FakeServer::start(vec![Answer::events(&[
                json!({"choices": [{"index": 0, "delta": {"role": "assistant", key: "Seventeen times "}, "finish_reason": null}]}),
                json!({"choices": [{"index": 0, "delta": {key: "twenty-three."}, "finish_reason": null}]}),
                json!({"choices": [{"index": 0, "delta": {"content": "391"}, "finish_reason": "stop"}]}),
            ])])
            .await;
            let mut seen = Vec::new();
            let done = ChatCompletions::new(&server.url, Secret::default()).stream(request(vec![Message::user("hi")]), &mut |event| seen.push(event)).await.unwrap();
            assert_eq!(seen[..2], [StreamEvent::Thinking("Seventeen times ".into()), StreamEvent::Thinking("twenty-three.".into())], "{key}");
            assert_eq!(done.blocks, vec![Block::Thinking { text: "Seventeen times twenty-three.".into() }, Block::Text { text: "391".into() }], "{key}");
        }
    }

    #[test]
    fn the_reasoning_level_is_sent_only_to_a_model_found_to_take_it() {
        let with = |reasoning: Option<ReasoningLevel>, levels: Vec<ReasoningLevel>| {
            let mut info = ModelInfo::named("local-model");
            info.reasoning_levels = levels;
            body(&Request { reasoning, model_info: Some(info), ..request(Vec::new()) })
        };
        assert_eq!(with(Some(ReasoningLevel::High), REASONING_LEVELS.to_vec())["reasoning_effort"], "high");
        // The model's own default sends nothing.
        assert!(with(None, REASONING_LEVELS.to_vec()).get("reasoning_effort").is_none());
        // Nor is anything sent to a model the server did not say can think, whatever level is stored.
        assert!(with(Some(ReasoningLevel::High), Vec::new()).get("reasoning_effort").is_none());
        assert!(body(&Request { reasoning: Some(ReasoningLevel::High), ..request(Vec::new()) }).get("reasoning_effort").is_none());
    }

    #[tokio::test]
    async fn a_plain_answer_finishes_and_a_cut_one_says_so() {
        let server = FakeServer::start(vec![
            Answer::events(&[
                json!({"choices": [{"index": 0, "delta": {"content": "Done"}, "finish_reason": null}]}),
                json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]}),
            ]),
            Answer::events(&[json!({"choices": [{"index": 0, "delta": {"content": "Part"}, "finish_reason": "length"}]})]),
        ])
        .await;
        let provider = ChatCompletions::new(&server.url, Secret::default());
        let done = provider.stream(request(vec![Message::user("hi")]), &mut |_| {}).await.unwrap();
        assert_eq!((done.stop, Message::assistant(done.blocks).text().as_str()), (StopReason::Finished, "Done"));
        let cut = provider.stream(request(vec![Message::user("hi")]), &mut |_| {}).await.unwrap();
        assert_eq!(cut.stop, StopReason::MaxTokens);
    }

    #[tokio::test]
    async fn an_error_in_the_stream_is_reported_without_the_token() {
        let server = FakeServer::start(vec![Answer::events(&[json!({"error": {"message": "model t-secret is busy"}})])]).await;
        let error = ChatCompletions::new(&server.url, Secret::new("t-secret"))
            .stream(request(vec![Message::user("hi")]), &mut |_| {})
            .await
            .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Rejected);
        assert!(!format!("{error:?}{error}").contains("t-secret"), "{error}");
    }

    #[test]
    fn the_history_is_sent_as_chat_messages() {
        let history = vec![
            Message::user("hi"),
            Message::assistant(vec![Block::Text { text: "Looking".into() }, Block::ToolCall(ToolCall { id: "c1".into(), name: "list_queries".into(), input: json!({}) })]),
            Message { role: Role::User, blocks: vec![Block::ToolResult(ToolResult { call_id: "c1".into(), name: "list_queries".into(), content: "none".into(), is_error: false, images: Vec::new() })] },
        ];
        let sent = body(&request(history));
        let messages = sent["messages"].as_array().unwrap();
        assert_eq!(messages[1], json!({"role": "user", "content": "hi"}));
        assert_eq!(messages[2]["role"], "assistant");
        assert_eq!(messages[2]["tool_calls"][0]["id"], "c1");
        assert_eq!(messages[2]["tool_calls"][0]["function"]["arguments"], "{}");
        assert_eq!(messages[3], json!({"role": "tool", "tool_call_id": "c1", "content": "none"}));
        assert_eq!(messages.len(), 4);
    }

    #[test]
    fn pictures_follow_all_the_results_they_came_with_and_name_their_calls() {
        let result = |id: &str, name: &str, images: Vec<Vec<u8>>| {
            Block::ToolResult(ToolResult { call_id: id.into(), name: name.into(), content: "facts".into(), is_error: false, images })
        };
        let history = vec![Message {
            role: Role::User,
            blocks: vec![
                result("c1", "inspect_rendered_page", vec![vec![1, 2, 3]]),
                result("c2", "list_queries", Vec::new()),
                result("c3", "view_attached_image", vec![vec![4, 5, 6]]),
                Block::Text { text: "and now this".into() },
            ],
        }];
        let sent = body(&request(history));
        let messages = sent["messages"].as_array().unwrap();
        assert_eq!(messages.iter().map(|message| message["role"].as_str().unwrap()).collect::<Vec<_>>(), ["system", "tool", "tool", "tool", "user"]);
        assert!(messages[1..4].iter().all(|message| message["content"] == "facts"));
        let parts = messages[4]["content"].as_array().unwrap();
        assert_eq!(parts.len(), 5);
        let label = |index: usize| parts[index]["text"].as_str().unwrap();
        assert!(label(0).contains("inspect_rendered_page, call c1"), "{}", label(0));
        assert_eq!(parts[1], json!({"type": "image_url", "image_url": {"url": "data:image/png;base64,AQID"}}));
        assert!(label(2).contains("view_attached_image, call c3"), "{}", label(2));
        assert_eq!(parts[3]["image_url"]["url"], "data:image/png;base64,BAUG");
        assert_eq!(parts[4], json!({"type": "text", "text": "and now this"}));
    }

    #[tokio::test]
    async fn whether_a_model_takes_pictures_is_taken_from_what_the_server_says() {
        let server = FakeServer::start(vec![
            Answer::ok(
                json!({"data": [{"id": "sees"}, {"id": "reads"}, {"id": "named"}, {"id": "silent"}, {"id": "routed", "architecture": {"input_modalities": ["text", "image"]}}]})
                    .to_string(),
            ),
            Answer::ok(
                json!({"data": [
                    {"id": "sees", "capabilities": ["chat"], "input_modalities": ["text", "image"]},
                    {"id": "reads", "capabilities": ["chat"], "input_modalities": ["text"]},
                    {"id": "named", "capabilities": ["chat", "vision"]},
                    {"id": "silent", "capabilities": ["chat"]},
                ]})
                .to_string(),
            ),
        ])
        .await;
        let models = ChatCompletions::new(&format!("{}/v1", server.url), Secret::default()).list_models().await.unwrap();
        let said: Vec<(&str, Option<bool>)> = models.iter().map(|model| (model.id.as_str(), model.supports_images)).collect();
        assert_eq!(said, [("sees", Some(true)), ("reads", Some(false)), ("named", Some(true)), ("silent", None), ("routed", Some(true))]);
    }
}

#[cfg(test)]
mod context_tests {
    use serde_json::json;

    use super::*;
    use crate::provider::{Provider, Request};
    use crate::providers::fake_server::{Answer, FakeServer};

    fn request() -> Request {
        Request {
            model: "lab-model".into(),
            system: String::new(),
            messages: vec![crate::model::Message::user("hi")],
            tools: Vec::new(),
            reasoning: None,
            show_thinking: false,
            model_info: None,
        }
    }

    fn missing() -> Answer {
        Answer { status: 404, body: String::new() }
    }

    #[tokio::test]
    async fn a_refused_request_for_its_size_is_context_full_with_the_size_named() {
        let server = FakeServer::start(vec![Answer {
            status: 400,
            body: json!({"error": {"code": 400, "message": "request (32849 tokens) exceeds the available context size (32768 tokens), try increasing it", "type": "exceed_context_size_error"}}).to_string(),
        }])
        .await;
        let error = ChatCompletions::new(&format!("{}/v1", server.url), Secret::default())
            .stream(request(), &mut |_| {})
            .await
            .unwrap_err();
        assert_eq!(error.kind, ErrorKind::ContextFull);
        assert_eq!(error.context_limit, Some(32768));
    }

    #[tokio::test]
    async fn a_too_large_request_reported_in_the_stream_is_context_full_too() {
        let server = FakeServer::start(vec![Answer::events(&[json!({"error": {"message": "This model's maximum context length is 8192 tokens. However, you requested 9000 tokens."}})])]).await;
        let error = ChatCompletions::new(&format!("{}/v1", server.url), Secret::default())
            .stream(request(), &mut |_| {})
            .await
            .unwrap_err();
        assert_eq!(error.kind, ErrorKind::ContextFull);
        assert_eq!(error.context_limit, Some(8192));
    }

    #[tokio::test]
    async fn a_llama_cpp_server_says_its_size_on_props() {
        let server = FakeServer::start(vec![missing(), Answer::ok(json!({"default_generation_settings": {"n_ctx": 32768}}).to_string())]).await;
        let window = ChatCompletions::new(&format!("{}/v1", server.url), Secret::default()).context_window("lab-model").await;
        assert_eq!(window, Some(32768));
        assert!(server.received()[1].head.starts_with("GET /props "), "{}", server.received()[1].head);
    }

    #[tokio::test]
    async fn a_localai_server_says_its_size_in_the_capabilities_of_each_model() {
        let server = FakeServer::start(vec![Answer::ok(json!({"data": [{"id": "lab-model", "context_size": 16384}, {"id": "other", "context_size": 2048}]}).to_string())]).await;
        let window = ChatCompletions::new(&format!("{}/v1", server.url), Secret::default()).context_window("lab-model").await;
        assert_eq!(window, Some(16384));
        assert!(server.received()[0].head.starts_with("GET /v1/models/capabilities "), "{}", server.received()[0].head);
    }

    #[tokio::test]
    async fn a_server_with_the_length_in_its_model_list_says_it_there() {
        let server = FakeServer::start(vec![missing(), missing(), Answer::ok(json!({"data": [{"id": "lab-model", "max_model_len": 8192}]}).to_string())]).await;
        let window = ChatCompletions::new(&format!("{}/v1", server.url), Secret::default()).context_window("lab-model").await;
        assert_eq!(window, Some(8192));
    }

    #[tokio::test]
    async fn lm_studio_says_the_size_it_has_loaded_before_the_largest_it_allows() {
        let server = FakeServer::start(vec![
            missing(),
            missing(),
            missing(),
            Answer::ok(json!([{"id": "lab-model", "max_context_length": 131072, "loaded_context_length": 4096}]).to_string()),
        ])
        .await;
        let window = ChatCompletions::new(&format!("{}/v1", server.url), Secret::default()).context_window("lab-model").await;
        assert_eq!(window, Some(4096));
    }

    #[tokio::test]
    async fn a_server_that_says_nothing_gives_no_window_and_the_training_length_is_not_taken() {
        let server = FakeServer::start(vec![
            missing(),
            missing(),
            Answer::ok(json!({"data": [{"id": "lab-model", "n_ctx_train": 131072}]}).to_string()),
            missing(),
        ])
        .await;
        let window = ChatCompletions::new(&format!("{}/v1", server.url), Secret::default()).context_window("lab-model").await;
        assert_eq!(window, None);
    }
}
