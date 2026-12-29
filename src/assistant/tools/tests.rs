use akhsia_ai::agent::Execution;
use akhsia_ai::model::ToolCall;
use serde_json::{Value, json};

use super::fake::{FakeApp, FakeStored, query, report};
use super::stored::{self, Found, Stored};
use super::permissions;
use crate::assistant::gates::{Gate, Offer, Permission, Thing};
use super::changes;
use super::*;
use super::Change;
use super::setting_keys;
use crate::formatting::DataKind;
use crate::state::{DataLoadStage, QueryResult, ResultCell, ResultColumn, ResultRow};
use crate::assistant::toolbox::Toolbox;
use crate::assistant::window_tools::{Errand, WindowTools};
use relm4::gtk::glib;
use crate::state::{ReportQuery, QueryPart};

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

    /// Looks up what a tool names among its needs, as is done before the window is asked.
    fn found(&self, name: &str, input: &Value) -> Found {
        // The kept copy of a job's report is the first open report.
        self.app.stored.kept().job_report = self.app.state.loaded_reports.first().map(|open| open.report.clone());
        let stored: Arc<dyn Stored> = self.app.stored.clone();
        let needs = (self.tool(name).needs)(input);
        glib::MainContext::new().block_on(stored::find(&stored, needs))
    }

    fn tool(&self, name: &str) -> Tool {
        self.catalog.get(name).unwrap_or_else(|| panic!("no tool {name}"))
    }

    fn run(&mut self, name: &str, input: Value) -> Result<Value, String> {
        match self.execute(name, &input, &Value::Null).execution {
            Execution::Done { content, .. } => Ok(serde_json::from_str(&content).unwrap()),
            Execution::Failed(reason) | Execution::Stale(reason) => Err(reason),
            Execution::Superseded => panic!("no tool sets itself aside"),
        }
    }

    /// What the user would be asked, and the ticket the call is carried out with.
    fn prepare(&mut self, name: &str, input: &Value) -> Result<akhsia_ai::agent::Prepared, String> {
        let (tool, found) = (self.tool(name), self.found(name, input));
        let mut context = Context { app: &mut self.app, seen: &mut self.seen, registry: &self.catalog.registry, found: &found };
        (tool.prepare)(&mut context, input)
    }

    fn execute(&mut self, name: &str, input: &Value, ticket: &Value) -> Executed {
        let (tool, found) = (self.tool(name), self.found(name, input));
        let mut context = Context { app: &mut self.app, seen: &mut self.seen, registry: &self.catalog.registry, found: &found };
        match (tool.run)(&mut context, input, ticket) {
            Outcome::Done(executed) => executed,
            Outcome::Stored(work) => glib::MainContext::new().block_on(work(self.app.stored.clone())),
            Outcome::Later(_) => panic!("this tool answers later"),
        }
    }

    fn offer(&self, name: &str, input: &Value) -> Offer {
        let found = if self.catalog.get(name).is_some() { self.found(name, input) } else { Found::default() };
        permissions::offer(&self.app, &found, name, input)
    }

    /// Approves and carries out a call.
    fn approved(&mut self, name: &str, input: Value) -> Executed {
        let prepared = self.prepare(name, &input).unwrap();
        assert!(prepared.preview.is_some(), "{name} must ask first");
        self.execute(name, &input, &prepared.ticket)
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
fn only_tools_that_read_run_without_approval() {
    let catalog = catalog();
    for spec in catalog.registry.specs() {
        // Some of what only reads asks all the same: it shows more of the user's setup than names.
        let asks = ["get_settings", "get_connection", "browse_database_schema", "test_connection", "get_job"].contains(&&*spec.name);
        assert_eq!(spec.gated, spec.access != akhsia_ai::tools::Access::View || spec.reads_data || asks, "{}", spec.name);
        assert_eq!(spec.enabled_by_default, !spec.reads_data, "{}", spec.name);
        assert!(!spec.summary.is_empty() && !spec.instructions.is_empty());
        assert_eq!(spec.input_schema["type"], "object", "{}", spec.name);
    }
}

#[test]
fn calls_are_carried_out_where_the_app_is() {
    let waiting: std::rc::Rc<std::cell::RefCell<Vec<Errand>>> = std::rc::Rc::default();
    let tools = {
        let waiting = waiting.clone();
        WindowTools::new(Box::new(move |errand| waiting.borrow_mut().push(errand)), Arc::new(FakeStored::default()))
    };
    let mut app = Bench::new().app;
    let call = |name: &str| ToolCall { id: "1".into(), name: name.into(), input: json!({"report_id": 1}) };
    let context = tools.app_context();
    let result = tools.execute(call("get_report"), Default::default(), None, akhsia_ai::agent::cancellation().1);
    let unknown = tools.prepare(call("launch"));
    tools.open_link("akhsia:screen:templates");
    tools.open_link("https://example.com");
    for errand in waiting.take() {
        errand(&mut app);
    }
    let main = glib::MainContext::new();
    assert!(main.block_on(context).contains("Sales"));
    assert!(matches!(main.block_on(result).execution, Execution::Done { content, .. } if content.contains("\"title\":\"Sales\"")));
    assert!(main.block_on(unknown).is_err());
    assert_eq!(app.followed, vec![Link::Screen(Screen::Templates)]);
    // A window that is gone answers nothing, rather than hanging.
    let gone = WindowTools::new(Box::new(drop), Arc::new(FakeStored::default()));
    assert!(matches!(main.block_on(gone.execute(call("get_report"), Default::default(), None, akhsia_ai::agent::cancellation().1)).execution, Execution::Failed(_)));
}

#[test]
fn an_edit_is_described_made_and_taken_back() {
    let mut bench = Bench::new();
    let input = json!({"report_id": 1, "title": "Revenue", "author": "Sam"});
    let preview = bench.prepare("edit_report", &input).unwrap().preview.unwrap();
    assert_eq!(preview.approve_label, "Allow Report Edit");
    assert_eq!(bench.app.state.loaded_reports[0].report.title, "Sales", "describing changes nothing");
    let executed = bench.approved("edit_report", input);
    assert!(matches!(executed.execution, Execution::Done { .. }));
    let report = &bench.app.state.loaded_reports[0];
    assert_eq!((report.report.title.as_str(), report.report.author.as_deref(), report.dirty), ("Revenue", Some("Sam"), true));
    changes::revert(&mut bench.app, &executed.changes[0]).unwrap();
    let report = &bench.app.state.loaded_reports[0];
    assert_eq!((report.report.title.as_str(), report.report.author.as_deref()), ("Sales", None));
}

#[test]
fn what_the_user_changed_since_is_never_overwritten() {
    let mut bench = Bench::new();
    let input = json!({"report_id": 1, "title": "Revenue"});
    // Changed while the request waits.
    let prepared = bench.prepare("edit_report", &input).unwrap();
    bench.app.state.loaded_reports[0].report.title = "Mine".into();
    assert!(matches!(bench.execute("edit_report", &input, &prepared.ticket).execution, Execution::Stale(_)));
    assert_eq!(bench.app.state.loaded_reports[0].report.title, "Mine");
    // Changed after it was made.
    let executed = bench.approved("edit_report", input);
    bench.app.state.loaded_reports[0].report.title = "Mine again".into();
    assert!(changes::revert(&mut bench.app, &executed.changes[0]).unwrap_err().contains("changed again"));
    assert_eq!(bench.app.state.loaded_reports[0].report.title, "Mine again");
    // Gone.
    bench.app.state.loaded_reports.clear();
    assert!(changes::revert(&mut bench.app, &executed.changes[0]).unwrap_err().contains("no longer open"));
}

#[test]
fn an_edit_that_changes_nothing_or_names_something_else_is_refused() {
    let mut bench = Bench::new();
    assert!(bench.prepare("edit_report", &json!({"report_id": 1, "title": "Sales"})).is_err());
    assert!(bench.prepare("edit_report", &json!({"report_id": 1, "title": " "})).is_err());
    assert!(bench.prepare("edit_report", &json!({"report_id": 1, "safe_mode": false})).is_err());
    assert!(bench.prepare("edit_report", &json!({"report_id": 7, "title": "x"})).is_err());
}

/// What a refused call would be told.
fn refusal(bench: &mut Bench, name: &str, input: Value) -> String {
    bench.prepare(name, &input).map(|_| ()).expect_err("the call should be refused")
}

fn changed(executed: Executed) -> Vec<Change> {
    assert!(matches!(executed.execution, Execution::Done { .. }), "{:?}", executed.execution);
    executed.changes
}

fn reverted(bench: &mut Bench, changes: &[Change]) {
    for change in changes.iter().rev() {
        if change.target.is_stored() {
            let stored: Arc<dyn Stored> = bench.app.stored.clone();
            glib::MainContext::new().block_on(stored::revert(&stored, change)).unwrap();
        } else {
            changes::revert(&mut bench.app, change).unwrap();
        }
    }
}

#[test]
fn sql_that_does_not_only_read_is_never_saved() {
    let mut bench = Bench::new();
    let id = bench.first_query();
    for sql in ["delete from orders", "select 1; drop table orders", "update orders set a = 1", "select * from t where a = ??nobody??; delete from t", "exec cleanup"] {
        for (tool, input) in [
            ("edit_query", json!({"report_id": 1, "query_id": id, "sql": sql})),
            ("create_query", json!({"report_id": 1, "name": "More", "sql": sql})),
            ("create_report", json!({"title": "New", "sql": sql})),
        ] {
            assert!(refusal(&mut bench, tool, input).contains("automatically rejected"), "{tool}: {sql}");
        }
    }
    let nowhere = json!({"report_id": 1, "query_id": id, "sql": "select 1", "connection": "Nowhere"});
    assert!(refusal(&mut bench, "edit_query", nowhere).contains("no connection named"));
    // A report flagged as unsafe is the user's alone.
    bench.app.state.loaded_reports[0].report.safe_mode = false;
    let input = json!({"report_id": 1, "query_id": id, "sql": "select 1"});
    assert!(refusal(&mut bench, "edit_query", input).contains("flagged as unsafe"));
}

#[test]
fn queries_are_created_changed_deleted_and_brought_back() {
    let mut bench = Bench::new();
    let first = bench.first_query();
    let before = bench.app.state.loaded_reports[0].report.queries.clone();
    let created = changed(bench.approved("create_query", json!({"report_id": 1, "name": "Totals", "sql": "select count(*) from ??schema??.orders"})));
    let queries = &bench.app.state.loaded_reports[0].report.queries;
    assert_eq!((queries.len(), queries[1].name.as_str()), (2, "Totals"));
    assert_eq!(queries[1].connection_name.as_deref(), Some("Warehouse"));
    assert!(queries[1].query_parts.contains(&QueryPart::SelectedSchema));
    assert_eq!(bench.app.state.loaded_reports[0].query_states.len(), 2);
    let edited = changed(bench.approved("edit_query", json!({"report_id": 1, "query_id": first, "sql": "select 2", "name": "Two"})));
    let deleted = changed(bench.approved("delete_query", json!({"report_id": 1, "query_id": first})));
    assert_eq!(bench.app.state.loaded_reports[0].report.queries.len(), 1);
    let only = bench.first_query();
    assert!(refusal(&mut bench, "delete_query", json!({"report_id": 1, "query_id": only})).contains("at least one"));
    reverted(&mut bench, &[created, edited, deleted].concat());
    assert_eq!(bench.app.state.loaded_reports[0].report.queries, before);
}

#[test]
fn prompts_are_checked_before_they_are_saved() {
    let mut bench = Bench::new();
    let prompt = json!({"variable_name": "region", "prompt_message": "Region?", "data_type": {"kind": "string"}});
    let made = bench.prepare("create_prompt", &json!({"report_id": 1, "prompt": prompt}));
    let made = made.unwrap_or_else(|reason| panic!("{reason}"));
    let changes = changed(bench.execute("create_prompt", &json!({"report_id": 1, "prompt": prompt}), &made.ticket));
    let mut misspelt = prompt.clone();
    misspelt["variable_name"] = json!("other");
    misspelt["colour"] = json!("blue");
    assert!(refusal(&mut bench, "create_prompt", json!({"report_id": 1, "prompt": misspelt})).contains("no setting named colour"));
    // The new prompt may now be used, and cannot be deleted while it is.
    let id = bench.first_query();
    bench.approved("edit_query", json!({"report_id": 1, "query_id": id, "sql": "select * from orders where region = ??region??"}));
    assert!(bench.app.state.loaded_reports[0].report.queries[0].query_parts.iter().any(|part| matches!(part, QueryPart::Prompt { .. })));
    assert!(refusal(&mut bench, "delete_prompt", json!({"report_id": 1, "variable_name": "region"})).contains("still use"));
    assert!(changes::revert(&mut bench.app, &changes[0]).unwrap_err().contains("still uses"));
}

/// The assistant writes formats with the tokens that are used now, not with those of old reports.
#[test]
fn the_formats_of_prompts_are_taken_as_they_are() {
    let mut bench = Bench::new();
    let data_type = json!({"kind": "date_time", "date_time_format": "D MMMM YYYY, h:mm A", "language": "de"});
    let prompt = json!({"variable_name": "since", "prompt_message": "Since?", "data_type": data_type});
    changed(bench.approved("create_prompt", json!({"report_id": 1, "prompt": prompt})));
    let crate::state::PromptDataType::DateTime(config) = &bench.app.state.loaded_reports[0].report.prompts[0].data_type else { panic!() };
    assert_eq!((config.date_time_format.as_str(), config.language.as_deref()), ("D MMMM YYYY, h:mm A", Some("de")));
}

#[test]
fn a_report_is_created_unsaved_and_unrun_and_can_be_taken_back() {
    let mut bench = Bench::new();
    let changes = changed(bench.approved("create_report", json!({"title": "Stock", "sql": "select * from stock"})));
    let report = &bench.app.state.loaded_reports[1];
    assert!(report.report.safe_mode && report.file_path.is_none() && report.active_execution_token.is_none());
    reverted(&mut bench, &changes);
    assert_eq!(bench.app.state.loaded_reports.len(), 1);
}

#[test]
fn only_a_report_with_a_file_is_saved() {
    let mut bench = Bench::new();
    assert!(refusal(&mut bench, "save_report", json!({"report_id": 1})).contains("no unsaved changes"));
    bench.approved("edit_report", json!({"report_id": 1, "title": "Renamed"}));
    let input = json!({"report_id": 1});
    let prepared = bench.prepare("save_report", &input).unwrap();
    // Approval of one state of the report does not cover another.
    bench.app.state.loaded_reports[0].report.title = "Changed by hand".into();
    assert!(matches!(bench.execute("save_report", &input, &prepared.ticket).execution, Execution::Stale(_)));
    assert!(bench.app.saved.is_empty());
    bench.approved("save_report", input);
    assert_eq!(bench.app.saved, [1]);
}

#[test]
fn page_sets_and_widgets_are_edited_and_brought_back() {
    let mut bench = Bench::new();
    let before = bench.app.state.loaded_reports[0].report.page_layout.clone();
    let made = changed(bench.approved("create_page_set", json!({"report_id": 1, "name": "Wide", "page_setup": {
        "paper_size": {"kind": "a4"}, "unit_system": "metric", "orientation": "landscape",
        "margins": {"top": {"value": 5.0, "unit": "mm"}, "right": {"value": 5.0, "unit": "mm"}, "bottom": {"value": 5.0, "unit": "mm"}, "left": {"value": 5.0, "unit": "mm"}},
    }})));
    let sets = bench.run("list_page_sets", json!({"report_id": 1})).unwrap();
    let set = sets["page_sets"][1]["page_set_id"].as_str().unwrap().to_owned();
    assert!(sets["page_sets"][1]["width_points"].as_f64().unwrap() > 800.0);
    let frame = json!({"x": {"value": 36, "unit": "pt"}, "y": {"value": 400, "unit": "pt"}, "width": {"value": 200, "unit": "pt"}, "height": {"value": 30, "unit": "pt"}});
    let text = json!({"type": "text_frame", "frame": frame, "config": {"runs": [{"kind": "literal", "value": "Hello"}]}});
    let added = changed(bench.approved("add_widgets", json!({"report_id": 1, "page_set_id": set, "widgets": [text]})));
    let widget = bench.app.state.loaded_reports[0].report.page_layout.as_ref().unwrap().objects.last().unwrap().id.clone();
    let edited = changed(bench.approved("edit_widgets", json!({"report_id": 1, "page_set_id": set, "widgets": [{"id": widget, "config": {"background_color": "#ff0000"}}]})));
    let read = bench.run("get_page_set", json!({"report_id": 1, "page_set_id": set})).unwrap();
    let last = read["widgets"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((last["config"]["background_color"].as_str(), last["config"]["runs"][0]["value"].as_str()), (Some("#ff0000"), Some("Hello")));
    let removed = changed(bench.approved("delete_widgets", json!({"report_id": 1, "page_set_id": set, "widget_ids": [widget]})));
    let renamed = changed(bench.approved("edit_page_set", json!({"report_id": 1, "page_set_id": set, "name": "Wider"})));
    let deleted = changed(bench.approved("delete_page_set", json!({"report_id": 1, "page_set_id": set})));
    reverted(&mut bench, &[made, added, edited, removed, renamed, deleted].concat());
    assert_eq!(bench.app.state.loaded_reports[0].report.page_layout, before);
}

#[test]
fn widgets_with_unknown_settings_or_file_paths_are_refused() {
    let mut bench = Bench::new();
    let set = bench.run("list_page_sets", json!({"report_id": 1})).unwrap()["page_sets"][0]["page_set_id"].as_str().unwrap().to_owned();
    let frame = json!({"x": {"value": 36, "unit": "pt"}, "y": {"value": 400, "unit": "pt"}, "width": {"value": 200, "unit": "pt"}, "height": {"value": 30, "unit": "pt"}});
    let mut add = |kind: &str, config: Value| refusal(&mut bench, "add_widgets", json!({"report_id": 1, "page_set_id": set, "widgets": [{"type": kind, "frame": frame, "config": config}]}));
    assert!(add("text_frame", json!({"runs": [], "colour": "red"})).contains("no setting named config.colour"));
    assert!(add("text_frame", json!({"runs": [], "style": {"bold": "very"}})).contains("not valid"));
    assert!(add("script", json!({})).contains("not a kind of widget"));
    let linked = json!({"source": {"source_type": "linked", "path": {"kind": "absolute", "components": ["etc", "passwd"]}}});
    assert!(add("image_frame", linked).contains("cannot be pointed at a file"));
}

#[test]
fn a_chart_series_is_described_well_enough_to_count_rows() {
    let mut bench = Bench::new();
    let reference = bench.run("get_widget_reference", json!({"type": "chart"})).unwrap();
    let series = &reference["widget"]["series_settings"];
    assert!(series["summary"]["values"].as_array().unwrap().contains(&json!("count")));
    let query = bench.app.state.loaded_reports[0].report.queries[0].query_uuid.to_string();
    let length = |value: u32| json!({"value": value, "unit": "pt"});
    let column = |name: &str| json!([{"kind": "field", "source_id": null, "name": name}]);
    let mut widget = json!({
        "id": "chart-1",
        "page_id": "page-1",
        "type": "chart",
        "frame": {"x": length(36), "y": length(36), "width": length(300), "height": length(200)},
        "config": {"version": 1, "chart_type": "pie", "series": [{"id": "s1", "query_id": query, "summary": "count", "roles": {"labels": column("region"), "values": column("total")}}]},
    });
    super::page_edits::read_widget(&widget).unwrap();
    widget["config"]["series"][0]["roles"]["values"][0]["aggregation"] = json!("count");
    let reason = super::page_edits::read_widget(&widget).unwrap_err();
    assert!(reason.contains("aggregation") && reason.contains("set summary on the series"), "{reason}");
}

#[test]
fn every_kind_of_widget_is_described() {
    let mut bench = Bench::new();
    let overview = bench.run("get_widget_reference", json!({})).unwrap();
    for widget in overview["widgets"].as_array().unwrap() {
        let kind = widget["type"].as_str().unwrap();
        let reference = bench.run("get_widget_reference", json!({"type": kind})).unwrap();
        assert!(reference["widget"]["settings"].is_object() && reference["widget"]["sample"].is_object(), "{kind}");
    }
    let bar = bench.run("get_widget_reference", json!({"chart_type": "bar"})).unwrap();
    assert!(bar["widget"]["style_options"]["bars.stack"].is_string(), "{bar}");
    assert!(bench.run("get_widget_reference", json!({"chart_type": "donut"})).unwrap_err().contains("pie"));
}

#[test]
fn samples_from_the_reference_can_be_added_to_a_page() {
    let mut bench = Bench::new();
    let query = bench.first_query();
    for kind in ["text_frame", "current_date", "line", "query_table", "chart", "watermark"] {
        let reference = bench.run("get_widget_reference", json!({"type": kind})).unwrap();
        let sample = reference["widget"]["sample"].to_string().replace("<query_id from list_queries>", &query);
        let sample: Value = serde_json::from_str(&sample).unwrap();
        let page = bench.run("list_page_sets", json!({"report_id": 1})).unwrap()["page_sets"][0]["page_set_id"].clone();
        bench.prepare("add_widgets", &json!({"report_id": 1, "page_set_id": page, "widgets": [sample]})).unwrap_or_else(|reason| panic!("{kind}: {reason}"));
    }
}

fn connection(name: &str) -> crate::state::ConnectionProfile {
    serde_json::from_value(json!({ "id": 1, "name": name, "description": null, "connection_type": "sqlite", "driver_name": "SQLite", "fields": [] })).unwrap()
}

fn with_results(bench: &mut Bench) {
    let column = |name: &str, kind| ResultColumn { name: name.into(), source: None, kind };
    let columns = vec![column("region", DataKind::Text), column("total", DataKind::Number)];
    let rows = [("north", "10"), ("south", "32")]
        .map(|(region, total)| ResultRow { values: vec![ResultCell::value(region.into()), ResultCell::value(total.into())] })
        .to_vec();
    let report = &mut bench.app.state.loaded_reports[0];
    report.query_states[0].current_result = Some(std::sync::Arc::new(QueryResult { columns, rows: rows.into(), row_count: 2 }));
}

#[test]
fn only_reports_known_to_only_read_are_run() {
    let mut bench = Bench::new();
    let input = json!({"report_id": 1});
    assert!(refusal(&mut bench, "run_report", input.clone()).contains("no connection that exists"));
    bench.app.state.connection_profiles.push(connection("Warehouse"));
    assert_eq!(bench.prepare("run_report", &input).unwrap().preview.unwrap().approve_label, "Run Report");
    // The flag refuses the whole report, whatever its SQL says.
    bench.app.state.loaded_reports[0].report.safe_mode = false;
    assert!(refusal(&mut bench, "run_report", input.clone()).contains("flagged as unsafe"));
    bench.app.state.loaded_reports[0].report.safe_mode = true;
    // One unsafe query among safe ones refuses all of them, though nothing flags it.
    let definition = &mut bench.app.state.loaded_reports[0].report;
    let mut second = definition.queries[0].clone();
    second.query_uuid = ReportQuery::new_uuid();
    second.name = "Cleanup".into();
    second.query_text = "delete from orders".into();
    second.query_parts = QueryPart::from_query_text(second.query_text.clone());
    definition.queries.push(second);
    let reason = refusal(&mut bench, "run_report", input);
    assert!(reason.contains("\"Cleanup\" is not known to only read") && reason.contains("No query was run"), "{reason}");
    assert!(bench.app.ran.is_empty());
}

#[test]
fn a_run_approved_for_one_query_does_not_cover_another() {
    let mut bench = Bench::new();
    bench.app.state.connection_profiles.push(connection("Warehouse"));
    let input = json!({"report_id": 1});
    let prepared = bench.prepare("run_report", &input).unwrap();
    bench.app.state.loaded_reports[0].report.queries[0].query_parts = QueryPart::from_query_text("select 2".into());
    assert!(matches!(bench.execute("run_report", &input, &prepared.ticket).execution, Execution::Stale(_)));
    assert!(bench.app.ran.is_empty());
}

#[test]
fn values_are_only_shared_after_approval_and_by_tools_switched_off() {
    let mut bench = Bench::new();
    let query_id = bench.first_query();
    for name in ["summarize_results", "read_results", "inspect_rendered_page"] {
        let spec = bench.catalog.get(name).unwrap().spec;
        assert!(spec.gated && spec.reads_data && !spec.enabled_by_default, "{name}");
    }
    with_results(&mut bench);
    let input = json!({"report_id": 1, "query_id": query_id, "columns": ["total"], "limit": 1, "offset": 1});
    let preview = bench.prepare("read_results", &input).unwrap().preview.unwrap();
    assert!(preview.warnings[0].contains("sent to the AI provider"));
    let Execution::Done { content, .. } = bench.approved("read_results", input).execution else { panic!() };
    assert!(content.contains("[[\"32\"]]") && !content.contains("north"), "{content}");
    let Execution::Done { content, .. } = bench.approved("summarize_results", json!({"report_id": 1, "query_id": query_id})).execution else { panic!() };
    let summary: Value = serde_json::from_str(&content).unwrap();
    assert_eq!((summary["columns"][1]["sum"].as_f64(), summary["columns"][0]["different"].as_u64()), (Some(42.0), Some(2)));
}

#[test]
fn a_page_is_described_and_pictured() {
    let mut bench = Bench::new();
    with_results(&mut bench);
    let set = bench.run("list_page_sets", json!({"report_id": 1})).unwrap()["page_sets"][0]["page_set_id"].as_str().unwrap().to_owned();
    let input = json!({"report_id": 1, "page_set_id": set});
    let tool = bench.catalog.get("inspect_redacted_page").unwrap();
    assert!(!tool.spec.gated);
    let Execution::Done { content, images } = bench.execute("inspect_redacted_page", &input, &Value::Null).execution else { panic!() };
    assert!(images[0].starts_with(b"\x89PNG"));
    assert!(content.contains("\"widgets\"") && !content.contains("north"), "{content}");
    assert!(matches!(bench.approved("inspect_rendered_page", input).execution, Execution::Done { .. }));
}

#[test]
fn a_run_is_over_when_nothing_is_loading() {
    let mut bench = Bench::new();
    let report = &mut bench.app.state.loaded_reports[0];
    report.active_execution_token = Some(1);
    assert!(run_outcome(&bench.app.state, 1).is_none());
    let report = &mut bench.app.state.loaded_reports[0];
    report.active_execution_token = None;
    report.data_load_stage = DataLoadStage::PromptShowing;
    assert!(run_outcome(&bench.app.state, 1).is_none(), "the user is still giving values");
    with_results(&mut bench);
    bench.app.state.loaded_reports[0].data_load_stage = DataLoadStage::Fetching;
    let outcome = run_outcome(&bench.app.state, 1).unwrap().unwrap();
    assert_eq!((outcome["succeeded"].as_bool(), outcome["queries"][0]["rows"].as_u64()), (Some(true), Some(2)));
    assert!(!outcome.to_string().contains("north"));
}

#[test]
fn every_listed_setting_can_be_read_and_written_back() {
    let settings = crate::app_settings::AppSettings::default();
    for setting in setting_keys::all() {
        let value = crate::app_settings::preference_json(&settings, setting.key).unwrap_or_else(|| panic!("{}", setting.key));
        crate::app_settings::with_preference_json(&settings, setting.key, &value).unwrap_or_else(|error| panic!("{}: {error}", setting.key));
    }
}

#[test]
fn only_listed_settings_exist_and_changes_to_them_can_be_taken_back() {
    let mut bench = Bench::new();
    for hidden in ["analytics.enabled", "ai.assistant.enabled", "connection_profiles", "files.last_export_dir"] {
        assert!(refusal(&mut bench, "get_settings", json!({"keys": [hidden]})).contains("no setting named"));
        assert!(refusal(&mut bench, "edit_settings", json!({"values": {hidden: true}})).contains("no setting named"));
    }
    let read = json!({"keys": ["notifications.job_failed"]});
    assert!(bench.prepare("get_settings", &read).unwrap().preview.is_some());
    assert!(refusal(&mut bench, "edit_settings", json!({"values": {"notifications.job_failed": "often"}})).contains("not a value"));
    assert!(refusal(&mut bench, "edit_settings", json!({"values": {"formats.numbers": {"colour": 1}}})).contains("colour"));
    let changes = changed(bench.approved("edit_settings", json!({"values": {"notifications.job_failed": false, "reports.default_author.name": "Sam"}})));
    assert!(!bench.app.state.settings.notifications.job_failed);
    reverted(&mut bench, &changes);
    assert!(bench.app.state.settings.notifications.job_failed);
    assert_eq!(bench.app.state.settings.reports.default_author.name, "");
}

fn warehouse() -> crate::state::ConnectionProfile {
    let field = |key: &str, value: &str, secret: bool| {
        json!({ "key": key, "label": key, "value": value, "required": key != "port", "mask_in_ui": secret, "exclude_from_export": secret || key == "user" })
    };
    serde_json::from_value(json!({ "id": 7, "name": "Warehouse", "description": null, "connection_type": "odbc", "driver_name": "PostgreSQL Unicode",
        "allow_writes": false, "fields": [field("server", "db.example", false), field("port", "5432", false), field("database", "sales", false), field("user", "sam-the-user", false), field("odbc_property:Pwd", "hunter22", false)] }))
    .unwrap()
}

#[test]
fn sensitive_connection_values_are_never_shown() {
    let mut bench = Bench::new();
    bench.app.state.connection_profiles.push(warehouse());
    let shown = bench.approved("get_connection", json!({"name": "Warehouse"}));
    let Execution::Done { content, .. } = shown.execution else { panic!() };
    assert!(content.contains("db.example") && content.contains("REDACTED_USERNAME") && content.contains("REDACTED_PASSWORD"), "{content}");
    assert!(!content.contains("hunter22") && !content.contains("sam-the-user"), "{content}");
}

#[test]
fn credentials_inside_a_value_are_hidden_and_the_user_can_see_what_is_sent() {
    let mut bench = Bench::new();
    let mut profile = warehouse();
    profile.fields[0].value = "https://kim:s3cretpw@db.example".into();
    profile.description = Some("UID=kim;PWD=s3cretpw".into());
    bench.app.state.connection_profiles.push(profile);
    let input = json!({"name": "Warehouse"});
    let preview = bench.prepare("get_connection", &input).unwrap().preview.unwrap();
    assert!(preview.warnings[0].starts_with("Sent to the AI provider: name, driver") && preview.warnings[0].contains("server") && preview.warnings[0].contains("\nNot sent: "), "{}", preview.warnings[0]);
    let akhsia_ai::agent::Detail::Sent(sent) = &preview.details[0] else { panic!("no sent values") };
    assert!(sent.contains(&("server (server)".into(), "https://REDACTED_USERNAME:REDACTED_PASSWORD@db.example".into())), "{sent:?}");
    let shown = bench.approved("get_connection", input);
    let Execution::Done { content, .. } = shown.execution else { panic!() };
    for secret in ["kim", "s3cretpw"] {
        assert!(!content.contains(secret) && !format!("{sent:?}").contains(secret), "{content}");
    }
    let listed = bench.run("list_connections", json!({})).unwrap().to_string();
    assert!(!listed.contains("s3cretpw"), "{listed}");
    for write in [
        json!({"name": "Warehouse", "fields": {"server": "https://REDACTED_USERNAME:REDACTED_PASSWORD@other"}}),
        json!({"name": "Warehouse", "fields": {"server": "https://a:b@other"}}),
        json!({"name": "Warehouse", "description": "UID=REDACTED_USERNAME"}),
    ] {
        assert!(refusal(&mut bench, "edit_connection", write).contains("automatically rejected"));
    }
}

#[test]
fn writing_a_sensitive_value_rejects_the_whole_call() {
    let mut bench = Bench::new();
    bench.app.state.connection_profiles.push(warehouse());
    for input in [
        json!({"name": "Warehouse", "fields": {"server": "other", "user": "root"}}),
        json!({"name": "Warehouse", "fields": {"odbc_property:Pwd": "x"}}),
        json!({"name": "Warehouse", "fields": {"server": "REDACTED_SECRET"}}),
    ] {
        let reason = refusal(&mut bench, "edit_connection", input);
        assert!(reason.contains("not allowed to write to a sensitive value"), "{reason}");
    }
    let reason = refusal(&mut bench, "create_connection", json!({"name": "New", "driver": "PostgreSQL Unicode", "fields": {"server": "a", "port": "1", "database": "b", "user": "u"}}));
    assert!(reason.contains("rejected because of: user"), "{reason}");
    assert!(refusal(&mut bench, "create_connection", json!({"name": "New", "driver": "/tmp/evil.so"})).contains("no installed driver"));
    assert!(refusal(&mut bench, "edit_connection", json!({"name": "Warehouse", "fields": {"ReadOnly": "0"}})).contains("has no field"));
    assert_eq!(bench.app.state.connection_profiles[0].fields[0].value, "db.example");
}

#[test]
fn a_connection_edit_empties_secrets_and_taking_it_back_restores_them() {
    let mut bench = Bench::new();
    bench.app.state.connection_profiles.push(warehouse());
    bench.app.stored.kept().jobs_on_connections = vec!["Nightly".into()];
    let input = json!({"name": "Warehouse", "fields": {"server": "db2.example"}});
    let preview = bench.prepare("edit_connection", &input).unwrap().preview.unwrap();
    let warnings = preview.warnings.join(" ");
    assert!(warnings.contains("user, odbc_property:Pwd") && warnings.contains("Nightly"), "{warnings}");
    let made = changed(bench.approved("edit_connection", input));
    let value = |bench: &Bench, key: &str| bench.app.state.connection_profiles[0].fields.iter().find(|field| field.key == key).unwrap().value.clone();
    assert_eq!((value(&bench, "server").as_str(), value(&bench, "user").as_str(), value(&bench, "odbc_property:Pwd").as_str()), ("db2.example", "", ""));
    // What is recorded never holds a secret.
    let recorded = serde_json::to_string(&made).unwrap();
    assert!(!recorded.contains("hunter22") && !recorded.contains("sam-the-user"), "{recorded}");
    reverted(&mut bench, &made);
    assert_eq!((value(&bench, "server").as_str(), value(&bench, "odbc_property:Pwd").as_str()), ("db.example", "hunter22"));

    // A password typed in since is the user's, and is not overwritten.
    let made = changed(bench.approved("edit_connection", json!({"name": "Warehouse", "fields": {"port": "6000"}})));
    bench.app.state.connection_profiles[0].fields[4].value = "new-secret".into();
    assert!(changes::revert(&mut bench.app, &made[0]).is_err());
}

#[test]
fn connections_are_made_read_only_and_can_be_deleted_and_restored() {
    let mut bench = Bench::new();
    let made = changed(bench.approved("create_connection", json!({"name": "Local", "driver": "SQLite", "fields": {"database_file": "/tmp/x.db"}})));
    assert!(!bench.app.state.connection_profiles[0].allow_writes);
    reverted(&mut bench, &made);
    assert!(bench.app.state.connection_profiles.is_empty());
    bench.app.state.connection_profiles.push(warehouse());
    assert!(bench.prepare("delete_connection", &json!({"name": "Warehouse"})).unwrap().preview.unwrap().destructive);
    let made = changed(bench.approved("delete_connection", json!({"name": "Warehouse"})));
    assert!(bench.app.state.connection_profiles.is_empty());
    reverted(&mut bench, &made);
    assert_eq!(bench.app.state.connection_profiles[0].fields[4].value, "hunter22");
}

#[test]
fn templates_are_made_changed_deleted_and_brought_back() {
    let mut bench = Bench::new();
    let set = bench.run("list_page_sets", json!({"report_id": 1})).unwrap()["page_sets"][0]["page_set_id"].as_str().unwrap().to_owned();
    let made = changed(bench.approved("create_template", json!({"title": "Invoice", "from_page_set": {"report_id": 1, "page_set_id": set}})));
    let file = bench.app.stored.kept().files["t1"].clone();
    assert!(file.page_layout.page_definitions[0].query_id.is_none() && !file.page_layout.objects.is_empty());
    assert!(refusal(&mut bench, "create_template", json!({"title": "Invoice"})).contains("already"));
    changed(bench.approved("create_template", json!({"title": "Empty"})));

    let first = file.page_layout.objects[0].id.clone();
    let edited = changed(bench.approved("edit_template", json!({"template_id": "t1", "title": "Bill", "delete_widgets": [first]})));
    assert_eq!(bench.app.stored.kept().files["t1"].template.title, "Bill");
    reverted(&mut bench, &edited);
    assert_eq!(bench.app.stored.kept().files["t1"].page_layout.objects.len(), file.page_layout.objects.len());

    let gone = changed(bench.approved("delete_template", json!({"template_id": "t1"})));
    assert!(!bench.app.stored.kept().files.contains_key("t1"));
    reverted(&mut bench, &gone);
    reverted(&mut bench, &made);
    assert!(!bench.app.stored.kept().files.contains_key("t1"));
}

#[test]
fn a_template_open_in_the_editor_is_left_alone() {
    let mut bench = Bench::new();
    changed(bench.approved("create_template", json!({"title": "Mine"})));
    bench.app.open_templates.push(("t1".into(), "Mine".into()));
    for (tool, input) in [("edit_template", json!({"template_id": "t1", "title": "Other"})), ("delete_template", json!({"template_id": "t1"}))] {
        assert!(refusal(&mut bench, tool, input).contains("open in the template editor"));
    }
}

/// A database that does not answer is not one without templates or jobs.
#[test]
fn what_cannot_be_looked_up_is_not_said_to_be_gone() {
    let mut bench = Bench::new();
    changed(bench.approved("create_template", json!({"title": "Mine"})));
    let input = scheduled(&mut bench);
    changed(bench.approved("create_job", input));
    bench.app.stored.kept().broken = true;
    for (tool, input) in [
        ("list_templates", json!({})),
        ("get_template", json!({"template_id": "t1"})),
        ("edit_template", json!({"template_id": "t1", "title": "Other"})),
        ("create_template", json!({"title": "Other"})),
        ("list_jobs", json!({})),
        ("get_job", json!({"job_id": "j1"})),
        ("delete_job", json!({"job_id": "j1"})),
    ] {
        let reason = bench.prepare(tool, &input).err().or_else(|| bench.run(tool, input).err()).unwrap_or_else(|| panic!("{tool} worked"));
        assert_eq!(reason, "the database is broken", "{tool}");
    }
}

/// What the user changes while the write waits for the database is kept.
#[test]
fn a_template_changed_since_the_call_was_planned_is_left_alone() {
    let mut bench = Bench::new();
    changed(bench.approved("create_template", json!({"title": "Mine"})));
    for (tool, input) in [("edit_template", json!({"template_id": "t1", "title": "Other"})), ("delete_template", json!({"template_id": "t1"}))] {
        let ticket = bench.prepare(tool, &input).unwrap().ticket;
        let found = bench.found(tool, &input);
        let mut context = Context { app: &mut bench.app, seen: &mut bench.seen, registry: &bench.catalog.registry, found: &found };
        let Outcome::Stored(work) = (bench.catalog.get(tool).unwrap().run)(&mut context, &input, &ticket) else { panic!("{tool} is not written elsewhere") };
        bench.app.stored.kept().files.get_mut("t1").unwrap().template.description = format!("By the user, during {tool}");
        let executed = glib::MainContext::new().block_on(work(bench.app.stored.clone()));
        assert!(matches!(executed.execution, Execution::Stale(_)) && executed.changes.is_empty(), "{tool}: {executed:?}");
        assert_eq!(bench.app.stored.kept().files["t1"].template.title, "Mine");
    }
}

/// Through the window: the change is shown there, taken back, and refused while the user has the template open.
#[test]
fn a_template_is_changed_and_reverted_away_from_the_window() {
    let app = std::rc::Rc::new(std::cell::RefCell::new(Bench::new().app));
    let stored = app.borrow().stored.clone();
    let tools = {
        let app = app.clone();
        WindowTools::new(Box::new(move |errand: Errand| errand(&mut *app.borrow_mut())), stored.clone())
    };
    let main = glib::MainContext::new();
    let carry_out = |name: &str, input: Value| {
        let call = ToolCall { id: "1".into(), name: name.into(), input };
        let checked = main.block_on(tools.prepare(call.clone())).unwrap();
        changed(main.block_on(tools.execute(call, checked.prepared, None, akhsia_ai::agent::cancellation().1)))
    };
    carry_out("create_template", json!({"title": "Mine"}));
    let edited = carry_out("edit_template", json!({"template_id": "t1", "title": "Other"}));
    assert_eq!((stored.kept().files["t1"].template.title.as_str(), app.borrow().templates_shown), ("Other", 2));
    app.borrow_mut().open_templates.push(("t1".into(), "Other".into()));
    assert!(main.block_on(tools.revert(edited.clone()))[0].as_ref().unwrap_err().contains("open in the template editor"));
    app.borrow_mut().open_templates.clear();
    assert_eq!(main.block_on(tools.revert(edited)), [Ok(())]);
    assert_eq!((stored.kept().files["t1"].template.title.as_str(), app.borrow().templates_shown), ("Mine", 3));
}

fn scheduled(bench: &mut Bench) -> Value {
    bench.app.state.connection_profiles.push(connection("Warehouse"));
    let folder = std::env::temp_dir();
    bench.app.state.loaded_reports[0].file_path = Some(folder.join("orders.akh"));
    json!({"report_id": 1, "name": "Daily", "format": "csv", "schedule": {"kind": "cron_local", "expression": "0 7 * * *"}})
}

#[test]
fn jobs_are_only_made_and_run_for_reports_that_only_read() {
    let mut bench = Bench::new();
    let input = scheduled(&mut bench);
    bench.app.state.loaded_reports[0].report.safe_mode = false;
    assert!(refusal(&mut bench, "create_job", input.clone()).contains("flagged as unsafe"));
    bench.app.state.loaded_reports[0].report.safe_mode = true;
    let mut elsewhere = input.clone();
    elsewhere["file_name"] = json!("../out.csv");
    assert!(refusal(&mut bench, "create_job", elsewhere).contains("cannot name a folder"));
    let made = changed(bench.approved("create_job", input));
    assert_eq!(bench.app.stored.kept().saved_jobs["j1"].configuration["output"]["options"]["folder"], json!(std::env::temp_dir()));

    // The kept copy turns out to write: it is neither run nor switched on.
    changed(bench.approved("edit_job", json!({"job_id": "j1", "enabled": false})));
    bench.app.state.loaded_reports[0].report.queries[0].query_text = "delete from orders".into();
    bench.app.state.loaded_reports[0].report.queries[0].query_parts = QueryPart::from_query_text("delete from orders".into());
    assert!(refusal(&mut bench, "run_job", json!({"job_id": "j1"})).contains("not known to only read"));
    assert!(refusal(&mut bench, "edit_job", json!({"job_id": "j1", "enabled": true})).contains("not known to only read"));
    assert!(bench.app.stored.kept().queued.is_empty());
    drop(made);
}

#[test]
fn a_job_is_changed_deleted_and_restored_without_showing_folders() {
    let mut bench = Bench::new();
    let input = scheduled(&mut bench);
    let made = changed(bench.approved("create_job", input));
    bench.app.stored.kept().saved_jobs.get_mut("j1").unwrap().configuration["output"]["options"]["folder"] = json!("/home/sam/out");
    let Execution::Done { content, .. } = bench.approved("get_job", json!({"job_id": "j1"})).execution else { panic!() };
    assert!(content.contains("cron_local") && !content.contains("/home/sam"), "{content}");
    bench.app.stored.kept().saved_jobs.get_mut("j1").unwrap().configuration["output"]["options"]["folder"] = json!(std::env::temp_dir());
    let edited = changed(bench.approved("edit_job", json!({"job_id": "j1", "name": "Morning", "schedule": {"kind": "cron_local", "expression": "0 8 * * *"}})));
    assert_eq!(bench.app.stored.kept().saved_jobs["j1"].name, "Morning");
    reverted(&mut bench, &edited);
    assert_eq!(bench.app.stored.kept().saved_jobs["j1"].name, "Daily");
    let gone = changed(bench.approved("delete_job", json!({"job_id": "j1"})));
    assert!(bench.app.stored.kept().saved_jobs.is_empty());
    reverted(&mut bench, &gone);
    assert_eq!(bench.app.stored.kept().saved_jobs["j1"].name, "Daily");
    drop(made);
}

#[test]
fn every_tool_of_the_design_exists() {
    let design = "get_report create_report edit_report save_report list_queries get_query validate_query create_query edit_query delete_query \
        list_prompts create_prompt edit_prompt delete_prompt list_page_sets get_page_set get_widget_reference validate_page_set create_page_set edit_page_set delete_page_set add_widgets edit_widgets delete_widgets \
        get_result_columns inspect_redacted_page summarize_results read_results inspect_rendered_page run_report export_report \
        list_connections get_connection browse_database_schema test_connection create_connection edit_connection delete_connection \
        list_templates get_template create_template edit_template delete_template list_jobs get_job create_job edit_job delete_job run_job \
        list_setting_keys link_to_setting link_to_ai_tool link_to_screen get_settings edit_settings view_attached_image add_attached_image list_attached_images remove_attached_image test_add_attached_image";
    let catalog = catalog();
    let mut there: Vec<String> = catalog.registry.specs().iter().map(|spec| spec.name.to_string()).collect();
    let mut wanted: Vec<String> = design.split_whitespace().map(str::to_owned).collect();
    there.sort();
    wanted.sort();
    assert_eq!(there, wanted);
}

/// Which gate each tool that asks may go through. A new tool fails this until someone decides, and until then it is
/// asked about every time.
const GATED: [(&str, Option<Gate>); 38] = [
    ("add_attached_image", Some(Gate::PageLayout)),
    ("add_widgets", Some(Gate::PageLayout)),
    ("browse_database_schema", Some(Gate::InspectDatabase)),
    ("create_connection", None),
    ("create_job", None),
    ("create_page_set", Some(Gate::PageLayout)),
    ("create_prompt", Some(Gate::ReportEdits)),
    ("create_query", Some(Gate::QueryEdits)),
    ("create_report", None),
    ("create_template", None),
    ("delete_connection", None),
    ("delete_job", None),
    ("delete_page_set", Some(Gate::ReportEdits)),
    ("delete_prompt", Some(Gate::ReportEdits)),
    ("delete_query", Some(Gate::ReportEdits)),
    ("delete_template", None),
    ("delete_widgets", Some(Gate::PageLayout)),
    ("edit_connection", None),
    ("edit_job", None),
    ("edit_page_set", Some(Gate::PageLayout)),
    ("edit_prompt", Some(Gate::ReportEdits)),
    ("edit_query", Some(Gate::QueryEdits)),
    ("edit_report", Some(Gate::ReportEdits)),
    ("edit_settings", None),
    ("edit_template", Some(Gate::TemplateEdits)),
    ("edit_widgets", Some(Gate::PageLayout)),
    ("export_report", None),
    ("get_connection", None),
    ("get_job", Some(Gate::ReadJob)),
    ("get_settings", Some(Gate::ReadSettings)),
    ("inspect_rendered_page", Some(Gate::ViewData)),
    ("read_results", Some(Gate::ViewData)),
    ("remove_attached_image", Some(Gate::PageLayout)),
    ("run_job", None),
    ("run_report", Some(Gate::RunReport)),
    ("save_report", None),
    ("summarize_results", Some(Gate::ViewData)),
    ("test_connection", Some(Gate::TestConnection)),
];

/// A bench with a connection, a template and a job, and arguments that name things that exist.
fn permitting() -> (Bench, Value) {
    let mut bench = Bench::new();
    changed(bench.approved("create_template", json!({"title": "Mine"})));
    // Also adds the connection "Warehouse".
    let job = scheduled(&mut bench);
    changed(bench.approved("create_job", job));
    let query = bench.first_query();
    let everything = json!({"report_id": 1, "query_id": query, "template_id": "t1", "name": "Warehouse", "job_id": "j1", "keys": ["formats.numbers"]});
    (bench, everything)
}

fn offered(bench: &Bench, tool: &str, input: &Value) -> Option<Permission> {
    match bench.offer(tool, input) {
        Offer::Remember(permission) => Some(permission),
        Offer::Nothing | Offer::EditNewReport => None,
    }
}

#[test]
fn every_tool_that_asks_has_been_given_its_gate_or_none() {
    let (bench, input) = permitting();
    let mut gated: Vec<&str> = catalog().registry.specs().iter().filter(|spec| spec.gated).map(|spec| spec.name).collect();
    gated.sort_unstable();
    assert_eq!(gated, GATED.map(|(name, _)| name));
    for (tool, gate) in GATED {
        assert_eq!(offered(&bench, tool, &input).map(|permission| permission.gate), gate, "{tool}");
    }
    assert_eq!(bench.offer("create_report", &input), Offer::EditNewReport);
    assert_eq!(bench.offer("a_tool_of_tomorrow", &input), Offer::Nothing);
    // Each gate is for one kind of thing, named by its id.
    for (tool, thing) in [
        ("edit_report", Thing::Report(1)),
        ("run_report", Thing::Report(1)),
        ("edit_template", Thing::Template("t1".into())),
        ("test_connection", Thing::Connection(1)),
        ("browse_database_schema", Thing::Connection(1)),
        ("get_job", Thing::Job("j1".into())),
    ] {
        assert_eq!(offered(&bench, tool, &input).unwrap().subjects.iter().map(|subject| subject.thing.clone()).collect::<Vec<_>>(), [thing], "{tool}");
    }
}

#[test]
fn nothing_is_offered_for_what_does_not_exist() {
    let (bench, _) = permitting();
    let missing = json!({"report_id": 9, "template_id": "t9", "name": "Nowhere", "job_id": "j9", "keys": ["no.such.key"]});
    for (tool, _) in GATED {
        for input in [&missing, &json!({}), &json!({"report_id": "1", "keys": []}), &json!({"keys": [1]})] {
            assert_eq!(offered(&bench, tool, input), None, "{tool} {input}");
        }
    }
}

#[test]
fn a_query_that_leaves_the_reports_connection_is_always_asked_about() {
    let (mut bench, input) = permitting();
    let query = input["query_id"].clone();
    let mut other = connection("Other");
    other.id = 2;
    bench.app.state.connection_profiles.push(other);
    for tool in ["create_query", "edit_query"] {
        let mut call = json!({"report_id": 1, "sql": "select 1"});
        if tool == "edit_query" {
            call["query_id"] = query.clone();
        }
        assert!(offered(&bench, tool, &call).is_some(), "{tool}");
        call["connection"] = json!("Warehouse");
        assert!(offered(&bench, tool, &call).is_some(), "{tool}");
        for elsewhere in [json!("Other"), json!("Unknown"), json!(5)] {
            call["connection"] = elsewhere;
            assert_eq!(offered(&bench, tool, &call), None, "{tool} {call}");
        }
    }
    // The report now uses another connection than the query does.
    bench.app.state.loaded_reports[0].active_connection_name = Some("Other".into());
    assert_eq!(offered(&bench, "edit_query", &json!({"report_id": 1, "query_id": query, "sql": "select 1"})), None);
    assert!(offered(&bench, "edit_query", &json!({"report_id": 1, "query_id": query, "connection": "Other"})).is_some());
    assert_eq!(offered(&bench, "edit_query", &json!({"report_id": 1, "query_id": "no such query", "connection": "Other"})), None);
}

#[test]
fn a_connection_that_allows_writes_is_never_run_or_tested_through_a_gate() {
    let (mut bench, input) = permitting();
    let run = offered(&bench, "run_report", &input).unwrap();
    let test = offered(&bench, "test_connection", &input).unwrap();
    bench.app.state.connection_profiles[0].allow_writes = true;
    for (tool, held) in [("run_report", run), ("test_connection", test)] {
        assert_eq!(offered(&bench, tool, &input), None, "{tool}");
        assert_eq!(permissions::subject(&bench.app, &Found::default(), held.gate, &held.subjects[0].thing).ok(), None, "{tool}: an open gate closes");
    }
}

#[test]
fn a_database_is_inspected_through_a_gate_only_while_its_connection_stays_the_same() {
    let (mut bench, input) = permitting();
    let still_open = |bench: &Bench, held: &Permission| {
        permissions::subject(&bench.app, &Found::default(), held.gate, &held.subjects[0].thing).is_ok_and(|now| now.state == held.subjects[0].state)
    };
    // Reading the structure writes nothing, so a connection that allows writes can be remembered as well.
    bench.app.state.connection_profiles[0].allow_writes = true;
    let held = offered(&bench, "browse_database_schema", &input).unwrap();
    // Which tables are asked for makes no difference.
    let some = offered(&bench, "browse_database_schema", &json!({"name": "Warehouse", "tables": ["orders"]})).unwrap();
    assert!(held.same_as(&some) && still_open(&bench, &held));
    bench.app.state.connection_profiles[0].schemas_fetched = true;
    assert!(still_open(&bench, &held), "finding its schemas is no change");
    bench.app.state.connection_profiles[0].description = Some("moved".into());
    assert!(!still_open(&bench, &held));
    bench.app.state.connection_profiles.clear();
    assert!(!still_open(&bench, &held));
}

#[test]
fn what_running_would_do_is_part_of_a_run_gate() {
    type Edit = fn(&mut Bench);
    let changes: [(&str, Edit); 6] = [
        ("sql", |bench| bench.app.state.loaded_reports[0].report.queries[0].query_parts = QueryPart::from_query_text("select 2".into())),
        ("another query", |bench| {
            let mut second = bench.app.state.loaded_reports[0].report.queries[0].clone();
            second.query_uuid = ReportQuery::new_uuid();
            second.name = "More".into();
            bench.app.state.loaded_reports[0].report.queries.push(second);
        }),
        ("connection", |bench| bench.app.state.connection_profiles[0].description = Some("moved".into())),
        ("active connection", |bench| bench.app.state.loaded_reports[0].active_connection_name = Some("Warehouse".into())),
        ("schema", |bench| bench.app.state.loaded_reports[0].active_schema_name = Some("other".into())),
        ("prompt", |bench| {
            let prompt = serde_json::from_value(json!({"variable_name": "region", "prompt_message": "Region?", "data_type": {"kind": "string"}})).unwrap();
            bench.app.state.loaded_reports[0].report.prompts.push(prompt);
        }),
    ];
    for (what, change) in changes {
        let (mut bench, input) = permitting();
        let before = offered(&bench, "run_report", &input).unwrap();
        assert!(before.same_as(&offered(&bench, "run_report", &input).unwrap()));
        change(&mut bench);
        let after = permissions::subject(&bench.app, &Found::default(), Gate::RunReport, &Thing::Report(1)).ok();
        assert_ne!(after.map(|subject| subject.state), Some(before.subjects[0].state.clone()), "{what}");
    }
    // A report that may no longer be run has no gate at all.
    let (mut bench, input) = permitting();
    bench.app.state.loaded_reports[0].report.safe_mode = false;
    assert_eq!(offered(&bench, "run_report", &input), None);
}

#[test]
fn finding_a_connections_schemas_does_not_end_a_run_permission() {
    let (mut bench, input) = permitting();
    let before = offered(&bench, "run_report", &input).unwrap();
    // Schema discovery fills in a connection's schemas after the user has already allowed a run.
    bench.app.state.connection_profiles[0].schemas_fetched = true;
    bench.app.state.connection_profiles[0].schemas.push(serde_json::from_value(json!({"name": "public"})).unwrap());
    assert!(before.same_as(&offered(&bench, "run_report", &input).unwrap()), "the permission should still match");
}

#[test]
fn a_call_let_through_is_not_carried_out_once_it_needs_something_else() {
    let (bench, input) = permitting();
    let allowed = offered(&bench, "run_report", &input).unwrap();
    let app = std::rc::Rc::new(std::cell::RefCell::new(bench.app));
    let tools = {
        let app = app.clone();
        WindowTools::new(Box::new(move |errand: Errand| errand(&mut *app.borrow_mut())), Arc::new(FakeStored::default()))
    };
    let main = glib::MainContext::new();
    let call = ToolCall { id: "1".into(), name: "run_report".into(), input: json!({"report_id": 1}) };
    let checked = main.block_on(tools.prepare(call.clone())).unwrap();
    assert_eq!(checked.offer, Offer::Remember(allowed.clone()));
    app.borrow_mut().state.loaded_reports[0].report.queries[0].query_parts = QueryPart::from_query_text("select 2".into());
    // Even with a ticket for the changed report, what the gate was for is not what would run.
    let fresh = main.block_on(tools.prepare(call.clone())).unwrap();
    assert!(matches!(main.block_on(tools.execute(call.clone(), fresh.prepared.clone(), Some(allowed), akhsia_ai::agent::cancellation().1)).execution, Execution::Stale(_)));
    assert!(app.borrow().ran.is_empty());
    // A call that only reads is offered nothing, and carries no gate.
    let read = ToolCall { id: "2".into(), name: "get_report".into(), input: json!({"report_id": 1}) };
    assert_eq!(main.block_on(tools.prepare(read)).unwrap().offer, Offer::Nothing);
}

#[test]
fn the_request_to_browse_names_the_tables_asked_for() {
    let mut bench = Bench::new();
    bench.app.state.connection_profiles.push(connection("Warehouse"));
    let input = json!({"name": "Warehouse", "tables": ["orders", "people"]});
    let preview = bench.prepare("browse_database_schema", &input).unwrap().preview.expect("asks first");
    let said = format!("{:?}", preview.description);
    assert!(said.contains("orders") && said.contains("people") && said.contains("Warehouse"), "{said}");

    // The schema is named as well, for any kind of database.
    let mut odbc = connection("Server");
    odbc.connection_type = crate::state::ConnectionType::Odbc;
    bench.app.state.connection_profiles.push(odbc);
    let mut said = |input: Value| format!("{:?}", bench.prepare("browse_database_schema", &input).unwrap().preview.expect("asks first").description);
    let columns = said(json!({"name": "Server", "tables": ["orders"], "schema": "sales"}));
    assert!(columns.contains("orders") && columns.contains("sales") && columns.contains("Server"), "{columns}");
    let listed = said(json!({"name": "Server", "schema": " sales ", "offset": 500}));
    assert!(listed.contains("sales") && !listed.contains(" sales "), "{listed}");
    assert!(!said(json!({"name": "Server", "schema": ""})).contains("schema"));
    // Nothing is asked of the user for what cannot be done.
    assert!(bench.prepare("browse_database_schema", &json!({"name": "Server", "schema": "a\nb"})).is_err());
    assert!(bench.prepare("browse_database_schema", &json!({"name": "Server", "offset": -1})).is_err());
    assert!(bench.prepare("browse_database_schema", &json!({"name": "Server", "contains": "a\nb"})).is_err());
    assert!(bench.prepare("browse_database_schema", &json!({"name": "Server", "contains": "ord"})).unwrap().preview.is_some());
}


/// Puts an image in the chat's store, as if the user had attached it, and returns its id.
fn attach(bench: &mut Bench, name: &str) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    let image = crate::assistant::chat_images::ChatImage { id: id.clone(), conversation: String::from("c1"), name: name.to_owned(), source_file_hash: String::from("original"), width: 2, height: 3, created_ms: 0 };
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(2, 3, image::Rgba([10, 120, 200, 255]))).write_to(&mut png, image::ImageFormat::Png).unwrap();
    bench.app.chat_images.insert(id.clone(), (image, png.into_inner()));
    id
}

/// The attachment hash and the widget ids that a successful call reported.
fn reported(executed: &Executed) -> Value {
    let Execution::Done { content, .. } = &executed.execution else { panic!("{:?}", executed.execution) };
    serde_json::from_str(content).unwrap()
}

#[test]
fn an_attached_image_is_shown_to_the_assistant_and_put_into_a_page_set_as_an_embedded_picture() {
    let mut bench = Bench::new();
    let id = attach(&mut bench, "logo.png");
    let set = bench.run("list_page_sets", json!({"report_id": 1})).unwrap()["page_sets"][0]["page_set_id"].as_str().unwrap().to_owned();

    let Execution::Done { content, images } = bench.execute("view_attached_image", &json!({"attachment_id": id}), &Value::Null).execution else { panic!() };
    assert!(images[0].starts_with(b"\x89PNG") && content.contains("logo.png"), "{content}");

    let added = bench.approved("add_attached_image", json!({"report_id": 1, "attachment_id": id, "format": "webp_lossless", "width": 4, "height": 6}));
    let hash = reported(&added)["attachment_hash"].as_str().unwrap().to_owned();
    let changes = changed(added);
    let attachment = &bench.app.state.loaded_reports[0].report.attachments.attachments[&hash];
    assert_eq!((attachment.mime_type.as_str(), attachment.width, attachment.height), ("image/webp", Some(4), Some(6)));
    assert_eq!(attachment.source_file_hash.as_deref(), Some("original"), "the original file is recorded");

    let frame = json!({"x": {"value": 36, "unit": "pt"}, "y": {"value": 400, "unit": "pt"}, "width": {"value": 200, "unit": "pt"}, "height": {"value": 60, "unit": "pt"}});
    let config = json!({"source": {"source_type": "embedded", "attachment_hash": hash}, "fit_mode": "contain", "opacity_percent": 100, "background_color": "#ffffff"});
    changed(bench.approved("add_widgets", json!({"report_id": 1, "page_set_id": set, "widgets": [{"type": "image_frame", "frame": frame, "config": config}]})));

    reverted(&mut bench, &changes);
    assert!(!bench.app.state.loaded_reports[0].report.attachments.attachments.contains_key(&hash), "taking the addition back removes the picture");
}

#[test]
fn the_same_copy_is_refused_as_unchanged_and_another_size_is_kept_alongside() {
    let mut bench = Bench::new();
    let id = attach(&mut bench, "logo.png");
    let first = bench.approved("add_attached_image", json!({"report_id": 1, "attachment_id": id, "format": "as_is"}));
    let first_hash = reported(&first)["attachment_hash"].as_str().unwrap().to_owned();
    changed(first);
    let again = bench.prepare("add_attached_image", &json!({"report_id": 1, "attachment_id": id, "format": "as_is"}));
    assert!(again.unwrap_err().contains("Nothing was changed"), "an identical copy is not added again");
    let smaller = bench.approved("add_attached_image", json!({"report_id": 1, "attachment_id": id, "format": "webp_lossless", "width": 1, "height": 1}));
    assert!(!reported(&smaller)["replaced"].as_bool().unwrap());
    changed(smaller);
    let attachments = &bench.app.state.loaded_reports[0].report.attachments.attachments;
    assert!(attachments.contains_key(&first_hash) && attachments.len() == 2, "a copy at another size is kept alongside");
}

#[test]
fn a_copy_at_the_same_size_replaces_the_one_there_and_says_so() {
    let mut bench = Bench::new();
    let id = attach(&mut bench, "logo.png");
    let first = bench.approved("add_attached_image", json!({"report_id": 1, "attachment_id": id, "format": "as_is"}));
    let hash = reported(&first)["attachment_hash"].as_str().unwrap().to_owned();
    changed(first);
    let prepared = bench.prepare("add_attached_image", &json!({"report_id": 1, "attachment_id": id, "format": "webp_lossy", "quality": 60})).unwrap();
    let preview = format!("{:?}", prepared.preview);
    assert!(preview.contains("replaces"), "the approval says what is replaced: {preview}");
    let replaced = bench.approved("add_attached_image", json!({"report_id": 1, "attachment_id": id, "format": "webp_lossy", "quality": 60}));
    assert_eq!(reported(&replaced)["attachment_hash"].as_str().unwrap(), hash, "the same size keeps the same key");
    assert!(reported(&replaced)["replaced"].as_bool().unwrap());
    changed(replaced);
    assert_eq!(bench.app.state.loaded_reports[0].report.attachments.attachments[&hash].mime_type, "image/webp");
}

#[test]
fn a_picture_that_a_widget_uses_is_not_removed_until_the_widget_is_gone() {
    let mut bench = Bench::new();
    let id = attach(&mut bench, "logo.png");
    let set = bench.run("list_page_sets", json!({"report_id": 1})).unwrap()["page_sets"][0]["page_set_id"].as_str().unwrap().to_owned();
    let added = bench.approved("add_attached_image", json!({"report_id": 1, "attachment_id": id, "format": "as_is"}));
    let hash = reported(&added)["attachment_hash"].as_str().unwrap().to_owned();
    changed(added);
    let frame = json!({"x": {"value": 36, "unit": "pt"}, "y": {"value": 400, "unit": "pt"}, "width": {"value": 200, "unit": "pt"}, "height": {"value": 60, "unit": "pt"}});
    let config = json!({"source": {"source_type": "embedded", "attachment_hash": hash}, "fit_mode": "contain", "opacity_percent": 100, "background_color": "#ffffff"});
    let placed = bench.approved("add_widgets", json!({"report_id": 1, "page_set_id": set, "widgets": [{"type": "image_frame", "frame": frame, "config": config}]}));
    let widget = reported(&placed)["added_widget_ids"][0].as_str().unwrap().to_owned();
    changed(placed);

    let refused = bench.prepare("remove_attached_image", &json!({"report_id": 1, "attachment_hash": hash})).unwrap_err();
    assert!(refused.contains(&widget) && refused.contains("was refused") && refused.contains("not denied by the user"), "{refused}");
    assert!(refused.contains("Abandon"), "the remedies are given");

    changed(bench.approved("delete_widgets", json!({"report_id": 1, "page_set_id": set, "widget_ids": [widget]})));
    changed(bench.approved("remove_attached_image", json!({"report_id": 1, "attachment_hash": hash})));
    assert!(!bench.app.state.loaded_reports[0].report.attachments.attachments.contains_key(&hash));
}

#[test]
fn listing_pictures_shows_embedded_copies_and_their_uses_without_changing_anything() {
    let mut bench = Bench::new();
    let id = attach(&mut bench, "logo.png");
    let added = bench.approved("add_attached_image", json!({"report_id": 1, "attachment_id": id, "format": "as_is"}));
    let hash = reported(&added)["attachment_hash"].as_str().unwrap().to_owned();
    changed(added);
    let listed = bench.run("list_attached_images", json!({"report_id": 1})).unwrap();
    let picture = &listed["pictures"][0];
    assert_eq!((picture["source"].as_str(), picture["attachment_hash"].as_str()), (Some("embedded"), Some(hash.as_str())));
    assert_eq!((picture["width"].as_u64(), picture["source_file_known"].as_bool()), (Some(2), Some(true)));
    assert_eq!(picture["used_by"], json!([]), "nothing uses it yet");
}

#[test]
fn a_copy_is_sized_on_request_and_its_size_is_checked_without_adding_it() {
    let mut bench = Bench::new();
    let id = attach(&mut bench, "logo.png");
    let sized = bench.run("test_add_attached_image", json!({"attachment_id": id, "format": "webp_lossy", "width": 4})).unwrap();
    assert_eq!((sized["width"].as_u64(), sized["height"].as_u64()), (Some(4), Some(6)), "one side alone keeps the aspect ratio");
    assert_eq!(sized["before_bytes"].as_u64(), Some(bench.app.chat_images[&id].1.len() as u64));
    assert!(bench.app.state.loaded_reports[0].report.attachments.attachments.is_empty(), "nothing is added by testing");
    assert!(bench.run("test_add_attached_image", json!({"attachment_id": id, "format": "as_is", "width": 4})).is_err());
    assert!(bench.run("test_add_attached_image", json!({"attachment_id": id, "format": "webp_lossless", "quality": 90})).is_err(), "a quality is only for lossy");
    assert!(bench.run("test_add_attached_image", json!({"attachment_id": id, "format": "webp_lossy", "quality": 0})).is_err());
    assert!(bench.run("test_add_attached_image", json!({"attachment_id": id, "format": "gif"})).is_err());
    assert!(bench.run("test_add_attached_image", json!({"attachment_id": id, "format": "webp_lossless", "width": 4000, "height": 2200})).is_err(), "more than 4K pixels");
}

#[test]
fn an_image_that_is_not_in_the_chat_is_refused() {
    let mut bench = Bench::new();
    assert!(bench.run("view_attached_image", json!({"attachment_id": "../application.sqlite"})).is_err());
    assert!(bench.run("view_attached_image", json!({"attachment_id": uuid::Uuid::new_v4().to_string()})).is_err());
    assert!(bench.prepare("add_attached_image", &json!({"report_id": 1, "attachment_id": "missing", "format": "as_is"})).is_err());
}
