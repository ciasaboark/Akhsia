//! Integration regressions for real SQLite execution, safety preflight, and exported output.
use super::*;
use crate::state::{ConnectionFieldValue, ConnectionType, QueryPart};

/// Schema overrides use live enabled identities; aliases are labels and cannot become SQL names.
#[test]
fn schema_overrides_preserve_defaults_and_reject_stale_choices() {
    let directory =
        std::env::temp_dir().join(format!("akhsia-schema-options-{}", uuid::Uuid::new_v4()));
    let (path, mut profile) = fixture(&directory);
    let mut report = crate::report_storage::import_report(&path).unwrap();
    report.selected_schema = Some("frozen_default".into());
    apply_schema_override(&mut report, None, &[]).unwrap();
    assert_eq!(
        report.selected_schema.as_deref(),
        Some("frozen_default"),
        "Old schedules must retain the frozen selection without requiring a new override"
    );
    // A SQLite profile has no schema picker and must not accept a persisted override.
    assert!(apply_schema_override(&mut report, Some("tenant_one"), &[profile.clone()]).is_err());
    profile.connection_type = ConnectionType::Odbc;
    profile.supports_schemas = true;
    profile.schemas = vec![crate::state::ConnectionSchema {
        name: "tenant_one".into(),
        enabled: true,
        source: Default::default(),
        alias: Some("Friendly tenant".into()),
    }];
    apply_schema_override(&mut report, Some("tenant_one"), &[profile.clone()]).unwrap();
    assert_eq!(report.selected_schema.as_deref(), Some("tenant_one"));
    assert!(
        apply_schema_override(&mut report, Some("Friendly tenant"), &[profile.clone()]).is_err()
    );
    // Disabled/deleted schemas and deleted connections can change after Save.
    // The runtime check must reject these before any database query is dispatched.
    profile.schemas[0].enabled = false;
    assert!(apply_schema_override(&mut report, Some("tenant_one"), &[profile.clone()]).is_err());
    profile.schemas.clear();
    assert!(apply_schema_override(&mut report, Some("tenant_one"), &[profile]).is_err());
    assert!(apply_schema_override(&mut report, Some("tenant_one"), &[]).is_err());
    std::fs::remove_dir_all(directory).unwrap();
}

/// Creates real data and a frozen report, touching only this test's temporary directory.
fn fixture(directory: &Path) -> (PathBuf, ConnectionProfile) {
    std::fs::create_dir_all(directory).unwrap();
    let database = directory.join("customers.sqlite");
    let connection = rusqlite::Connection::open(&database).unwrap();
    connection.execute_batch("CREATE TABLE customers(id INTEGER, name TEXT); INSERT INTO customers VALUES(1, 'Zoë');").unwrap();
    drop(connection);
    let profile = ConnectionProfile {
        id: 1,
        name: "Reporting".into(),
        description: None,
        connection_type: ConnectionType::Sqlite,
        driver_name: "SQLite".into(),
        fields: vec![ConnectionFieldValue {
            key: "database_file".into(),
            label: "Database File".into(),
            value: database.to_string_lossy().into_owned(),
            required: true,
            mask_in_ui: false,
            exclude_from_export: false,
        }],
        allow_writes: false,
        supports_schemas: false,
        schemas: Vec::new(),
        schemas_fetched: false,
    };
    let mut report = crate::report_storage::import_report(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/report_file_v5_page_layout.akh"),
    )
    .unwrap();
    report.queries.truncate(1);
    let query = &mut report.queries[0];
    query.sql_variant = "SQLite".into();
    query.query_text = "SELECT id, name FROM customers".into();
    query.query_parts = QueryPart::from_query_text(query.query_text.clone());
    query.connection_name = Some(profile.name.clone());
    report.prompts.clear();
    report.connection_name = Some(profile.name.clone());
    let path = directory.join("frozen.akh");
    crate::report_storage::save_report(&path, &report, None).unwrap();
    (path, profile)
}

/// Real queries preserve Unicode and honor edited managed connections without replacing snapshots.
#[test]
fn executes_safe_report_and_uses_current_connection_settings() {
    let directory = std::env::temp_dir().join(format!("akhsia-runner-{}", uuid::Uuid::new_v4()));
    let (path, mut profile) = fixture(&directory);
    let mut configuration = super::super::configuration::test_configuration(directory.clone());
    let outputs = execute(
        prepare(&path, configuration.clone(), 1700000000, &[profile.clone()]).unwrap(),
        RunControl::default(),
    )
    .unwrap();
    assert!(
        std::fs::read_to_string(&outputs[0])
            .unwrap()
            .contains("Zoë")
    );
    let replacement = directory.join("replacement.sqlite");
    rusqlite::Connection::open(&replacement).unwrap().execute_batch("CREATE TABLE customers(id INTEGER, name TEXT); INSERT INTO customers VALUES(2, 'Changed at runtime');").unwrap();
    profile.fields[0].value = replacement.to_string_lossy().into_owned();
    let mut options = configuration.output.file_options().unwrap();
    options.filename = "runtime.csv".into();
    configuration.output = super::super::outputs::OutputDefinition::file(options);
    let outputs = execute(
        prepare(&path, configuration.clone(), 1700000000, &[profile.clone()]).unwrap(),
        RunControl::default(),
    )
    .unwrap();
    assert!(
        std::fs::read_to_string(&outputs[0])
            .unwrap()
            .contains("Changed at runtime")
    );
    let mut options = configuration.output.file_options().unwrap();
    options.export = ScheduledExport::Xlsx;
    options.filename = "report.xlsx".into();
    configuration.output = super::super::outputs::OutputDefinition::file(options);
    let outputs = execute(
        prepare(&path, configuration, 1700000000, &[profile]).unwrap(),
        RunControl::default(),
    )
    .unwrap();
    assert!(std::fs::read(&outputs[0]).unwrap().starts_with(b"PK"));
    std::fs::remove_dir_all(directory).unwrap();
}

/// A later unsafe query must reject the entire report before any connection/query dispatch.
#[test]
fn all_query_preflight_missing_connections_and_cancellation() {
    let directory =
        std::env::temp_dir().join(format!("akhsia-runner-safety-{}", uuid::Uuid::new_v4()));
    let (path, profile) = fixture(&directory);
    let configuration = super::super::configuration::test_configuration(directory.clone());
    let prepared = prepare(&path, configuration.clone(), 1700000000, &[profile.clone()]).unwrap();
    let control = RunControl::default();
    control.cancel();
    assert!(execute(prepared, control).is_err());
    assert!(!directory.join("report.csv").exists());
    assert!(prepare(&path, configuration.clone(), 1700000000, &[]).is_err());
    let mut report = crate::report_storage::import_report(&path).unwrap();
    let mut unsafe_query = report.queries[0].clone();
    unsafe_query.query_uuid = uuid::Uuid::new_v4();
    unsafe_query.name = "Unsafe".into();
    unsafe_query.query_text = "DELETE FROM customers".into();
    unsafe_query.query_parts = QueryPart::from_query_text(unsafe_query.query_text.clone());
    report.queries.push(unsafe_query);
    crate::report_storage::save_report(&path, &report, None).unwrap();
    assert!(prepare(&path, configuration, 1700000000, &[profile]).is_err());
    let connection = rusqlite::Connection::open(directory.join("customers.sqlite")).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT COUNT(*) FROM customers", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
    drop(connection);
    std::fs::remove_dir_all(directory).unwrap();
}

/// Unreferenced prompt definitions must not require scheduled values.
#[test]
fn unused_required_prompt_does_not_block_scheduled_execution() {
    let directory =
        std::env::temp_dir().join(format!("akhsia-unused-prompt-{}", uuid::Uuid::new_v4()));
    let (path, profile) = fixture(&directory);
    let mut report = crate::report_storage::import_report(&path).unwrap();
    // Reports can retain unused definitions after their queries are edited.
    // The interactive runner omits them; scheduling must use the same filter.
    report.prompts.push(crate::state::ReportPrompt {
        variable_name: "unused_required".into(),
        prompt_message: "Unused".into(),
        help_text: None,
        data_type: crate::state::PromptDataType::String(crate::state::PromptStringConfig {
            min_length: Some(5),
            ..Default::default()
        }),
    });
    crate::report_storage::save_report(&path, &report, None).unwrap();
    let prepared = prepare(
        &path,
        super::super::configuration::test_configuration(directory.clone()),
        1700000000,
        &[profile],
    )
    .unwrap();
    assert!(
        !prepared.values.contains_key("unused_required"),
        "Unused prompt must not be resolved or audited"
    );
    assert_eq!(execute(prepared, RunControl::default()).unwrap().len(), 1);
    std::fs::remove_dir_all(directory).unwrap();
}

/// Cancelling an already dispatched query must stop the run without publishing an export.
#[test]
fn cancellation_during_query_does_not_publish_output() {
    let directory =
        std::env::temp_dir().join(format!("akhsia-runner-cancel-{}", uuid::Uuid::new_v4()));
    let (path, profile) = fixture(&directory);
    let mut report = crate::report_storage::import_report(&path).unwrap();
    // This read-only aggregate deliberately keeps SQLite busy long enough to
    // cancel after dispatch. A tiny query could finish before cancellation and
    // would only retest the already-covered pre-execution cancellation path.
    let query = &mut report.queries[0];
    query.query_text = "WITH RECURSIVE numbers(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM numbers WHERE n < 100000000) SELECT SUM(n) FROM numbers".into();
    query.query_parts = QueryPart::from_query_text(query.query_text.clone());
    crate::report_storage::save_report(&path, &report, None).unwrap();
    let configuration = super::super::configuration::test_configuration(directory.clone());
    let prepared = prepare(&path, configuration, 1700000000, &[profile]).unwrap();
    let control = RunControl::default();
    let worker_control = control.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        sender.send(execute(prepared, worker_control)).unwrap();
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while control.query.lock().unwrap().is_none() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let dispatched = control.query.lock().unwrap().is_some();
    control.cancel();
    // Wait for the real execution path to acknowledge cancellation, not merely
    // for the control flag to change. No final or staging file may survive it.
    let result = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("Dispatched SQLite query must acknowledge cancellation promptly");
    worker.join().unwrap();
    assert!(
        dispatched,
        "Cancellation must occur after a query was dispatched"
    );
    assert!(result.is_err(), "Cancelled run must not report success");
    assert!(!directory.join("report.csv").exists());
    assert!(!std::fs::read_dir(&directory).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".akhsia-export-")
    }));
    std::fs::remove_dir_all(directory).unwrap();
}

/// Generates reproducible real-app UAT inputs only when explicitly invoked with a /tmp path.
#[test]
#[ignore = "Manual UAT fixture generator; requires AKHSIA_SCHEDULER_UAT_DIR"]
fn generate_scheduler_uat_inputs() {
    let directory = PathBuf::from(
        std::env::var_os("AKHSIA_SCHEDULER_UAT_DIR").expect("Set the UAT output directory"),
    );
    assert!(
        directory.is_absolute() && directory.starts_with("/tmp/"),
        "UAT fixtures must remain under /tmp"
    );
    let (safe, profile) = fixture(&directory);
    std::fs::write(
        directory.join("profiles.json"),
        serde_json::to_vec_pretty(&vec![profile]).unwrap(),
    )
    .unwrap();
    let mut unsafe_report = crate::report_storage::import_report(&safe).unwrap();
    let mut query = unsafe_report.queries[0].clone();
    query.name = "Unsafe".into();
    query.query_uuid = uuid::Uuid::new_v4();
    query.query_text = "DELETE FROM customers".into();
    query.query_parts = QueryPart::from_query_text(query.query_text.clone());
    unsafe_report.queries.push(query);
    crate::report_storage::save_report(&directory.join("unsafe.akh"), &unsafe_report, None)
        .unwrap();
    let mut prompt_report = crate::report_storage::import_report(&safe).unwrap();
    prompt_report.prompts = vec![crate::state::ReportPrompt {
        variable_name: "run_date".into(),
        prompt_message: "Run Date".into(),
        help_text: None,
        data_type: crate::state::PromptDataType::Date(crate::state::PromptDateConfig {
            default_kind: crate::state::PromptDateDefaultKind::Today,
            default_value: None,
            date_format: "YYYY-MM-DD".into(),
            ..crate::state::PromptDateConfig::default()
        }),
    }];
    prompt_report.queries[0].query_parts = vec![
        QueryPart::Text {
            value: "SELECT ".into(),
        },
        QueryPart::Prompt {
            variable_name: "run_date".into(),
        },
        QueryPart::Text {
            value: " AS run_date".into(),
        },
    ];
    prompt_report.queries[0].query_text = QueryPart::render(&prompt_report.queries[0].query_parts);
    crate::report_storage::save_report(&directory.join("prompt.akh"), &prompt_report, None)
        .unwrap();
}
