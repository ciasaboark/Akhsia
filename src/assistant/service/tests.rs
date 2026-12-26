use std::cell::Cell;

use akhsia_ai::error::ErrorKind;
use akhsia_ai::scripted::ScriptedProvider;

use super::*;

fn with_service(providers: ProviderFactory, test: impl FnOnce(&AssistantService)) {
    let directory = std::env::temp_dir().join(format!("akhsia-assistant-service-{}", uuid::Uuid::new_v4()));
    let service = AssistantService::for_test(&directory, providers);
    test(&service);
    drop(service);
    std::fs::remove_dir_all(directory).unwrap();
}

fn scripted() -> ProviderFactory {
    Arc::new(|connection, secret| {
        if connection.kind == ConnectionKind::Claude && secret.expose() != "good" {
            Box::new(akhsia_ai::providers::claude::Claude::new(Some("http://127.0.0.1:1"), secret))
        } else {
            Box::new(ScriptedProvider::new(Vec::new()))
        }
    })
}

#[test]
fn checking_a_connection_records_what_it_found() {
    with_service(scripted(), |service| {
        let claude = Connection::new("a", ConnectionKind::Claude, "");
        let secrets = StoredSecrets { api_key: Secret::new("bad"), ..StoredSecrets::default() };
        service.block(service.save_connection(&claude, Some(&secrets))).unwrap();
        assert_eq!(service.status("a"), Status::Unknown);
        let context = glib::MainContext::new();
        context.block_on(service.check("a".into()));
        assert!(matches!(service.status("a"), Status::Problem { kind: ErrorKind::Unreachable, .. }));

        let secrets = StoredSecrets { api_key: Secret::new("good"), ..StoredSecrets::default() };
        service.block(service.save_connection(&claude, Some(&secrets))).unwrap();
        assert_eq!(service.status("a"), Status::Unknown, "a changed connection is not known to work");
        context.block_on(service.check("a".into()));
        assert_eq!(service.status("a"), Status::Ready);
        assert!(!service.connection("a").unwrap().models.is_empty());
    });
}

#[test]
fn listeners_hear_of_changes_until_they_are_dropped() {
    with_service(scripted(), |service| {
        let heard = Rc::new(Cell::new(0));
        let listener: Rc<dyn Fn()> = {
            let heard = heard.clone();
            Rc::new(move || heard.set(heard.get() + 1))
        };
        service.listen(&listener);
        service.update_preferences(|preferences| preferences.enabled = true).unwrap();
        assert_eq!(heard.get(), 1);
        drop(listener);
        service.update_preferences(|preferences| preferences.enabled = false).unwrap();
        assert_eq!(heard.get(), 1);
    });
}

#[test]
fn an_optional_token_is_kept_for_ollama_and_openai_compatible_servers() {
    with_service(scripted(), |service| {
        let home = Connection::new("a", ConnectionKind::Ollama, "Home");
        service.block(service.save_connection(&home, Some(&StoredSecrets { api_key: Secret::new("ollama-token"), ..StoredSecrets::default() }))).unwrap();
        let lab = Connection { base_url: Some("http://10.0.0.5:8000/v1".into()), ..Connection::new("b", ConnectionKind::OpenAiCompatible, "Lab") };
        service.block(service.save_connection(&lab, None)).unwrap();
        assert_eq!(service.block(service.secrets("a")).unwrap().api_key.expose(), "ollama-token");
        assert!(service.block(service.secrets("b")).unwrap().api_key.is_empty(), "no token was given");
        // A later save without secrets leaves the token as it was.
        service.block(service.save_connection(&home, None)).unwrap();
        assert_eq!(service.block(service.secrets("a")).unwrap().api_key.expose(), "ollama-token");
    });
}

#[test]
fn removing_the_preferred_connection_forgets_the_preference() {
    with_service(scripted(), |service| {
        service.block(service.save_connection(&Connection::new("a", ConnectionKind::Ollama, "Home"), None)).unwrap();
        service.update_preferences(|preferences| preferences.preferred_connection = Some("a".into())).unwrap();
        service.block(service.remove_connection("a")).unwrap();
        assert_eq!(service.preferences().preferred_connection, None);
    });
}

/// A token endpoint on this computer that gives one answer to each request.
fn token_server(answers: Vec<(u16, &'static str)>) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for (status, body) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 4096]).unwrap();
            write!(stream, "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    url
}

#[test]
fn an_old_access_token_is_refreshed_once_and_an_ended_sign_in_is_forgotten() {
    with_service(scripted(), |service| {
        let mut service = service.clone();
        let url = token_server(vec![
            (200, r#"{"access_token":"new-access","refresh_token":"new-refresh","expires_in":3600}"#),
            (400, r#"{"error":"invalid_grant"}"#),
        ]);
        service.sign_in_at(akhsia_ai::signin::Endpoints { token: url, ..akhsia_ai::signin::Endpoints::default() });
        let connection = Connection::new("s", ConnectionKind::OpenAiSignIn, "");
        let mut secrets = StoredSecrets {
            access_token: Secret::new("old-access"),
            refresh_token: Secret::new("old-refresh"),
            expires_at: Some(now_seconds() - 1),
            client_id: Some("app-1".into()),
            ..StoredSecrets::default()
        };
        service.block(service.save_connection(&connection, Some(&secrets))).unwrap();
        for _ in 0..2 {
            service.block(service.access().provider(connection.clone())).map(drop).unwrap();
        }
        assert_eq!(service.block(service.secrets("s")).unwrap().refresh_token.expose(), "new-refresh");

        secrets.expires_at = Some(0);
        service.block(service.save_connection(&connection, Some(&secrets))).unwrap();
        let error = service.block(service.access().provider(connection.clone())).map(drop).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Authentication);
        let left = service.block(service.secrets("s")).unwrap();
        assert!(left.access_token.is_empty() && left.refresh_token.is_empty());
        assert_eq!(left.client_id.as_deref(), Some("app-1"));
        let host = service.block(async { service.database().lock().await.ai_host_id().await }).unwrap();
        assert_eq!(service.block(async { service.database().lock().await.ai_host_id().await }).unwrap(), host);
    });
}

/// Nothing the windows ask for waits while something else keeps the database, and nothing is lost.
#[test]
fn a_busy_database_holds_nothing_up() {
    with_service(scripted(), |service| {
        service.block(service.save_connection(&Connection::new("a", ConnectionKind::Ollama, "Home"), None)).unwrap();
        let held = service.block(service.database().lock_owned());
        let started = std::time::Instant::now();
        for limit in 1..=20 {
            service.update_preferences(|preferences| preferences.calls.per_turn = limit).unwrap();
        }
        assert_eq!(service.preferences().calls.per_turn, 20);
        assert_eq!(service.connections().len(), 1);
        assert_eq!(service.last_known_usage("a"), TokenTotals::default());
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(!service.queue().finish(service.runtime(), Duration::from_millis(50)), "it is still waiting for the database");
        drop(held);
        service.finish_writing();
        let saved = service.block(async { service.database().lock().await.ai_preferences().await }).unwrap();
        assert_eq!(saved.calls.per_turn, 20, "the last one asked for");
    });
}

/// The answer to an old check is not kept for a connection that was changed meanwhile.
#[test]
fn models_are_only_learned_for_the_connection_that_was_asked() {
    with_service(scripted(), |service| {
        let old = Connection::new("a", ConnectionKind::Ollama, "Home");
        service.block(service.save_connection(&old, None)).unwrap();
        let new = Connection { base_url: Some("http://10.0.0.5:1".into()), ..old.clone() };
        service.block(service.save_connection_with(&new, None, Some(vec![ModelInfo::named("new")]))).unwrap();
        assert!(!service.block(service.learn_models(&old, vec![ModelInfo::named("old")])).unwrap());
        assert_eq!(service.connection("a").unwrap().models, [ModelInfo::named("new")]);
    });
}

/// Settings that could not be read are not overwritten with the defaults.
#[test]
fn settings_that_were_not_read_are_left_alone() {
    let directory = std::env::temp_dir().join(format!("akhsia-assistant-service-{}", uuid::Uuid::new_v4()));
    let service = AssistantService::for_test(&directory, scripted());
    service.update_preferences(|preferences| preferences.enabled = true).unwrap();
    service.finish_writing();
    *service.shared.setup.borrow_mut() = None;
    let context = glib::MainContext::new();
    context
        .with_thread_default(|| {
            assert!(!service.preferences().enabled);
            assert!(service.update_preferences(|preferences| preferences.show_timestamps = true).is_err());
            // It is read again for the next time.
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while !service.preferences().enabled {
                assert!(std::time::Instant::now() < deadline);
                context.iteration(false);
            }
        })
        .unwrap();
    assert!(!service.preferences().show_timestamps);
    drop(service);
    std::fs::remove_dir_all(directory).unwrap();
}
