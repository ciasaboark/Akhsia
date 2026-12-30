// Release builds on Windows are GUI programs so no console window opens beside
// the application. Debug builds keep the console for `cargo run` output.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// The report file container and the thumbnail code live in `akhsia-core`, which the thumbnailers share. They are
// named here so that `crate::akh_wrapper` and `crate::thumbnail` keep working throughout the application.
use akhsia_core::{akh_wrapper, thumbnail};
mod app;
mod app_settings;
mod app_update;
mod appimage_desktop_integration;
mod application_database;
mod application_services;
mod assistant;
mod build_info;
mod chart_data;
mod chart_render;
mod chart_rules;
mod chart_style;
mod connection_storage;
mod analytics;
mod thumbnail_cache;
mod window_state;
mod crash_reporting;
mod export;
mod fonts;
mod formatting;
mod i18n;
mod icons;
mod image_render;
mod image_support;
mod import;
mod locale_format;
mod logging;
mod login_start;
mod odbc_properties;
mod platform;
mod render_pool;
mod prompt_format;
mod prompt_validation;
mod query_execution;
mod redaction;
mod report_storage;
mod scheduler;
mod sql_completion;
mod sql_dialects;
mod sql_format;
mod sql_names;
mod state;
mod system_tray;
mod template_catalog;
mod template_storage;
#[cfg(test)]
mod uat_data;
#[cfg(test)]
mod showcase_data;
mod ui;
mod session_end;
mod single_instance;
mod window_chrome;
#[cfg(windows)]
mod windows_integration;
mod windows_theme;

use app::AppModel;
use relm4::RelmApp;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

/// Delivers document-open requests even when they arrive before the root model exists.
static DOCUMENT_MESSAGES: relm4::MessageBroker<app::AppInput> = relm4::MessageBroker::new();

/// Reports a failure that prevents the application from starting, then exits.
///
/// A Windows release build has no console, so the message is also shown in a
/// GTK alert; otherwise the application would silently fail to open.
fn exit_with_startup_error(message: &str) -> ! {
    eprintln!("{message}");
    if relm4::gtk::init().is_ok() {
        let main_loop = glib::MainLoop::new(None, false);
        let dialog = relm4::gtk::AlertDialog::builder()
            .message("Akhsia could not start")
            .detail(message)
            .buttons(["Close"])
            .cancel_button(0)
            .default_button(0)
            .build();
        let quit = main_loop.clone();
        dialog.choose(
            None::<&relm4::gtk::Window>,
            None::<&relm4::gtk::gio::Cancellable>,
            move |_| quit.quit(),
        );
        main_loop.run();
    }
    std::process::exit(1);
}

/// Whether the GTK application exists yet, so that a request from a later launch does not reach for it too early.
static APPLICATION_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Acts, in the running instance, on what a later launch handed over: opens its files and brings the window forward.
fn handle_forwarded_launch(request: single_instance::Request) {
    if request.quit {
        // The installer needs the program's files. The checks for unsaved reports still run, and show their windows.
        DOCUMENT_MESSAGES.send(app::AppInput::ExitFromTray);
        return;
    }
    if request.activate && APPLICATION_READY.load(std::sync::atomic::Ordering::SeqCst) {
        relm4::main_application().activate();
    }
    // The broker queues these until the root model can receive them, as it does for a launch with files.
    for path in request.files {
        DOCUMENT_MESSAGES.send(app::AppInput::OpenReport { path });
    }
}

/// The marker the update helper waits for, when this copy was started by it.
static UPDATE_MARKER: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Tells the update helper that this copy has finished starting. Does nothing when no helper is waiting.
pub(crate) fn signal_update_ready() {
    if let Some(marker) = UPDATE_MARKER.get() {
        if let Err(error) = std::fs::write(marker, "started") {
            log::warn!("Unable to write the update start marker: {error}");
        }
    }
}

/// The file the update helper expects this copy to write once it has started. The helper gives the path in an
/// environment variable, because a path among the arguments would be read as a file to open.
fn update_marker_argument() -> Option<std::path::PathBuf> {
    std::env::var_os("AKHSIA_UPDATE_MARKER").map(std::path::PathBuf::from)
}

/// Makes the first launch for this data directory the running instance. A later launch hands its files to that
/// instance and ends here, instead of starting a second copy that would fail on the application database.
fn claim_single_instance() -> Option<single_instance::Instance> {
    let directory = application_database::ApplicationDatabase::data_directory().ok()?;
    // A launch at login only finds out whether Akhsia is running; it must not bring a hidden window back.
    let autostart = std::env::args_os().any(|arg| arg == "--autostart");
    // `--quit` asks the running copy to quit, as the installer does before it replaces the program. It never starts one.
    let quit = std::env::args_os().any(|arg| arg == "--quit");
    let request = if quit {
        Some(single_instance::Request { files: Vec::new(), activate: false, quit: true })
    } else {
        (!autostart).then(|| single_instance::Request {
            files: logging::file_arguments()
                .into_iter()
                // Resolves relative names against this launch's folder, and addresses such as file:///.
                .filter_map(|arg| relm4::gtk::gio::File::for_commandline_arg(arg).path())
                .collect(),
            activate: true,
            quit: false,
        })
    };
    match single_instance::claim(&directory, request.as_ref(), single_instance::FORWARD_PATIENCE) {
        // Nothing was running, so there is nothing to quit, and a launch that was only to quit does not start.
        _ if quit => std::process::exit(0),
        single_instance::Claim::Primary(instance) => {
            // The request runs on the main thread, where GTK may be used.
            let _ = instance.listen(|request| {
                glib::MainContext::default().invoke(move || handle_forwarded_launch(request));
            });
            Some(instance)
        }
        single_instance::Claim::Forwarded => std::process::exit(0),
        single_instance::Claim::Unavailable => None,
    }
}

/// Starts the Akhsia desktop application using the Relm4 component tree.
fn main() {
    // First of all, so that a launch that only hands its files to the running copy does no other work.
    let _single_instance = claim_single_instance();
    // Only the copy that keeps running writes the log, so that two copies never rotate the same file.
    let _log_handle = logging::start();
    log::info!(
        "Akhsia {} ({} {}, {}, {} build)",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        if cfg!(feature = "portable_config") { "portable" } else { "installed" },
        if cfg!(debug_assertions) { "debug" } else { "release" },
    );
    // A portable update that was interrupted is undone before anything reads the program files.
    #[cfg(all(windows, feature = "portable_config"))]
    app_update::recover_interrupted_update();
    // Reporting starts first, if the user allowed it, so that a crash while starting is reported too.
    analytics::mark_started();
    let settings = app_settings::PreferenceStore::open_or_default().settings().clone();
    crash_reporting::apply(&settings.analytics);
    analytics::apply(&settings.analytics);
    analytics::settings_snapshot(&settings);
    // A portable folder can be moved, and a build folder can be deleted. Registrations the user turned on follow this
    // copy, or are removed when their handler no longer exists; nothing new is registered.
    #[cfg(windows)]
    windows_integration::repair_registrations();
    if let Err(error) = platform::initialize_runtime() {
        // Report before the alert: the alert waits for the user to close it.
        crate::crash_reporting::report("startup.runtime", "failed");
        crate::crash_reporting::flush();
        exit_with_startup_error(&format!("Unable to initialize bundled runtime: {error}"));
    }
    /*
     * GTK reads this before window creation to decide whether to use
     * client-side decorations. Setting it before RelmApp initialization keeps
     * all Akhsia windows on host-provided titlebars where the platform/theme
     * honors GTK_CSD.
     */
    let _ = glib::setenv("GTK_CSD", "0", false);
    i18n::initialize();

    /*
     * The stable application id lets GTK/GIO route later launches in the same
     * user session back to the existing application instance where supported.
     */
    let autostart = std::env::args_os().any(|arg| arg == "--autostart");
    let application = RelmApp::new("com.akhsia.desktop")
        .with_broker(&DOCUMENT_MESSAGES)
        .visible_on_activate(false);
    window_chrome::install();
    if let Err(error) = fonts::initialize() {
        crate::crash_reporting::report("startup.fonts", "failed");
        crate::crash_reporting::flush();
        exit_with_startup_error(&format!("Unable to initialize report fonts: {error}"));
    }
    let gtk_application = relm4::main_application();
    APPLICATION_READY.store(true, std::sync::atomic::Ordering::SeqCst);
    // NON_UNIQUE: the single-instance claim above decides which copy runs. GLib's own check looks up the name on the
    // session bus, and on Windows a bus left behind by an earlier copy answers for a primary that is gone. A new copy
    // would then wait on it forever, with no window.
    gtk_application.set_flags(
        relm4::gtk::gio::ApplicationFlags::HANDLES_OPEN
            | relm4::gtk::gio::ApplicationFlags::HANDLES_COMMAND_LINE
            | relm4::gtk::gio::ApplicationFlags::NON_UNIQUE,
    );
    // Where the desktop has a session manager, GTK hears from it that the user is logging out or the computer is
    // shutting down, and closing the window then does not ask about scheduled reports. Windows has no such manager;
    // `session_end` asks the system itself.
    gtk_application.set_register_session(true);
    gtk_application.connect_query_end(|_| session_end::mark_ending());
    gtk_application.add_main_option(
        "autostart",
        0u8.into(),
        glib::OptionFlags::NONE,
        glib::OptionArg::None,
        "Start in the tray or minimized",
        None,
    );
    // Read by `logging::start` before GTK runs. It is registered here only so that GTK accepts it.
    gtk_application.add_main_option(
        "log-level",
        0u8.into(),
        glib::OptionFlags::NONE,
        glib::OptionArg::String,
        "Log level: error, warn, info, debug or trace",
        Some("LEVEL"),
    );
    let services = application_services::ApplicationServices::install(&gtk_application, autostart);
    gtk_application.connect_activate({
        let services = services.clone();
        move |_| services.activate_main()
    });
    gtk_application.connect_command_line(|application, command| {
        let autostart = command
            .options_dict()
            .lookup::<bool>("autostart")
            .ok()
            .flatten()
            .unwrap_or(false);
        // Login launch must not restore an already running, intentionally hidden instance.
        if autostart && command.is_remote() {
            return glib::ExitCode::SUCCESS;
        }
        application.activate();
        for argument in logging::file_arguments_from(command.arguments().into_iter().skip(1)) {
            if let Some(path) = command.create_file_for_arg(argument).path() {
                DOCUMENT_MESSAGES.send(app::AppInput::OpenReport { path });
            }
        }
        glib::ExitCode::SUCCESS
    });
    gtk_application.connect_open(|application, files, _hint| {
        // Relm4 creates the root model on activation. The broker queues file
        // messages until that model can receive them, including cold launches.
        application.activate();
        for file in files {
            if let Some(path) = file.path() {
                DOCUMENT_MESSAGES.send(app::AppInput::OpenReport { path });
            }
        }
    });
    icons::register();
    analytics::follow_focus(&relm4::main_application());
    // The update helper that started this copy waits for the marker. It is written once the database is open, so a copy
    // that stalls before then is rolled back instead of being left running.
    if let Some(marker) = update_marker_argument() {
        let _ = UPDATE_MARKER.set(marker);
    }
    application.run::<AppModel>(services.clone());
    log::info!("Akhsia closed");
    analytics::finish();
    services.shutdown();
}
