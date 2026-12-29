use std::cell::Cell;
use std::time::{Duration, Instant};

use akhsia_ai::agent::Span;
use akhsia_ai::connection::{Connection, ConnectionKind};
use akhsia_ai::scripted::{ScriptedProvider, Step};
use akhsia_ai::tools::{Access, Area, Registry, ToolSpec};
use sea_orm::ConnectionTrait;
use serde_json::json;

use super::*;
use crate::application_database::assistant::{AuditFilter, RecordedChange};
use crate::assistant::service::ProviderFactory;
use crate::assistant::toolbox::{Answer, Checked};
use crate::assistant::gates::{Offer, Permission, Subject, Thing};
use crate::assistant::tools::{Change as Edited, Executed, Target};
use crate::assistant::transcript::ChangeState;

/// A provider that plays the same script however often it is made.
#[derive(Clone)]
struct Shared(Arc<ScriptedProvider>);

#[async_trait]
impl akhsia_ai::provider::Provider for Shared {
    fn origin(&self) -> String {
        self.0.origin()
    }
    async fn list_models(&self) -> Result<Vec<akhsia_ai::provider::ModelInfo>, ProviderError> {
        self.0.list_models().await
    }
    async fn stream(
        &self,
        request: akhsia_ai::provider::Request,
        events: &mut akhsia_ai::provider::EventSink<'_>,
    ) -> Result<akhsia_ai::provider::Response, ProviderError> {
        self.0.stream(request, events).await
    }
}

#[derive(Default)]
struct Tools {
    registry: Arc<Registry>,
    executed: RefCell<Vec<String>>,
    outdated: std::cell::Cell<bool>,
    reverted: RefCell<Vec<String>>,
}

impl Toolbox for Tools {
    fn registry(&self) -> Arc<Registry> {
        self.registry.clone()
    }
    fn app_context(&self) -> Answer<String> {
        Box::pin(async { "No reports are open.".to_owned() })
    }
    fn prepare(&self, _: ToolCall) -> Answer<Result<Checked, String>> {
        let prepared = Prepared {
            preview: Some(Preview {
                title: "Allow it?".into(),
                description: vec![Span::Text("Does it.".into())],
                details: Vec::new(),
                warnings: Vec::new(),
                approve_label: "Allow".into(),
                destructive: false,
            }),
            ticket: json!(null),
        };
        Box::pin(async { Ok(Checked { prepared, offer: Offer::Nothing }) })
    }
    fn open_link(&self, _: &str) {}
    fn states(&self, things: Vec<(Gate, Thing)>) -> Answer<Vec<Result<Subject, String>>> {
        Box::pin(async move { vec![Err("it is gone".to_owned()); things.len()] })
    }
    fn new_report_permissions(&self, _: u64) -> Answer<Vec<Permission>> {
        Box::pin(async { Vec::new() })
    }
    fn execute(&self, call: ToolCall, _: Prepared, _: Option<Permission>, _: akhsia_ai::agent::Cancelled) -> Answer<Executed> {
        self.executed.borrow_mut().push(call.name);
        let change = Edited {
            target: Target::report_details(1),
            label: "The thing".to_owned(),
            before: Some(json!(1)),
            after: Some(json!(2)),
        };
        Box::pin(async { Executed { execution: Execution::done("did it"), changes: vec![change], edit: None } })
    }
    fn still_current(&self, _: ToolCall, _: Prepared) -> Answer<bool> {
        let current = !self.outdated.get();
        Box::pin(async move { current })
    }
    fn revert(&self, changes: Vec<Edited>) -> Answer<Vec<Result<(), String>>> {
        self.reverted.borrow_mut().extend(changes.iter().map(|change| change.label.clone()));
        let results = vec![Ok(()); changes.len()];
        Box::pin(async { results })
    }
}

struct Fixture {
    directory: std::path::PathBuf,
    context: glib::MainContext,
    session: ChatSession,
    provider: Arc<ScriptedProvider>,
    tools: Rc<Tools>,
}

impl Fixture {
    fn new(steps: Vec<Step>) -> Self {
        let directory = std::env::temp_dir().join(format!("akhsia-assistant-session-{}", uuid::Uuid::new_v4()));
        let provider = Arc::new(ScriptedProvider::new(steps));
        let factory: ProviderFactory = {
            let provider = provider.clone();
            Arc::new(move |_, _| Box::new(Shared(provider.clone())))
        };
        let service = AssistantService::for_test(&directory, factory);
        service.block(service.save_connection(&Connection::new("a", ConnectionKind::Ollama, "Test"), None)).unwrap();
        service.update_preferences(|preferences| preferences.enabled = true).unwrap();
        let spec = ToolSpec::action("do_it", Area::Reports, Access::Edit, "Does it.", "Does it.", json!({"type": "object"}));
        let tools = Rc::new(Tools { registry: Arc::new(Registry::new(vec![spec])), ..Tools::default() });
        let session = ChatSession::new(service, tools.clone());
        session.set_shown(true);
        Self { directory, context: glib::MainContext::new(), session, provider, tools }
    }

    fn send(&self, text: &str) {
        self.context.with_thread_default(|| assert!(self.session.send(text))).unwrap();
    }

    /// Runs the context until `done`, answering as the GTK thread would.
    fn wait_until(&self, done: impl Fn(&ChatSession) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        self.context
            .with_thread_default(|| {
                while !done(&self.session) {
                    assert!(Instant::now() < deadline, "the turn did not get there");
                    if !self.context.iteration(false) {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                }
            })
            .unwrap();
    }

    fn recorded_changes(&self) -> Vec<RecordedChange> {
        self.session.service().block(self.session.recorded_changes(10)).unwrap()
    }

    /// Runs a turn whose one change is allowed, to its end.
    fn change_something(&self) {
        self.send("Do it");
        self.wait_until(|session| session.activity() == Some(Activity::AwaitingApproval) && session.item_count() == 3);
        let Some(Item::Approval { call, .. }) = self.session.item(2) else { panic!("no card") };
        self.session.decide(&call.id, Reply::Allow);
        self.wait_until(|session| !session.is_running());
    }

    fn run_sql(&self, sql: &str) {
        let service = self.session.service();
        service.block(async { service.database().lock().await.connection().execute_unprepared(sql).await }).unwrap();
    }

    fn items(&self) -> Vec<Item> {
        (0..self.session.item_count()).filter_map(|index| self.session.item(index)).collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn a_message_is_answered_and_recorded() {
    let fixture = Fixture::new(vec![Step::text("Hello there")]);
    fixture.send("Hi");
    fixture.wait_until(|session| !session.is_running());
    assert_eq!(fixture.items(), vec![Item::User("Hi".into()), Item::Response("Hello there".into())]);
    let sent = fixture.provider.requests()[0].messages[0].text();
    assert_eq!(sent, "<app_context>\nNo reports are open.\n</app_context>\nHi");
    let service = fixture.session.service();
    let records = service
        .block(service.queue().ask(|database| async move { database.lock().await.ai_audit(&AuditFilter { limit: 10, ..AuditFilter::default() }).await }))
        .unwrap();
    let mut events: Vec<&str> = records.iter().map(|record| record.event.as_str()).collect();
    events.reverse();
    assert_eq!(events, ["user", "context", "assistant"]);
    assert!(service.preferences().last_connection.is_some());
}

#[test]
fn a_gated_call_waits_for_the_answer() {
    for approved in [true, false] {
        let fixture = Fixture::new(vec![Step::calls(&[("do_it", json!({}))]), Step::text("Finished")]);
        fixture.send("Do it");
        fixture.wait_until(|session| session.activity() == Some(Activity::AwaitingApproval) && session.item_count() == 3);
        assert!(fixture.tools.executed.borrow().is_empty());
        let Some(Item::Approval { call, .. }) = fixture.session.item(2) else { panic!("no card") };
        fixture.session.decide(&call.id, if approved { Reply::Allow } else { Reply::Deny });
        fixture.wait_until(|session| !session.is_running());
        assert_eq!(fixture.tools.executed.borrow().len(), usize::from(approved));
        let expected = if approved { ApprovalState::Approved } else { ApprovalState::Denied };
        assert!(matches!(fixture.session.item(2), Some(Item::Approval { state, .. }) if state == expected));
        assert_eq!(fixture.items().get(3), Some(&Item::Response("Finished".into())));
        assert_eq!(fixture.items().len(), if approved { 5 } else { 4 }, "only a turn that changed something lists changes");
    }
}

#[test]
fn what_a_turn_changed_is_recorded_and_can_be_reverted() {
    let fixture = Fixture::new(vec![Step::calls(&[("do_it", json!({}))]), Step::text("Finished"), Step::text("Noted")]);
    fixture.send("Do it");
    fixture.wait_until(|session| session.activity() == Some(Activity::AwaitingApproval) && session.item_count() == 3);
    let Some(Item::Approval { call, .. }) = fixture.session.item(2) else { panic!("no card") };
    fixture.session.decide(&call.id, Reply::Allow);
    fixture.wait_until(|session| !session.is_running());
    let Some(Item::Changes(rows)) = fixture.session.item(4) else { panic!("no changes listed") };
    assert_eq!((rows[0].label.as_str(), &rows[0].state), ("The thing", &ChangeState::Applied));
    assert!(!fixture.recorded_changes()[0].reverted);

    let session = fixture.session.clone();
    fixture.context.with_thread_default(|| session.revert(vec![rows[0].id.clone()], |_| {})).unwrap();
    fixture.wait_until(|session| matches!(session.item(4), Some(Item::Changes(rows)) if rows[0].state == ChangeState::Reverted));
    assert!(matches!(fixture.session.item(2), Some(Item::Approval { state: ApprovalState::Reverted, .. })));
    assert!(fixture.recorded_changes()[0].reverted);
    // A change is taken back once, and the model hears of it.
    let answered = Rc::new(Cell::new(false));
    let answer = answered.clone();
    fixture.context.with_thread_default(|| session.revert(vec![rows[0].id.clone()], move |outcomes| answer.set(outcomes.is_empty()))).unwrap();
    fixture.wait_until(|_| answered.get());
    assert_eq!(fixture.tools.reverted.borrow().len(), 1);
    fixture.send("And?");
    fixture.wait_until(|session| !session.is_running());
    let sent = fixture.provider.requests().last().unwrap().messages.last().unwrap().text();
    assert!(sent.contains("The user reverted your change: The thing."), "{sent}");
}

#[test]
fn a_request_for_approval_expires_when_its_target_changes() {
    let fixture = Fixture::new(vec![Step::calls(&[("do_it", json!({}))]), Step::text("I see")]);
    fixture.send("Do it");
    fixture.wait_until(|session| session.activity() == Some(Activity::AwaitingApproval) && session.item_count() == 3);
    fixture.tools.outdated.set(true);
    fixture.wait_until(|session| !session.is_running());
    assert!(matches!(fixture.session.item(2), Some(Item::Approval { state: ApprovalState::Expired, .. })));
    assert!(fixture.tools.executed.borrow().is_empty());
}

#[test]
fn stopping_ends_a_turn_and_a_new_conversation_empties_it() {
    let fixture = Fixture::new(vec![Step::Hang]);
    fixture.send("Hi");
    fixture.session.stop();
    fixture.wait_until(|session| !session.is_running());
    assert!(matches!(fixture.items().last(), Some(Item::Notice { .. })));
    fixture.session.new_conversation();
    assert_eq!(fixture.session.item_count(), 0);
}

#[test]
fn a_running_turn_is_halted_from_the_service_without_a_window() {
    let fixture = Fixture::new(vec![Step::Hang]);
    fixture.send("Hi");
    assert!(fixture.session.is_running());
    assert!(fixture.session.service().halt_running(), "the running turn is found");
    fixture.wait_until(|session| !session.is_running());
    assert!(!fixture.session.service().halt_running(), "nothing is left to halt once it has ended");
}

#[test]
fn nothing_is_sent_while_the_assistant_is_off() {
    let fixture = Fixture::new(Vec::new());
    fixture.session.service().update_preferences(|preferences| preferences.enabled = false).unwrap();
    assert!(!fixture.session.send("Hi"));
    assert!(fixture.provider.requests().is_empty());
}

fn one_change() -> Fixture {
    Fixture::new(vec![Step::calls(&[("do_it", json!({}))]), Step::text("Finished")])
}

/// The chat, its records and its settings go on while something else keeps the database.
#[test]
fn the_window_never_waits_for_a_busy_database() {
    let fixture = one_change();
    let service = fixture.session.service().clone();
    let held = service.block(service.database().lock_owned());
    let started = Instant::now();
    service.update_preferences(|preferences| preferences.show_timestamps = true).unwrap();
    assert!(service.preferences().show_timestamps && service.connection("a").is_some());
    fixture.send("Hi");
    fixture.session.stop();
    fixture.context.with_thread_default(|| fixture.session.revert(vec!["x".into()], |_| {})).unwrap();
    assert!(started.elapsed() < Duration::from_secs(2), "it waited");
    drop(held);
    fixture.wait_until(|session| !session.is_running());
    // Everything arrived, in the order it was said.
    let records = service.block(service.queue().ask(|database| async move { database.lock().await.ai_audit(&AuditFilter { limit: 10, ..AuditFilter::default() }).await })).unwrap();
    assert_eq!(records.last().unwrap().event, "user");
    assert!(service.block(async { service.database().lock().await.ai_preferences().await }).unwrap().show_timestamps);
}

#[test]
fn a_change_that_cannot_be_recorded_is_told_of_and_offers_no_revert() {
    let fixture = one_change();
    fixture.run_sql("ALTER TABLE ai_changes RENAME TO ai_changes_away");
    fixture.change_something();
    let told = |session: &ChatSession| (0..session.item_count()).any(|index| matches!(session.item(index), Some(Item::Notice { text, .. }) if text.contains("could not be recorded")));
    fixture.wait_until(told);
    let applied = |item: &Item| matches!(item, Item::Changes(rows) if rows.iter().any(|row| row.state == ChangeState::Applied));
    assert!(!fixture.items().iter().any(applied), "{:?}", fixture.items());
}

#[test]
fn a_revert_whose_record_cannot_be_read_says_so_and_can_be_asked_for_again() {
    let fixture = one_change();
    fixture.change_something();
    let id = fixture.recorded_changes()[0].id.clone();
    let revert = || {
        let answered = Rc::new(Cell::new(None));
        let answer = answered.clone();
        fixture.context.with_thread_default(|| fixture.session.revert(vec![id.clone()], move |outcomes| answer.set(Some(outcomes.len())))).unwrap();
        fixture.wait_until(|_| answered.get().is_some());
        answered.get().unwrap()
    };
    // The list is drawn anew, which gives its button back.
    let drawn = Rc::new(Cell::new(0));
    fixture.session.set_listener({
        let drawn = drawn.clone();
        move |update| {
            if matches!(update, Update::Transcript(Change::Updated(4))) {
                drawn.set(drawn.get() + 1);
            }
        }
    });
    fixture.run_sql("ALTER TABLE ai_changes RENAME TO ai_changes_away");
    assert_eq!(revert(), 0);
    assert_eq!(drawn.get(), 1);
    assert!(matches!(fixture.items().last(), Some(Item::Notice { text, .. }) if text.contains("nothing was reverted")));
    fixture.run_sql("ALTER TABLE ai_changes_away RENAME TO ai_changes");
    assert_eq!(revert(), 1);
    assert_eq!(fixture.tools.reverted.borrow().len(), 1);
}

/// Asked for twice at once, a change is taken back once.
#[test]
fn two_clicks_on_revert_take_a_change_back_once() {
    let fixture = one_change();
    fixture.change_something();
    let id = fixture.recorded_changes()[0].id.clone();
    let answers = Rc::new(RefCell::new(Vec::new()));
    fixture
        .context
        .with_thread_default(|| {
            for _ in 0..2 {
                let answers = answers.clone();
                fixture.session.revert(vec![id.clone()], move |outcomes| answers.borrow_mut().push(outcomes.len()));
            }
        })
        .unwrap();
    fixture.wait_until(|_| answers.borrow().len() == 2);
    assert_eq!(*answers.borrow(), [1, 0]);
    assert_eq!(fixture.tools.reverted.borrow().len(), 1);
}
