//! One turn of a conversation: the user's message goes to the model, the tools it asks for are checked, approved and
//! carried out, and their results go back until the model has nothing more to ask.
//!
//! Every rule about what may happen is applied here, in code. The model is assumed to be capable of asking for
//! anything.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::NaiveDate;
use serde_json::Value;
use tokio::sync::watch;

use crate::compaction::{self, Compacted};
use crate::error::ProviderError;
use crate::limits::{self, CallLimits, TokenLimits, TokenTotals};
use crate::model::{Block, Message, ReasoningLevel, Role, StopReason, ToolCall, ToolResult, Usage};
use crate::provider::{ModelInfo, Provider, Request, StreamEvent};
use crate::tools::{CallCounter, Registry, ToolSpec, ToolSwitches, UsageKind};

/// What the agent is doing, for the status shown to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Activity {
    /// The request was sent, and nothing but thinking has come back.
    Thinking,
    /// The response is arriving.
    Working,
    AwaitingApproval,
    RunningTool(String),
    Summarizing,
}

/// How a tool call ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallStatus {
    Succeeded,
    /// It was approved or needed no approval, and then failed.
    Failed,
    /// A rule refused it before the user was asked.
    Rejected,
    Denied,
    /// What it was about changed before it could be carried out.
    Expired,
    Cancelled,
}

impl CallStatus {
    pub fn id(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Rejected => "rejected",
            Self::Denied => "denied",
            Self::Expired => "expired",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Succeeded => "Done",
            Self::Failed => "Failed",
            Self::Rejected => "Rejected",
            Self::Denied => "Denied by user",
            Self::Expired => "Expired",
            Self::Cancelled => "Cancelled",
        }
    }
}

/// One line of a change list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeKind {
    // Deletions sort first, so that they cannot be missed below a long list.
    Delete,
    Add,
    Modify,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeLine {
    pub kind: ChangeKind,
    pub what: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

impl ChangeLine {
    pub fn new(kind: ChangeKind, what: impl Into<String>) -> Self {
        Self { kind, what: what.into(), old: None, new: None }
    }

    pub fn modified(what: impl Into<String>, old: impl Into<String>, new: impl Into<String>) -> Self {
        Self { kind: ChangeKind::Modify, what: what.into(), old: Some(old.into()), new: Some(new.into()) }
    }
}

/// Part of a sentence in an approval request. Names are set apart so that they stand out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Span {
    Text(String),
    Name(String),
}

/// The details under the description of an approval request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detail {
    /// A change of a text, shown line by line.
    Diff { label: String, old: String, new: String },
    Changes(Vec<ChangeLine>),
    /// Values worth showing as they are, as label and value.
    Facts(Vec<(String, String)>),
}

/// What the user is asked to approve. The application builds it from the real arguments and the current data, never
/// from anything the model says about them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// For example "Allow query edit?".
    pub title: String,
    pub description: Vec<Span>,
    pub details: Vec<Detail>,
    pub warnings: Vec<String>,
    /// The approve button, which names what will happen: "Allow Query Edit".
    pub approve_label: String,
    /// Whether something is removed that may be hard to get back.
    pub destructive: bool,
}

/// A call that passed its checks and can be carried out.
#[derive(Clone, Debug, Default)]
pub struct Prepared {
    /// Required for gated tools.
    pub preview: Option<Preview>,
    /// Whatever the host needs in `execute`, such as the state of the target that the preview was made from.
    pub ticket: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Approved,
    Denied,
    /// The request stopped making sense before the user answered.
    Expired,
}

/// What came of carrying out a call.
#[derive(Clone, Debug)]
pub enum Execution {
    Done { content: String, images: Vec<Vec<u8>> },
    Failed(String),
    /// The target changed since `prepare`, so nothing was done.
    Stale(String),
}

impl Execution {
    pub fn done(content: impl Into<String>) -> Self {
        Self::Done { content: content.into(), images: Vec::new() }
    }
}

/// What the host is told as the turn goes on.
#[derive(Clone, Debug)]
pub enum Event {
    Activity(Activity),
    Thinking(String),
    Text(String),
    /// A response ended; this is all of its visible text.
    Said(String),
    ToolRequested(ToolCall),
    ToolFinished { call: ToolCall, status: CallStatus, detail: String },
    Warning(String),
    Compacted(Compacted),
}

/// The state of a connection's token allowance.
#[derive(Clone, Debug)]
pub struct Budget {
    pub provider: String,
    pub limits: TokenLimits,
    pub used: TokenTotals,
    pub today: NaiveDate,
    /// Whether the user has another connection that could be used instead.
    pub another_available: bool,
}

/// Everything the turn needs from the application.
#[async_trait]
pub trait Host: Send + Sync {
    /// Asked before every request, including those that follow tool calls.
    async fn budget(&self) -> Budget;
    async fn record_usage(&self, usage: Usage, kind: UsageKind);
    /// Checks the arguments and the target, and describes what would happen. An error is the reason given to the
    /// model for refusing the call.
    async fn prepare(&self, call: &ToolCall) -> Result<Prepared, String>;
    /// Asks the user.
    async fn approve(&self, call: &ToolCall, preview: &Preview) -> Decision;
    async fn execute(&self, call: &ToolCall, prepared: Prepared) -> Execution;
    fn event(&self, event: Event);
}

/// Added to a result that says what was wrong with a call, so that a model that guessed can do better than guess again.
fn guidance(spec: &ToolSpec, input: &Value) -> String {
    let required: Vec<&str> = spec.input_schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut text = format!("\n\nYou sent: {input}\n\nAbout {}: {}\nIt accepts these arguments:", spec.name, spec.instructions);
    let properties = spec.input_schema["properties"].as_object();
    for (name, schema) in properties.into_iter().flatten() {
        let need = if required.contains(&name.as_str()) { "required" } else { "optional" };
        text.push_str(&format!("\n- {name} ({need}): {schema}"));
    }
    if properties.is_none_or(|properties| properties.is_empty()) {
        text.push_str(" none.");
    }
    text.push_str(
        "\n\nDo not send the same call again. Change what the reason above is about, reading the current values first if you \
         need them. If the reason says that this is not allowed, or you cannot tell what to change, tell the user instead.",
    );
    text
}

/// Adds to what the model is told about a call, but not to what the user is shown.
fn add_for_model(mut block: Block, note: &str) -> Block {
    if let Block::ToolResult(result) = &mut block {
        result.content.push_str(note);
    }
    block
}

/// Stops a turn from outside.
#[derive(Clone, Debug)]
pub struct Canceller(watch::Sender<bool>);

/// The turn's side of a [`Canceller`].
#[derive(Clone, Debug)]
pub struct Cancelled(watch::Receiver<bool>);

pub fn cancellation() -> (Canceller, Cancelled) {
    let (sender, receiver) = watch::channel(false);
    (Canceller(sender), Cancelled(receiver))
}

impl Canceller {
    pub fn cancel(&self) {
        self.0.send_replace(true);
    }
}

impl Cancelled {
    pub fn is_cancelled(&self) -> bool {
        *self.0.borrow()
    }

    /// Resolves once the turn is cancelled. A dropped canceller never cancels.
    async fn wait(&self) {
        let mut receiver = self.0.clone();
        if receiver.wait_for(|cancelled| *cancelled).await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

#[derive(Clone, Debug)]
pub struct TurnSettings {
    pub model: String,
    pub model_info: Option<ModelInfo>,
    pub system: String,
    pub reasoning: Option<ReasoningLevel>,
    pub show_thinking: bool,
    pub call_limits: CallLimits,
}

/// How a turn ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnEnd {
    Completed,
    Cancelled,
    Failed(ProviderError),
    /// A token limit is used up; this is the message for the user.
    TokensExhausted(String),
    /// A limit on tool calls was reached. The user may continue.
    CallLimit(String),
    /// The response was cut short.
    Truncated,
    Refused,
}

/// The result given to the model for a call that was not carried out because the turn ended.
const NOT_RUN: &str = "This tool call was not carried out because the response ended first.";

fn result(call: &ToolCall, content: impl Into<String>, is_error: bool) -> Block {
    Block::ToolResult(ToolResult {
        call_id: call.id.clone(),
        name: call.name.clone(),
        content: content.into(),
        is_error,
        images: Vec::new(),
    })
}

pub struct Turn<'a> {
    pub provider: &'a dyn Provider,
    pub registry: &'a Registry,
    pub switches: &'a ToolSwitches,
    pub host: &'a dyn Host,
    pub settings: &'a TurnSettings,
    pub cancelled: Cancelled,
}

impl Turn<'_> {
    /// Runs until the model is done, appending to `history`. Whatever way the turn ends, the history stays one that
    /// can be sent again: every tool call in it has a result.
    pub async fn run(&self, history: &mut Vec<Message>) -> TurnEnd {
        let mut counter = CallCounter::new(self.settings.call_limits);
        let mut kind = UsageKind::Chat;
        // How often each call, with its arguments, has failed in this turn.
        let mut failures: HashMap<(String, String), u32> = HashMap::new();
        loop {
            if self.cancelled.is_cancelled() {
                return TurnEnd::Cancelled;
            }
            if let Some(message) = self.exhausted().await {
                return TurnEnd::TokensExhausted(message);
            }
            let mut request = self.request(Vec::new());
            self.shorten(&request, history).await;
            request.messages = history.clone();

            self.host.event(Event::Activity(Activity::Thinking));
            let mut partial = String::new();
            let mut working = false;
            let response = {
                let mut sink = |event: StreamEvent| {
                    if !working && !matches!(event, StreamEvent::Thinking(_)) {
                        working = true;
                        self.host.event(Event::Activity(Activity::Working));
                    }
                    match event {
                        StreamEvent::Thinking(text) => self.host.event(Event::Thinking(text)),
                        StreamEvent::Text(text) => {
                            partial.push_str(&text);
                            self.host.event(Event::Text(text));
                        }
                        StreamEvent::ToolCallStarted { .. } => {}
                    }
                };
                tokio::select! {
                    biased;
                    () = self.cancelled.wait() => None,
                    response = self.provider.stream(request, &mut sink) => Some(response),
                }
            };
            let response = match response {
                Some(Ok(response)) => response,
                // What had arrived stays in the conversation.
                None => {
                    self.keep_partial(history, partial);
                    return TurnEnd::Cancelled;
                }
                Some(Err(error)) => {
                    self.keep_partial(history, partial);
                    return TurnEnd::Failed(error);
                }
            };

            let message = Message::assistant(response.blocks);
            let said = message.text();
            if !said.is_empty() {
                self.host.event(Event::Said(said));
            }
            let calls: Vec<ToolCall> = message.tool_calls().cloned().collect();
            // The request is counted as the most significant work it was part of.
            let asked = calls.iter().filter_map(|call| self.registry.get(&call.name)).map(ToolSpec::usage_kind).max();
            self.record(response.usage, asked.map_or(kind, |asked| asked.max(kind))).await;
            kind = asked.unwrap_or(UsageKind::Chat);
            if !message.blocks.is_empty() {
                history.push(message);
            }

            let cut_short = match response.stop {
                StopReason::Refused => Some(TurnEnd::Refused),
                StopReason::MaxTokens => Some(TurnEnd::Truncated),
                _ => None,
            };
            if let Some(end) = cut_short {
                // Arguments of a cut off or refused response cannot be trusted.
                if !calls.is_empty() {
                    let results = calls.iter().map(|call| self.finish(call, CallStatus::Cancelled, NOT_RUN)).collect();
                    history.push(Message { role: Role::User, blocks: results });
                }
                return end;
            }
            if calls.is_empty() {
                if response.stop == StopReason::Paused {
                    continue;
                }
                return TurnEnd::Completed;
            }

            let mut results = Vec::with_capacity(calls.len());
            let mut limit = None;
            for call in &calls {
                self.host.event(Event::ToolRequested(call.clone()));
                let block = if self.cancelled.is_cancelled() {
                    self.finish(call, CallStatus::Cancelled, "The user stopped the response.")
                } else if let Err(reason) = counter.count(&call.name) {
                    limit = Some(reason.clone());
                    self.finish(call, CallStatus::Rejected, &reason)
                } else {
                    self.call(call).await
                };
                let failed = matches!(&block, Block::ToolResult(result) if result.is_error);
                let times = failures.entry((call.name.clone(), call.input.to_string())).or_insert(0_u32);
                *times += u32::from(failed);
                results.push(if failed && *times > 1 {
                    add_for_model(
                        block,
                        &format!("\n\nWARNING: this exact call has now failed {times} times. Sending it again will fail again. Send different arguments, use another tool, or stop and tell the user what is in the way."),
                    )
                } else {
                    block
                });
            }
            history.push(Message { role: Role::User, blocks: results });
            if self.cancelled.is_cancelled() {
                return TurnEnd::Cancelled;
            }
            if let Some(reason) = limit {
                return TurnEnd::CallLimit(reason);
            }
        }
    }

    fn request(&self, messages: Vec<Message>) -> Request {
        Request {
            model: self.settings.model.clone(),
            system: self.settings.system.clone(),
            messages,
            tools: self.registry.definitions(self.switches),
            reasoning: self.settings.reasoning,
            show_thinking: self.settings.show_thinking,
            model_info: self.settings.model_info.clone(),
        }
    }

    async fn exhausted(&self) -> Option<String> {
        let budget = self.host.budget().await;
        let period = budget.limits.exhausted(budget.used)?;
        Some(limits::exhausted_message(&budget.provider, period, budget.today, budget.another_available))
    }

    async fn record(&self, usage: Usage, kind: UsageKind) {
        let before = self.host.budget().await;
        self.host.record_usage(usage, kind).await;
        let after = self.host.budget().await;
        for (period, percent) in before.limits.warnings(before.used, after.used) {
            self.host.event(Event::Warning(limits::warning_message(&before.provider, period, percent)));
        }
    }

    /// Compacts the history when it is close to what the model can read.
    async fn shorten(&self, request: &Request, history: &mut Vec<Message>) {
        let overhead = (request.system.len() as u64
            + request.tools.iter().map(|tool| (tool.description.len() + tool.input_schema.to_string().len()) as u64).sum::<u64>())
            / 4;
        let window = self.settings.model_info.as_ref().and_then(|info| info.context_window);
        if !compaction::is_due(history, overhead, window) {
            return;
        }
        self.host.event(Event::Activity(Activity::Summarizing));
        let compacted = tokio::select! {
            biased;
            () = self.cancelled.wait() => None,
            compacted = compaction::compact(self.provider, request, history) => compacted,
        };
        if let Some((outcome, usage)) = compacted {
            // Older thinking blocks are bound to the history they were written in.
            compaction::strip_provider_data(history);
            self.record(usage, UsageKind::Compaction).await;
            self.host.event(Event::Compacted(outcome));
        }
    }

    fn keep_partial(&self, history: &mut Vec<Message>, partial: String) {
        if !partial.is_empty() {
            self.host.event(Event::Said(partial.clone()));
            history.push(Message::assistant(vec![Block::Text { text: partial }]));
        }
    }

    fn finish(&self, call: &ToolCall, status: CallStatus, detail: &str) -> Block {
        self.host.event(Event::ToolFinished { call: call.clone(), status, detail: detail.to_owned() });
        result(call, detail, status != CallStatus::Succeeded)
    }

    /// Takes one call through the rules, the user's approval and its execution.
    async fn call(&self, call: &ToolCall) -> Block {
        let Some(spec) = self.registry.get(&call.name) else {
            return self.finish(call, CallStatus::Rejected, &format!("There is no tool named {}.", call.name));
        };
        if !self.switches.is_enabled(spec) {
            let reason = format!(
                "The tool {} is disabled by the user, so nothing was done. You can show the user where to enable it with a link to ai-tools:{}.",
                spec.name, spec.name
            );
            return self.finish(call, CallStatus::Rejected, &reason);
        }
        if !call.input.is_object() {
            let block = self.finish(call, CallStatus::Rejected, "The arguments must be a JSON object.");
            return add_for_model(block, &guidance(spec, &call.input));
        }
        let prepared = match self.host.prepare(call).await {
            Ok(prepared) => prepared,
            Err(reason) => return add_for_model(self.finish(call, CallStatus::Rejected, &reason), &guidance(spec, &call.input)),
        };
        if spec.gated {
            // A gated call without a description of what it does is never shown or run.
            let Some(preview) = &prepared.preview else {
                return self.finish(call, CallStatus::Rejected, "The call could not be described to the user, so it was not run.");
            };
            self.host.event(Event::Activity(Activity::AwaitingApproval));
            let decision = tokio::select! {
                biased;
                () = self.cancelled.wait() => None,
                decision = self.host.approve(call, preview) => Some(decision),
            };
            match decision {
                Some(Decision::Approved) => {}
                Some(Decision::Denied) => {
                    return self.finish(call, CallStatus::Denied, "The user denied this request. Do not repeat it unless they ask.");
                }
                Some(Decision::Expired) => {
                    return self.finish(call, CallStatus::Expired, "The request expired before the user answered. Read the target again.");
                }
                None => return self.finish(call, CallStatus::Cancelled, "The user stopped the response."),
            }
        }
        if self.cancelled.is_cancelled() {
            return self.finish(call, CallStatus::Cancelled, "The user stopped the response.");
        }
        self.host.event(Event::Activity(Activity::RunningTool(call.name.clone())));
        match self.host.execute(call, prepared).await {
            Execution::Done { mut content, mut images } => {
                let blind = self.settings.model_info.as_ref().is_some_and(|model| model.supports_images == Some(false));
                if blind && !images.is_empty() {
                    images.clear();
                    content.push_str("\n(The picture was left out: this model does not take images.)");
                }
                self.host.event(Event::ToolFinished { call: call.clone(), status: CallStatus::Succeeded, detail: content.clone() });
                Block::ToolResult(ToolResult { call_id: call.id.clone(), name: call.name.clone(), content, is_error: false, images })
            }
            Execution::Failed(reason) => {
                let block = self.finish(call, CallStatus::Failed, &reason);
                // A call that needed no approval had its arguments read only now.
                if spec.gated { block } else { add_for_model(block, &guidance(spec, &call.input)) }
            }
            Execution::Stale(reason) => self.finish(call, CallStatus::Expired, &reason),
        }
    }
}

#[cfg(test)]
mod tests;
