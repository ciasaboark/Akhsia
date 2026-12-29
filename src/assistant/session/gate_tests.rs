//! Remembered approvals, with the real tools working on a made-up app and a provider that asks for what a test says.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use akhsia_ai::connection::{Connection, ConnectionKind};
use akhsia_ai::scripted::{ScriptedProvider, Step};
use serde_json::{Value, json};

use super::*;
use crate::application_database::assistant::AuditFilter;
use crate::assistant::service::ProviderFactory;
use crate::assistant::tools::fake::{FakeApp, query, report};
use crate::assistant::window_tools::{Errand, WindowTools};
use crate::state::{ConnectionProfile, QueryPart};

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

fn connection(id: u64, name: &str) -> ConnectionProfile {
    serde_json::from_value(json!({ "id": id, "name": name, "description": null, "connection_type": "sqlite", "driver_name": "SQLite", "fields": [] })).unwrap()
}

/// Two reports, "Sales" and "Stock", on the connection "Warehouse".
fn app() -> FakeApp {
    let mut app = FakeApp { view: ("page set view", None), ..FakeApp::default() };
    app.state.connection_profiles.push(connection(1, "Warehouse"));
    app.state.connection_profiles.push(connection(2, "Other"));
    let mut orders = query("Orders", "select 1");
    orders.query_uuid = uuid::Uuid::from_u128(1);
    app.open(1, report("Sales", vec![orders]), Some("/tmp/sales.akh"));
    app.open(2, report("Stock", vec![query("Items", "select 2")]), Some("/tmp/stock.akh"));
    app
}

pub(crate) fn retitle(report: u64, title: &str) -> (&'static str, Value) {
    ("edit_report", json!({"report_id": report, "title": title}))
}

fn run(report: u64) -> (&'static str, Value) {
    ("run_report", json!({"report_id": report}))
}

/// Edits the query "Orders".
fn edit_orders(sql: &str) -> (&'static str, Value) {
    ("edit_query", json!({"report_id": 1, "query_id": uuid::Uuid::from_u128(1).to_string(), "sql": sql}))
}

fn add_query(name: &str) -> (&'static str, Value) {
    ("create_query", json!({"report_id": 1, "name": name, "sql": format!("select '{name}'")}))
}

fn set_sql(app: &mut FakeApp, sql: &str) {
    app.state.loaded_reports[0].report.queries[0].query_parts = QueryPart::from_query_text(sql.into());
}

/// What the user does in the app.
type UserChange = Box<dyn FnOnce(&mut FakeApp)>;

/// What became of the one call of a message.
#[derive(Debug, PartialEq)]
enum Seen {
    /// The user is asked, and may be offered this.
    Asked(Offer),
    /// It went through the gate of this name without asking.
    Through(&'static str),
}

pub(crate) struct Fixture {
    directory: std::path::PathBuf,
    context: glib::MainContext,
    pub(crate) session: ChatSession,
    app: Rc<RefCell<FakeApp>>,
    passed: Rc<Cell<u64>>,
    /// What the user does right after the assistant next adds or changes a query, before anything else hears of it.
    after_edit: Rc<RefCell<Option<UserChange>>>,
}

impl Fixture {
    /// A conversation in which the model makes one of these calls for each message.
    fn new(calls: Vec<(&str, Value)>) -> Self {
        Self::on(glib::MainContext::new(), calls)
    }

    /// The same, answered on `context`.
    pub(crate) fn on(context: glib::MainContext, calls: Vec<(&str, Value)>) -> Self {
        let steps = calls.into_iter().flat_map(|(tool, input)| [Step::calls(&[(tool, input)]), Step::text("Done")]).collect();
        Self::scripted(context, steps)
    }

    pub(crate) fn scripted(context: glib::MainContext, steps: Vec<Step>) -> Self {
        let directory = std::env::temp_dir().join(format!("akhsia-assistant-gates-{}", uuid::Uuid::new_v4()));
        let provider = Arc::new(ScriptedProvider::new(steps));
        let factory: ProviderFactory = Arc::new(move |_, _| Box::new(Shared(provider.clone())));
        let service = AssistantService::for_test(&directory, factory);
        service.block(service.save_connection(&Connection::new("a", ConnectionKind::Ollama, "Test"), None)).unwrap();
        service
            .update_preferences(|preferences| (preferences.enabled, preferences.remember_approvals) = (true, true))
            .unwrap();
        let app = Rc::new(RefCell::new(app()));
        let after_edit: Rc<RefCell<Option<UserChange>>> = Rc::default();
        let tools = {
            let stored = app.borrow().stored.clone();
            let (app, after_edit) = (app.clone(), after_edit.clone());
            let post = Box::new(move |errand: Errand| {
                let app = &mut *app.borrow_mut();
                let queries = |app: &FakeApp| format!("{:?}", app.state.loaded_reports.iter().map(|open| &open.report.queries).collect::<Vec<_>>());
                let before = queries(app);
                errand(app);
                if queries(app) != before
                    && let Some(change) = after_edit.borrow_mut().take()
                {
                    change(app);
                }
            });
            WindowTools::new(post, stored)
        };
        let session = ChatSession::new(service, Rc::new(tools));
        session.set_shown(true);
        let passed = Rc::new(Cell::new(0));
        let start = Moment::now();
        session.set_clock({
            let passed = passed.clone();
            move || {
                let passed = Duration::from_secs(passed.get());
                Moment { steady: start.steady + passed, wall: start.wall + passed }
            }
        });
        Self { directory, context, session, app, passed, after_edit }
    }

    fn within<T>(&self, work: impl FnOnce(&ChatSession) -> T) -> T {
        self.context.with_thread_default(|| work(&self.session)).unwrap()
    }

    fn wait_until(&self, done: impl Fn(&ChatSession) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        self.within(|session| {
            while !done(session) {
                assert!(Instant::now() < deadline, "the turn did not get there");
                if !self.context.iteration(false) {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        });
    }

    /// Lets time pass for the conversation.
    pub(crate) fn pass(&self, seconds: u64) {
        self.passed.set(self.passed.get() + seconds);
    }

    /// Runs until the turn asks for something or is over.
    pub(crate) fn rest(&self) {
        self.wait_until(|session| Self::waiting(session).is_some() || !session.is_running());
    }

    fn items(&self) -> Vec<Item> {
        (0..self.session.item_count()).filter_map(|index| self.session.item(index)).collect()
    }

    /// Has the open permissions compared with the app as it is.
    fn revalidate(&self) {
        self.context.block_on(self.session.revalidate());
    }

    /// What the chat said about permissions that ended early.
    fn ended(&self) -> Vec<String> {
        let notices = self.items().into_iter().filter_map(|item| match item {
            Item::Notice { text, .. } => Some(text),
            _ => None,
        });
        notices.filter(|text| text.contains(" permission for ")).collect()
    }

    fn waiting(session: &ChatSession) -> Option<String> {
        session.state.borrow().running.as_ref().and_then(|running| running.approval.as_ref()).map(|(id, _)| id.clone())
    }

    /// Sends a message and runs until the call it leads to is asked about, or the turn is over.
    fn ask(&self) -> Seen {
        let before = self.session.item_count();
        self.within(|session| assert!(session.send("Go")));
        self.wait_until(|session| Self::waiting(session).is_some() || !session.is_running());
        if let Some(id) = Self::waiting(&self.session) {
            return Seen::Asked(self.session.offer(&id));
        }
        let items = self.items().split_off(before);
        let through = items.iter().find_map(|item| match item {
            Item::Approval { state: ApprovalState::AutoApproved(gate), .. } => Some(*gate),
            _ => None,
        });
        let through = through.unwrap_or_else(|| panic!("neither asked nor let through: {items:?}"));
        let worked = items.iter().any(|item| matches!(item, Item::Tool { outcome: Some((CallStatus::Succeeded, _)), approved: Some("Auto-approved"), .. }));
        assert!(worked, "{items:?}");
        Seen::Through(through)
    }

    fn answer(&self, reply: Reply) {
        let id = Self::waiting(&self.session).expect("a request waiting");
        self.within(|session| session.decide(&id, reply));
        self.wait_until(|session| !session.is_running());
    }

    /// Sends a message, expects to be asked with an offer for `gate`, and answers.
    fn asked_for(&self, gate: Gate, reply: Reply) {
        match self.ask() {
            Seen::Asked(Offer::Remember(permission)) => assert_eq!(permission.gate, gate),
            other => panic!("expected to be asked with an offer for {gate:?}: {other:?}"),
        }
        self.answer(reply);
    }

    /// Sends a message, expects to be asked with nothing offered, and answers as eagerly as a card could.
    fn always_asked(&self) {
        assert_eq!(self.ask(), Seen::Asked(Offer::Nothing));
        self.answer(Reply::AllowAndRemember);
    }

    fn open(&self) -> Vec<(Gate, String)> {
        self.session.open_gates().into_iter().map(|open| (open.gate, open.names)).collect()
    }

    pub(crate) fn title(&self, report: u64) -> String {
        self.app.borrow().state.loaded_reports.iter().find(|open| open.id == report).unwrap().report.title.clone()
    }

    /// The tools of the made-up app.
    pub(crate) fn toolbox(&self) -> Rc<dyn Toolbox> {
        let (app, stored) = (self.app.clone(), self.app.borrow().stored.clone());
        Rc::new(WindowTools::new(Box::new(move |errand: Errand| errand(&mut *app.borrow_mut())), stored))
    }

    pub(crate) fn preferences(&self, change: impl FnOnce(&mut crate::application_database::assistant::AssistantPreferences)) {
        self.session.service().update_preferences(change).unwrap();
    }

    fn recorded(&self) -> Vec<(String, String)> {
        let service = self.session.service();
        let mut records = service
            .block(service.queue().ask(|database| async move { database.lock().await.ai_audit(&AuditFilter { limit: 200, ..AuditFilter::default() }).await }))
            .unwrap();
        records.reverse();
        records.into_iter().filter(|record| record.event == "gate").map(|record| (record.status, record.content)).collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn only_a_remembered_approval_lets_the_next_call_through_and_only_for_the_same_work_on_the_same_thing() {
    let fixture = Fixture::new(vec![
        retitle(1, "A"),
        retitle(1, "B"),
        retitle(1, "C"),
        ("create_prompt", json!({"report_id": 1, "prompt": {"variable_name": "region", "prompt_message": "Region?", "data_type": {"kind": "string"}}})),
        retitle(2, "Other"),
        ("create_page_set", json!({"report_id": 1, "name": "More"})),
        ("delete_connection", json!({"name": "Other"})),
        ("save_report", json!({"report_id": 1})),
    ]);
    fixture.asked_for(Gate::ReportEdits, Reply::Allow);
    assert!(fixture.open().is_empty(), "allowing once remembers nothing");
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    assert_eq!(fixture.open(), [(Gate::ReportEdits, "B".to_owned())]);
    assert_eq!(fixture.ask(), Seen::Through("Report edits"));
    assert_eq!(fixture.title(1), "C");
    assert_eq!(fixture.ask(), Seen::Through("Report edits"));
    fixture.asked_for(Gate::ReportEdits, Reply::Deny);
    assert_eq!(fixture.title(2), "Stock");
    fixture.asked_for(Gate::PageLayout, Reply::Deny);
    fixture.always_asked();
    assert_eq!(fixture.open().len(), 1, "denying opens nothing, and nothing is opened for what is always asked");
    fixture.always_asked();
    assert!(fixture.app.borrow().saved.contains(&1));
    let recorded = fixture.recorded();
    assert_eq!(recorded.iter().map(|(status, _)| status.as_str()).collect::<Vec<_>>(), ["opened", "used", "used"], "{recorded:?}");
    assert!(recorded[0].1.starts_with("Report edits for ") && recorded[0].1.ends_with("5 minutes"), "{recorded:?}");
}

#[test]
fn what_went_through_a_gate_can_be_seen_and_reverted() {
    let fixture = Fixture::new(vec![retitle(1, "A"), retitle(1, "B")]);
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    assert_eq!(fixture.ask(), Seen::Through("Report edits"));
    let items = fixture.items();
    let Some(Item::Approval { preview, call, .. }) = items.iter().rev().find(|item| matches!(item, Item::Approval { .. })) else { panic!() };
    assert!(!preview.details.is_empty(), "what changed is on the card");
    assert_eq!(fixture.session.offer(&call.id), Offer::Nothing);
    let Some(Item::Changes(rows)) = items.last() else { panic!("{items:?}") };
    let ids = vec![rows[0].id.clone()];
    fixture.within(|session| session.revert(ids, |_| {}));
    fixture.wait_until(|session| (0..session.item_count()).any(|index| matches!(session.item(index), Some(Item::Changes(rows)) if rows[0].state == crate::assistant::transcript::ChangeState::Reverted)));
    assert_eq!(fixture.title(1), "A");
    assert_eq!(fixture.items().iter().filter(|item| matches!(item, Item::Approval { state: ApprovalState::Reverted, .. })).count(), 1);
}

#[test]
fn writing_during_a_turn_withdraws_the_request_and_reaches_the_model() {
    let fixture = Fixture::new(vec![retitle(1, "A")]);
    assert!(matches!(fixture.ask(), Seen::Asked(_)));
    let id = Fixture::waiting(&fixture.session).unwrap();
    fixture.within(|session| {
        assert!(session.steer("not that report"));
        // A click that comes too late counts for nothing.
        session.decide(&id, Reply::AllowAndRemember);
    });
    fixture.wait_until(|session| !session.is_running());
    assert_eq!(fixture.title(1), "Sales");
    assert!(fixture.session.state.borrow().gates.is_empty());
    assert_eq!(fixture.session.queued(), None);
    let items = fixture.items();
    assert!(items.iter().any(|item| matches!(item, Item::Approval { state: ApprovalState::Superseded, .. })), "{items:?}");
    assert!(items.iter().any(|item| matches!(item, Item::Tool { outcome: Some((CallStatus::Superseded, _)), .. })));
    assert!(items.iter().any(|item| matches!(item, Item::User(text) if text == "not that report")));
}

#[test]
fn what_would_have_gone_through_an_open_gate_waits_for_the_message_too() {
    let steps = vec![
        Step::calls(&[retitle(1, "A")]),
        Step::text("Done"),
        Step::calls(&[retitle(2, "B"), retitle(1, "C")]),
        Step::text("Understood"),
        Step::calls(&[retitle(1, "D")]),
        Step::text("Done"),
    ];
    let fixture = Fixture::scripted(glib::MainContext::new(), steps);
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    assert!(matches!(fixture.ask(), Seen::Asked(_)), "the other report is asked about first");
    fixture.within(|session| assert!(session.steer("wait")));
    fixture.wait_until(|session| !session.is_running());
    assert_eq!((fixture.title(1), fixture.title(2)), ("A".to_owned(), "Stock".to_owned()));
    assert_eq!(fixture.open().len(), 1, "the permission stays");
    assert_eq!(fixture.ask(), Seen::Through("Report edits"), "and works again once the message is read");
    assert_eq!(fixture.title(1), "D");
}

#[test]
fn a_request_that_arrives_while_a_message_waits_is_turned_away() {
    let fixture = Fixture::new(vec![retitle(1, "A")]);
    let call = ToolCall { id: "late".into(), name: "edit_report".into(), input: json!({"report_id": 1, "title": "Z"}) };
    let preview = Preview { title: "Allow?".into(), description: Vec::new(), details: Vec::new(), warnings: Vec::new(), approve_label: "Allow".into(), destructive: false };
    fixture.within(|session| {
        // The turn has not started, so the message stays where it is.
        assert!(session.send("Go"));
        assert!(session.steer("first"));
        assert!(session.steer("second"));
        assert_eq!(session.queued().as_deref(), Some("first\n\nsecond"));
        let (reply, mut decision) = oneshot::channel();
        assert!(session.answer(Ask::Approve(call.clone(), preview, reply)));
        assert_eq!(decision.try_recv().unwrap(), Decision::Superseded);
        let (reply, mut execution) = oneshot::channel();
        assert!(session.answer(Ask::Execute(call.clone(), Prepared::default(), reply)));
        assert!(matches!(execution.try_recv().unwrap(), Execution::Superseded));
        session.stop();
    });
    fixture.wait_until(|session| !session.is_running());
    assert_eq!(fixture.title(1), "Sales");
}

#[test]
fn stopping_cancels_the_report_runs_the_assistant_started() {
    let fixture = Fixture::scripted(glib::MainContext::new(), vec![Step::text("Hello")]);
    fixture.within(|session| {
        assert!(session.send("Hi"));
    });
    fixture.rest();
    fixture.within(|session| session.stop());
    assert_eq!(fixture.app.borrow().runs_cancelled, 1, "stop asks the app to cancel the runs of the turn");
}

#[test]
fn an_attached_image_is_named_to_the_user_given_to_the_model_by_id_and_deleted_with_its_conversation() {
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nbytes";
    let fixture = Fixture::scripted(glib::MainContext::new(), vec![Step::text("Hello")]);
    let image = fixture.within(|session| session.add_image("logo.png", "original", PNG, 2, 3)).unwrap();
    fixture.within(|session| assert!(session.send_with("look at this", std::slice::from_ref(&image))));
    fixture.rest();
    let shown: Vec<String> = fixture.within(|session| {
        (0..session.item_count())
            .filter_map(|index| match session.item(index) {
                Some(Item::User(text)) => Some(text),
                _ => None,
            })
            .collect()
    });
    assert_eq!(shown, vec![String::from("look at this\n[image: logo.png]")], "the user sees the name, not the id");
    assert_eq!(fixture.session.service().images().png(&image.id).unwrap(), PNG, "the picture can be looked at while the conversation lasts");

    fixture.within(|session| session.new_conversation());
    assert!(fixture.session.service().images().png(&image.id).is_err(), "a new conversation deletes the pictures of the old one");
}

#[test]
fn an_attached_image_goes_to_the_model_with_the_message_and_comes_back_when_it_is_not_sent() {
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nbytes";
    let fixture = Fixture::scripted(glib::MainContext::new(), vec![Step::text("A logo")]);
    let image = fixture.within(|session| session.add_image("logo.png", "original", PNG, 2, 3)).unwrap();
    fixture.within(|session| assert!(session.send_with("what is this?", std::slice::from_ref(&image))));
    fixture.rest();
    {
        let state = fixture.session.state.borrow();
        let message = &state.history[0];
        assert_eq!(message.pictures().map(|picture| (picture.id.as_str(), picture.png.as_slice())).collect::<Vec<_>>(), [(image.id.as_str(), PNG)]);
        assert!(message.text().contains(&image.id), "the id is given too");
    }

    let fixture = Fixture::new(vec![retitle(1, "A")]);
    let back = Rc::new(RefCell::new(Vec::new()));
    fixture.session.set_listener({
        let back = back.clone();
        move |update| {
            if let Update::Unsent { words, images } = update {
                back.borrow_mut().push((words.clone(), images.clone()));
            }
        }
    });
    let image = fixture.within(|session| session.add_image("logo.png", "original", PNG, 2, 3)).unwrap();
    fixture.within(|session| {
        assert!(session.send("Go"));
        assert!(session.steer_with("and this", std::slice::from_ref(&image)));
        assert_eq!(session.queued().as_deref(), Some("and this\n[image: logo.png]"), "the user is not shown ids");
        session.stop();
    });
    fixture.wait_until(|session| !session.is_running());
    assert_eq!(*back.borrow(), [(String::from("and this"), vec![image])]);
}

#[test]
fn a_message_that_was_not_sent_is_handed_back() {
    type End = fn(&ChatSession);
    let ways: [End; 3] = [ChatSession::stop, ChatSession::take_back, ChatSession::new_conversation];
    for end in ways {
        let fixture = Fixture::new(vec![retitle(1, "A")]);
        let back = Rc::new(RefCell::new(Vec::new()));
        fixture.session.set_listener({
            let back = back.clone();
            move |update| {
                if let Update::Unsent { words, .. } = update {
                    back.borrow_mut().push(words.clone());
                }
            }
        });
        // Before the turn has had any chance to take it.
        fixture.within(|session| {
            assert!(session.send("Go"));
            assert!(session.steer("never mind"));
            end(session);
            assert_eq!(session.queued(), None);
            session.stop();
        });
        fixture.wait_until(|session| !session.is_running());
        assert_eq!(*back.borrow(), ["never mind"]);
        assert!(!fixture.items().iter().any(|item| matches!(item, Item::User(text) if text == "never mind")));
    }
}

#[test]
fn nothing_is_written_to_a_turn_that_is_over_or_stopping() {
    let fixture = Fixture::new(vec![retitle(1, "A")]);
    assert!(!fixture.session.steer("no turn"));
    fixture.ask();
    fixture.within(|session| {
        assert!(!session.steer("  "));
        session.stop();
        assert!(!session.steer("too late"));
    });
    fixture.wait_until(|session| !session.is_running());
}

#[test]
fn revoking_all_closes_every_gate_and_the_next_calls_ask() {
    let fixture = Fixture::new(vec![retitle(1, "A"), retitle(2, "B"), retitle(1, "C"), retitle(2, "D")]);
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    assert_eq!(fixture.open().len(), 2);
    fixture.session.revoke_all();
    assert!(fixture.open().is_empty() && fixture.session.state.borrow().gates.is_empty());
    fixture.asked_for(Gate::ReportEdits, Reply::Deny);
    fixture.asked_for(Gate::ReportEdits, Reply::Deny);
    assert!(fixture.recorded().iter().filter(|(_, content)| content.ends_with("all were revoked by the user")).count() == 2);
}

#[test]
fn revoking_all_also_stops_what_was_allowed_for_a_report_still_being_made() {
    let create = ("create_report", json!({"title": "Fresh", "sql": "select 1", "connection": "Warehouse"}));
    let fixture = Fixture::new(vec![create]);
    assert_eq!(fixture.ask(), Seen::Asked(Offer::EditNewReport));
    let id = Fixture::waiting(&fixture.session).unwrap();
    fixture.within(|session| {
        session.decide(&id, Reply::AllowAndRemember);
        session.revoke_all();
    });
    fixture.wait_until(|session| !session.is_running());
    assert!(fixture.open().is_empty());
}

#[test]
fn leaving_the_chat_revokes_everything_and_stops_the_turn() {
    // A cancelled turn asks the model for nothing more.
    let steps = vec![Step::calls(&[retitle(1, "A")]), Step::text("Done"), Step::calls(&[retitle(2, "B")]), Step::calls(&[retitle(1, "C")]), Step::text("Done")];
    let fixture = Fixture::scripted(glib::MainContext::new(), steps);
    let back = Rc::new(RefCell::new(Vec::new()));
    fixture.session.set_listener({
        let back = back.clone();
        move |update| {
            if let Update::Unsent { words, .. } = update {
                back.borrow_mut().push(words.clone());
            }
        }
    });
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    assert!(matches!(fixture.ask(), Seen::Asked(_)));
    let id = Fixture::waiting(&fixture.session).unwrap();
    fixture.within(|session| {
        session.set_shown(false);
        assert!(session.state.borrow().gates.is_empty());
        // The card is settled at once, and a late click counts for nothing.
        assert!(matches!((0..session.item_count()).rev().find_map(|index| match session.item(index) {
            Some(Item::Approval { state, .. }) => Some(state),
            _ => None,
        }), Some(ApprovalState::Cancelled)));
        session.decide(&id, Reply::AllowAndRemember);
        assert!(!session.send("Go on") && !session.steer("Go on"));
    });
    fixture.wait_until(|session| !session.is_running());
    assert_eq!(fixture.title(2), "Stock");
    assert!(fixture.open().is_empty());
    assert!(fixture.recorded().last().unwrap().1.ends_with("the sidebar was closed"));
    assert!(!fixture.within(|session| session.send("Go")), "nothing is sent while the chat is away");
    fixture.within(|session| session.set_shown(true));
    fixture.asked_for(Gate::ReportEdits, Reply::Deny);

    // A message that was waiting is handed back, not sent.
    let fixture = Fixture::new(vec![retitle(1, "A")]);
    fixture.session.set_listener({
        let back = back.clone();
        move |update| {
            if let Update::Unsent { words, .. } = update {
                back.borrow_mut().push(words.clone());
            }
        }
    });
    fixture.within(|session| {
        assert!(session.send("Go"));
        assert!(session.steer("also this"));
        assert!(session.send_now());
        session.set_shown(false);
    });
    fixture.wait_until(|session| !session.is_running());
    assert_eq!(*back.borrow(), ["also this"]);
}

#[test]
fn no_tool_is_checked_asked_about_or_run_once_the_turn_is_halted() {
    for hide in [true, false] {
        let fixture = Fixture::new(vec![retitle(1, "A")]);
        let call = ToolCall { id: "late".into(), name: "edit_report".into(), input: json!({"report_id": 1, "title": "Z"}) };
        let preview = Preview { title: "Allow?".into(), description: Vec::new(), details: Vec::new(), warnings: Vec::new(), approve_label: "Allow".into(), destructive: false };
        fixture.within(|session| {
            assert!(session.send("Go"));
            // What the turn had already asked for when the user stopped it.
            if hide { session.set_shown(false) } else { session.stop() }
            let (reply, mut prepared) = oneshot::channel();
            assert!(session.answer(Ask::Prepare(call.clone(), reply)));
            assert!(prepared.try_recv().unwrap().is_err());
            let (reply, mut decision) = oneshot::channel();
            assert!(session.answer(Ask::Approve(call.clone(), preview, reply)));
            assert_eq!(decision.try_recv().unwrap(), Decision::Denied);
            assert_eq!(Fixture::waiting(session), None);
            let (reply, mut execution) = oneshot::channel();
            assert!(session.answer(Ask::Execute(call.clone(), Prepared::default(), reply)));
            assert!(matches!(execution.try_recv().unwrap(), Execution::Stale(_)));
        });
        fixture.wait_until(|session| !session.is_running());
        assert_eq!(fixture.title(1), "Sales");
    }
}

#[test]
fn a_call_still_on_its_way_to_the_app_is_not_run_after_the_turn_is_cancelled() {
    let fixture = Fixture::new(Vec::new());
    let (canceller, cancelled) = cancellation();
    canceller.cancel();
    let call = ToolCall { id: "late".into(), name: "edit_report".into(), input: json!({"report_id": 1, "title": "Z"}) };
    let running = fixture.toolbox().execute(call, Prepared::default(), None, cancelled);
    let executed = fixture.context.block_on(running);
    assert!(matches!(executed.execution, Execution::Stale(_)));
    assert!(executed.changes.is_empty());
    assert_eq!(fixture.title(1), "Sales");
}

#[test]
fn a_turn_can_be_interrupted_to_send_what_is_waiting() {
    let steps = vec![Step::calls(&[retitle(1, "A")]), Step::text("Done"), Step::Hang, Step::text("Heard")];
    let fixture = Fixture::scripted(glib::MainContext::new(), steps);
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    fixture.within(|session| {
        assert!(session.send("Go"));
        assert!(!session.send_now(), "nothing waits");
    });
    fixture.wait_until(|session| matches!(session.activity(), Some(Activity::Thinking)));
    // The model hangs, so only an interruption gets the message to it. It is given time to be asked first.
    let asked = Instant::now();
    fixture.wait_until(|_| asked.elapsed() > Duration::from_millis(500));
    fixture.within(|session| {
        assert!(session.steer("faster"));
        assert!(session.can_send_now() && session.send_now());
        assert!(!session.can_send_now() && !session.send_now());
        assert_eq!(session.queued().as_deref(), Some("faster"));
    });
    fixture.wait_until(|session| !session.is_running());
    let items = fixture.items();
    assert!(matches!(&items[items.len() - 2], Item::User(text) if text == "faster"), "{items:?}");
    assert!(matches!(&items[items.len() - 1], Item::Response(text) if text == "Heard"), "{items:?}");
    assert!(!items.iter().any(|item| matches!(item, Item::Notice { text, .. } if text == "Stopped.")));
    assert_eq!(fixture.open().len(), 1, "interrupting is not revoking");
}

#[test]
fn stopping_after_asking_to_send_now_cancels_the_message_too() {
    let fixture = Fixture::new(vec![retitle(1, "A")]);
    let back = Rc::new(RefCell::new(Vec::new()));
    fixture.session.set_listener({
        let back = back.clone();
        move |update| {
            if let Update::Unsent { words, .. } = update {
                back.borrow_mut().push(words.clone());
            }
        }
    });
    fixture.within(|session| {
        assert!(session.send("Go"));
        assert!(session.steer("never mind"));
        assert!(session.send_now());
        session.stop();
        assert_eq!(session.queued(), None);
    });
    fixture.wait_until(|session| !session.is_running());
    assert_eq!(*back.borrow(), ["never mind"]);
    assert!(!fixture.items().iter().any(|item| matches!(item, Item::User(text) if text == "never mind")));
}

#[test]
fn a_request_is_not_expired_by_the_watch_over_an_earlier_one_with_the_same_id() {
    // The scripted provider, like some real ones, gives each of these calls the same id.
    let fixture = Fixture::new(vec![retitle(1, "A"), retitle(1, "B")]);
    assert!(matches!(fixture.ask(), Seen::Asked(_)));
    fixture.answer(Reply::Deny);
    assert!(matches!(fixture.ask(), Seen::Asked(_)));
    let asked = Instant::now();
    fixture.wait_until(|_| asked.elapsed() > RECHECK * 3);
    assert!(Fixture::waiting(&fixture.session).is_some(), "{:?}", fixture.items());
    fixture.answer(Reply::Allow);
    assert_eq!(fixture.title(1), "B");
}

#[test]
fn using_a_gate_does_not_make_it_last_longer() {
    let fixture = Fixture::new(vec![retitle(1, "A"), retitle(1, "B"), retitle(1, "C"), retitle(1, "D")]);
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    fixture.passed.set(200);
    assert_eq!(fixture.ask(), Seen::Through("Report edits"));
    assert!(fixture.session.open_gates()[0].remaining <= Duration::from_secs(100));
    fixture.passed.set(299);
    assert_eq!(fixture.ask(), Seen::Through("Report edits"));
    fixture.passed.set(300);
    assert!(fixture.open().is_empty());
    fixture.asked_for(Gate::ReportEdits, Reply::Deny);
    assert_eq!(fixture.title(1), "C");
}

#[test]
fn an_open_gate_is_closed_on_screen_when_its_time_runs_out() {
    let fixture = Fixture::new(vec![retitle(1, "A")]);
    let told = Rc::new(Cell::new(0));
    fixture.session.set_listener({
        let told = told.clone();
        move |update| {
            if matches!(update, Update::Gates) {
                told.set(told.get() + 1);
            }
        }
    });
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    let before = told.get();
    fixture.passed.set(301);
    fixture.wait_until(|session| session.state.borrow().gates.is_empty() && !session.state.borrow().watching);
    assert!(told.get() > before);
    assert!(fixture.recorded().last().unwrap().1.ends_with("its time ran out"));
}

#[test]
fn everything_that_should_close_the_gates_does() {
    type Close = fn(&Fixture);
    let ways: [(&str, Close); 7] = [
        ("the tag's close button", |fixture| fixture.session.close_gate(fixture.session.open_gates()[0].id)),
        ("stop", |fixture| fixture.within(ChatSession::stop)),
        ("a new conversation", |fixture| fixture.within(ChatSession::new_conversation)),
        ("another model", |fixture| fixture.session.adjust(|selection| selection.model = Some("another".into()))),
        ("another provider", |fixture| {
            let service = fixture.session.service();
            service.block(service.save_connection(&Connection::new("b", ConnectionKind::Ollama, "Second"), None)).unwrap();
            fixture.session.choose_connection("b");
        }),
        // Neither of these tells the session anything: it has to find out by itself.
        ("the setting off and on again", |fixture| {
            fixture.preferences(|preferences| preferences.remember_approvals = false);
            assert!(fixture.open().is_empty(), "gone the moment the setting is off");
            fixture.preferences(|preferences| preferences.remember_approvals = true);
        }),
        ("the assistant off and on again", |fixture| {
            fixture.preferences(|preferences| preferences.enabled = false);
            assert!(fixture.open().is_empty());
            fixture.preferences(|preferences| preferences.enabled = true);
        }),
    ];
    for (way, close) in ways {
        let fixture = Fixture::new(vec![retitle(1, "A"), retitle(1, "B")]);
        fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
        assert_eq!(fixture.open().len(), 1);
        close(&fixture);
        // The provider and the model are chosen anew by some of these; what matters is the next call.
        match fixture.ask() {
            Seen::Asked(Offer::Remember(_)) => {}
            other => panic!("{way}: {other:?}"),
        }
        assert!(fixture.open().is_empty(), "{way}");
    }
}

#[test]
fn switching_the_setting_off_takes_the_gates_away_at_once() {
    let fixture = Fixture::new(vec![retitle(1, "A"), retitle(1, "B")]);
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    fixture.preferences(|preferences| preferences.remember_approvals = false);
    fixture.session.sync_gates();
    assert!(fixture.session.state.borrow().gates.is_empty());
    fixture.always_asked();
    assert!(fixture.session.state.borrow().gates.is_empty());
}

#[test]
fn nothing_is_offered_or_remembered_while_the_setting_is_off() {
    let fixture = Fixture::new(vec![retitle(1, "A"), retitle(1, "B"), ("create_report", json!({"title": "New", "sql": "select 1", "connection": "Warehouse"}))]);
    fixture.preferences(|preferences| preferences.remember_approvals = false);
    fixture.always_asked();
    fixture.always_asked();
    fixture.always_asked();
    assert!(fixture.session.state.borrow().gates.is_empty() && fixture.recorded().is_empty());
}

#[test]
fn the_setting_is_off_until_the_user_turns_it_on() {
    assert!(!crate::application_database::assistant::AssistantPreferences::default().remember_approvals);
    let earlier: crate::application_database::assistant::AssistantPreferences = serde_json::from_value(json!({"enabled": true})).unwrap();
    assert!(!earlier.remember_approvals);
}

#[test]
fn a_request_on_screen_follows_the_setting() {
    let fixture = Fixture::new(vec![retitle(1, "A")]);
    let updated = Rc::new(Cell::new(0));
    fixture.session.set_listener({
        let updated = updated.clone();
        move |update| {
            if matches!(update, Update::Transcript(Change::Updated(_))) {
                updated.set(updated.get() + 1);
            }
        }
    });
    assert!(matches!(fixture.ask(), Seen::Asked(Offer::Remember(_))));
    let id = Fixture::waiting(&fixture.session).unwrap();
    let before = updated.get();
    fixture.preferences(|preferences| preferences.remember_approvals = false);
    fixture.session.sync_gates();
    assert_eq!((fixture.session.offer(&id), updated.get()), (Offer::Nothing, before + 1));
    // A box ticked on a card that was not yet redrawn opens nothing.
    fixture.answer(Reply::AllowAndRemember);
    assert!(fixture.session.state.borrow().gates.is_empty());
    assert_eq!(fixture.title(1), "A");
}

#[test]
fn nothing_is_opened_by_an_answer_given_after_stop() {
    let fixture = Fixture::new(vec![retitle(1, "A")]);
    fixture.ask();
    let id = Fixture::waiting(&fixture.session).unwrap();
    fixture.within(|session| {
        session.stop();
        session.decide(&id, Reply::AllowAndRemember);
    });
    fixture.wait_until(|session| !session.is_running());
    assert!(fixture.session.state.borrow().gates.is_empty());
    assert_eq!(fixture.title(1), "Sales");
}

#[test]
fn a_gate_opened_for_a_call_that_did_not_work_is_closed_again() {
    let fixture = Fixture::new(vec![retitle(1, "A"), retitle(1, "B")]);
    fixture.ask();
    // The report changes between the request and the answer, so the approved call is not carried out.
    fixture.app.borrow_mut().state.loaded_reports[0].report.title = "Changed meanwhile".into();
    fixture.answer(Reply::AllowAndRemember);
    assert_eq!(fixture.title(1), "Changed meanwhile");
    assert!(fixture.open().is_empty());
    fixture.asked_for(Gate::ReportEdits, Reply::Deny);
}

#[test]
fn a_closed_report_takes_its_gates_with_it() {
    let fixture = Fixture::new(vec![retitle(1, "A"), retitle(2, "B")]);
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    fixture.asked_for(Gate::ReportEdits, Reply::AllowAndRemember);
    fixture.app.borrow_mut().state.loaded_reports.retain(|open| open.id != 1);
    fixture.wait_until(|session| session.open_gates().len() == 1);
    assert_eq!(fixture.open(), [(Gate::ReportEdits, "B".to_owned())]);
}

#[test]
fn changed_sql_is_never_run_through_an_earlier_gate() {
    let add_prompt = ("create_prompt", json!({"report_id": 1, "prompt": {"variable_name": "region", "prompt_message": "Region?", "data_type": {"kind": "string"}}}));
    let fixture = Fixture::new(vec![run(1), run(1), add_prompt, run(1), run(1), run(1)]);
    fixture.asked_for(Gate::RunReport, Reply::AllowAndRemember);
    assert_eq!(fixture.ask(), Seen::Through("Run report"));
    // What the assistant itself changes closes the gate as soon as it is changed.
    fixture.asked_for(Gate::ReportEdits, Reply::Allow);
    assert!(fixture.open().is_empty());
    fixture.asked_for(Gate::RunReport, Reply::AllowAndRemember);
    // So does what the user changes, even if it is changed back before the next call.
    let sql = |text: &str| fixture.app.borrow_mut().state.loaded_reports[0].report.queries[0].query_parts = QueryPart::from_query_text(text.into());
    sql("select 99");
    fixture.wait_until(|session| session.open_gates().is_empty());
    sql("select 1");
    fixture.asked_for(Gate::RunReport, Reply::AllowAndRemember);
    sql("select 100");
    fixture.asked_for(Gate::RunReport, Reply::Deny);
    assert_eq!(fixture.app.borrow().ran, [1, 1, 1, 1], "the denied one did not run");
}

#[test]
fn a_run_permission_outlasts_allowed_query_edits_but_not_its_time() {
    let fixture = Fixture::new(vec![run(1), add_query("a"), run(1), edit_orders("select 2"), run(1), edit_orders("select 3"), run(1), run(1)]);
    fixture.asked_for(Gate::RunReport, Reply::AllowAndRemember);
    fixture.asked_for(Gate::QueryEdits, Reply::AllowAndRemember);
    for _ in 0..2 {
        assert_eq!(fixture.ask(), Seen::Through("Run report"));
        assert_eq!(fixture.ask(), Seen::Through("Query edits"));
    }
    fixture.passed.set(119);
    assert_eq!(fixture.ask(), Seen::Through("Run report"));
    fixture.passed.set(120);
    fixture.asked_for(Gate::RunReport, Reply::Deny);
    assert_eq!(fixture.app.borrow().ran, [1, 1, 1, 1]);
    assert!(fixture.ended().is_empty(), "running out of time is no surprise");
    assert_eq!(fixture.recorded().iter().filter(|(status, _)| status == "kept").count(), 3);
}

#[test]
fn a_query_edit_allowed_once_on_its_card_keeps_the_run_permission_too() {
    let fixture = Fixture::new(vec![run(1), edit_orders("select 2"), run(1), add_query("a"), run(1)]);
    fixture.asked_for(Gate::RunReport, Reply::AllowAndRemember);
    for _ in 0..2 {
        fixture.asked_for(Gate::QueryEdits, Reply::Allow);
        assert_eq!(fixture.open(), [(Gate::RunReport, "Sales".to_owned())]);
        assert_eq!(fixture.ask(), Seen::Through("Run report"));
    }
}

#[test]
fn every_other_change_ends_a_run_permission_and_the_chat_says_which() {
    fn sales(app: &mut FakeApp) -> &mut crate::state::OpenReportState {
        &mut app.state.loaded_reports[0]
    }
    type Change = fn(&mut FakeApp);
    let changes: [(&str, Change); 10] = [
        ("the report's queries were changed", |app| set_sql(app, "select 99")),
        ("the report's queries were changed", |app| {
            let mut more = query("More", "select 3");
            more.connection_name = sales(app).report.queries[0].connection_name.clone();
            sales(app).report.queries.push(more);
        }),
        ("the report's prompts were changed", |app| {
            let prompt = json!({"variable_name": "region", "prompt_message": "Region?", "data_type": {"kind": "string"}});
            sales(app).report.prompts.push(serde_json::from_value(prompt).unwrap());
        }),
        ("the report's schema was changed", |app| sales(app).active_schema_name = Some("other".into())),
        ("the connections the report uses were changed", |app| sales(app).active_connection_name = Some("Other".into())),
        ("the connections the report uses were changed", |app| sales(app).report.queries[0].connection_name = Some("Other".into())),
        ("the connections the report uses were changed", |app| app.state.connection_profiles[0].description = Some("moved".into())),
        ("a connection the report uses allows writes", |app| app.state.connection_profiles[0].allow_writes = true),
        ("the report was flagged as unsafe", |app| sales(app).report.safe_mode = false),
        ("the report has a query that is not known to only read, or that has no connection", |app| set_sql(app, "delete from orders")),
    ];
    for (reason, change) in changes {
        let fixture = Fixture::new(vec![run(1)]);
        fixture.asked_for(Gate::RunReport, Reply::AllowAndRemember);
        fixture.revalidate();
        assert_eq!(fixture.open().len(), 1);
        change(&mut fixture.app.borrow_mut());
        fixture.revalidate();
        assert!(fixture.open().is_empty(), "{reason}");
        assert_eq!(fixture.ended(), [format!("Run report permission for Sales ended: {reason}.")]);
    }
}

#[test]
fn a_query_the_assistant_moves_or_adds_to_another_connection_ends_the_run_permission() {
    for (tool, mut input) in [edit_orders("select 2"), add_query("a")] {
        input["connection"] = json!("Other");
        let fixture = Fixture::new(vec![run(1), (tool, input), run(1)]);
        fixture.asked_for(Gate::RunReport, Reply::AllowAndRemember);
        fixture.always_asked();
        assert!(fixture.open().is_empty(), "{tool}");
        assert_eq!(fixture.ended(), ["Run report permission for Sales ended: the connections the report uses were changed."]);
        fixture.asked_for(Gate::RunReport, Reply::Deny);
    }
}

#[test]
fn a_change_by_the_user_right_before_or_after_an_allowed_edit_ends_the_run_permission() {
    let before = Fixture::new(vec![run(1), add_query("a"), run(1)]);
    before.asked_for(Gate::RunReport, Reply::AllowAndRemember);
    // Nothing has looked at the report between the user's change and the assistant's edit.
    set_sql(&mut before.app.borrow_mut(), "select 99");
    let after = Fixture::new(vec![run(1), add_query("a"), run(1)]);
    after.asked_for(Gate::RunReport, Reply::AllowAndRemember);
    *after.after_edit.borrow_mut() = Some(Box::new(|app| set_sql(app, "select 99")));
    for fixture in [before, after] {
        fixture.asked_for(Gate::QueryEdits, Reply::Allow);
        assert!(fixture.after_edit.borrow().is_none());
        assert!(fixture.open().is_empty());
        assert_eq!(fixture.ended(), ["Run report permission for Sales ended: the report's queries were changed."]);
        fixture.asked_for(Gate::RunReport, Reply::Deny);
    }
}

#[test]
fn permissions_are_not_judged_while_a_query_edit_is_on_its_way() {
    let fixture = Fixture::new(vec![run(1)]);
    fixture.asked_for(Gate::RunReport, Reply::AllowAndRemember);
    set_sql(&mut fixture.app.borrow_mut(), "select 2");
    fixture.session.state.borrow_mut().query_edits = (1, 1);
    fixture.revalidate();
    assert_eq!(fixture.open().len(), 1, "the edit has yet to be told of");
    fixture.session.state.borrow_mut().query_edits.0 = 0;
    fixture.revalidate();
    assert!(fixture.open().is_empty());
}

#[test]
fn a_connection_that_comes_to_allow_writes_is_asked_about_again() {
    let test = ("run_report", json!({"report_id": 1}));
    let fixture = Fixture::new(vec![test.clone(), test]);
    fixture.asked_for(Gate::RunReport, Reply::AllowAndRemember);
    fixture.app.borrow_mut().state.connection_profiles[0].allow_writes = true;
    fixture.always_asked();
    assert!(fixture.open().is_empty());
}

#[test]
fn inspecting_a_database_can_be_allowed_for_two_minutes_and_for_that_connection_only() {
    let browse = |name: &str| ("browse_database_schema", json!({"name": name}));
    let test = ("test_connection", json!({"name": "Warehouse"}));
    let fixture = Fixture::new(vec![browse("Warehouse"), browse("Other"), test, browse("Warehouse")]);
    let path = std::env::temp_dir().join(format!("akhsia-inspect-{}.db", uuid::Uuid::new_v4()));
    rusqlite::Connection::open(&path).unwrap().execute_batch("create table orders (id integer)").unwrap();
    for profile in &mut fixture.app.borrow_mut().state.connection_profiles {
        let file = json!({ "key": "database_file", "label": "File", "value": path.display().to_string(), "required": true });
        profile.fields.push(serde_json::from_value(file).unwrap());
    }
    fixture.asked_for(Gate::InspectDatabase, Reply::AllowAndRemember);
    assert_eq!(fixture.open(), [(Gate::InspectDatabase, "Warehouse".to_owned())]);
    fixture.asked_for(Gate::InspectDatabase, Reply::Deny);
    fixture.asked_for(Gate::TestConnection, Reply::Deny);
    fixture.passed.set(119);
    assert_eq!(fixture.ask(), Seen::Through("Inspect database"));
    fixture.passed.set(120);
    assert!(fixture.open().is_empty());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_query_moved_to_another_connection_is_asked_about_though_query_edits_are_allowed() {
    let sql = |text: &str| ("create_query", json!({"report_id": 1, "name": text, "sql": format!("select '{text}'")}));
    let mut elsewhere = sql("c");
    elsewhere.1["connection"] = json!("Other");
    let fixture = Fixture::new(vec![sql("a"), sql("b"), elsewhere, sql("d")]);
    fixture.asked_for(Gate::QueryEdits, Reply::AllowAndRemember);
    assert_eq!(fixture.ask(), Seen::Through("Query edits"));
    fixture.always_asked();
    assert_eq!(fixture.ask(), Seen::Through("Query edits"));
}

#[test]
fn a_new_reports_edits_are_allowed_only_when_the_user_says_so_and_only_for_it() {
    let create = |title: &str| ("create_report", json!({"title": title, "sql": format!("select '{title}'"), "connection": "Warehouse"}));
    let fixture = Fixture::new(vec![create("Plain"), retitle(3, "x"), create("Fresh"), retitle(4, "Mine"), retitle(1, "Theirs"), create("Again")]);
    assert_eq!(fixture.ask(), Seen::Asked(Offer::EditNewReport));
    fixture.answer(Reply::Allow);
    assert!(fixture.open().is_empty());
    fixture.asked_for(Gate::ReportEdits, Reply::Deny);
    assert_eq!(fixture.ask(), Seen::Asked(Offer::EditNewReport));
    fixture.answer(Reply::AllowAndRemember);
    assert_eq!(fixture.open(), [(Gate::PageLayout, "Fresh".to_owned()), (Gate::ReportEdits, "Fresh".to_owned())]);
    assert_eq!(fixture.ask(), Seen::Through("Report edits"));
    fixture.asked_for(Gate::ReportEdits, Reply::Deny);
    // Creating a report is asked about every time.
    assert_eq!(fixture.ask(), Seen::Asked(Offer::EditNewReport));
    fixture.answer(Reply::Deny);
}

#[test]
fn only_the_settings_that_were_shown_are_read_without_asking() {
    let read = |keys: &[&str]| ("get_settings", json!({"keys": keys}));
    let fixture = Fixture::new(vec![read(&["formats.numbers", "formats.dates"]), read(&["formats.dates"]), read(&["formats.dates", "formats.times"])]);
    fixture.asked_for(Gate::ReadSettings, Reply::AllowAndRemember);
    assert_eq!(fixture.ask(), Seen::Through("Read settings"));
    fixture.asked_for(Gate::ReadSettings, Reply::Deny);
}

#[test]
fn a_refused_picture_is_recorded_and_the_chat_shows_only_the_answer() {
    use akhsia_ai::error::{ErrorKind, ProviderError};
    let refusal = ProviderError::new(ErrorKind::ServiceDown, "image input is not supported", &[]);
    let fixture = Fixture::scripted(glib::MainContext::new(), vec![Step::Fail(refusal), Step::text("I cannot see it")]);
    let image = fixture.within(|session| session.add_image("logo.png", "original", b"\x89PNG\r\n\x1a\nbytes", 2, 3)).unwrap();
    fixture.within(|session| assert!(session.send_with("what is this?", std::slice::from_ref(&image))));
    fixture.rest();
    let items = fixture.items();
    assert!(matches!(items.as_slice(), [Item::User(_), Item::Response(text)] if text == "I cannot see it"), "{items:?}");
    let service = fixture.session.service();
    let records = service.block(service.queue().ask(|database| async move { database.lock().await.ai_audit(&AuditFilter { limit: 200, ..AuditFilter::default() }).await })).unwrap();
    assert!(records.iter().any(|record| record.status == "picture_refused" && record.content.contains("image input is not supported")));
}
