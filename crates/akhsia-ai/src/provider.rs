//! What every provider does. Everything that differs between providers stays inside its adapter.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::ProviderError;
use crate::model::{Block, Message, ReasoningLevel, StopReason, Usage};

/// A tool as the model is told about it.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    /// A JSON Schema object for the arguments.
    pub input_schema: Value,
}

/// One request for one response.
#[derive(Clone, Debug)]
pub struct Request {
    pub model: String,
    pub system: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolDefinition>,
    pub reasoning: Option<ReasoningLevel>,
    /// Whether thinking should be sent back so that it can be shown.
    pub show_thinking: bool,
    /// What the model is known to be able to do, when its provider has said.
    pub model_info: Option<ModelInfo>,
}

/// What is known about a model. `None` and empty mean that the provider does not say.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub supports_tools: Option<bool>,
    pub supports_images: Option<bool>,
    pub reasoning_levels: Vec<ReasoningLevel>,
    pub context_window: Option<u64>,
    pub max_output: Option<u64>,
}

impl ModelInfo {
    pub fn named(id: impl Into<String>) -> Self {
        let id = id.into();
        Self { name: id.clone(), id, ..Self::default() }
    }
}

/// Something that arrived while a response was being written.
#[derive(Clone, Debug, PartialEq)]
pub enum StreamEvent {
    Thinking(String),
    Text(String),
    /// The model began asking for a tool.
    ToolCallStarted { name: String },
}

/// A complete response.
#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    /// The content in the order it was written.
    pub blocks: Vec<Block>,
    pub usage: Usage,
    pub stop: StopReason,
}

/// Receives the events of a response as they arrive.
pub type EventSink<'a> = dyn FnMut(StreamEvent) + Send + 'a;

/// One configured connection to a service that runs models.
///
/// A request is cancelled by dropping its future, which also closes the connection it uses.
#[async_trait]
pub trait Provider: Send + Sync {
    /// Distinguishes the data that only this provider understands. See [`Block::Opaque`].
    fn origin(&self) -> String;

    /// The models that can be chosen. This spends no tokens, so it also serves as the status check.
    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError>;

    /// Checks that the connection works, for the test a user asks for, and returns the models it offers. This may
    /// send a small request, which spends a few tokens, where listing does not; by default it only lists.
    async fn test(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        self.list_models().await
    }

    /// Sends one request and returns the whole response, reporting its parts as they arrive.
    async fn stream(&self, request: Request, events: &mut EventSink<'_>) -> Result<Response, ProviderError>;

    /// How many tokens the model can read, as the server says, or `None` when it does not say. Servers differ in
    /// where they report it, so providers may ask more than one place.
    async fn context_window(&self, _model: &str) -> Option<u64> {
        None
    }
}
