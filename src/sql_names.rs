//! The names of tables and columns that the SQL editor suggests: which are known for each connection, and reading the
//! others in the background. A connection is never opened for this unless the user asks for it.

use std::cell::RefCell;
use std::collections::HashMap;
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
/// How long reading a few names takes before the user is told about it.
const QUIET_FOR: Duration = Duration::from_millis(500);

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
    Loading(SqlNamesWanted),
    Failed(SqlNamesWanted, String),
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
    /// When the tables were read.
    read_at: Option<Instant>,
    /// Whether the tables were ever read, and the other databases since then.
    has_tables: bool,
    has_databases: bool,
    /// What is being read or is to be, and since when.
    loading: HashMap<SqlNamesWanted, Instant>,
    /// What waits for its turn. A connection does one thing at a time.
    queue: Vec<SqlNamesWanted>,
    running: Option<Instant>,
    /// What the editor has a use for and does not have.
    wanted: Vec<SqlNamesWanted>,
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
            known.drop_queue();
        }
        let ask = inner.ask.clone();
        drop(inner);
        ask(NamesRequest::Closed);
    }

    /// The names known for a connection. Reads which tables there are when that is not known and can be read.
    pub(crate) fn of(&self, connection: Option<&str>) -> (Option<Rc<SqlMetadata>>, NamesStatus) {
        let Some(profile) = self.profile(connection) else { return (None, NamesStatus::Fine) };
        let is_open = self.0.borrow().is_open(&profile);
        let due = {
            let mut inner = self.0.borrow_mut();
            let known = inner.known.entry(profile.id).or_default();
            let is_fresh = known.read_at.is_some_and(|read_at| read_at.elapsed() < KEPT_FOR);
            if !is_fresh && known.can_read(&SqlNamesWanted::Overview) {
                Some(SqlNamesWanted::Overview)
            } else {
                // The others come after the tables, which may be all that is needed.
                let is_next = profile.connection_type == ConnectionType::Odbc && !known.has_databases && !known.loading.contains_key(&SqlNamesWanted::Overview);
                Some(SqlNamesWanted::Databases).filter(|databases| is_next && known.can_read(databases))
            }
        };
        if let Some(due) = due.filter(|_| is_open) {
            self.read(&profile, due);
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
            // The file of an SQLite database has told all there is.
            let is_known = |wanted: &SqlNamesWanted| profile.connection_type == ConnectionType::Sqlite || matches!(wanted, SqlNamesWanted::Overview | SqlNamesWanted::Databases);
            known.wanted = wanted;
            if !is_open {
                return;
            }
            known.wanted.iter().filter(|wanted| !is_known(wanted) && known.can_read(wanted)).cloned().collect()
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
            known.has_databases = false;
            known.failed.clear();
            if let Some(names) = &mut known.names {
                Rc::make_mut(names).described.clear();
            }
        }
        self.changed();
    }

    /// Tries again what could not be read.
    pub(crate) fn retry(&self, connection: Option<&str>) {
        let Some(profile) = self.profile(connection) else { return };
        if let Some(known) = self.0.borrow_mut().known.get_mut(&profile.id) {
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

    /// Puts `wanted` in the queue. It starts when all that is asked for at this moment is in there, so that the most
    /// urgent goes first.
    fn read(&self, profile: &ConnectionProfile, wanted: SqlNamesWanted) {
        let mut inner = self.0.borrow_mut();
        let known = inner.known.entry(profile.id).or_default();
        known.loading.insert(wanted.clone(), Instant::now());
        known.queue.push(wanted.clone());
        drop(inner);
        let (names, profile) = (self.clone(), profile.clone());
        glib::spawn_future_local(async move {
            names.start_next(&profile);
            // To say that it takes long.
            glib::timeout_future(QUIET_FOR + Duration::from_millis(50)).await;
            if names.0.borrow().known.get(&profile.id).is_some_and(|known| known.wanted.contains(&wanted) && known.loading.contains_key(&wanted)) {
                names.changed();
            }
        });
    }

    fn start_next(&self, profile: &ConnectionProfile) {
        let mut inner = self.0.borrow_mut();
        let (round, stop, manager) = (inner.round, inner.stop.clone(), inner.manager.clone());
        let Some(known) = inner.known.get_mut(&profile.id).filter(|known| known.running.is_none()) else { return };
        // Fields are what is waited for in the middle of a query.
        let Some(next) = (0..known.queue.len()).min_by_key(|&index| match known.queue[index] {
            SqlNamesWanted::Columns(_) | SqlNamesWanted::Described(_) => 0,
            SqlNamesWanted::Database(_) => 1,
            SqlNamesWanted::Overview => 2,
            SqlNamesWanted::Databases => 3,
        }) else {
            return;
        };
        let wanted = known.queue.remove(next);
        known.running = Some(Instant::now());
        drop(inner);

        let (sender, receiver) = oneshot::channel();
        let respond = move |result| {
            let _ = sender.send(result);
        };
        match profile.connection_type {
            // All there is to know, as the file is at hand.
            ConnectionType::Sqlite => {
                let profile = profile.clone();
                gio::spawn_blocking(move || respond(crate::query_execution::sqlite::inspect_metadata(&profile).map(SqlNamesFound::Overview).map_err(NamesError::Failed)));
            }
            ConnectionType::Odbc => manager.read_names(profile.id, wanted.clone(), stop.clone(), respond),
        }
        let (names, profile) = (self.clone(), profile.clone());
        glib::spawn_future_local(async move {
            // Without an answer the connection was given up.
            let result = receiver.await.unwrap_or_else(|_| Err(if stop.load(Ordering::Relaxed) { NamesError::Stopped } else { NamesError::NotConnected }));
            names.arrived(profile.id, &profile.name, round, &wanted, result);
            names.start_next(&profile);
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
            let took = known.running.take().map_or(0.0, |started| started.elapsed().as_secs_f32());
            match result {
                Ok(found) => {
                    log::info!("Names for the SQL editor from \"{name}\": {wanted} took {took:.1} s");
                    let names = Rc::make_mut(known.names.get_or_insert_default());
                    match wanted {
                        SqlNamesWanted::Overview => {
                            if known.read_at.replace(Instant::now()).is_some() {
                                // These are as old as the tables were.
                                names.described.clear();
                                known.has_databases = false;
                            }
                            known.has_tables = true;
                        }
                        SqlNamesWanted::Databases => known.has_databases = true,
                        _ => {}
                    }
                    names.add(wanted, found);
                }
                Err(NamesError::Failed(message)) => {
                    log::warn!("Names for the SQL editor from \"{name}\": {wanted} could not be read after {took:.1} s: {message}");
                    known.failed.insert(wanted.clone(), message);
                }
                Err(NamesError::NotConnected) => {
                    known.drop_queue();
                    lost = Some(ask);
                }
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

impl Known {
    /// Whether `wanted` is neither being read nor could not be read before.
    fn can_read(&self, wanted: &SqlNamesWanted) -> bool {
        !self.loading.contains_key(wanted) && !self.failed.contains_key(wanted)
    }

    fn drop_queue(&mut self) {
        for wanted in self.queue.drain(..) {
            self.loading.remove(&wanted);
        }
    }

    /// What there is to say while the connection is open.
    fn progress(&self) -> NamesStatus {
        let failed = |wanted: &SqlNamesWanted| Some(NamesStatus::Failed(wanted.clone(), self.failed.get(wanted)?.clone()));
        let is_slow = |wanted: &&SqlNamesWanted| self.loading.get(*wanted).is_some_and(|since| since.elapsed() >= QUIET_FOR);
        let overview = SqlNamesWanted::Overview;
        if let Some(failed) = self.wanted.iter().find_map(failed) {
            return failed;
        }
        if let Some(wanted) = self.wanted.iter().find(is_slow) {
            return NamesStatus::Loading(wanted.clone());
        }
        failed(&overview).unwrap_or_else(|| {
            let is_first = !self.has_tables && self.loading.contains_key(&overview);
            if is_first { NamesStatus::Loading(overview) } else { NamesStatus::Fine }
        })
    }
}

impl Inner {
    /// Whether names can be read without anything that the user would notice.
    fn is_open(&self, profile: &ConnectionProfile) -> bool {
        profile.connection_type == ConnectionType::Sqlite || self.states.get(&profile.name).is_some_and(ConnectionRuntimeState::is_connected)
    }

    fn status(&self, profile: &ConnectionProfile, known: &Known, is_open: bool) -> NamesStatus {
        if is_open {
            return match known.progress() {
                // A file is read too quickly to say so.
                NamesStatus::Loading(_) if profile.connection_type == ConnectionType::Sqlite => NamesStatus::Fine,
                status => status,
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
            assert_eq!(names.of(shop).1, NamesStatus::Loading(SqlNamesWanted::Overview));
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
    fn fields_go_first_and_each_failure_is_told_where_it_matters() {
        with_loop(|wait| {
            let Fixture { names, asked, .. } = fixture(profile(1, "Shop", "odbc", "server", "nowhere"));
            let shop = Some("Shop");
            let fields = SqlNamesWanted::Described(vec![crate::sql_completion::SqlWrittenName { name: String::from("t"), is_quoted: false }]);
            names.connections_changed(&state("Shop", ConnectionRuntimeState::Connected));
            names.of(shop);
            names.want(shop, vec![fields.clone(), SqlNamesWanted::Databases]);
            names.want(shop, vec![fields.clone(), SqlNamesWanted::Databases]);
            assert_eq!(names.0.borrow().known[&1].queue, [SqlNamesWanted::Overview, fields.clone()], "each is asked for once");
            names.start_next(&profile(1, "Shop", "odbc", "server", "nowhere"));
            assert_eq!(names.0.borrow().known[&1].queue, [SqlNamesWanted::Overview]);
            // A lost connection takes what waits with it.
            wait(&|| !asked.borrow().is_empty());
            assert!(names.0.borrow().known[&1].loading.is_empty());

            let fail = |wanted: &SqlNamesWanted| names.arrived(1, "Shop", 0, wanted, Err(NamesError::Failed(String::from("Too slow."))));
            let failed = |wanted: &SqlNamesWanted| NamesStatus::Failed(wanted.clone(), String::from("Too slow."));
            names.arrived(1, "Shop", 0, &SqlNamesWanted::Overview, Ok(SqlNamesFound::Overview(SqlMetadata::default())));
            fail(&fields);
            fail(&SqlNamesWanted::Databases);
            assert_eq!(names.of(shop).1, failed(&fields));
            names.want(shop, vec![SqlNamesWanted::Databases]);
            assert_eq!(names.of(shop).1, failed(&SqlNamesWanted::Databases));
            names.want(shop, Vec::new());
            assert_eq!(names.of(shop).1, NamesStatus::Fine);
            names.retry(shop);
            assert!(names.0.borrow().known[&1].failed.is_empty() && names.0.borrow().known[&1].read_at.is_some());
        });
    }

    #[test]
    fn sqlite_files_are_read_in_the_background_and_failures_only_once() {
        let path = std::env::temp_dir().join(format!("akhsia-names-{}.sqlite", uuid::Uuid::new_v4()));
        with_loop(|wait| {
            let Fixture { names, changes, .. } = fixture(profile(1, "File", "sqlite", "database_file", path.to_str().unwrap()));
            let file = Some("File");
            assert_eq!(names.of(file), (None, NamesStatus::Fine));
            wait(&|| *changes.borrow() == 1);
            assert!(matches!(names.of(file), (None, NamesStatus::Failed(..))));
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
