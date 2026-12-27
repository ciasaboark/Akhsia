//! The names of tables and columns that the SQL editor suggests: which are known for each connection, and reading the
//! others in the background. A connection is never opened for this unless the user asks for it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use relm4::gtk::{gio, glib};
use relm4::tokio::sync::oneshot;

use crate::query_execution::{ConnectionManager, NamesError};
use crate::sql_completion::{SqlMetadata, SqlNamesFound, SqlNamesWanted};
use crate::state::{ConnectionProfile, ConnectionRuntimeState, ConnectionType};

/// How long names are used before they are read again.
const KEPT_FOR: Duration = Duration::from_secs(2 * 60 * 60);

/// Whether the names of a connection can be suggested.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NamesStatus {
    /// There is nothing to say about them, also when no connection is chosen.
    Fine,
    /// The user has to connect first.
    NotConnected,
    Connecting,
    /// The user asked to connect, and this went wrong.
    ConnectFailed(String),
    Loading,
    Failed(String),
}

/// What an SQL editor asks the application to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NamesRequest {
    /// Open this connection, also when no open report uses it.
    Connect(String),
    /// The database has closed this connection.
    Lost(String),
    /// No SQL editor is open any more, so that none needs a connection.
    Closed,
}

#[derive(Clone)]
pub(crate) struct SqlNames(Rc<RefCell<Inner>>);

struct Inner {
    profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    manager: ConnectionManager,
    ask: Rc<dyn Fn(NamesRequest)>,
    states: HashMap<String, ConnectionRuntimeState>,
    /// By the id of the connection.
    known: HashMap<u64, Known>,
    /// Called when names or the state of a connection have changed, for each open editor.
    editors: HashMap<u64, Rc<dyn Fn()>>,
    last_editor: u64,
    /// Counts how often everything was forgotten, so that what was asked before is dropped when it arrives.
    round: u64,
    /// Set when the last editor closes, to end what is still being read.
    stop: Arc<AtomicBool>,
}

#[derive(Default)]
struct Known {
    names: Option<Rc<SqlMetadata>>,
    read_at: Option<Instant>,
    loading: HashSet<SqlNamesWanted>,
    /// What could not be read. It is not tried again until the user asks.
    failed: HashMap<SqlNamesWanted, String>,
    /// Whether names are missing that only an open connection can give.
    is_waiting: bool,
    /// Whether the user asked to connect here.
    asked_to_connect: bool,
}

impl SqlNames {
    pub(crate) fn new(profiles: Rc<RefCell<Vec<ConnectionProfile>>>, manager: ConnectionManager, ask: impl Fn(NamesRequest) + 'static) -> Self {
        Self(Rc::new(RefCell::new(Inner {
            profiles,
            manager,
            ask: Rc::new(ask),
            states: HashMap::new(),
            known: HashMap::new(),
            editors: HashMap::new(),
            last_editor: 0,
            round: 0,
            stop: Arc::default(),
        })))
    }

    /// Calls `changed` from now on until [`Self::close_editor`] is called with the result.
    pub(crate) fn open_editor(&self, changed: impl Fn() + 'static) -> u64 {
        let mut inner = self.0.borrow_mut();
        if inner.editors.is_empty() {
            inner.stop = Arc::default();
        }
        inner.last_editor += 1;
        let editor = inner.last_editor;
        inner.editors.insert(editor, Rc::new(changed));
        editor
    }

    pub(crate) fn close_editor(&self, editor: u64) {
        let mut inner = self.0.borrow_mut();
        if inner.editors.remove(&editor).is_none() || !inner.editors.is_empty() {
            return;
        }
        inner.stop.store(true, Ordering::Relaxed);
        for known in inner.known.values_mut() {
            known.asked_to_connect = false;
        }
        let ask = inner.ask.clone();
        drop(inner);
        ask(NamesRequest::Closed);
    }

    /// The names known for a connection. Reads which tables there are when that is not known and can be read.
    pub(crate) fn of(&self, connection: Option<&str>) -> (Option<Rc<SqlMetadata>>, NamesStatus) {
        let Some(profile) = self.profile(connection) else { return (None, NamesStatus::Fine) };
        let is_open = self.0.borrow().is_open(&profile);
        let is_due = {
            let mut inner = self.0.borrow_mut();
            let known = inner.known.entry(profile.id).or_default();
            let is_fresh = known.read_at.is_some_and(|read_at| read_at.elapsed() < KEPT_FOR);
            !is_fresh && !known.loading.contains(&SqlNamesWanted::Overview) && !known.failed.contains_key(&SqlNamesWanted::Overview)
        };
        if is_due && is_open {
            self.read(&profile, SqlNamesWanted::Overview);
        }
        let inner = self.0.borrow();
        let known = &inner.known[&profile.id];
        (known.names.clone(), inner.status(&profile, known, is_open))
    }

    /// Reads names that are missing, unless they are being read or could not be read before.
    pub(crate) fn want(&self, connection: Option<&str>, wanted: Vec<SqlNamesWanted>) {
        let Some(profile) = self.profile(connection) else { return };
        let wanted: Vec<SqlNamesWanted> = {
            let mut inner = self.0.borrow_mut();
            let is_open = inner.is_open(&profile);
            let known = inner.known.entry(profile.id).or_default();
            known.is_waiting = !is_open && !wanted.is_empty();
            if !is_open {
                return;
            }
            wanted.into_iter().filter(|wanted| !known.loading.contains(wanted) && !known.failed.contains_key(wanted)).collect()
        };
        for wanted in wanted {
            self.read(&profile, wanted);
        }
    }

    /// Opens the connection, because the user asked for it.
    pub(crate) fn connect(&self, connection: Option<&str>) {
        let Some(profile) = self.profile(connection) else { return };
        let mut inner = self.0.borrow_mut();
        inner.known.entry(profile.id).or_default().asked_to_connect = true;
        let ask = inner.ask.clone();
        drop(inner);
        ask(NamesRequest::Connect(profile.name));
    }

    /// Reads everything again. What is known stays in use until then.
    pub(crate) fn refresh(&self, connection: Option<&str>) {
        let Some(profile) = self.profile(connection) else { return };
        if let Some(known) = self.0.borrow_mut().known.get_mut(&profile.id) {
            known.read_at = None;
            known.failed.clear();
        }
        self.changed();
    }

    /// Takes over which connections are open.
    pub(crate) fn connections_changed(&self, states: &HashMap<String, ConnectionRuntimeState>) {
        if self.0.borrow().states == *states {
            return;
        }
        self.0.borrow_mut().states = states.clone();
        self.changed();
    }

    /// Forgets all names, as the connections were edited.
    pub(crate) fn forget(&self) {
        let mut inner = self.0.borrow_mut();
        inner.known.clear();
        inner.round += 1;
        drop(inner);
        self.changed();
    }

    fn changed(&self) {
        let editors: Vec<Rc<dyn Fn()>> = self.0.borrow().editors.values().cloned().collect();
        for changed in editors {
            changed();
        }
    }

    fn profile(&self, connection: Option<&str>) -> Option<ConnectionProfile> {
        let name = connection?;
        self.0.borrow().profiles.borrow().iter().find(|profile| profile.name == name).cloned()
    }

    fn read(&self, profile: &ConnectionProfile, wanted: SqlNamesWanted) {
        let (sender, receiver) = oneshot::channel();
        let respond = move |result| {
            let _ = sender.send(result);
        };
        let mut inner = self.0.borrow_mut();
        inner.known.entry(profile.id).or_default().loading.insert(wanted.clone());
        let (round, stop, manager) = (inner.round, inner.stop.clone(), inner.manager.clone());
        drop(inner);
        match profile.connection_type {
            // All there is to know, as the file is at hand.
            ConnectionType::Sqlite => {
                let profile = profile.clone();
                gio::spawn_blocking(move || respond(crate::query_execution::sqlite::inspect_metadata(&profile).map(SqlNamesFound::Overview).map_err(NamesError::Failed)));
            }
            ConnectionType::Odbc => manager.read_names(profile.id, wanted.clone(), stop.clone(), respond),
        }
        let (names, id, name) = (self.clone(), profile.id, profile.name.clone());
        glib::spawn_future_local(async move {
            // Without an answer the connection was given up.
            let result = receiver.await.unwrap_or_else(|_| Err(if stop.load(Ordering::Relaxed) { NamesError::Stopped } else { NamesError::NotConnected }));
            names.arrived(id, &name, round, &wanted, result);
        });
    }

    fn arrived(&self, id: u64, name: &str, round: u64, wanted: &SqlNamesWanted, result: Result<SqlNamesFound, NamesError>) {
        let mut lost = None;
        {
            let mut inner = self.0.borrow_mut();
            if inner.round != round {
                return;
            }
            let ask = inner.ask.clone();
            let known = inner.known.entry(id).or_default();
            known.loading.remove(wanted);
            match result {
                Ok(found) => {
                    if *wanted == SqlNamesWanted::Overview {
                        known.read_at = Some(Instant::now());
                    }
                    Rc::make_mut(known.names.get_or_insert_default()).add(wanted, found);
                }
                Err(NamesError::Failed(message)) => {
                    log::warn!("Names for the SQL editor could not be read from \"{name}\": {message}");
                    known.failed.insert(wanted.clone(), message);
                }
                Err(NamesError::NotConnected) => lost = Some(ask),
                // Nothing changed. Saying so would have the editors ask for the same again.
                Err(NamesError::Stopped) => return,
            }
        }
        match lost {
            // The application says so to the editors.
            Some(ask) => ask(NamesRequest::Lost(name.to_owned())),
            None => self.changed(),
        }
    }
}

impl Inner {
    /// Whether names can be read without anything that the user would notice.
    fn is_open(&self, profile: &ConnectionProfile) -> bool {
        profile.connection_type == ConnectionType::Sqlite || self.states.get(&profile.name).is_some_and(ConnectionRuntimeState::is_connected)
    }

    fn status(&self, profile: &ConnectionProfile, known: &Known, is_open: bool) -> NamesStatus {
        if is_open {
            return match known.failed.values().next() {
                Some(message) => NamesStatus::Failed(message.clone()),
                // A file is read too quickly to say so.
                None if known.names.is_none() && profile.connection_type != ConnectionType::Sqlite => NamesStatus::Loading,
                None => NamesStatus::Fine,
            };
        }
        if known.names.is_some() && !known.is_waiting {
            return NamesStatus::Fine;
        }
        match self.states.get(&profile.name) {
            Some(ConnectionRuntimeState::Connecting) => NamesStatus::Connecting,
            Some(ConnectionRuntimeState::Failed { message }) if known.asked_to_connect => NamesStatus::ConnectFailed(message.clone()),
            _ => NamesStatus::NotConnected,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: u64, name: &str, kind: &str, key: &str, value: &str) -> ConnectionProfile {
        serde_json::from_value(serde_json::json!({ "id": id, "name": name, "description": null, "connection_type": kind, "driver_name": kind,
            "fields": [{ "key": key, "label": key, "value": value, "required": true, "mask_in_ui": false, "exclude_from_export": false }] }))
        .unwrap()
    }

    struct Fixture {
        names: SqlNames,
        asked: Rc<RefCell<Vec<NamesRequest>>>,
        changes: Rc<RefCell<usize>>,
        editor: u64,
    }

    fn fixture(profile: ConnectionProfile) -> Fixture {
        let (asked, changes) = (Rc::<RefCell<Vec<NamesRequest>>>::default(), Rc::<RefCell<usize>>::default());
        let names = SqlNames::new(Rc::new(RefCell::new(vec![profile])), ConnectionManager::default(), {
            let asked = asked.clone();
            move |request| asked.borrow_mut().push(request)
        });
        let editor = names.open_editor({
            let changes = changes.clone();
            move || *changes.borrow_mut() += 1
        });
        Fixture { names, asked, changes, editor }
    }

    /// Runs `work` where background results arrive, and gives it a way to wait for one.
    fn with_loop(work: impl FnOnce(&dyn Fn(&dyn Fn() -> bool))) {
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                work(&|is_done| {
                    let end = Instant::now() + Duration::from_secs(10);
                    while !is_done() {
                        assert!(Instant::now() < end, "nothing arrived");
                        context.iteration(false);
                        std::thread::sleep(Duration::from_millis(2));
                    }
                });
            })
            .unwrap();
    }

    fn state(name: &str, state: ConnectionRuntimeState) -> HashMap<String, ConnectionRuntimeState> {
        HashMap::from([(name.to_owned(), state)])
    }

    #[test]
    fn a_closed_connection_is_only_opened_when_the_user_asks() {
        with_loop(|wait| {
            let Fixture { names, asked, changes, editor } = fixture(profile(1, "Shop", "odbc", "server", "nowhere"));
            let shop = Some("Shop");
            let columns = SqlNamesWanted::Database(String::from("other"));
            for _ in 0..3 {
                assert_eq!(names.of(shop), (None, NamesStatus::NotConnected));
                names.want(shop, vec![columns.clone()]);
            }
            names.refresh(shop);
            assert_eq!(names.of(None).1, NamesStatus::Fine);
            assert_eq!(names.of(Some("gone")).1, NamesStatus::Fine);
            assert!(asked.borrow().is_empty() && names.0.borrow().known[&1].loading.is_empty());

            // A failure is only told to those who asked for the connection.
            let failed = ConnectionRuntimeState::Failed { message: String::from("No route.") };
            names.connections_changed(&state("Shop", failed.clone()));
            assert_eq!(names.of(shop).1, NamesStatus::NotConnected);
            names.connect(shop);
            assert_eq!(asked.take(), [NamesRequest::Connect(String::from("Shop"))]);
            names.connections_changed(&state("Shop", ConnectionRuntimeState::Connecting));
            assert_eq!(names.of(shop).1, NamesStatus::Connecting);
            names.connections_changed(&state("Shop", failed));
            assert_eq!(names.of(shop).1, NamesStatus::ConnectFailed(String::from("No route.")));

            // It counts as open but is not: the application is told, and nothing connects.
            names.connections_changed(&state("Shop", ConnectionRuntimeState::Connected));
            assert_eq!(names.of(shop).1, NamesStatus::Loading);
            wait(&|| !asked.borrow().is_empty());
            assert_eq!(asked.take(), [NamesRequest::Lost(String::from("Shop"))]);
            let before = *changes.borrow();
            names.connections_changed(&state("Shop", ConnectionRuntimeState::Disconnected));
            assert_eq!(*changes.borrow(), before + 1);
            assert_eq!(names.of(shop).1, NamesStatus::NotConnected);

            names.close_editor(editor);
            names.close_editor(editor);
            assert_eq!(asked.take(), [NamesRequest::Closed]);
        });
    }

    #[test]
    fn known_names_stay_in_use_when_the_connection_closes() {
        let Fixture { names, changes, .. } = fixture(profile(1, "Shop", "odbc", "server", "nowhere"));
        let shop = Some("Shop");
        names.arrived(1, "Shop", 0, &SqlNamesWanted::Overview, Ok(SqlNamesFound::Overview(SqlMetadata::default())));
        assert_eq!(names.of(shop), (Some(Rc::default()), NamesStatus::Fine));
        // Until some are missing.
        names.want(shop, vec![SqlNamesWanted::Database(String::from("other"))]);
        assert_eq!(names.of(shop).1, NamesStatus::NotConnected);
        names.want(shop, Vec::new());
        assert_eq!(names.of(shop).1, NamesStatus::Fine);

        // Names that did not come are not asked for again at once.
        let before = *changes.borrow();
        names.arrived(1, "Shop", 0, &SqlNamesWanted::Overview, Err(NamesError::Stopped));
        assert_eq!(*changes.borrow(), before);

        // What was asked before the connections were edited is too late.
        names.forget();
        names.arrived(1, "Shop", 0, &SqlNamesWanted::Overview, Ok(SqlNamesFound::Overview(SqlMetadata::default())));
        assert_eq!(names.of(shop), (None, NamesStatus::NotConnected));
    }

    #[test]
    fn sqlite_files_are_read_in_the_background_and_failures_only_once() {
        let path = std::env::temp_dir().join(format!("akhsia-names-{}.sqlite", uuid::Uuid::new_v4()));
        with_loop(|wait| {
            let Fixture { names, changes, .. } = fixture(profile(1, "File", "sqlite", "database_file", path.to_str().unwrap()));
            let file = Some("File");
            assert_eq!(names.of(file), (None, NamesStatus::Fine));
            wait(&|| *changes.borrow() == 1);
            assert!(matches!(names.of(file), (None, NamesStatus::Failed(_))));
            assert!(names.0.borrow().known[&1].loading.is_empty(), "it is not tried again by itself");

            rusqlite::Connection::open(&path).unwrap().execute_batch("create table orders (id integer)").unwrap();
            names.refresh(file);
            assert!(names.of(file).0.is_none());
            wait(&|| *changes.borrow() == 3);
            let (found, status) = names.of(file);
            assert_eq!((found.unwrap().schemas[0].tables[0].columns.clone(), status), (Some(vec![String::from("id")]), NamesStatus::Fine));
        });
        std::fs::remove_file(path).unwrap();
    }
}
