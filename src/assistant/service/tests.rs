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
        service.save_connection(&claude, Some(&secrets)).unwrap();
        assert_eq!(service.status("a"), Status::Unknown);
        let context = glib::MainContext::new();
        context.block_on(service.check("a".into()));
        assert!(matches!(service.status("a"), Status::Problem { kind: ErrorKind::Unreachable, .. }));

        let secrets = StoredSecrets { api_key: Secret::new("good"), ..StoredSecrets::default() };
        service.save_connection(&claude, Some(&secrets)).unwrap();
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
fn removing_the_preferred_connection_forgets_the_preference() {
    with_service(scripted(), |service| {
        service.save_connection(&Connection::new("a", ConnectionKind::Ollama, "Home"), None).unwrap();
        service.update_preferences(|preferences| preferences.preferred_connection = Some("a".into())).unwrap();
        service.remove_connection("a").unwrap();
        assert_eq!(service.preferences().preferred_connection, None);
    });
}
