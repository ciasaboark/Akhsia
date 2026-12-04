use std::sync::Mutex;

use serde_json::json;

use super::*;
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
    let end = Turn { provider, registry: &registry, switches: &switches, host, settings: &settings, cancelled }
        .run(&mut history)
        .await;
    (end, history)
}

/// A turn whose limits on calls are out of the way.
async fn run_patiently(provider: &ScriptedProvider, host: &Fake) -> (TurnEnd, Vec<Message>) {
    let (registry, switches) = (registry(), ToolSwitches::default());
    let settings = TurnSettings { call_limits: CallLimits { per_turn: 50, per_tool: 10 }, ..settings() };
    let mut history = vec![Message::user("hello")];
    let end = Turn { provider, registry: &registry, switches: &switches, host, settings: &settings, cancelled: cancellation().1 }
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
        Step::calls(&[("read", json!({})), ("edit", json!({}))]),
        Step::calls(&[("edit", json!({}))]),
        Step::text("done"),
    ]);
    let host = Fake::approving(&[Decision::Approved, Decision::Denied]);
    let (end, history) = run(&provider, &host, cancellation().1).await;
    assert_eq!(end, TurnEnd::Completed);
    assert_eq!(*host.asked.lock().unwrap(), 2);
    assert_eq!(*host.executed.lock().unwrap(), ["read", "edit"]);
    assert_eq!(host.statuses(), [CallStatus::Succeeded, CallStatus::Succeeded, CallStatus::Denied]);
    assert_eq!(*host.kinds.lock().unwrap(), [UsageKind::ReportEdit, UsageKind::ReportEdit, UsageKind::ReportEdit]);
    assert_answered(&history);
}

#[tokio::test]
async fn disabled_unknown_and_unpreparable_calls_are_refused() {
    let provider = ScriptedProvider::new([
        Step::calls(&[("rows", json!({})), ("shell", json!({})), ("edit", json!({"closed": true}))]),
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
    let provider = ScriptedProvider::new([Step::calls(&[
        ("read", json!({})),
        ("read", json!({})),
        ("read", json!({})),
        ("read", json!({})),
    ])]);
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
    assert_eq!(host.statuses(), [CallStatus::Cancelled; 2]);
    assert_answered(&history);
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
        Turn { provider: &provider, registry: &registry, switches: &switches, host: &host, settings: &settings, cancelled: cancellation().1 }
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
