use std::sync::Mutex;

use serde_json::json;

use super::*;
use crate::model::Picture;
use crate::steering::Steering;
use crate::error::ErrorKind;
use crate::scripted::{ScriptedProvider, Step};
use crate::tools::{Access, Area};

#[derive(Default)]
struct Fake {
    limits: TokenLimits,
    used: Mutex<u64>,
    kinds: Mutex<Vec<UsageKind>>,
    decisions: Mutex<Vec<Decision>>,
    executed: Mutex<Vec<String>>,
    events: Mutex<Vec<Event>>,
    asked: Mutex<u32>,
    /// Never answers an approval request.
    silent: bool,
}

impl Fake {
    fn approving(decisions: &[Decision]) -> Self {
        Self { decisions: Mutex::new(decisions.to_vec()), ..Self::default() }
    }

    fn statuses(&self) -> Vec<CallStatus> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|event| match event {
                Event::ToolFinished { status, .. } => Some(*status),
                _ => None,
            })
            .collect()
    }
}

#[async_trait]
impl Host for Fake {
    async fn budget(&self) -> Budget {
        let used = *self.used.lock().unwrap();
        Budget {
            provider: "Claude".into(),
            limits: self.limits,
            used: TokenTotals { today: used, this_month: used },
            today: NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
            another_available: false,
        }
    }

    async fn record_usage(&self, usage: Usage, kind: UsageKind) {
        *self.used.lock().unwrap() += usage.total();
        self.kinds.lock().unwrap().push(kind);
    }

    async fn prepare(&self, call: &ToolCall) -> Result<Prepared, String> {
        if call.input.get("closed").is_some() {
            return Err("The report is no longer open.".into());
        }
        Ok(Prepared {
            preview: Some(Preview {
                title: "Allow edit?".into(),
                description: vec![Span::Text("Edit".into())],
                details: Vec::new(),
                warnings: Vec::new(),
                approve_label: "Allow Edit".into(),
                destructive: false,
            }),
            ticket: Value::Null,
        })
    }

    async fn approve(&self, _: &ToolCall, _: &Preview) -> Decision {
        *self.asked.lock().unwrap() += 1;
        if self.silent {
            std::future::pending::<()>().await;
        }
        let mut decisions = self.decisions.lock().unwrap();
        if decisions.is_empty() { Decision::Denied } else { decisions.remove(0) }
    }

    async fn execute(&self, call: &ToolCall, _: Prepared) -> Execution {
        self.executed.lock().unwrap().push(call.name.clone());
        Execution::done("ok")
    }

    fn event(&self, event: Event) {
        self.events.lock().unwrap().push(event);
    }
}

fn registry() -> Registry {
    let schema = || json!({"type": "object"});
    Registry::new(vec![
        ToolSpec::view("read", Area::Reports, "Read", "Reads.", schema()),
        ToolSpec::action("edit", Area::Reports, Access::Edit, "Edit", "Edits.", schema()),
        ToolSpec::view("rows", Area::QueryData, "Rows", "Reads rows.", schema()).reads_data(),
    ])
}

fn settings() -> TurnSettings {
    TurnSettings {
        model: "m".into(),
        model_info: None,
        system: "system".into(),
        reasoning: None,
        show_thinking: false,
        call_limits: CallLimits { per_turn: 5, per_tool: 3 },
    }
}

async fn run(provider: &ScriptedProvider, host: &Fake, cancelled: Cancelled) -> (TurnEnd, Vec<Message>) {
    let (registry, switches, settings) = (registry(), ToolSwitches::default(), settings());
    let mut history = vec![Message::user("hello")];
    let end = Turn { provider, registry: &registry, switches: &switches, host, settings: &settings, cancelled, steering: Steering::default() }
        .run(&mut history)
        .await;
    (end, history)
}

/// A turn whose limits on calls are out of the way.
async fn run_patiently(provider: &ScriptedProvider, host: &Fake) -> (TurnEnd, Vec<Message>) {
    let (registry, switches) = (registry(), ToolSwitches::default());
    let settings = TurnSettings { call_limits: CallLimits { per_turn: 50, per_tool: 10 }, ..settings() };
    let mut history = vec![Message::user("hello")];
    let end = Turn { provider, registry: &registry, switches: &switches, host, settings: &settings, cancelled: cancellation().1, steering: Steering::default() }
        .run(&mut history)
        .await;
    (end, history)
}

/// Every call in a history is answered, which every provider requires.
fn assert_answered(history: &[Message]) {
    for (index, message) in history.iter().enumerate() {
        for call in message.tool_calls() {
            let answered = history.get(index + 1).is_some_and(|next| {
                next.blocks.iter().any(|block| matches!(block, Block::ToolResult(result) if result.call_id == call.id))
            });
            assert!(answered, "call {} has no result", call.id);
        }
    }
}

#[tokio::test]
async fn read_tools_run_without_asking_and_edits_wait_for_approval() {
    let provider = ScriptedProvider::new([
        Step::calls(&[("read", json!({}))]),
        Step::calls(&[("edit", json!({}))]),
        Step::text("done"),
    ]);
    let host = Fake::approving(&[Decision::Denied]);
    let (end, history) = run(&provider, &host, cancellation().1).await;
    assert_eq!(end, TurnEnd::Completed);
    assert_eq!(*host.asked.lock().unwrap(), 1);
    assert_eq!(*host.executed.lock().unwrap(), ["read"]);
    assert_eq!(host.statuses(), [CallStatus::Succeeded, CallStatus::Denied]);
    assert_answered(&history);
}

/// The model may ask for several calls in one response, but only the first is carried out: the others wait until it
/// has heard the result, and they are not failures.
#[tokio::test]
async fn only_the_first_call_of_a_response_is_carried_out() {
    let provider = ScriptedProvider::new([
        Step::calls(&[("read", json!({})), ("edit", json!({})), ("read", json!({}))]),
        Step::text("done"),
    ]);
    let host = Fake::default();
    let (end, history) = run(&provider, &host, cancellation().1).await;
    assert_eq!(end, TurnEnd::Completed);
    assert_eq!(*host.asked.lock().unwrap(), 0, "the calls after the first are not even asked about");
    assert_eq!(*host.executed.lock().unwrap(), ["read"]);
    assert_eq!(host.statuses(), [CallStatus::Succeeded, CallStatus::Held, CallStatus::Held]);
    assert_answered(&history);
    let sent = &provider.requests()[1].messages;
    let results = results(sent.last().unwrap());
    assert_eq!(results.len(), 3);
    assert!(!results[1].is_error && !results[2].is_error, "waiting is no error");
    assert_eq!(results[1].content, ONE_CALL_AT_A_TIME);
    assert_eq!(results[2].content, ONE_CALL_AT_A_TIME);
    assert!(!results[0].content.contains("only one tool call"), "the first call's result is its own");
}

#[tokio::test]
async fn disabled_unknown_and_unpreparable_calls_are_refused() {
    let provider = ScriptedProvider::new([
        Step::calls(&[("rows", json!({}))]),
        Step::calls(&[("shell", json!({}))]),
        Step::calls(&[("edit", json!({"closed": true}))]),
        Step::text("sorry"),
    ]);
    let host = Fake::approving(&[Decision::Approved]);
    let (end, history) = run(&provider, &host, cancellation().1).await;
    assert_eq!(end, TurnEnd::Completed);
    assert_eq!(host.statuses(), [CallStatus::Rejected; 3]);
    assert_eq!(*host.asked.lock().unwrap(), 0);
    assert!(host.executed.lock().unwrap().is_empty());
    // The model still hears about the disabled tool.
    let tools = &provider.requests()[0].tools;
    assert!(tools.iter().any(|tool| tool.name == "rows" && tool.description.starts_with("[DISABLED")));
    assert_answered(&history);
}

#[tokio::test]
async fn call_limits_end_the_turn() {
    let provider = ScriptedProvider::new([
        Step::calls(&[("read", json!({}))]),
        Step::calls(&[("read", json!({}))]),
        Step::calls(&[("read", json!({}))]),
        Step::calls(&[("read", json!({}))]),
    ]);
    let host = Fake::default();
    let (end, history) = run(&provider, &host, cancellation().1).await;
    assert!(matches!(end, TurnEnd::CallLimit(ref reason) if reason.contains("3 calls of read")));
    assert_eq!(host.executed.lock().unwrap().len(), 3);
    assert_answered(&history);
}

#[tokio::test]
async fn a_used_up_limit_stops_the_follow_up_request() {
    let provider = ScriptedProvider::new([Step::calls(&[("read", json!({}))]), Step::text("never")]);
    let host = Fake { limits: TokenLimits { daily: Some(15), monthly: None }, ..Fake::default() };
    let (end, history) = run(&provider, &host, cancellation().1).await;
    assert!(matches!(end, TurnEnd::TokensExhausted(ref message) if message.contains("today")));
    assert_eq!(provider.requests().len(), 1);
    assert_answered(&history);
}

#[tokio::test]
async fn warnings_come_as_the_limit_approaches() {
    let provider = ScriptedProvider::new([Step::text("hi")]);
    let host = Fake { limits: TokenLimits { daily: Some(20), monthly: None }, ..Fake::default() };
    run(&provider, &host, cancellation().1).await;
    assert!(host.events.lock().unwrap().iter().any(|event| matches!(event, Event::Warning(text) if text.contains("75%"))));
}

#[tokio::test]
async fn stopping_while_the_server_hangs_ends_the_turn() {
    let provider = ScriptedProvider::new([Step::Hang]);
    let (canceller, cancelled) = cancellation();
    let host = Fake::default();
    let ((end, _), ()) = tokio::join!(run(&provider, &host, cancelled), async {
        tokio::task::yield_now().await;
        canceller.cancel();
    });
    assert_eq!(end, TurnEnd::Cancelled);
}

#[tokio::test]
async fn stopping_during_an_approval_runs_nothing() {
    let provider = ScriptedProvider::new([Step::calls(&[("edit", json!({})), ("read", json!({}))])]);
    let (canceller, cancelled) = cancellation();
    let host = Fake { silent: true, ..Fake::default() };
    let ((end, history), ()) = tokio::join!(run(&provider, &host, cancelled), async {
        while *host.asked.lock().unwrap() == 0 {
            tokio::task::yield_now().await;
        }
        canceller.cancel();
    });
    assert_eq!(end, TurnEnd::Cancelled);
    assert!(host.executed.lock().unwrap().is_empty());
    // The call that was waiting is cancelled; the one after it in the same response was never its turn.
    assert_eq!(host.statuses(), [CallStatus::Cancelled, CallStatus::Held]);
    assert_answered(&history);
}

#[tokio::test]
async fn stopping_a_tool_that_is_still_running_ends_the_turn_at_once() {
    /// A tool that starts and never finishes.
    struct Stuck(Fake);
    #[async_trait]
    impl Host for Stuck {
        async fn budget(&self) -> Budget {
            self.0.budget().await
        }
        async fn record_usage(&self, usage: Usage, kind: UsageKind) {
            self.0.record_usage(usage, kind).await
        }
        async fn prepare(&self, call: &ToolCall) -> Result<Prepared, String> {
            self.0.prepare(call).await
        }
        async fn approve(&self, call: &ToolCall, preview: &Preview) -> Decision {
            self.0.approve(call, preview).await
        }
        async fn execute(&self, call: &ToolCall, _: Prepared) -> Execution {
            self.0.executed.lock().unwrap().push(call.name.clone());
            std::future::pending().await
        }
        fn event(&self, event: Event) {
            self.0.event(event)
        }
    }

    let (canceller, cancelled) = cancellation();
    let provider = ScriptedProvider::new([Step::calls(&[("read", json!({}))]), Step::text("never reached")]);
    let host = Stuck(Fake::default());
    let (registry, switches, settings) = (registry(), ToolSwitches::default(), settings());
    let mut history = vec![Message::user("hello")];
    let turn = Turn { provider: &provider, registry: &registry, switches: &switches, host: &host, settings: &settings, cancelled, steering: Steering::default() };
    let (end, ()) = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        tokio::join!(turn.run(&mut history), async {
            while host.0.executed.lock().unwrap().is_empty() {
                tokio::task::yield_now().await;
            }
            canceller.cancel();
        })
    })
    .await
    .expect("the turn did not end when it was stopped");
    assert_eq!(end, TurnEnd::Cancelled);
    assert_eq!(host.0.statuses(), [CallStatus::Cancelled]);
    assert_answered(&history);
}

#[tokio::test]
async fn a_request_refused_for_its_size_is_shortened_and_asked_again_without_an_error() {
    // The first request is too large for the model, which can read 1000 tokens. The summary and the retry follow.
    let too_large = ProviderError::context_full("HTTP 400: too big", Some(1000), &[]);
    let provider = ScriptedProvider::new([Step::Fail(too_large), Step::text("they asked things"), Step::text("Done")]);
    let host = Fake::default();
    let (registry, switches, settings) = (registry(), ToolSwitches::default(), settings());
    let mut history: Vec<Message> = (0..4)
        .flat_map(|turn| [Message::user(format!("question {turn} {}", "x".repeat(800))), Message::assistant(vec![Block::Text { text: format!("answer {turn}") }])])
        .collect();
    let end = Turn { provider: &provider, registry: &registry, switches: &switches, host: &host, settings: &settings, cancelled: cancellation().1, steering: Steering::default() }
        .run(&mut history)
        .await;
    assert_eq!(end, TurnEnd::Completed);
    assert_eq!(provider.requests().len(), 3, "refused, summarized, asked again");
    let events = host.events.lock().unwrap();
    assert!(events.iter().any(|event| matches!(event, Event::Compacted(_))));
    assert!(!events.iter().any(|event| matches!(event, Event::Warning(_))), "nothing is shown to the user as an error");
    assert_answered(&history);
}

#[tokio::test]
async fn a_request_that_stays_too_large_after_shortening_is_an_error_in_the_end() {
    // Nothing older than the latest turn can be removed, so the refusal is the answer the user gets.
    let too_large = || ProviderError::context_full("HTTP 400: too big", Some(1000), &[]);
    let provider = ScriptedProvider::new([Step::Fail(too_large()), Step::Fail(too_large()), Step::Fail(too_large()), Step::Fail(too_large())]);
    let host = Fake::default();
    let (registry, switches, settings) = (registry(), ToolSwitches::default(), settings());
    let mut history = vec![Message::user("only question")];
    let end = Turn { provider: &provider, registry: &registry, switches: &switches, host: &host, settings: &settings, cancelled: cancellation().1, steering: Steering::default() }
        .run(&mut history)
        .await;
    assert!(matches!(end, TurnEnd::Failed(ref error) if error.kind == ErrorKind::ContextFull), "{end:?}");
}

#[tokio::test]
async fn a_truncated_or_refused_response_runs_no_tools() {
    for (stop, expected) in [(StopReason::MaxTokens, TurnEnd::Truncated), (StopReason::Refused, TurnEnd::Refused)] {
        let Step::Reply(mut response) = Step::calls(&[("read", json!({}))]) else { unreachable!() };
        response.stop = stop;
        let provider = ScriptedProvider::new([Step::Reply(response)]);
        let host = Fake::default();
        let (end, history) = run(&provider, &host, cancellation().1).await;
        assert_eq!(end, expected);
        assert!(host.executed.lock().unwrap().is_empty());
        assert_answered(&history);
    }
}

#[tokio::test]
async fn pictures_are_left_out_for_a_model_that_takes_none() {
    struct Pictures(Fake);
    #[async_trait]
    impl Host for Pictures {
        async fn budget(&self) -> Budget {
            self.0.budget().await
        }
        async fn record_usage(&self, usage: Usage, kind: UsageKind) {
            self.0.record_usage(usage, kind).await
        }
        async fn prepare(&self, call: &ToolCall) -> Result<Prepared, String> {
            self.0.prepare(call).await
        }
        async fn approve(&self, call: &ToolCall, preview: &Preview) -> Decision {
            self.0.approve(call, preview).await
        }
        async fn execute(&self, _: &ToolCall, _: Prepared) -> Execution {
            Execution::Done { content: "a page".into(), images: vec![vec![1, 2, 3]] }
        }
        fn event(&self, event: Event) {
            self.0.event(event)
        }
    }

    for (supports, expected) in [(Some(false), 0), (Some(true), 1), (None, 1)] {
        let provider = ScriptedProvider::new([Step::calls(&[("read", json!({}))]), Step::text("done")]);
        let (registry, switches, mut settings) = (registry(), ToolSwitches::default(), settings());
        settings.model_info = Some(crate::provider::ModelInfo { supports_images: supports, ..crate::provider::ModelInfo::named("m") });
        let mut history = vec![Message::user("hello")];
        let host = Pictures(Fake::default());
        Turn { provider: &provider, registry: &registry, switches: &switches, host: &host, settings: &settings, cancelled: cancellation().1, steering: Steering::default() }
            .run(&mut history)
            .await;
        let sent = history
            .iter()
            .flat_map(|message| &message.blocks)
            .find_map(|block| match block {
                Block::ToolResult(result) => Some((result.images.len(), result.content.contains("left out"))),
                _ => None,
            })
            .unwrap();
        assert_eq!(sent, (expected, expected == 0));
    }
}

#[tokio::test]
async fn a_tool_that_keeps_failing_is_called_out_ever_more_firmly_and_ends_the_turn() {
    let again = || Step::calls(&[("edit", json!({"closed": true}))]);
    let provider = ScriptedProvider::new([again(), again(), again(), again(), Step::text("never reached")]);
    let host = Fake::approving(&[]);
    let (end, history) = run_patiently(&provider, &host).await;
    assert!(matches!(&end, TurnEnd::RepeatedFailures(message) if message.contains("edit failed 4 times")), "{end:?}");
    let results: Vec<&ToolResult> = history
        .iter()
        .flat_map(|message| &message.blocks)
        .filter_map(|block| if let Block::ToolResult(result) = block { Some(result) } else { None })
        .collect();
    assert_eq!(results.len(), 4);
    assert!(results[0].content.contains("You sent: {\"closed\":true}") && results[0].content.contains("It accepts these arguments"));
    assert!(!results[0].content.contains("WARNING"));
    assert!(results[1].content.contains("failed 2 times") && results[1].content.contains("will end this turn early"));
    assert!(results[2].content.contains("tell the user"));
    assert!(results[3].content.contains("being ended early"));
}

#[tokio::test]
async fn calls_that_fail_together_are_one_attempt() {
    let call = ("edit", json!({"closed": true}));
    let provider = ScriptedProvider::new([Step::calls(&[call.clone(), call.clone(), call.clone(), call.clone(), call]), Step::text("sorry")]);
    let host = Fake::approving(&[]);
    let (end, _) = run_patiently(&provider, &host).await;
    assert_eq!(end, TurnEnd::Completed);
}

#[tokio::test]
async fn a_denied_call_comes_with_what_to_do_next_and_the_user_sees_it_too() {
    let provider = ScriptedProvider::new([Step::calls(&[("edit", json!({}))]), Step::text("ok")]);
    let host = Fake::approving(&[Decision::Denied]);
    let (_, history) = run(&provider, &host, cancellation().1).await;
    let told = history
        .iter()
        .flat_map(|message| &message.blocks)
        .find_map(|block| if let Block::ToolResult(result) = block { Some(result.content.clone()) } else { None })
        .unwrap();
    assert!(told.starts_with("The user denied this request.") && told.contains("Do not call edit with these arguments again"), "{told}");
    let shown = host.events.lock().unwrap().iter().any(|event| matches!(event, Event::ToolAdvice { text, .. } if told.ends_with(text)));
    assert!(shown);
}

/// A user who writes while a request for approval or a call is up.
#[derive(Default)]
struct Writer {
    host: Fake,
    steering: Steering,
    /// What is written when approval is asked for, and while a call runs.
    on_approve: Mutex<Option<&'static str>>,
    on_execute: Mutex<Option<&'static str>>,
}

#[async_trait]
impl Host for Writer {
    async fn budget(&self) -> Budget {
        self.host.budget().await
    }
    async fn record_usage(&self, usage: Usage, kind: UsageKind) {
        self.host.record_usage(usage, kind).await
    }
    async fn prepare(&self, call: &ToolCall) -> Result<Prepared, String> {
        self.host.prepare(call).await
    }
    async fn approve(&self, call: &ToolCall, preview: &Preview) -> Decision {
        let written = self.on_approve.lock().unwrap().take();
        if let Some(text) = written {
            self.steering.add(text);
            std::future::pending::<()>().await;
        }
        self.host.approve(call, preview).await
    }
    async fn execute(&self, call: &ToolCall, prepared: Prepared) -> Execution {
        if let Some(text) = self.on_execute.lock().unwrap().take() {
            self.steering.add(text);
        }
        self.host.execute(call, prepared).await
    }
    fn event(&self, event: Event) {
        self.host.event(event)
    }
}

async fn steered(provider: &ScriptedProvider, writer: &Writer) -> (TurnEnd, Vec<Message>) {
    let (registry, switches, settings) = (registry(), ToolSwitches::default(), settings());
    let mut history = vec![Message::user("hello")];
    let steering = writer.steering.clone();
    let end = Turn { provider, registry: &registry, switches: &switches, host: writer, settings: &settings, cancelled: cancellation().1, steering }
        .run(&mut history)
        .await;
    (end, history)
}

fn results(message: &Message) -> Vec<&ToolResult> {
    message.blocks.iter().filter_map(|block| match block { Block::ToolResult(result) => Some(result), _ => None }).collect()
}

#[tokio::test]
async fn a_message_cancels_the_request_on_screen_and_the_calls_after_it() {
    let provider = ScriptedProvider::new([Step::calls(&[("edit", json!({}))]), Step::text("understood")]);
    let writer = Writer { on_approve: Mutex::new(Some("not that one")), ..Writer::default() };
    let (end, history) = steered(&provider, &writer).await;
    assert_eq!(end, TurnEnd::Completed);
    assert!(writer.host.executed.lock().unwrap().is_empty());
    assert_eq!(writer.host.statuses(), [CallStatus::Superseded]);
    assert_answered(&history);
    let sent = &provider.requests()[1].messages;
    let last = sent.last().unwrap();
    let results = results(last);
    assert_eq!(results.len(), 1);
    for result in results {
        assert!(!result.is_error, "a call set aside is no error");
        assert!(result.content.contains("not an error") && result.content.contains("submit the same call again"), "{}", result.content);
        assert_eq!(result.content, SUPERSEDED, "nothing is added about failing");
    }
    // The message comes after the results, and says the calls may be made again.
    assert!(matches!(last.blocks.last(), Some(Block::Text { text }) if text.starts_with(STEERED_AFTER_CANCELLING) && text.ends_with("not that one")));
    assert!(!last.is_user_prompt(), "it cannot be parted from the calls it answers");
    assert!(writer.host.events.lock().unwrap().iter().any(|event| matches!(event, Event::Steered(text) if text == "not that one")));
}

#[tokio::test]
async fn a_running_call_finishes_and_the_next_does_not_start() {
    let provider = ScriptedProvider::new([Step::calls(&[("read", json!({}))]), Step::calls(&[("read", json!({}))]), Step::text("done")]);
    let writer = Writer { on_execute: Mutex::new(Some("hold on")), ..Writer::default() };
    let (end, history) = steered(&provider, &writer).await;
    assert_eq!(end, TurnEnd::Completed);
    // The running call finishes, and the next request, made after the message was read, runs as usual.
    assert_eq!(writer.host.statuses(), [CallStatus::Succeeded, CallStatus::Succeeded]);
    assert_answered(&history);
}

#[tokio::test]
async fn calls_set_aside_do_not_count_as_failures() {
    let mut steps = Vec::new();
    for _ in 0..advice::MAX_FAILED_ATTEMPTS + 1 {
        steps.push(Step::calls(&[("edit", json!({}))]));
    }
    steps.push(Step::text("done"));
    let provider = ScriptedProvider::new(steps);

    /// Writes at every request for approval.
    struct Always(Writer);
    #[async_trait]
    impl Host for Always {
        async fn budget(&self) -> Budget { self.0.budget().await }
        async fn record_usage(&self, usage: Usage, kind: UsageKind) { self.0.record_usage(usage, kind).await }
        async fn prepare(&self, call: &ToolCall) -> Result<Prepared, String> { self.0.prepare(call).await }
        async fn approve(&self, _: &ToolCall, _: &Preview) -> Decision {
            self.0.steering.add("again");
            Decision::Superseded
        }
        async fn execute(&self, call: &ToolCall, prepared: Prepared) -> Execution { self.0.execute(call, prepared).await }
        fn event(&self, event: Event) { self.0.event(event) }
    }
    let host = Always(Writer::default());
    let (registry, switches) = (registry(), ToolSwitches::default());
    let settings = TurnSettings { call_limits: CallLimits { per_turn: 50, per_tool: 10 }, ..settings() };
    let mut history = vec![Message::user("hello")];
    let end = Turn { provider: &provider, registry: &registry, switches: &switches, host: &host, settings: &settings, cancelled: cancellation().1, steering: host.0.steering.clone() }
        .run(&mut history)
        .await;
    assert_eq!(end, TurnEnd::Completed);
}

#[tokio::test]
async fn a_message_during_the_final_answer_keeps_the_turn_going() {
    let provider = ScriptedProvider::new([Step::text("all done"), Step::text("and that too")]);

    /// Writes as soon as the answer begins.
    struct Late(Writer);
    #[async_trait]
    impl Host for Late {
        async fn budget(&self) -> Budget { self.0.budget().await }
        async fn record_usage(&self, usage: Usage, kind: UsageKind) { self.0.record_usage(usage, kind).await }
        async fn prepare(&self, call: &ToolCall) -> Result<Prepared, String> { self.0.prepare(call).await }
        async fn approve(&self, call: &ToolCall, preview: &Preview) -> Decision { self.0.approve(call, preview).await }
        async fn execute(&self, call: &ToolCall, prepared: Prepared) -> Execution { self.0.execute(call, prepared).await }
        fn event(&self, event: Event) {
            if matches!(&event, Event::Text(text) if text == "all done") {
                self.0.steering.add("one more thing");
            }
            self.0.event(event)
        }
    }
    let host = Late(Writer::default());
    let (registry, switches, settings) = (registry(), ToolSwitches::default(), settings());
    let mut history = vec![Message::user("hello")];
    let end = Turn { provider: &provider, registry: &registry, switches: &switches, host: &host, settings: &settings, cancelled: cancellation().1, steering: host.0.steering.clone() }
        .run(&mut history)
        .await;
    assert_eq!(end, TurnEnd::Completed);
    let sent = &provider.requests()[1].messages;
    let last = sent.last().unwrap();
    assert_eq!(last.role, Role::User);
    assert!(last.text().starts_with(STEERED) && !last.text().contains("cancelled") && last.text().ends_with("one more thing"));
}

#[tokio::test]
async fn a_message_stays_waiting_when_no_further_request_may_be_made() {
    let provider = ScriptedProvider::new([Step::calls(&[("read", json!({}))]), Step::text("never")]);
    let writer = Writer { host: Fake { limits: TokenLimits { daily: Some(15), monthly: None }, ..Fake::default() }, on_execute: Mutex::new(Some("wait")), ..Writer::default() };
    let (end, history) = steered(&provider, &writer).await;
    assert!(matches!(end, TurnEnd::TokensExhausted(_)), "{end:?}");
    assert_eq!(writer.steering.waiting().as_deref(), Some("wait"));
    assert_answered(&history);
}


/// Runs a turn on a conversation in which a tool has already returned a picture.
async fn run_with_a_picture(provider: &ScriptedProvider, host: &Fake) -> (TurnEnd, Vec<Message>) {
    let (registry, switches, settings) = (registry(), ToolSwitches::default(), settings());
    let call = ToolCall { id: "c1".into(), name: "read".into(), input: json!({}) };
    let seen = ToolResult { call_id: "c1".into(), name: "read".into(), content: "a page".into(), is_error: false, images: vec![vec![1, 2, 3]] };
    let mut history = vec![
        Message::user("hello"),
        Message::assistant(vec![Block::ToolCall(call)]),
        Message { role: Role::User, blocks: vec![Block::ToolResult(seen)] },
    ];
    let end = Turn { provider, registry: &registry, switches: &switches, host, settings: &settings, cancelled: cancellation().1, steering: Steering::default() }
        .run(&mut history)
        .await;
    (end, history)
}

/// Whether the refusal was noted for the records, without a word of it to the user.
fn noted(host: &Fake) -> bool {
    let events = host.events.lock().unwrap();
    assert!(!events.iter().any(|event| matches!(event, Event::Warning(_))), "the user is not bothered with it");
    events.iter().any(|event| matches!(event, Event::PicturesRefused(_)))
}

fn refusal(kind: ErrorKind, detail: &str) -> Step {
    Step::Fail(ProviderError::new(kind, detail, &[]))
}

#[tokio::test]
async fn a_refused_picture_is_taken_out_and_the_conversation_goes_on() {
    for kind in [ErrorKind::Rejected, ErrorKind::ServiceDown] {
        let provider = ScriptedProvider::new([refusal(kind, "image input is not supported"), Step::text("I could not see it")]);
        let host = Fake::default();
        let (end, history) = run_with_a_picture(&provider, &host).await;
        assert_eq!(end, TurnEnd::Completed);
        let requests = provider.requests();
        assert_eq!(requests.len(), 2);
        assert!(has_pictures(&requests[0].messages) && !has_pictures(&requests[1].messages));
        let Block::ToolResult(told) = &requests[1].messages[2].blocks[0] else { panic!("a tool result") };
        assert!(told.content.starts_with("a page") && told.content.contains("You have not seen it"), "{}", told.content);
        assert!(!has_pictures(&history), "a later request must not be refused for the same picture");
        assert!(noted(&host));
    }
}

/// Runs a turn on a message that the user attached a picture to.
async fn run_with_an_attached_picture(provider: &ScriptedProvider, host: &Fake, supports: Option<bool>) -> (TurnEnd, Vec<Message>) {
    let (registry, switches, mut settings) = (registry(), ToolSwitches::default(), settings());
    settings.model_info = Some(crate::provider::ModelInfo { supports_images: supports, ..crate::provider::ModelInfo::named("m") });
    let mut history = vec![Message::user_with("what is this?", vec![Picture { id: "p1".into(), png: vec![1, 2, 3] }])];
    let end = Turn { provider, registry: &registry, switches: &switches, host, settings: &settings, cancelled: cancellation().1, steering: Steering::default() }
        .run(&mut history)
        .await;
    (end, history)
}

#[tokio::test]
async fn an_attached_picture_goes_with_the_message_unless_the_model_is_known_not_to_take_any() {
    for (supports, sent) in [(Some(true), true), (None, true), (Some(false), false)] {
        let provider = ScriptedProvider::new([Step::text("a logo")]);
        let host = Fake::default();
        let (end, history) = run_with_an_attached_picture(&provider, &host, supports).await;
        assert_eq!(end, TurnEnd::Completed);
        let first = &provider.requests()[0].messages[0];
        assert_eq!(first.pictures().count() == 1, sent, "{supports:?}");
        assert_eq!(first.text().contains("this model does not take images"), !sent);
        assert!(has_pictures(&history), "it stays for a model that can see");
        assert!(!noted(&host));
    }
}

#[tokio::test]
async fn an_attached_picture_that_is_refused_is_left_out_and_the_message_is_sent_again() {
    let provider = ScriptedProvider::new([refusal(ErrorKind::Rejected, "no images"), Step::text("I cannot see it")]);
    let host = Fake::default();
    let (end, history) = run_with_an_attached_picture(&provider, &host, None).await;
    assert_eq!(end, TurnEnd::Completed);
    let requests = provider.requests();
    assert!(has_pictures(&requests[0].messages) && !has_pictures(&requests[1].messages));
    assert!(requests[1].messages[0].text().contains("You have not seen it"));
    assert!(!has_pictures(&history) && noted(&host));
    // A model known to be blind was sent none, so a refusal is not about them.
    let provider = ScriptedProvider::new([refusal(ErrorKind::Rejected, "no"), Step::text("never reached")]);
    let (end, history) = run_with_an_attached_picture(&provider, &Fake::default(), Some(false)).await;
    assert!(matches!(end, TurnEnd::Failed(_)) && has_pictures(&history));
    assert_eq!(provider.requests().len(), 1);
}

#[tokio::test]
async fn every_kind_of_connection_sends_a_refused_message_again_without_the_picture_but_with_its_id() {
    use crate::providers::fake_server::{Answer, FakeServer};
    use crate::providers::{chat_completions::ChatCompletions, claude::Claude, ollama::Ollama, openai::{Auth, OpenAi}};
    use crate::connection::Secret;

    // As LocalAI refuses a picture for a model that only reads text.
    let localai = json!({"error": {"code": 500, "message": "rpc error: code = InvalidArgument desc = image input is not supported - hint: if this is unexpected, you may need to provide the mmproj", "type": ""}});
    type Connect = fn(&str) -> Box<dyn Provider>;
    let chat: Connect = |url| Box::new(ChatCompletions::new(&format!("{url}/v1"), Secret::default()));
    let ollama: Connect = |url| Box::new(Ollama::new(url, Secret::default()));
    let claude: Connect = |url| Box::new(Claude::new(Some(url), Secret::default()));
    let openai: Connect = |url| Box::new(OpenAi::new(Some(url), Secret::default(), Auth::ApiKey));
    let said_by_chat = Answer::events(&[json!({"choices": [{"delta": {"content": "ok"}, "finish_reason": "stop"}]})]);
    let said_by_ollama = Answer::lines(&[json!({"message": {"role": "assistant", "content": "ok"}, "done": true, "done_reason": "stop"})]);
    let said_by_claude = Answer::events(&[
        json!({"type": "message_start", "message": {"usage": {"input_tokens": 1, "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "ok"}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 1}}),
        json!({"type": "message_stop"}),
    ]);
    let said_by_openai = Answer::events(&[
        json!({"type": "response.output_item.done", "item": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "ok"}]}}),
        json!({"type": "response.completed", "response": {"usage": {"input_tokens": 1, "output_tokens": 1}}}),
    ]);
    let cases: Vec<(&str, Connect, Answer, Answer)> = vec![
        ("LocalAI", chat, Answer::status(500, localai), said_by_chat.clone()),
        ("a 400", chat, Answer::status(400, json!({"error": {"message": "This model does not support image input."}})), said_by_chat.clone()),
        ("a 404, as routers give", chat, Answer::status(404, json!({"error": {"message": "No endpoints found that support image input"}})), said_by_chat.clone()),
        ("a 413", chat, Answer::status(413, json!({"error": {"message": "Request entity too large"}})), said_by_chat.clone()),
        ("an error in the stream", chat, Answer::events(&[json!({"error": {"message": "image input is not supported"}})]), said_by_chat.clone()),
        ("too large for the model", chat, Answer::status(400, json!({"error": {"code": 400, "message": "request (32849 tokens) exceeds the available context size (32768 tokens), try increasing it", "type": "exceed_context_size_error"}})), said_by_chat),
        ("Ollama", ollama, Answer::status(500, json!({"error": "this model is missing data required for image input"})), said_by_ollama),
        ("Claude", claude, Answer::status(400, json!({"type": "error", "error": {"type": "invalid_request_error", "message": "Could not process image"}})), said_by_claude),
        ("OpenAI", openai, Answer::status(400, json!({"error": {"code": "invalid_image", "message": "The image is not valid."}})), said_by_openai),
    ];
    let line = crate::model::picture_line("logo.png", "p1", 2, 3);
    // Whether the server said nothing about pictures, or wrongly said that the model takes them.
    for supports in [None, Some(true)] {
        for (name, connect, refusal, answer) in &cases {
            let server = FakeServer::start(vec![refusal.clone(), answer.clone()]).await;
            let provider = connect(&server.url);
            let (registry, switches, mut settings) = (registry(), ToolSwitches::default(), settings());
            settings.model_info = Some(crate::provider::ModelInfo { supports_images: supports, context_window: Some(100_000), ..crate::provider::ModelInfo::named("m") });
            let host = Fake::default();
            let mut history = vec![Message::user_with(format!("what is this?\n{line}"), vec![Picture { id: "p1".into(), png: b"PICTURE".to_vec() }])];
            let end = Turn { provider: provider.as_ref(), registry: &registry, switches: &switches, host: &host, settings: &settings, cancelled: cancellation().1, steering: Steering::default() }
                .run(&mut history)
                .await;
            assert_eq!(end, TurnEnd::Completed, "{name}");
            assert_eq!(history.last().unwrap().text(), "ok", "{name}");
            let sent = server.received();
            assert_eq!(sent.len(), 2, "{name}");
            assert!(sent[0].text.contains("UElDVFVSRQ=="), "{name}: the picture is tried first");
            assert!(!sent[1].text.contains("UElDVFVSRQ=="), "{name}: and not sent again");
            assert!(sent[1].text.contains("attachment_id p1, 2x3") && sent[1].text.contains("You have not seen it"), "{name}: {}", sent[1].text);
            assert!(noted(&host), "{name}");
        }
    }
}

#[tokio::test]
async fn a_picture_written_during_the_turn_reaches_the_model_with_its_message() {
    let provider = ScriptedProvider::new([Step::text("seen")]);
    let writer = Writer::default();
    writer.steering.add(crate::steering::Written { words: "this".into(), shown: "this\n[image: a]".into(), text: "this, attached".into(), pictures: vec![Picture { id: "p1".into(), png: vec![1] }] });
    let (_, _) = steered(&provider, &writer).await;
    let sent = &provider.requests()[0].messages;
    let last = sent.last().unwrap();
    assert!(last.text().ends_with("this, attached"));
    assert_eq!(last.pictures().map(|picture| picture.id.as_str()).collect::<Vec<_>>(), ["p1"]);
    assert!(writer.host.events.lock().unwrap().iter().any(|event| matches!(event, Event::Steered(shown) if shown == "this\n[image: a]")));
}

#[tokio::test]
async fn pictures_are_kept_when_the_request_fails_without_them_too() {
    let provider = ScriptedProvider::new([refusal(ErrorKind::Rejected, "no such model"), refusal(ErrorKind::Rejected, "still no such model")]);
    let host = Fake::default();
    let (end, history) = run_with_a_picture(&provider, &host).await;
    assert!(matches!(&end, TurnEnd::Failed(error) if error.full_message().ends_with("\n\nno such model")), "{end:?}");
    assert_eq!(provider.requests().len(), 2, "it is tried once without them");
    assert!(has_pictures(&history));
    assert!(!noted(&host));
}

#[tokio::test]
async fn a_failure_that_pictures_cannot_cause_is_not_tried_without_them() {
    for kind in [ErrorKind::Authentication, ErrorKind::Unreachable, ErrorKind::RateLimited] {
        let provider = ScriptedProvider::new([refusal(kind, "no"), Step::text("never reached")]);
        let (end, history) = run_with_a_picture(&provider, &Fake::default()).await;
        assert!(matches!(end, TurnEnd::Failed(_)));
        assert_eq!(provider.requests().len(), 1);
        assert!(has_pictures(&history));
    }
    // Nor is a refusal in a conversation without pictures.
    let provider = ScriptedProvider::new([refusal(ErrorKind::Rejected, "no"), Step::text("never reached")]);
    let (end, _) = run(&provider, &Fake::default(), cancellation().1).await;
    assert!(matches!(end, TurnEnd::Failed(_)));
    assert_eq!(provider.requests().len(), 1);
}
