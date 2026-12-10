//! A provider that answers from a script, so that the turn loop and the user interface can be tried without a
//! service.

use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use serde_json::Value;

use crate::error::ProviderError;
use crate::model::{Block, StopReason, ToolCall, Usage};
use crate::provider::{EventSink, ModelInfo, Provider, Request, Response, StreamEvent};

/// How one request is answered.
#[derive(Clone, Debug)]
pub enum Step {
    Reply(Response),
    Fail(ProviderError),
    /// Never answers, like a server that hangs.
    Hang,
}

impl Step {
    pub fn text(text: &str) -> Self {
        Self::Reply(Response {
            blocks: vec![Block::Text { text: text.to_owned() }],
            usage: Usage { input: 10, output: 5, ..Usage::default() },
            stop: StopReason::Finished,
        })
    }

    /// A reply asking for tools, given as names and arguments.
    pub fn calls(calls: &[(&str, Value)]) -> Self {
        Self::Reply(Response {
            blocks: calls
                .iter()
                .enumerate()
                .map(|(index, (name, input))| {
                    Block::ToolCall(ToolCall { id: format!("call-{name}-{index}"), name: (*name).to_owned(), input: input.clone() })
                })
                .collect(),
            usage: Usage { input: 10, output: 5, ..Usage::default() },
            stop: StopReason::ToolUse,
        })
    }
}

#[derive(Default)]
pub struct ScriptedProvider {
    steps: Mutex<VecDeque<Step>>,
    requests: Mutex<Vec<Request>>,
}

impl ScriptedProvider {
    pub fn new(steps: impl IntoIterator<Item = Step>) -> Self {
        Self { steps: Mutex::new(steps.into_iter().collect()), requests: Mutex::default() }
    }

    /// Every request received so far.
    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().map(|requests| requests.clone()).unwrap_or_default()
    }
}

#[async_trait]
impl Provider for ScriptedProvider {
    fn origin(&self) -> String {
        "scripted".to_owned()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        Ok(vec![ModelInfo::named("scripted-model")])
    }

    async fn stream(&self, request: Request, events: &mut EventSink<'_>) -> Result<Response, ProviderError> {
        if let Ok(mut requests) = self.requests.lock() {
            requests.push(request);
        }
        let step = self.steps.lock().ok().and_then(|mut steps| steps.pop_front());
        match step {
            Some(Step::Reply(response)) => {
                for block in &response.blocks {
                    match block {
                        Block::Text { text } => events(StreamEvent::Text(text.clone())),
                        Block::Thinking { text } => events(StreamEvent::Thinking(text.clone())),
                        Block::ToolCall(call) => events(StreamEvent::ToolCallStarted { name: call.name.clone() }),
                        _ => {}
                    }
                }
                Ok(response)
            }
            Some(Step::Fail(error)) => Err(error),
            Some(Step::Hang) => std::future::pending().await,
            None => Err(ProviderError::protocol("The script has no more replies")),
        }
    }
}
