use akhsia_ai::agent::Execution;
use akhsia_ai::model::ToolCall;
use serde_json::{Value, json};

use super::fake::FakeApp;
use super::*;
use crate::assistant::toolbox::Toolbox;
use crate::assistant::window_tools::{Errand, WindowTools};
use relm4::gtk::glib;
use crate::state::default_page_report::build_default_page_layout_for_queries;
use crate::state::ReportDefinition;
use crate::state::{ReportAssetsV1, ReportAttachmentsV1, ReportLayout, ReportPrompt, ReportQuery, QueryPart};

fn query(name: &str, sql: &str) -> ReportQuery {
    ReportQuery {
        query_uuid: ReportQuery::new_uuid(),
        name: name.to_owned(),
        sql_variant: "Generic SQL".to_owned(),
        query_text: sql.to_owned(),
        query_parts: QueryPart::from_query_text(sql.to_owned()),
        connection_name: Some("Warehouse".to_owned()),
    }
}

fn report(title: &str, queries: Vec<ReportQuery>) -> ReportDefinition {
    let names: Vec<String> = queries.iter().map(|query| query.name.clone()).collect();
    let ids: Vec<uuid::Uuid> = queries.iter().map(|query| query.query_uuid).collect();
    ReportDefinition {
        title: title.to_owned(),
        description: None,
        author: None,
        sql_variant: queries[0].sql_variant.clone(),
        query_text: queries[0].query_text.clone(),
        query_parts: queries[0].query_parts.clone(),
        safe_mode: true,
        connection_name: queries[0].connection_name.clone(),
        selected_schema: None,
        layout: ReportLayout::Page,
        page_layout: Some(build_default_page_layout_for_queries(&names, &ids)),
        assets: ReportAssetsV1::default(),
        attachments: ReportAttachmentsV1::default(),
        zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
        prompts: Vec::<ReportPrompt>::new(),
        queries,
    }
}

struct Bench {
    app: FakeApp,
    seen: Seen,
    catalog: Arc<Catalog>,
}

impl Bench {
    fn new() -> Self {
        let mut app = FakeApp { view: ("page set view", None), ..FakeApp::default() };
        app.open(1, report("Sales", vec![query("Orders", "select secret_column from orders")]), Some("/home/someone/private/sales.akh"));
        Self { app, seen: Seen::default(), catalog: catalog() }
    }

    fn run(&mut self, name: &str, input: Value) -> Result<Value, String> {
        let tool = self.catalog.get(name).unwrap_or_else(|| panic!("no tool {name}"));
        let mut context = Context { app: &mut self.app, seen: &mut self.seen, registry: &self.catalog.registry };
        match (tool.run)(&mut context, &input) {
            Outcome::Done(Execution::Done { content, .. }) => Ok(serde_json::from_str(&content).unwrap()),
            Outcome::Done(Execution::Failed(reason) | Execution::Stale(reason)) => Err(reason),
            Outcome::Later(_) => panic!("this tool answers later"),
        }
    }

    fn context(&mut self) -> String {
        describe_app(&mut self.app, &mut self.seen)
    }

    fn first_query(&mut self) -> String {
        self.run("list_queries", json!({"report_id": 1})).unwrap()["queries"][0]["query_id"].as_str().unwrap().to_owned()
    }
}

#[test]
fn the_context_names_reports_without_folders_or_queries() {
    let mut bench = Bench::new();
    let context = bench.context();
    assert!(context.contains("id 1: \"Sales\" (sales.akh), selected, page layout, showing the page set view"), "{context}");
    for private in ["/home", "private", "secret_column", "Warehouse"] {
        assert!(!context.contains(private), "{context}");
    }
}

#[test]
fn a_closed_report_is_announced_once_and_its_calls_are_rejected() {
    let mut bench = Bench::new();
    bench.context();
    bench.app.state.loaded_reports.clear();
    assert!(bench.context().contains("Closed since you last heard of it: report \"Sales\" (sales.akh)"));
    assert!(!bench.context().contains("Closed since"));
    let reason = bench.run("get_report", json!({"report_id": 1})).unwrap_err();
    assert!(reason.starts_with("This tool call was automatically rejected because report \"Sales\" (sales.akh) is no longer open."), "{reason}");
    assert!(bench.run("get_report", json!({"report_id": 9})).unwrap_err().contains("no open report with id 9"));
}

#[test]
fn queries_are_read_and_checked() {
    let mut bench = Bench::new();
    let query_id = bench.first_query();
    let query = bench.run("get_query", json!({"report_id": 1, "query_id": query_id})).unwrap();
    assert_eq!(query["sql"], "select secret_column from orders");
    assert_eq!(bench.run("validate_query", json!({"report_id": 1, "query_id": query_id})).unwrap()["safe"], true);
    bench.app.state.loaded_reports[0].report.queries[0].query_parts = QueryPart::from_query_text("delete from orders".to_owned());
    assert_eq!(bench.run("validate_query", json!({"report_id": 1, "query_id": query_id})).unwrap()["safe"], false);
    assert!(bench.run("get_result_columns", json!({"report_id": 1, "query_id": query_id})).unwrap_err().contains("no results"));
    assert!(bench.run("get_query", json!({"report_id": 1})).unwrap_err().contains("arguments are not valid"));
}

#[test]
fn page_sets_are_listed_and_read() {
    let mut bench = Bench::new();
    let definition = &mut bench.app.state.loaded_reports[0].report;
    let key = definition.queries[0].query_uuid.to_string();
    definition.page_layout.as_mut().unwrap().page_definitions[0].query_id = Some(key);
    let sets = bench.run("list_page_sets", json!({"report_id": 1})).unwrap();
    let id = sets["page_sets"][0]["page_set_id"].as_str().unwrap().to_owned();
    assert_eq!(sets["page_sets"][0]["query_name"], "Orders");
    let set = bench.run("get_page_set", json!({"report_id": 1, "page_set_id": id})).unwrap();
    assert!(!set["widgets"].as_array().unwrap().is_empty());
    assert_eq!(bench.run("validate_page_set", json!({"report_id": 1})).unwrap()["valid"], true);
}

#[test]
fn folders_of_linked_images_are_hidden() {
    let mut value = json!({"widgets": [{"config": {"source": {"source_type": "linked", "path": {"kind": "absolute", "components": ["home", "someone", "logo.png"]}}}}]});
    hide_folders(&mut value);
    let text = value.to_string();
    assert!(text.contains("logo.png") && !text.contains("someone"), "{text}");
}

#[test]
fn links_lead_only_to_known_places() {
    let mut bench = Bench::new();
    let made = bench.run("link_to_setting", json!({"key": "formats.dates"})).unwrap();
    assert_eq!(made["markdown"], "[Formats › Dates](akhsia:setting:formats.dates)");
    assert!(bench.run("link_to_setting", json!({"key": "analytics.enabled"})).is_err());
    assert!(bench.run("link_to_ai_tool", json!({"tool": "nothing"})).is_err());
    assert!(bench.run("link_to_screen", json!({"screen": "report", "report_id": 1, "page_set_id": "none"})).is_err());
    for link in [
        Link::Setting("formats.dates".into()),
        Link::Tool("get_query".into()),
        Link::Screen(Screen::Scheduler),
        Link::Report { report_id: 4, page_set: Some("a set) [x]".into()) },
    ] {
        let target = link.target();
        assert!(!target.contains(' ') && !target.contains(')'), "{target}");
        assert_eq!(Link::parse(&target), Some(link));
    }
    for bad in ["https://example.com", "akhsia:setting:analytics.enabled", "akhsia:screen:shell", "akhsia:report:x", "akhsia:run:1"] {
        assert_eq!(Link::parse(bad), None, "{bad}");
    }
}

#[test]
fn nothing_about_the_assistant_or_analytics_can_be_named() {
    let mut bench = Bench::new();
    let listed = bench.run("list_setting_keys", json!({})).unwrap().to_string();
    assert!(!listed.contains("analytics") && !listed.contains("assistant") && !listed.contains("ai."), "{listed}");
}

#[test]
fn every_read_tool_runs_without_approval() {
    let catalog = catalog();
    for spec in catalog.registry.specs() {
        assert!(!spec.gated && spec.enabled_by_default, "{}", spec.name);
        assert!(!spec.summary.is_empty() && !spec.instructions.is_empty());
        assert_eq!(spec.input_schema["type"], "object", "{}", spec.name);
    }
}

#[test]
fn calls_are_carried_out_where_the_app_is() {
    let waiting: std::rc::Rc<std::cell::RefCell<Vec<Errand>>> = std::rc::Rc::default();
    let tools = {
        let waiting = waiting.clone();
        WindowTools::new(Box::new(move |errand| waiting.borrow_mut().push(errand)))
    };
    let mut app = Bench::new().app;
    let call = |name: &str| ToolCall { id: "1".into(), name: name.into(), input: json!({"report_id": 1}) };
    let context = tools.app_context();
    let result = tools.execute(call("get_report"), Default::default());
    let unknown = tools.prepare(call("launch"));
    tools.open_link("akhsia:screen:templates");
    tools.open_link("https://example.com");
    for errand in waiting.take() {
        errand(&mut app);
    }
    let main = glib::MainContext::new();
    assert!(main.block_on(context).contains("Sales"));
    assert!(matches!(main.block_on(result), Execution::Done { content, .. } if content.contains("\"title\":\"Sales\"")));
    assert!(main.block_on(unknown).is_err());
    assert_eq!(app.followed, vec![Link::Screen(Screen::Templates)]);
    // A window that is gone answers nothing, rather than hanging.
    let gone = WindowTools::new(Box::new(drop));
    assert!(matches!(main.block_on(gone.execute(call("get_report"), Default::default())), Execution::Failed(_)));
}
