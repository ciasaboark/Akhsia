//! The assistant's connections, preferences and records as the windows see them.
//!
//! Like the template catalog, the methods that only read or write block until the database answers, which it does
//! quickly. Anything that talks to a provider runs on the runtime and is awaited. The service lives on the GTK thread.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use akhsia_ai::connection::{Connection, ConnectionKind, Secret};
use akhsia_ai::error::ProviderError;
use akhsia_ai::limits::TokenTotals;
use akhsia_ai::provider::{ModelInfo, Provider};
use akhsia_ai::providers::for_connection;
use akhsia_ai::signin::Endpoints;
use relm4::gtk::glib;
use relm4::tokio::runtime::{Handle, Runtime};

use super::status::Status;
use crate::application_database::assistant::{AssistantPreferences, StoredConnection, StoredSecrets};
use crate::application_services::SharedDatabase;

/// How often connections are checked while the assistant is on.
const CHECK_EVERY: Duration = Duration::from_secs(15 * 60);

/// Makes the client for a connection; tests put their own in its place.
pub(crate) type ProviderFactory = Arc<dyn Fn(&Connection, Secret) -> Box<dyn Provider> + Send + Sync>;

thread_local! {
    static CURRENT: RefCell<Option<AssistantService>> = const { RefCell::new(None) };
}

/// Makes `service` the one the windows use. The application does this once, at startup.
pub(crate) fn install(service: AssistantService) {
    CURRENT.with(|current| *current.borrow_mut() = Some(service));
}

pub(crate) fn current() -> Option<AssistantService> {
    CURRENT.with(|current| current.borrow().clone())
}

#[derive(Default)]
struct Shared {
    statuses: RefCell<HashMap<String, Status>>,
    listeners: RefCell<Vec<Weak<dyn Fn()>>>,
    /// Stops each running turn. A halt is dropped with its turn, so a dead one is skipped.
    halts: RefCell<Vec<Weak<dyn Fn()>>>,
    /// Whether the user last left the box for remembering an approval unticked. It starts out ticked.
    not_remembering: Cell<bool>,
    /// Counts the times remembered approvals were taken back as a whole.
    revocations: Cell<u64>,
}

#[derive(Clone)]
pub(crate) struct AssistantService {
    database: SharedDatabase,
    runtime: Handle,
    providers: ProviderFactory,
    endpoints: Endpoints,
    shared: Rc<Shared>,
    /// The images the user has attached to the chat.
    images: super::chat_images::ChatImages,
    /// Keeps a runtime this service created for itself alive (tests).
    _owned_runtime: Option<Arc<Runtime>>,
}

/// What it takes to make the client of a saved connection, away from the GTK thread.
#[derive(Clone)]
pub(crate) struct Access {
    database: SharedDatabase,
    providers: ProviderFactory,
    endpoints: Endpoints,
}

impl Access {
    /// The client for a saved connection, with its current secret.
    pub(crate) async fn provider(self, connection: Connection) -> Result<Box<dyn Provider>, ProviderError> {
        let secret = match connection.kind {
            ConnectionKind::OpenAiSignIn => signin::access_token(&self.database, &self.endpoints, &connection.id).await?,
            kind => secret_of(kind, &self.database.lock().await.ai_secrets(&connection.id).await.map_err(ProviderError::protocol)?),
        };
        Ok((self.providers)(&connection, secret))
    }
}

fn secret_of(kind: ConnectionKind, secrets: &StoredSecrets) -> Secret {
    match kind {
        ConnectionKind::Claude | ConnectionKind::OpenAiApiKey => secrets.api_key.clone(),
        ConnectionKind::OpenAiSignIn => secrets.access_token.clone(),
        // An optional token, which such a server may not need.
        ConnectionKind::Ollama | ConnectionKind::OpenAiCompatible => secrets.api_key.clone(),
        ConnectionKind::AzureOpenAi => secrets.api_key.clone(),
    }
}

pub(crate) fn now_seconds() -> i64 {
    chrono::Utc::now().timestamp()
}

pub(crate) fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// The day that usage and limits are counted by: the user's own.
pub(crate) fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

impl AssistantService {
    pub(crate) fn new(database: SharedDatabase, runtime: Handle) -> Self {
        let folder = super::chat_images::ChatImages::default_directory().unwrap_or_else(|_| std::env::temp_dir().join("akhsia-chat-images"));
        Self { database, runtime, providers: Arc::new(for_connection), endpoints: Endpoints::default(), shared: Rc::default(), images: super::chat_images::ChatImages::new(folder), _owned_runtime: None }
    }

    /// A service with a database of its own in `directory`, whose connections are served by `providers`.
    #[cfg(test)]
    pub(crate) fn for_test(directory: &std::path::Path, providers: ProviderFactory) -> Self {
        let runtime = Arc::new(Runtime::new().expect("a runtime"));
        let database = runtime
            .block_on(crate::application_database::ApplicationDatabase::open(directory))
            .expect("a database");
        Self {
            database: Arc::new(relm4::tokio::sync::Mutex::new(database)),
            runtime: runtime.handle().clone(),
            providers,
            endpoints: Endpoints::default(),
            shared: Rc::default(),
            images: super::chat_images::ChatImages::new(directory.join("chat-images")),
            _owned_runtime: Some(runtime),
        }
    }

    pub(crate) fn database(&self) -> SharedDatabase {
        self.database.clone()
    }

    /// The images the user has attached to the chat.
    pub(crate) fn images(&self) -> &super::chat_images::ChatImages {
        &self.images
    }

    pub(crate) fn runtime(&self) -> &Handle {
        &self.runtime
    }

    pub(crate) fn block<T>(&self, future: impl std::future::Future<Output = T>) -> T {
        self.runtime.block_on(future)
    }

    /// Calls `listener` after anything about the assistant's setup changes, for as long as the caller keeps it.
    pub(crate) fn listen(&self, listener: &Rc<dyn Fn()>) {
        self.shared.listeners.borrow_mut().push(Rc::downgrade(listener));
    }

    /// Keeps a running turn's halt, so that it can be stopped without the window it was started from.
    pub(crate) fn register_halt(&self, halt: Weak<dyn Fn()>) {
        self.shared.halts.borrow_mut().push(halt);
    }

    /// Stops every running turn, as its Stop button does. Returns whether there was one.
    pub(crate) fn halt_running(&self) -> bool {
        let halts: Vec<Rc<dyn Fn()>> = {
            let mut held = self.shared.halts.borrow_mut();
            held.retain(|halt| halt.strong_count() > 0);
            held.iter().filter_map(Weak::upgrade).collect()
        };
        for halt in &halts {
            halt();
        }
        !halts.is_empty()
    }

    pub(crate) fn changed(&self) {
        let listeners: Vec<Rc<dyn Fn()>> = {
            let mut held = self.shared.listeners.borrow_mut();
            held.retain(|listener| listener.strong_count() > 0);
            held.iter().filter_map(Weak::upgrade).collect()
        };
        for listener in listeners {
            listener();
        }
    }

    /// The preferences, or the defaults (which leave the assistant off) when they cannot be read.
    pub(crate) fn preferences(&self) -> AssistantPreferences {
        self.block(async { self.database.lock().await.ai_preferences().await }).unwrap_or_else(|_| {
            log::warn!("The assistant's preferences could not be read.");
            AssistantPreferences::default()
        })
    }

    pub(crate) fn update_preferences(&self, change: impl FnOnce(&mut AssistantPreferences)) -> Result<(), String> {
        let mut preferences = self.preferences();
        change(&mut preferences);
        if preferences.enabled {
            crate::crash_reporting::withhold_error_texts();
        }
        // Before saving, so that permissions are gone even if saving fails.
        if !(preferences.enabled && preferences.remember_approvals) {
            self.shared.revocations.set(self.shared.revocations.get() + 1);
        }
        self.block(async { self.database.lock().await.save_ai_preferences(&preferences).await })?;
        self.changed();
        Ok(())
    }

    /// Whether approvals may be remembered at all.
    pub(crate) fn remembering_allowed(&self) -> bool {
        let preferences = self.preferences();
        preferences.enabled && preferences.remember_approvals
    }

    /// Changes whenever remembered approvals have to be forgotten.
    pub(crate) fn revocations(&self) -> u64 {
        self.shared.revocations.get()
    }

    /// Whether the box for remembering an approval starts out ticked: as the user last left it.
    pub(crate) fn remember_choice(&self) -> bool {
        !self.shared.not_remembering.get()
    }

    pub(crate) fn set_remember_choice(&self, remember: bool) {
        self.shared.not_remembering.set(!remember);
    }

    pub(crate) fn connections(&self) -> Vec<StoredConnection> {
        self.block(async { self.database.lock().await.ai_connections().await }).unwrap_or_else(|_| {
            log::warn!("The assistant's connections could not be read.");
            Vec::new()
        })
    }

    pub(crate) fn connection(&self, id: &str) -> Option<StoredConnection> {
        self.connections().into_iter().find(|stored| stored.connection.id == id)
    }

    pub(crate) fn save_connection(&self, connection: &Connection, secrets: Option<&StoredSecrets>) -> Result<(), String> {
        self.block(async { self.database.lock().await.save_ai_connection(connection, secrets, now_seconds()).await })?;
        // What was learned before may no longer hold.
        self.shared.statuses.borrow_mut().remove(&connection.id);
        self.changed();
        Ok(())
    }

    pub(crate) fn set_models(&self, id: &str, models: &[ModelInfo]) -> Result<(), String> {
        self.block(async { self.database.lock().await.set_ai_models(id, models).await })?;
        self.changed();
        Ok(())
    }

    pub(crate) fn remove_connection(&self, id: &str) -> Result<(), String> {
        if self.connection(id).is_some_and(|stored| stored.connection.kind == ConnectionKind::OpenAiSignIn) {
            // Not waited for: removing works without a network.
            let (service, secrets) = (self.clone(), self.secrets(id));
            glib::spawn_future_local(async move {
                if service.end_sign_in(secrets).await.is_err() {
                    log::warn!("OpenAI did not confirm that a removed sign-in has ended.");
                }
            });
        }
        self.block(async { self.database.lock().await.delete_ai_connection(id).await })?;
        self.shared.statuses.borrow_mut().remove(id);
        self.update_preferences(|preferences| {
            if preferences.preferred_connection.as_deref() == Some(id) {
                preferences.preferred_connection = None;
                preferences.preferred_model = None;
            }
        })
    }

    pub(crate) fn secrets(&self, id: &str) -> StoredSecrets {
        self.block(async { self.database.lock().await.ai_secrets(id).await }).unwrap_or_default()
    }

    pub(crate) fn usage(&self, id: &str) -> TokenTotals {
        self.block(async { self.database.lock().await.ai_usage_totals(id, today()).await }).unwrap_or_default()
    }

    /// The usage of a connection since `since`, by day and kind of work.
    pub(crate) fn usage_days(&self, id: &str, since: chrono::NaiveDate) -> Vec<crate::application_database::assistant::DayUsage> {
        self.block(async { self.database.lock().await.ai_usage_days(id, since).await }).unwrap_or_default()
    }

    pub(crate) fn status(&self, id: &str) -> Status {
        self.shared.statuses.borrow().get(id).cloned().unwrap_or_default()
    }

    fn set_status(&self, id: &str, status: Status) {
        self.shared.statuses.borrow_mut().insert(id.to_owned(), status);
        self.changed();
    }

    pub(crate) fn access(&self) -> Access {
        Access { database: self.database(), providers: self.providers.clone(), endpoints: self.endpoints.clone() }
    }

    /// Asks a connection that may not be saved yet for its models, which also tests it. Spends no tokens.
    pub(crate) async fn try_connection(
        &self,
        connection: Connection,
        secrets: StoredSecrets,
    ) -> Result<Vec<ModelInfo>, ProviderError> {
        let (providers, access) = (self.providers.clone(), self.access());
        self.runtime
            .spawn(async move {
                // A sign-in is tested with what is saved, which is refreshed when need be.
                if connection.kind == ConnectionKind::OpenAiSignIn {
                    return access.provider(connection).await?.list_models().await;
                }
                let secret = secret_of(connection.kind, &secrets);
                providers(&connection, secret).test().await
            })
            .await
            .unwrap_or_else(|_| Err(ProviderError::protocol("The check stopped unexpectedly.")))
    }

    /// Checks a saved connection, and remembers its models when it answers.
    pub(crate) async fn check(&self, id: String) {
        let Some(stored) = self.connection(&id) else { return };
        if self.status(&id) == Status::Checking {
            return;
        }
        self.set_status(&id, Status::Checking);
        let access = self.access();
        let connection = stored.connection.clone();
        let result = self
            .runtime
            .spawn(async move { access.provider(connection).await?.list_models().await })
            .await
            .unwrap_or_else(|_| Err(ProviderError::protocol("The check stopped unexpectedly.")));
        // The connection may have been changed or removed while it was being asked.
        if self.connection(&id).is_none_or(|now| now.connection != stored.connection) {
            self.shared.statuses.borrow_mut().remove(&id);
            self.changed();
            return;
        }
        match result {
            Ok(models) => {
                if self.set_models(&id, &models).is_err() {
                    log::warn!("The models of an assistant connection could not be saved.");
                }
                self.set_status(&id, Status::Ready);
            }
            Err(error) => {
                self.set_status(&id, Status::Problem { kind: error.kind, message: error.full_message() });
            }
        }
    }

    /// Checks every connection, if the assistant is on. Must be called on the GTK thread.
    pub(crate) fn check_all(&self) {
        if !self.preferences().enabled {
            return;
        }
        for stored in self.connections() {
            let service = self.clone();
            glib::spawn_future_local(async move { service.check(stored.connection.id).await });
        }
    }

    /// Prunes old records now and then, and checks the connections while the assistant is on.
    pub(crate) fn start_upkeep(&self) {
        if self.preferences().enabled {
            crate::crash_reporting::withhold_error_texts();
        }
        self.prune();
        self.check_all();
        let service = self.clone();
        glib::timeout_add_local(CHECK_EVERY, move || {
            service.prune();
            service.check_all();
            glib::ControlFlow::Continue
        });
    }

    fn prune(&self) {
        self.images.purge_before(now_millis() - super::chat_images::RETENTION_MS);
        if self.block(async { self.database.lock().await.prune_ai(now_millis(), today()).await }).is_err() {
            log::warn!("Old assistant records could not be removed.");
        }
    }
}

mod signin;
#[cfg(test)]
mod tests;
