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
