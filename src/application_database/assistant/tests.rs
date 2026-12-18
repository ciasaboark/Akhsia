use super::*;

fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

/// Runs against a database of its own, which is removed afterwards.
fn with_database(test: impl AsyncFnOnce(&ApplicationDatabase)) {
    let directory = std::env::temp_dir().join(format!("akhsia-assistant-{}", uuid::Uuid::new_v4()));
    let runtime = relm4::tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let database = ApplicationDatabase::open(&directory).await.unwrap();
        test(&database).await;
        database.connection().clone().close().await.unwrap();
    });
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_assistant_is_off_until_turned_on() {
    with_database(async |database| {
        let mut preferences = database.ai_preferences().await.unwrap();
        assert!(!preferences.enabled);
        assert_eq!(preferences.calls, CallLimits { per_turn: 50, per_tool: 10 });
        preferences.enabled = true;
        preferences.tools.0.insert("read_results".into(), true);
        database.save_ai_preferences(&preferences).await.unwrap();
        assert_eq!(database.ai_preferences().await.unwrap(), preferences);
    });
}

/// Azure resources keep their deployments, and several may be set up, each under its own name, as the other kinds
/// that allow several do; a name used twice is refused.
#[test]
fn azure_resources_keep_their_deployments_and_may_be_several() {
    with_database(async |database| {
        let deployments = vec![Deployment { name: "prod-mini".into(), model: "gpt-5-mini".into() }, Deployment { name: "plain".into(), model: "gpt-4o".into() }];
        let prod = Connection { base_url: Some("https://acme.openai.azure.com".into()), deployments: deployments.clone(), ..Connection::new("a", ConnectionKind::AzureOpenAi, "Prod") };
        let secrets = StoredSecrets { api_key: Secret::new("azure-key"), ..StoredSecrets::default() };
        database.save_ai_connection(&prod, Some(&secrets), 1).await.unwrap();
        let other = Connection { base_url: Some("https://other.openai.azure.com".into()), deployments: deployments.clone(), ..Connection::new("b", ConnectionKind::AzureOpenAi, "Test") };
        database.save_ai_connection(&other, Some(&secrets), 2).await.unwrap();
        let twin = Connection { base_url: Some("https://third.openai.azure.com".into()), deployments, ..Connection::new("c", ConnectionKind::AzureOpenAi, "prod") };
        assert!(database.save_ai_connection(&twin, Some(&secrets), 3).await.is_err(), "a name used twice is refused");

        let stored = database.ai_connections().await.unwrap();
        assert_eq!(stored.len(), 2);
        assert_eq!(stored[0].connection, prod, "the deployments come back as they were saved");
        assert_eq!(database.ai_secrets("a").await.unwrap().api_key.expose(), "azure-key");

        // Changing the deployments is saved, and nothing else changes.
        let mut renamed = prod.clone();
        renamed.deployments.pop();
        database.save_ai_connection(&renamed, None, 4).await.unwrap();
        assert_eq!(database.ai_connections().await.unwrap()[0].connection.deployments.len(), 1);
        assert_eq!(database.ai_secrets("a").await.unwrap().api_key.expose(), "azure-key");
    });
}

#[test]
fn connections_keep_their_settings_and_secrets_go_with_them() {
    with_database(async |database| {
        let mut claude = Connection::new("a", ConnectionKind::Claude, "");
        claude.limits.daily = Some(1000);
        claude.defaults.reasoning = Some(ReasoningLevel::High);
        let secrets = StoredSecrets { api_key: Secret::new("key-value"), ..StoredSecrets::default() };
        database.save_ai_connection(&claude, Some(&secrets), 1).await.unwrap();
        assert!(database.save_ai_connection(&Connection::new("b", ConnectionKind::Claude, ""), None, 2).await.is_err());
        for (id, name) in [("c", "Home"), ("d", "Work")] {
            database.save_ai_connection(&Connection::new(id, ConnectionKind::Ollama, name), None, 3).await.unwrap();
        }
        assert!(database.save_ai_connection(&Connection::new("e", ConnectionKind::Ollama, "home"), None, 4).await.is_err());
        // OpenAI Compatible servers may also be several, each under its own name, and apart from Ollama's names.
        for (id, name) in [("f", "Lab"), ("g", "Cloud")] {
            let server = Connection { base_url: Some("http://10.0.0.5:8000/v1".into()), ..Connection::new(id, ConnectionKind::OpenAiCompatible, name) };
            database.save_ai_connection(&server, None, 4).await.unwrap();
        }
        let twin = Connection { base_url: Some("http://10.0.0.6/v1".into()), ..Connection::new("h", ConnectionKind::OpenAiCompatible, "lab") };
        assert!(database.save_ai_connection(&twin, None, 4).await.is_err());
        let ollama_lab = Connection::new("i", ConnectionKind::Ollama, "Lab");
        database.save_ai_connection(&ollama_lab, None, 4).await.unwrap();

        // Saving again without secrets keeps them.
        claude.defaults.show_thinking = true;
        database.save_ai_connection(&claude, None, 5).await.unwrap();
        database.set_ai_models("a", &[ModelInfo::named("m")]).await.unwrap();
        let stored = database.ai_connections().await.unwrap();
        assert_eq!(stored.len(), 6);
        assert_eq!(stored[0].connection, claude);
        assert_eq!(stored[0].models[0].id, "m");
        assert_eq!(database.ai_secrets("a").await.unwrap(), secrets);

        database.delete_ai_connection("a").await.unwrap();
        assert_eq!(database.ai_secrets("a").await.unwrap(), StoredSecrets::default());
    });
}

#[test]
fn usage_adds_up_by_day_and_month() {
    with_database(async |database| {
        let usage = Usage { input: 10, output: 5, cache_read: 3, cache_write: 2 };
        for (when, kind) in [
            (day(2026, 11, 30), UsageKind::Chat),
            (day(2026, 12, 1), UsageKind::Chat),
            (day(2026, 12, 3), UsageKind::Chat),
            (day(2026, 12, 3), UsageKind::Chat),
            (day(2026, 12, 3), UsageKind::ReportEdit),
        ] {
            database.add_ai_usage("a", when, kind, usage).await.unwrap();
        }
        let totals = database.ai_usage_totals("a", day(2026, 12, 3)).await.unwrap();
        assert_eq!(totals, TokenTotals { today: 60, this_month: 80 });
        assert_eq!(database.ai_usage_totals("other", day(2026, 12, 3)).await.unwrap(), TokenTotals::default());
        let days = database.ai_usage_days("a", day(2026, 12, 2)).await.unwrap();
        assert_eq!(days.len(), 2);
        assert_eq!(days[0], DayUsage { day: day(2026, 12, 3), kind: UsageKind::Chat, tokens: 40 });
    });
}

#[test]
fn the_audit_log_is_filtered_pruned_and_cleared() {
    with_database(async |database| {
        let today = day(2026, 12, 3);
        let now = today.and_time(chrono::NaiveTime::MIN).and_utc().timestamp_millis();
        let entry = |at: i64, event: &str, content: &str| AuditEntry {
            at,
            event: event.into(),
            content: content.into(),
            conversation: "c".into(),
            ..AuditEntry::default()
        };
        let long_ago = now - 100 * 86_400_000;
        database.add_ai_audit(&entry(long_ago, "user", "old")).await.unwrap();
        database.add_ai_audit(&entry(now - 80 * 86_400_000, "user", "Recent Sales")).await.unwrap();
        database.add_ai_audit(&entry(now, "assistant", "100% done")).await.unwrap();
        database.add_ai_usage("a", day(2026, 5, 1), UsageKind::Chat, Usage::default()).await.unwrap();
        database.prune_ai(now, today).await.unwrap();
        let all = database.ai_audit(&AuditFilter { limit: 10, ..AuditFilter::default() }).await.unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].content, "100% done");
        assert!(database.ai_usage_days("a", day(2026, 1, 1)).await.unwrap().is_empty());
        let found = database
            .ai_audit(&AuditFilter { search: "sales".into(), event: Some("user".into()), limit: 10, ..AuditFilter::default() })
            .await
            .unwrap();
        assert_eq!(found.len(), 1);
        database.clear_ai_audit().await.unwrap();
        assert!(database.ai_audit(&AuditFilter { limit: 10, ..AuditFilter::default() }).await.unwrap().is_empty());
    });
}

#[cfg(unix)]
#[test]
fn the_database_is_readable_by_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    with_database(async |database| {
        let mode = std::fs::metadata(database.directory.join("application.sqlite")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    });
}
