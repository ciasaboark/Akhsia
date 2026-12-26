//! The assistant's connections, preferences and records as the windows see them.
//!
//! The preferences and connections are read once, at startup, and kept: only this service changes them, so what the
//! windows ask for is at hand. Everything else in the database goes through a [`DatabaseQueue`] and is awaited, and so
//! is anything that talks to a provider, which runs on the runtime. The service lives on the GTK thread.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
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
use queue::DatabaseQueue;
use crate::application_database::assistant::{AssistantPreferences, DayUsage, StoredConnection, StoredSecrets};
use crate::application_services::SharedDatabase;

/// How often connections are checked while the assistant is on.
const CHECK_EVERY: Duration = Duration::from_secs(15 * 60);

/// How long closing the app waits for the assistant's records to be written.
const FINISH_WITHIN: Duration = Duration::from_secs(15);

const NOT_READ: &str = "The assistant's settings could not be read, so they were not changed.";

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

/// What the user has set up, as it is in the database or about to be.
#[derive(Clone, Debug, Default)]
struct Setup {
    preferences: AssistantPreferences,
    connections: Vec<StoredConnection>,
}

async fn read_setup(database: SharedDatabase) -> Result<Setup, String> {
    let database = database.lock().await;
    Ok(Setup { preferences: database.ai_preferences().await?, connections: database.ai_connections().await? })
}

#[derive(Default)]
struct Shared {
    /// Nothing while it could not be read. The assistant is then off, and nothing is saved over what is there.
    setup: RefCell<Option<Setup>>,
    /// Counts what was asked about the connections, and the newest of it that was taken over, so that a late answer
    /// never replaces a newer one.
    connections_asked: Cell<u64>,
    connections_known: Cell<u64>,
    /// The tokens each connection had used when that was last read.
    used: RefCell<HashMap<String, TokenTotals>>,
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
    queue: DatabaseQueue,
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
    /// The service of the application. Waits for the setup to be read, which is done before there are windows.
    pub(crate) fn new(database: SharedDatabase, runtime: Handle) -> Self {
        let folder = super::chat_images::ChatImages::default_directory().unwrap_or_else(|_| std::env::temp_dir().join("akhsia-chat-images"));
        Self::on(database, runtime, Arc::new(for_connection), folder)
    }

    fn on(database: SharedDatabase, runtime: Handle, providers: ProviderFactory, images: std::path::PathBuf) -> Self {
        let shared = Shared::default();
        match runtime.block_on(read_setup(database.clone())) {
            Ok(setup) => *shared.setup.borrow_mut() = Some(setup),
            Err(_) => log::warn!("The assistant's settings could not be read."),
        }
        Self {
            queue: DatabaseQueue::new(database.clone(), &runtime),
            database,
            runtime,
            providers,
            endpoints: Endpoints::default(),
            shared: Rc::new(shared),
            images: super::chat_images::ChatImages::new(images),
            _owned_runtime: None,
        }
    }

    /// A service with a database of its own in `directory`, whose connections are served by `providers`.
    #[cfg(test)]
    pub(crate) fn for_test(directory: &std::path::Path, providers: ProviderFactory) -> Self {
        let runtime = Arc::new(Runtime::new().expect("a runtime"));
        let database = runtime
            .block_on(crate::application_database::ApplicationDatabase::open(directory))
            .expect("a database");
        let database = Arc::new(relm4::tokio::sync::Mutex::new(database));
        let service = Self::on(database, runtime.handle().clone(), providers, directory.join("chat-images"));
        Self { _owned_runtime: Some(runtime), ..service }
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

    /// The assistant's work in the database, in order.
    pub(crate) fn queue(&self) -> &DatabaseQueue {
        &self.queue
    }

    /// Waits for what is still to be written, so that closing the app does not lose it.
    pub(crate) fn finish_writing(&self) {
        if !self.queue.finish(&self.runtime, FINISH_WITHIN) {
            log::warn!("The assistant's last records were not written, as the database was busy.");
        }
    }

    #[cfg(test)]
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

    /// Reads the setup again when it could not be read before.
    fn read_setup_again(&self) {
        if self.shared.setup.borrow().is_some() {
            return;
        }
        let service = self.clone();
        let read = self.queue.ask(read_setup);
        glib::spawn_future_local(async move {
            let Ok(setup) = read.await else { return };
            if service.shared.setup.borrow().is_some() {
                return;
            }
            if setup.preferences.enabled {
                crate::crash_reporting::withhold_error_texts();
            }
            *service.shared.setup.borrow_mut() = Some(setup);
            service.changed();
        });
    }

    /// The preferences, or the defaults (which leave the assistant off) when they cannot be read.
    pub(crate) fn preferences(&self) -> AssistantPreferences {
        self.shared.setup.borrow().as_ref().map(|setup| setup.preferences.clone()).unwrap_or_default()
    }

    /// Changes the preferences at once, and saves them in the background.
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
        let known = self.shared.setup.borrow_mut().as_mut().map(|setup| setup.preferences = preferences.clone()).is_some();
        if !known {
            self.read_setup_again();
            return Err(NOT_READ.to_owned());
        }
        // Each save holds all of the preferences, so one that fails is made good by the next.
        self.queue.write("The assistant's preferences could not be saved.", |database| async move {
            database.lock().await.save_ai_preferences(&preferences).await
        });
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
        self.shared.setup.borrow().as_ref().map(|setup| setup.connections.clone()).unwrap_or_default()
    }

    pub(crate) fn connection(&self, id: &str) -> Option<StoredConnection> {
        self.shared.setup.borrow().as_ref()?.connections.iter().find(|stored| stored.connection.id == id).cloned()
    }

    /// Does some work that may change the connections, and takes over how they are after it.
    async fn with_connections<T, F>(&self, work: impl FnOnce(SharedDatabase) -> F) -> Result<T, String>
    where
        T: Send + 'static,
        F: Future<Output = Result<(T, Vec<StoredConnection>), String>> + Send + 'static,
    {
        if self.shared.setup.borrow().is_none() {
            self.read_setup_again();
            return Err(NOT_READ.to_owned());
        }
        let asked = self.shared.connections_asked.get() + 1;
        self.shared.connections_asked.set(asked);
        let (done, connections) = self.queue.ask(work).await?;
        if asked > self.shared.connections_known.get() {
            self.shared.connections_known.set(asked);
            if let Some(setup) = self.shared.setup.borrow_mut().as_mut() {
                setup.connections = connections;
            }
        }
        Ok(done)
    }

    /// Saves a connection, with its secrets when they are given.
    pub(crate) async fn save_connection(&self, connection: &Connection, secrets: Option<&StoredSecrets>) -> Result<(), String> {
        self.save_connection_with(connection, secrets, None).await
    }

    /// Saves a connection along with the models it is known to offer.
    pub(crate) async fn save_connection_with(
        &self,
        connection: &Connection,
        secrets: Option<&StoredSecrets>,
        models: Option<Vec<ModelInfo>>,
    ) -> Result<(), String> {
        let (saved, secrets) = (connection.clone(), secrets.cloned());
        self.with_connections(|database| async move {
            let database = database.lock().await;
            database.save_ai_connection(&saved, secrets.as_ref(), now_seconds()).await?;
            if let Some(models) = models {
                database.set_ai_models(&saved.id, &models).await?;
            }
            Ok(((), database.ai_connections().await?))
        })
        .await?;
        // What was learned before may no longer hold.
        self.shared.statuses.borrow_mut().remove(&connection.id);
        self.changed();
        Ok(())
    }

    /// Keeps the models a connection answered with, unless it was changed or removed while it was being asked. Returns
    /// whether they were kept.
    async fn learn_models(&self, connection: &Connection, models: Vec<ModelInfo>) -> Result<bool, String> {
        let asked = connection.clone();
        let kept = self
            .with_connections(|database| async move {
                let database = database.lock().await;
                let same = database.ai_connections().await?.iter().any(|stored| stored.connection == asked);
                if same {
                    database.set_ai_models(&asked.id, &models).await?;
                }
                Ok((same, database.ai_connections().await?))
            })
            .await?;
        self.changed();
        Ok(kept)
    }

    #[cfg(test)]
    pub(crate) fn set_models(&self, id: &str, models: &[ModelInfo]) -> Result<(), String> {
        let connection = self.connection(id).expect("the connection").connection;
        self.block(self.learn_models(&connection, models.to_vec())).map(|kept| assert!(kept))
    }

    pub(crate) async fn remove_connection(&self, id: &str) -> Result<(), String> {
        let removed = id.to_owned();
        let secrets = self
            .with_connections(|database| async move {
                let database = database.lock().await;
                let signed_in = database.ai_connections().await?.iter().any(|stored| stored.connection.id == removed && stored.connection.kind == ConnectionKind::OpenAiSignIn);
                let secrets = if signed_in { Some(database.ai_secrets(&removed).await.unwrap_or_default()) } else { None };
                database.delete_ai_connection(&removed).await?;
                Ok((secrets, database.ai_connections().await?))
            })
            .await?;
        if let Some(secrets) = secrets {
            // Not waited for: removing works without a network.
            let service = self.clone();
            glib::spawn_future_local(async move {
                if service.end_sign_in(secrets).await.is_err() {
                    log::warn!("OpenAI did not confirm that a removed sign-in has ended.");
                }
            });
        }
        self.shared.statuses.borrow_mut().remove(id);
        self.update_preferences(|preferences| {
            if preferences.preferred_connection.as_deref() == Some(id) {
                preferences.preferred_connection = None;
                preferences.preferred_model = None;
            }
        })
    }

    pub(crate) async fn secrets(&self, id: &str) -> Result<StoredSecrets, String> {
        let id = id.to_owned();
        self.queue.ask(|database| async move { database.lock().await.ai_secrets(&id).await }).await
    }

    /// The tokens a connection had used when that was last read. [`Self::refresh_usage`] reads it.
    pub(crate) fn last_known_usage(&self, id: &str) -> TokenTotals {
        self.shared.used.borrow().get(id).copied().unwrap_or_default()
    }

    /// Reads what every connection has used, and tells the listeners when it is not what was known.
    pub(crate) fn refresh_usage(&self) {
        let ids: Vec<String> = self.connections().into_iter().map(|stored| stored.connection.id).collect();
        if ids.is_empty() {
            return;
        }
        let service = self.clone();
        let read = self.queue.ask(|database| async move {
            let database = database.lock().await;
            let mut used = HashMap::new();
            for id in ids {
                let totals = database.ai_usage_totals(&id, today()).await?;
                used.insert(id, totals);
            }
            Ok(used)
        });
        glib::spawn_future_local(async move {
            let Ok(used) = read.await else {
                log::warn!("The tokens used by the assistant could not be read.");
                return;
            };
            if *service.shared.used.borrow() != used {
                *service.shared.used.borrow_mut() = used;
                service.changed();
            }
        });
    }

    pub(crate) async fn usage(&self, id: &str) -> Result<TokenTotals, String> {
        let id = id.to_owned();
        self.queue.ask(|database| async move { database.lock().await.ai_usage_totals(&id, today()).await }).await
    }

    /// The usage of a connection since `since`, by day and kind of work.
    pub(crate) async fn usage_days(&self, id: &str, since: chrono::NaiveDate) -> Result<Vec<DayUsage>, String> {
        let id = id.to_owned();
        self.queue.ask(|database| async move { database.lock().await.ai_usage_days(&id, since).await }).await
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
        let status = match result {
            Ok(models) => {
                if self.learn_models(&stored.connection, models).await.is_err() {
                    log::warn!("The models of an assistant connection could not be saved.");
                }
                Status::Ready
            }
            Err(error) => Status::Problem { kind: error.kind, message: error.full_message() },
        };
        // The connection may have been changed or removed while it was being asked.
        if self.connection(&id).is_none_or(|now| now.connection != stored.connection) {
            self.shared.statuses.borrow_mut().remove(&id);
            self.changed();
            return;
        }
        self.set_status(&id, status);
    }

    /// Checks every connection, if the assistant is on. Must be called on the GTK thread.
    pub(crate) fn check_all(&self) {
        self.read_setup_again();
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
        self.refresh_usage();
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
        self.queue.write("Old assistant records could not be removed.", |database| async move {
            database.lock().await.prune_ai(now_millis(), today()).await
        });
    }
}

pub(crate) mod queue;
mod signin;
#[cfg(test)]
mod tests;
