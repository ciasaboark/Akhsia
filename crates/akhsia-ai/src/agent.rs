//! One turn of a conversation: the user's message goes to the model, the tools it asks for are checked, approved and
//! carried out, and their results go back until the model has nothing more to ask.
//!
//! Every rule about what may happen is applied here, in code. The model is assumed to be capable of asking for
//! anything.

use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::NaiveDate;
use serde_json::Value;
use tokio::sync::watch;

use crate::compaction::{self, Compacted};
use crate::error::ErrorKind;
use crate::error::ProviderError;
use crate::limits::{self, CallLimits, TokenLimits, TokenTotals};
use crate::model::{Block, Message, ReasoningLevel, Role, StopReason, ToolCall, ToolResult, Usage};
use crate::provider::{ModelInfo, Provider, Request, StreamEvent};
use crate::steering::{Steering, Written};
use crate::tools::{CallCounter, Registry, ToolSpec, ToolSwitches, UsageKind};

mod advice;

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
    /// Not carried out because the user wrote a message first. It may be asked for again.
    Superseded,
    /// Not carried out because it came after another call in the same response. The model may make it on its own.
    Held,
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
            Self::Superseded => "superseded",
            Self::Held => "held",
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
            Self::Superseded => "Cancelled by your message",
            Self::Held => "Held back: one call at a time",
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
    /// Everything that will be sent to the provider if the request is approved, as label and value. Too long for the
    /// request itself, so it is shown on asking.
    Sent(Vec<(String, String)>),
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
    /// The user wrote a message instead of answering.
    Superseded,
}

/// What came of carrying out a call.
#[derive(Clone, Debug)]
pub enum Execution {
    Done { content: String, images: Vec<Vec<u8>> },
    Failed(String),
    /// The target changed since `prepare`, so nothing was done.
    Stale(String),
    /// The user wrote a message before it was started, so nothing was done.
    Superseded,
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
    /// What the model was told to do next, along with how a call ended.
    ToolAdvice { call: ToolCall, text: String },
    Warning(String),
    Compacted(Compacted),
    /// The message the user wrote during the turn is on its way to the model. This is how the user is shown it.
    Steered(String),
}

/// How many times a turn shortens its conversation and asks again after a request was refused for being too large.
const OVERFLOW_RETRIES: u32 = 3;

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
    /// A tool kept failing; this is the message for the user.
    RepeatedFailures(String),
    /// The response was cut short.
    Truncated,
    Refused,
}

/// The result given to the model for a call set aside for a message from the user. It must not read as a failure.
const SUPERSEDED: &str = "This tool call was cancelled before it ran, because the user sent a new message. This is not an error, \
you did nothing wrong, and the user did not deny the call. Read the user's message, then submit the same call again if it is \
still appropriate.";

const STEERED: &str = "The user sent this message while you were working.";

const STEERED_AFTER_CANCELLING: &str = "The user sent this message while you were working. Tool calls that had not run yet were \
cancelled so that you could read it first. That was not an error on your part: you may submit any of them again if they are \
still appropriate.";

/// The result given to the model for a call that came after another call in the same response.
const ONE_CALL_AT_A_TIME: &str = "This tool call was not carried out, because only one tool call is made at a time and the \
first call in your last response was run instead. This is not an error, and you did nothing wrong. Read the result of the \
first call, then make this one again on its own if it is still needed.";

/// Added in place of a picture, for a model that is known not to take any.
const PICTURE_NOT_TAKEN: &str = "\n(The picture was left out: this model does not take images.)";

/// Added in place of a picture, when the request was only accepted without it.
const PICTURE_REFUSED: &str = "\n(The picture was left out: the server did not accept it. You have not seen it, so do not describe it.)";

/// What the user is told when that happens.
const PICTURE_REFUSED_NOTICE: &str = "The AI provider did not accept a picture, so the model carries on without seeing it. The model may not support images.";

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
    /// Where messages the user writes during the turn arrive.
    pub steering: Steering,
}

impl Turn<'_> {
    /// Runs until the model is done, appending to `history`. Whatever way the turn ends, the history stays one that
    /// can be sent again: every tool call in it has a result.
    pub async fn run(&self, history: &mut Vec<Message>) -> TurnEnd {
        let mut counter = CallCounter::new(self.settings.call_limits);
        let mut kind = UsageKind::Chat;
        // How often each call, with its arguments, has failed in this turn, and each tool since it last worked.
        let mut identical: HashMap<(String, String), u32> = HashMap::new();
        let mut attempts: HashMap<String, u32> = HashMap::new();
        // Whether calls were set aside that the model has yet to be told the reason for.
        let mut set_aside = false;
        // How much the model can read: what the turn was given, or else what the provider says.
        let mut window = self.window().await;
        let mut overflows = 0;
        // Why the last request was refused, while it is tried again without its pictures.
        let mut refused: Option<ProviderError> = None;
        loop {
            if self.cancelled.is_cancelled() {
                return TurnEnd::Cancelled;
            }
            if let Some(message) = self.exhausted().await {
                return TurnEnd::TokensExhausted(message);
            }
            let mut request = self.request(Vec::new());
            self.shorten(&request, history, window).await;
            if let Some(written) = self.steering.take() {
                self.steer(history, written, std::mem::take(&mut set_aside));
            }
            compaction::forget_old_pictures(history);
            request.messages = history.clone();
            // They stay in the conversation, which may move to a model that can see.
            if self.is_blind() {
                leave_out_pictures(&mut request.messages, PICTURE_NOT_TAKEN);
            } else if refused.is_some() {
                leave_out_pictures(&mut request.messages, PICTURE_REFUSED);
            }
            let overhead = overhead(&request);

            self.host.event(Event::Activity(Activity::Thinking));
            let mut partial = String::new();
            let mut working = false;
            let mut answering = false;
            let response = {
                let mut sink = |event: StreamEvent| {
                    answering = true;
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
                    response = self.provider.stream(request.clone(), &mut sink) => Some(response),
                }
            };
            let response = match response {
                Some(Ok(response)) => {
                    // The pictures were what was wrong. They would be refused again with every later request.
                    if refused.take().is_some() {
                        leave_out_pictures(history, PICTURE_REFUSED);
                        self.host.event(Event::Warning(PICTURE_REFUSED_NOTICE.to_owned()));
                    }
                    response
                }
                // What had arrived stays in the conversation.
                None => {
                    self.keep_partial(history, partial);
                    return TurnEnd::Cancelled;
                }
                // Too large for the model is not an answer to the user: the conversation is shortened, and asked again.
                Some(Err(error)) if error.kind == ErrorKind::ContextFull && overflows < OVERFLOW_RETRIES => {
                    overflows += 1;
                    // What the server said holds for this turn only: servers change their window on the fly.
                    if let Some(limit) = error.context_limit {
                        window = Some(limit);
                    }
                    // Down to about half of what the model can read, which leaves room for the answer and what follows.
                    let budget = window.map_or_else(|| compaction::estimate(history) / 2, |window| window / 2);
                    self.host.event(Event::Activity(Activity::Summarizing));
                    let compacted = tokio::select! {
                        biased;
                        () = self.cancelled.wait() => return TurnEnd::Cancelled,
                        compacted = compaction::compact_to(self.provider, &request, history, budget, overhead) => compacted,
                    };
                    let Some((outcome, usage)) = compacted else {
                        // Nothing older is left to remove, but the pictures may be what does not fit.
                        if refused.is_none() && !self.is_blind() && has_pictures(history) {
                            refused = Some(error);
                            continue;
                        }
                        return TurnEnd::Failed(refused.unwrap_or(error));
                    };
                    compaction::strip_provider_data(history);
                    self.record(usage, UsageKind::Compaction).await;
                    self.host.event(Event::Compacted(outcome));
                    continue;
                }
                // A model that cannot see may refuse the whole request, and servers word that in many ways and report it
                // as either kind of failure. So the request is tried once without its pictures.
                Some(Err(error))
                    if refused.is_none()
                        && !answering
                        && matches!(error.kind, ErrorKind::Rejected | ErrorKind::ServiceDown | ErrorKind::ContextFull)
                        && !self.is_blind()
                        && has_pictures(history) =>
                {
                    refused = Some(error);
                    continue;
                }
                Some(Err(error)) => {
                    self.keep_partial(history, partial);
                    // When it fails without the pictures too, they were not the reason, and they are kept.
                    return TurnEnd::Failed(refused.unwrap_or(error));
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
                    let results = calls.iter().map(|call| self.finish(call, CallStatus::Cancelled, NOT_RUN).0).collect();
                    history.push(Message { role: Role::User, blocks: results });
                }
                return end;
            }
            if calls.is_empty() {
                // A message that is waiting keeps the turn going, so that it gets an answer.
                if response.stop == StopReason::Paused || self.steering.is_waiting() {
                    continue;
                }
                return TurnEnd::Completed;
            }

            let mut results = Vec::with_capacity(calls.len());
            let mut limit = None;
            let mut stuck = None;
            // Calls made together are one attempt: the model has heard nothing between them.
            let mut counted = HashSet::new();
            for (index, call) in calls.iter().enumerate() {
                self.host.event(Event::ToolRequested(call.clone()));
                // One call is carried out per response, so the model hears each result before it asks for another.
                // The rest are not run, and are not counted as attempts or failures.
                if index > 0 {
                    results.push(self.finish(call, CallStatus::Held, ONE_CALL_AT_A_TIME).0);
                    continue;
                }
                let mut over_limit = false;
                // Once one call of a response is set aside, so are all that follow it.
                let (mut block, status) = if self.cancelled.is_cancelled() {
                    self.finish(call, CallStatus::Cancelled, "The user stopped the response.")
                } else if set_aside || self.steering.is_waiting() {
                    self.supersede(call)
                } else if let Err(reason) = counter.count(&call.name) {
                    limit = Some(reason.clone());
                    over_limit = true;
                    self.finish(call, CallStatus::Rejected, &reason)
                } else {
                    self.call(call).await
                };
                set_aside |= status == CallStatus::Superseded;
                let mut record = advice::Record::default();
                if status == CallStatus::Succeeded {
                    attempts.remove(&call.name);
                } else if advice::is_failure(status) && !over_limit {
                    let tool = attempts.entry(call.name.clone()).or_default();
                    *tool += u32::from(counted.insert(call.name.clone()));
                    let same = identical.entry((call.name.clone(), call.input.to_string())).or_default();
                    *same += 1;
                    record = advice::Record { attempts: *tool, identical: *same };
                    if record.attempts >= advice::MAX_FAILED_ATTEMPTS {
                        stuck = Some(format!(
                            "The assistant's turn was ended because {} failed {} times. Send another message to carry on, with more detail if you can.",
                            call.name, record.attempts
                        ));
                    }
                }
                // A call over a limit says all there is to say about it.
                if !over_limit
                    && let Some(text) = advice::advice(self.registry, self.switches, call, status, record)
                    && let Block::ToolResult(result) = &mut block
                {
                    result.content.push_str("\n\n");
                    result.content.push_str(&text);
                    self.host.event(Event::ToolAdvice { call: call.clone(), text });
                }
                results.push(block);
            }
            history.push(Message { role: Role::User, blocks: results });
            if self.cancelled.is_cancelled() {
                return TurnEnd::Cancelled;
            }
            if let Some(reason) = limit {
                return TurnEnd::CallLimit(reason);
            }
            if let Some(message) = stuck {
                return TurnEnd::RepeatedFailures(message);
            }
        }
    }

    /// Puts the user's message where the model reads it next: after the results of its calls, or on its own.
    fn steer(&self, history: &mut Vec<Message>, written: Written, set_aside: bool) {
        let note = if set_aside { STEERED_AFTER_CANCELLING } else { STEERED };
        let message = Message::user_with(format!("{note}\n\n{}", written.text), written.pictures);
        match history.last_mut() {
            Some(last) if last.role == Role::User => last.blocks.extend(message.blocks),
            _ => history.push(message),
        }
        self.host.event(Event::Steered(written.shown));
    }

    /// Whether the model is known not to take pictures.
    fn is_blind(&self) -> bool {
        self.settings.model_info.as_ref().is_some_and(|model| model.supports_images == Some(false))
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

    /// How much the model can read: what the turn was given, or else what the provider says, if anything.
    async fn window(&self) -> Option<u64> {
        match self.settings.model_info.as_ref().and_then(|info| info.context_window) {
            Some(window) => Some(window),
            None => self.provider.context_window(&self.settings.model).await,
        }
    }

    /// Compacts the history when it is close to what the model can read.
    async fn shorten(&self, request: &Request, history: &mut Vec<Message>, window: Option<u64>) {
        let overhead = overhead(request);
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

    fn finish(&self, call: &ToolCall, status: CallStatus, detail: &str) -> (Block, CallStatus) {
        self.host.event(Event::ToolFinished { call: call.clone(), status, detail: detail.to_owned() });
        (result(call, detail, !matches!(status, CallStatus::Succeeded | CallStatus::Superseded | CallStatus::Held)), status)
    }

    fn supersede(&self, call: &ToolCall) -> (Block, CallStatus) {
        self.finish(call, CallStatus::Superseded, SUPERSEDED)
    }

    /// Takes one call through the rules, the user's approval and its execution.
    async fn call(&self, call: &ToolCall) -> (Block, CallStatus) {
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
            return self.finish(call, CallStatus::Rejected, "The arguments must be a JSON object.");
        }
        let prepared = match self.host.prepare(call).await {
            Ok(prepared) => prepared,
            Err(reason) => return self.finish(call, CallStatus::Rejected, &reason),
        };
        if self.steering.is_waiting() {
            return self.supersede(call);
        }
        if spec.gated {
            // A gated call without a description of what it does is never shown or run.
            let Some(preview) = &prepared.preview else {
                return self.finish(call, CallStatus::Rejected, "The call could not be described to the user, so it was not run.");
            };
            self.host.event(Event::Activity(Activity::AwaitingApproval));
            let decision = tokio::select! {
                biased;
                () = self.cancelled.wait() => None,
                () = self.steering.arrived() => Some(Decision::Superseded),
                decision = self.host.approve(call, preview) => Some(decision),
            };
            match decision {
                Some(Decision::Approved) => {}
                Some(Decision::Superseded) => return self.supersede(call),
                Some(Decision::Denied) => {
                    return self.finish(call, CallStatus::Denied, "The user denied this request.");
                }
                Some(Decision::Expired) => {
                    return self.finish(call, CallStatus::Expired, "The request expired before the user answered.");
                }
                None => return self.finish(call, CallStatus::Cancelled, "The user stopped the response."),
            }
        }
        if self.cancelled.is_cancelled() {
            return self.finish(call, CallStatus::Cancelled, "The user stopped the response.");
        }
        if self.steering.is_waiting() {
            return self.supersede(call);
        }
        self.host.event(Event::Activity(Activity::RunningTool(call.name.clone())));
        // A tool still running when the user stops the response is not waited for: the call is cancelled at once.
        let execution = tokio::select! {
            biased;
            () = self.cancelled.wait() => None,
            execution = self.host.execute(call, prepared) => Some(execution),
        };
        let Some(execution) = execution else {
            return self.finish(call, CallStatus::Cancelled, "The user stopped the response.");
        };
        match execution {
            Execution::Done { mut content, mut images } => {
                if self.is_blind() && !images.is_empty() {
                    images.clear();
                    content.push_str(PICTURE_NOT_TAKEN);
                }
                self.host.event(Event::ToolFinished { call: call.clone(), status: CallStatus::Succeeded, detail: content.clone() });
                (Block::ToolResult(ToolResult { call_id: call.id.clone(), name: call.name.clone(), content, is_error: false, images }), CallStatus::Succeeded)
            }
            Execution::Failed(reason) => self.finish(call, CallStatus::Failed, &reason),
            Execution::Stale(reason) => self.finish(call, CallStatus::Expired, &reason),
            Execution::Superseded => self.supersede(call),
        }
    }
}

fn has_pictures(messages: &[Message]) -> bool {
    messages.iter().flat_map(|message| &message.blocks).any(|block| match block {
        Block::ToolResult(result) => !result.images.is_empty(),
        Block::Picture(_) => true,
        _ => false,
    })
}

/// Takes every picture out, and says why in its place.
fn leave_out_pictures(messages: &mut [Message], why: &str) {
    for message in messages {
        message.replace_pictures(|_| why.to_owned());
        for block in &mut message.blocks {
            if let Block::ToolResult(result) = block
                && !result.images.is_empty()
            {
                result.images.clear();
                result.content.push_str(why);
            }
        }
    }
}

/// The tokens that the system prompt and the tool descriptions take, which are sent with every request.
fn overhead(request: &Request) -> u64 {
    (request.system.len() as u64
        + request.tools.iter().map(|tool| (tool.description.len() + tool.input_schema.to_string().len()) as u64).sum::<u64>())
        / 4
}

#[cfg(test)]
mod tests;
