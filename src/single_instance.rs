//! One running Akhsia per data directory, and a way for a second launch to hand its files to the first.
//!
//! A file manager opens a document by starting the program with its path. With D-Bus, GLib forwards that launch to
//! the running copy, but Windows and macOS have no session bus, so every launch would become a second full instance
//! and fail on the application database. This module does the forwarding itself, the same way on every platform:
//!
//! - **Who is first.** A launch takes an OS file lock in the data directory. The lock is released when the process
//!   ends, however it ends, so a crash never leaves a stale owner. Separate data directories (such as two portable
//!   folders) are separate instances.
//! - **How a later launch reaches it.** The first instance listens on a local socket (a named pipe on Windows, a Unix
//!   socket elsewhere) whose name comes from the data directory. A later launch sends its files and whether to bring
//!   the window forward, waits for an acknowledgement, and exits.
//! - **Who may ask.** The first instance writes a random token to a file in the data directory, which only the
//!   current user can read, and ignores requests that do not carry it. Other local users cannot make it open files.
//!
//! Only `.akh` files that exist are accepted, a limited number, and nothing else is acted on.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream, ToNsName, prelude::*};
use serde::{Deserialize, Serialize};

/// The largest request that is read, in bytes.
const MAX_REQUEST_BYTES: u64 = 64 * 1024;
/// The most files that one request may name.
const MAX_FILES: usize = 64;
/// How long a launch waits for the first instance to answer before it gives up on forwarding.
pub(crate) const FORWARD_PATIENCE: Duration = Duration::from_secs(5);
/// How long one attempt to talk to the first instance may take.
const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(3);

/// What a later launch asks the running instance to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Request {
    /// Report files to open, as absolute paths.
    pub(crate) files: Vec<PathBuf>,
    /// Whether to bring the application window forward.
    pub(crate) activate: bool,
    /// Whether to ask the application to quit. Sent by the installer, which has to replace the program's files, and
    /// which cannot ask a program that sits hidden in the notification area to close by closing its window.
    #[serde(default)]
    pub(crate) quit: bool,
}

/// A request with the token that shows it comes from this user's own launch.
#[derive(Serialize, Deserialize)]
struct Envelope {
    token: String,
    request: Request,
}

/// What this launch is, among the launches that share a data directory.
pub(crate) enum Claim {
    /// This launch is the first, and must keep the guard for as long as it runs.
    Primary(Instance),
    /// The first instance took the request. This launch has nothing more to do.
    Forwarded,
    /// The state could not be established (for example, the data directory is not writable), so the launch carries on
    /// alone, as it did before this module existed, and reports its own problem if there is one.
    Unavailable,
}

/// The first instance: owns the lock for as long as it is alive.
pub(crate) struct Instance {
    _lock: File,
    directory: PathBuf,
    token: String,
}

/// Decides whether this launch is the first. If it is not, `forward` (when there is one) is handed to the first
/// instance, and the launch can end. A launch with nothing to forward, such as the automatic one at login, only
/// finds out whether there is a first instance.
pub(crate) fn claim(directory: &Path, forward: Option<&Request>, patience: Duration) -> Claim {
    let lock = match std::fs::create_dir_all(directory).and_then(|()| {
        OpenOptions::new().read(true).write(true).create(true).truncate(false).open(directory.join("instance.lock"))
    }) {
        Ok(lock) => lock,
        Err(_) => return Claim::Unavailable,
    };
    match lock.try_lock() {
        Ok(()) => {
            let token = new_token();
            match write_token(directory, &token) {
                Ok(()) => Claim::Primary(Instance { _lock: lock, directory: directory.to_path_buf(), token }),
                Err(_) => Claim::Unavailable,
            }
        }
        Err(TryLockError::WouldBlock) => match forward {
            None => Claim::Forwarded,
            Some(request) if forward_to_primary(directory, request, patience) => Claim::Forwarded,
            // The first instance never answered. Carry on, and let the usual checks speak.
            Some(_) => Claim::Unavailable,
        },
        Err(TryLockError::Error(_)) => Claim::Unavailable,
    }
}

impl Instance {
    /// Starts listening for later launches. `on_request` is called, on another thread, for each valid request.
    pub(crate) fn listen(&self, on_request: impl Fn(Request) + Send + Sync + 'static) -> io::Result<()> {
        let listener = ListenerOptions::new().name(socket_name(&self.directory)?).try_overwrite(true).create_sync()?;
        let token = self.token.clone();
        let on_request = std::sync::Arc::new(on_request);
        std::thread::Builder::new().name(String::from("akhsia-single-instance")).spawn(move || {
            for connection in listener.incoming().filter_map(Result::ok) {
                // One thread per connection, so that a client that stalls cannot hold up the others.
                let (token, on_request) = (token.clone(), on_request.clone());
                let _ = std::thread::Builder::new()
                    .name(String::from("akhsia-single-instance-request"))
                    .spawn(move || serve(connection, &token, on_request.as_ref()));
            }
        })?;
        Ok(())
    }
}

/// Reads one request from a connection, answers it, and passes it on if it is valid.
fn serve(connection: Stream, token: &str, on_request: &dyn Fn(Request)) {
    let mut reader = BufReader::new(connection.take(MAX_REQUEST_BYTES));
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let Ok(envelope) = serde_json::from_str::<Envelope>(&line) else { return };
    if !same_token(&envelope.token, token) {
        return;
    }
    let request = accept(envelope.request);
    // The acknowledgement goes first, so that the launch that is waiting can end at once.
    let mut connection = reader.into_inner().into_inner();
    let _ = connection.write_all(b"ok\n");
    let _ = connection.flush();
    on_request(request);
}

/// Keeps only what may be acted on: existing `.akh` files that are given as absolute paths, and not too many.
fn accept(request: Request) -> Request {
    let files = request
        .files
        .into_iter()
        .filter(|path| {
            path.is_absolute()
                && path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("akh"))
                && path.is_file()
        })
        .take(MAX_FILES)
        .collect();
    Request { files, activate: request.activate, quit: request.quit }
}

/// Hands a request to the first instance, retrying while it may still be starting. Gives up after `patience`.
fn forward_to_primary(directory: &Path, request: &Request, patience: Duration) -> bool {
    let deadline = Instant::now() + patience;
    // Explorer starts this process, so it holds the right to take the foreground; pass that on to the first instance.
    allow_foreground();
    loop {
        if let Some(token) = read_token(directory) {
            if attempt(directory, &token, request) {
                return true;
            }
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// One try at sending the request and getting the acknowledgement, with a time limit.
fn attempt(directory: &Path, token: &str, request: &Request) -> bool {
    let message = match serde_json::to_string(&Envelope { token: token.to_owned(), request: request.clone() }) {
        Ok(message) => message,
        Err(_) => return false,
    };
    let directory = directory.to_path_buf();
    let (done, answer) = mpsc::channel();
    // The streams have no time limit of their own, so the attempt runs on a thread that can be abandoned.
    std::thread::spawn(move || {
        let sent = (|| -> io::Result<bool> {
            let stream = Stream::connect(socket_name(&directory)?)?;
            let mut reader = BufReader::new(stream);
            reader.get_mut().write_all(message.as_bytes())?;
            reader.get_mut().write_all(b"\n")?;
            reader.get_mut().flush()?;
            let mut reply = String::new();
            reader.read_line(&mut reply)?;
            Ok(reply.trim() == "ok")
        })();
        let _ = done.send(sent.unwrap_or(false));
    });
    answer.recv_timeout(ATTEMPT_TIMEOUT).unwrap_or(false)
}

/// The name of the socket: the same for every launch that shares a data directory, and different otherwise.
fn socket_name(directory: &Path) -> io::Result<interprocess::local_socket::Name<'static>> {
    let hash = blake3::hash(directory.to_string_lossy().as_bytes()).to_hex();
    format!("akhsia-{}", &hash[..24]).to_ns_name::<GenericNamespaced>()
}

/// A random token that a request must carry.
fn new_token() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

fn token_path(directory: &Path) -> PathBuf {
    directory.join("instance.token")
}

/// Writes the token where only the current user can read it.
fn write_token(directory: &Path, token: &str) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(token_path(directory))?;
    #[cfg(unix)]
    {
        // A token file that already existed keeps its old permissions, so set them again.
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(token.as_bytes())
}

fn read_token(directory: &Path) -> Option<String> {
    let token = std::fs::read_to_string(token_path(directory)).ok()?;
    let token = token.trim();
    (!token.is_empty()).then(|| token.to_owned())
}

/// Compares tokens without stopping at the first difference.
fn same_token(given: &str, expected: &str) -> bool {
    given.len() == expected.len() && given.bytes().zip(expected.bytes()).fold(0u8, |diff, (a, b)| diff | (a ^ b)) == 0
}

/// Lets the first instance take the foreground, which Windows otherwise allows only to the process that was just
/// launched by the user. Other platforms do not restrict this.
fn allow_foreground() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn AllowSetForegroundWindow(process_id: u32) -> i32;
        }
        const ASFW_ANY: u32 = u32::MAX;
        // SAFETY: a plain call with a constant argument.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};

    fn scratch_directory(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!("akhsia-single-instance-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    /// A first instance in a scratch directory, with the requests it receives on a channel.
    fn primary(directory: &Path) -> (Instance, Receiver<Request>) {
        let Claim::Primary(instance) = claim(directory, None, Duration::ZERO) else { panic!("the first launch is primary") };
        let (sender, requests) = channel();
        let sender = std::sync::Mutex::new(sender);
        instance.listen(move |request| sender.lock().unwrap().send(request).unwrap()).unwrap();
        (instance, requests)
    }

    fn report_file(directory: &Path, name: &str) -> PathBuf {
        let path = directory.join(name);
        std::fs::write(&path, b"report").unwrap();
        path
    }

    #[test]
    fn the_first_launch_is_primary_and_a_later_one_is_not() {
        let directory = scratch_directory("roles");
        let first = claim(&directory, None, Duration::ZERO);
        assert!(matches!(first, Claim::Primary(_)));
        // Nothing to forward: the later launch only learns that someone else is running.
        assert!(matches!(claim(&directory, None, Duration::ZERO), Claim::Forwarded));
        drop(first);
        // The lock goes with the owner, so the next launch is first again.
        assert!(matches!(claim(&directory, None, Duration::ZERO), Claim::Primary(_)));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_later_launch_hands_its_files_to_the_first() {
        let directory = scratch_directory("forward");
        let (_instance, requests) = primary(&directory);
        let file = report_file(&directory, "My Report.akh");
        let request = Request { files: vec![file.clone()], activate: true, quit: false };
        assert!(matches!(claim(&directory, Some(&request), Duration::from_secs(5)), Claim::Forwarded));
        assert_eq!(requests.recv_timeout(Duration::from_secs(5)).unwrap(), request);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_launch_with_no_files_asks_only_to_come_forward() {
        let directory = scratch_directory("activate");
        let (_instance, requests) = primary(&directory);
        let request = Request { files: vec![], activate: true, quit: false };
        assert!(matches!(claim(&directory, Some(&request), Duration::from_secs(5)), Claim::Forwarded));
        assert_eq!(requests.recv_timeout(Duration::from_secs(5)).unwrap(), request);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_request_to_quit_reaches_the_first_instance_and_an_older_request_does_not_ask_for_it() {
        let directory = scratch_directory("quit");
        let (_instance, requests) = primary(&directory);
        let request = Request { files: vec![], activate: false, quit: true };
        assert!(matches!(claim(&directory, Some(&request), Duration::from_secs(5)), Claim::Forwarded));
        let received = requests.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(received.quit && !received.activate);
        // A request from a version that had no such field says nothing about quitting.
        let older: Request = serde_json::from_str(r#"{"files":[],"activate":true}"#).unwrap();
        assert!(!older.quit);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn only_existing_akh_files_with_absolute_paths_are_accepted() {
        let directory = scratch_directory("accept");
        let good = report_file(&directory, "a.AKH");
        let wrong_type = report_file(&directory, "a.txt");
        let request = Request {
            files: vec![good.clone(), wrong_type, directory.join("missing.akh"), PathBuf::from("relative.akh"), directory.clone()],
            activate: false,
            quit: false,
        };
        assert_eq!(accept(request).files, vec![good]);
        let many = (0..MAX_FILES + 10).map(|_| report_file(&directory, "b.akh")).collect();
        assert_eq!(accept(Request { files: many, activate: false, quit: false }).files.len(), MAX_FILES);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_request_without_the_token_is_ignored() {
        let directory = scratch_directory("token");
        let (_instance, requests) = primary(&directory);
        let file = report_file(&directory, "c.akh");
        let request = Request { files: vec![file], activate: true, quit: false };
        assert!(!attempt(&directory, "not the token", &request), "no acknowledgement is given");
        assert!(requests.recv_timeout(Duration::from_millis(300)).is_err(), "and nothing is passed on");
        let token = read_token(&directory).unwrap();
        assert!(attempt(&directory, &token, &request));
        assert!(requests.recv_timeout(Duration::from_secs(5)).is_ok());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_first_instance_that_never_answers_does_not_hang_a_later_launch() {
        let directory = scratch_directory("silent");
        // The lock is held and a token exists, but nobody listens.
        let first = claim(&directory, None, Duration::ZERO);
        assert!(matches!(first, Claim::Primary(_)));
        let request = Request { files: vec![], activate: true, quit: false };
        let started = Instant::now();
        assert!(matches!(claim(&directory, Some(&request), Duration::from_millis(300)), Claim::Unavailable));
        assert!(started.elapsed() < Duration::from_secs(10));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn separate_data_directories_are_separate_instances() {
        let (one, two) = (scratch_directory("one"), scratch_directory("two"));
        let first = claim(&one, None, Duration::ZERO);
        let second = claim(&two, None, Duration::ZERO);
        assert!(matches!(first, Claim::Primary(_)) && matches!(second, Claim::Primary(_)));
        assert_ne!(socket_name(&one).unwrap(), socket_name(&two).unwrap());
        std::fs::remove_dir_all(one).unwrap();
        std::fs::remove_dir_all(two).unwrap();
    }

    #[test]
    fn tokens_are_compared_whole() {
        assert!(same_token("abc", "abc"));
        assert!(!same_token("abc", "abd"));
        assert!(!same_token("abc", "abcd"));
        assert!(!same_token("", "abc"));
    }
}
