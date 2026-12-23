//! Writes the application's log to a rotating file, and works out how much of it to record.
//!
//! The level comes from, in order of precedence: the build's default (`debug` for debug builds, `info` otherwise), the
//! `AKHSIA_LOG_LEVEL` environment variable, and the `--log-level <LEVEL>` command line option. Level names are not case
//! sensitive. A value that is not a level is reported and ignored.
//!
//! The log is kept beside the program for a portable build, and in the per-user data folder otherwise. It rotates at
//! 5 MB and keeps the last three files.

use flexi_logger::{Cleanup, Criterion, DeferredNow, Duplicate, FileSpec, LogSpecification, Logger, LoggerHandle, Naming, WriteMode};
use log::LevelFilter;
use std::ffi::OsString;
use std::path::PathBuf;

const LEVEL_OPTION: &str = "--log-level";
/// The option that gives the update helper's start marker. Its value is a path, not a file to open.
const UPDATE_MARKER_OPTION: &str = "--update-marker";
const LEVEL_VARIABLE: &str = "AKHSIA_LOG_LEVEL";
const LOG_FILE_BYTES: u64 = 5 * 1024 * 1024;
const KEPT_LOG_FILES: usize = 3;

/// The level recorded when no environment variable or option asks for another. Debug builds stop short of `trace`,
/// which the database and network crates use for every call and which fills a log file in minutes; ask for it with
/// `--log-level trace` when it is needed.
fn default_level() -> LevelFilter {
    if cfg!(debug_assertions) { LevelFilter::Debug } else { LevelFilter::Info }
}

/// Starts writing the log. The returned handle must stay alive for as long as the program runs. A failure to start is
/// reported on the console and the program carries on without a log file.
pub fn start() -> Option<LoggerHandle> {
    let mut level = default_level();
    let mut problems = Vec::new();
    match environment_level() {
        Ok(Some(chosen)) => level = chosen,
        Ok(None) => {}
        Err(problem) => problems.push(problem),
    }
    match command_line_level() {
        Ok(Some(chosen)) => level = chosen,
        Ok(None) => {}
        Err(problem) => problems.push(problem),
    }
    let started = log_directory().and_then(|directory| start_writing(level, directory));
    match started {
        Ok(handle) => {
            log_panics();
            for problem in &problems {
                log::warn!("{problem}");
            }
            log::info!("Logging at {level} level");
            Some(handle)
        }
        Err(error) => {
            eprintln!("Akhsia could not write its log file: {error}");
            for problem in &problems {
                eprintln!("{problem}");
            }
            None
        }
    }
}

/// Writes a panic to the log, where and why, before the hook that was there runs: the one that prints it, and later
/// the crash reporter's, which wraps this one.
fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| String::from("no message"));
        let place = info.location().map_or_else(|| String::from("an unknown place"), |location| format!("{}:{}", location.file(), location.line()));
        log::error!("Akhsia stopped on an error at {place}: {message}");
        previous(info);
    }));
}

/// The arguments after the program name that name files to open. Options, and the value of `--log-level`, are left out.
pub fn file_arguments() -> Vec<OsString> {
    file_arguments_from(std::env::args_os().skip(1))
}

/// The same selection as [`file_arguments`], for the arguments of any launch, such as one forwarded from a second copy.
pub fn file_arguments_from(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut files = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        // The value of an option is not a file. The update helper's marker path is one of these values.
        if arg == LEVEL_OPTION || arg == UPDATE_MARKER_OPTION {
            args.next();
        } else if !arg.to_string_lossy().starts_with('-') {
            files.push(arg);
        }
    }
    files
}

fn environment_level() -> Result<Option<LevelFilter>, String> {
    match std::env::var(LEVEL_VARIABLE) {
        Ok(value) => parse_level(&value)
            .map(Some)
            .ok_or_else(|| unknown_level(&value, LEVEL_VARIABLE)),
        Err(_) => Ok(None),
    }
}

fn command_line_level() -> Result<Option<LevelFilter>, String> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg != LEVEL_OPTION {
            continue;
        }
        let Some(value) = args.next() else {
            return Err(format!("{LEVEL_OPTION} needs a level: error, warn, info, debug or trace."));
        };
        let value = value.to_string_lossy().into_owned();
        return parse_level(&value)
            .map(Some)
            .ok_or_else(|| unknown_level(&value, LEVEL_OPTION));
    }
    Ok(None)
}

/// Accepts the five levels that record something, in any letter case. `off` is refused, since it would switch logging off.
fn parse_level(value: &str) -> Option<LevelFilter> {
    match value.trim().parse::<LevelFilter>() {
        Ok(LevelFilter::Off) | Err(_) => None,
        Ok(level) => Some(level),
    }
}

fn unknown_level(value: &str, source: &str) -> String {
    format!("\"{value}\" from {source} is not a log level. Use error, warn, info, debug or trace.")
}

/// Libraries whose lines carry what the log must not: relm4 writes every message a component is sent, whole, at `info`,
/// and those messages hold query results, report contents and connection settings. sqlparser writes about a thousand
/// lines at `debug` for each query it parses. Only their warnings are kept.
const QUIETED: [&str; 2] = ["relm4", "sqlparser"];

/// What is asked of the log: `level` for everything, except the libraries that are kept to their warnings.
fn specification(level: LevelFilter) -> LogSpecification {
    let mut specification = LogSpecification::builder();
    specification.default(level);
    for module in QUIETED {
        specification.module(module, level.min(LevelFilter::Warn));
    }
    specification.build()
}

/// Writes a line: when, how important, where from, and the message with every secret in it replaced.
fn write_line(out: &mut dyn std::io::Write, now: &mut DeferredNow, record: &log::Record) -> std::io::Result<()> {
    let message = crate::redaction::for_log(&record.args().to_string());
    write!(out, "{} {:<5} [{}] {message}", now.format("%Y-%m-%d %H:%M:%S%.3f"), record.level(), record.target())
}

fn start_writing(level: LevelFilter, directory: PathBuf) -> Result<LoggerHandle, String> {
    let mut logger = Logger::with(specification(level))
        .format_for_files(write_line)
        .format_for_stderr(write_line)
        .log_to_file(FileSpec::default().directory(directory).basename("akhsia").suffix("log"))
        .rotate(
            Criterion::Size(LOG_FILE_BYTES),
            Naming::Numbers,
            Cleanup::KeepLogFiles(KEPT_LOG_FILES),
        )
        // Written as each line is logged, so the last lines before a crash or a forced exit are kept.
        .write_mode(WriteMode::Direct);
    if cfg!(debug_assertions) {
        // A debug build run from `cargo run` also shows the log in that terminal.
        logger = logger.duplicate_to_stderr(Duplicate::All);
    }
    logger.start().map_err(|error| error.to_string())
}

/// The folder for the log file: `logs` beside the program for a portable build, otherwise `logs` in the per-user data
/// folder.
fn log_directory() -> Result<PathBuf, String> {
    if cfg!(feature = "portable_config") {
        let executable = std::env::current_exe()
            .map_err(|error| format!("Unable to resolve the executable path: {error}"))?;
        return executable
            .parent()
            .map(|folder| folder.join("logs"))
            .ok_or_else(|| "Unable to determine the executable directory for the log.".to_owned());
    }
    directories::ProjectDirs::from("com", "Akhsia", "Akhsia")
        .map(|dirs| dirs.data_local_dir().join("logs"))
        .ok_or_else(|| "Unable to resolve the per-user data directory for the log.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_update_marker_path_is_not_a_file_to_open() {
        let args = ["--update-marker", r"C:\Akhsia\update-start.marker", "report.akh"].map(OsString::from);
        assert_eq!(file_arguments_from(args), vec![OsString::from("report.akh")]);
    }

    #[test]
    fn level_names_are_accepted_in_any_case() {
        assert_eq!(parse_level("TRACE"), Some(LevelFilter::Trace));
        assert_eq!(parse_level("Debug"), Some(LevelFilter::Debug));
        assert_eq!(parse_level(" info "), Some(LevelFilter::Info));
        assert_eq!(parse_level("warn"), Some(LevelFilter::Warn));
        assert_eq!(parse_level("ERROR"), Some(LevelFilter::Error));
    }

    /// A line as it is written to the log file.
    fn written(target: &str, message: std::fmt::Arguments) -> String {
        let mut out = Vec::new();
        let record = log::Record::builder().args(message).level(log::Level::Warn).target(target).build();
        write_line(&mut out, &mut DeferredNow::new(), &record).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn a_line_has_its_time_level_and_source_and_no_secrets() {
        let line = written("akhsia::query", format_args!("Connecting with {}", "Server=db;PWD=hunter2"));
        let (time, rest) = line.split_at(23);
        assert!(time.chars().filter(char::is_ascii_digit).count() == 17, "the time is first: {line}");
        assert_eq!(rest, " WARN  [akhsia::query] Connecting with Server=db;PWD=REDACTED_PASSWORD");
    }

    #[test]
    fn libraries_that_write_whole_messages_are_kept_to_their_warnings() {
        for level in [LevelFilter::Trace, LevelFilter::Info, LevelFilter::Warn, LevelFilter::Error] {
            let specification = specification(level);
            for library in ["relm4", "sqlparser"] {
                let own = specification.module_filters().iter().find(|filter| filter.module_name.as_deref() == Some(library)).expect("it has its own level");
                assert_eq!(own.level_filter, level.min(LevelFilter::Warn), "{library}");
            }
            let default = specification.module_filters().iter().find(|filter| filter.module_name.is_none()).expect("a default level");
            assert_eq!(default.level_filter, level);
        }
    }

    #[test]
    fn values_that_are_not_levels_are_refused() {
        assert_eq!(parse_level("off"), None);
        assert_eq!(parse_level("verbose"), None);
        assert_eq!(parse_level(""), None);
    }
}
