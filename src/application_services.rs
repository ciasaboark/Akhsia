//! Initializes application-owned resources only after GTK elects a primary instance.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use relm4::gtk;
use relm4::tokio::{runtime::Runtime, sync::Mutex};

use crate::application_database::ApplicationDatabase;

/// Shared access to the internal database, serialized across background operations.
pub(crate) type SharedDatabase = Arc<Mutex<ApplicationDatabase>>;

/// Owns the runtime and database throughout the primary application's lifetime.
pub(crate) struct ApplicationServices {
    runtime: Runtime,
    database: OnceCell<SharedDatabase>,
    control: crate::scheduler::manager::SchedulerControl,
    scheduler: RefCell<Option<relm4::tokio::task::JoinHandle<()>>>,
    notifications: RefCell<Option<gtk::glib::SourceId>>,
    tray: RefCell<Option<crate::system_tray::TrayController>>,
    main_window: gtk::glib::WeakRef<gtk::ApplicationWindow>,
    autostart: bool,
    first_activation: Cell<bool>,
}

impl ApplicationServices {
    /// Registers before Relm4's startup handler, so migration errors prevent shell creation.
    pub(crate) fn install(application: &gtk::Application, autostart: bool) -> Rc<Self> {
        let services = Rc::new(Self {
            runtime: Runtime::new().expect("Unable to create application database runtime"),
            database: OnceCell::new(),
            control: Default::default(),
            scheduler: RefCell::new(None),
            notifications: RefCell::new(None),
            tray: RefCell::new(None),
            main_window: Default::default(),
            autostart,
            first_activation: Cell::new(true),
        });
        let startup_services = services.clone();
        application.connect_startup(move |application| {
            // GApplication emits startup only in the elected primary process.
            // Secondary launches therefore forward requests without touching SQLite.
            let directory = ApplicationDatabase::data_directory();
            let result = directory.clone().and_then(|directory| {
                startup_services
                    .runtime
                    .block_on(ApplicationDatabase::open(&directory))
            });
            match result {
                Ok(database) => {
                    let _ = startup_services
                        .database
                        .set(Arc::new(Mutex::new(database)));
                    // An update that started this copy is waiting for this, to know the copy has really started.
                    crate::signal_update_ready();
                    // The update check uses the database, so it starts only now that the database is open.
                    crate::app_update::start_background_check(
                        startup_services.database(),
                        startup_services.runtime.handle().clone(),
                    );
                    // How many scheduled jobs there are, for analytics; nothing about what they are.
                    let counted = startup_services.database();
                    startup_services.runtime.spawn(async move {
                        if let Ok(jobs) = counted.lock().await.jobs().await {
                            crate::analytics::track(
                                "scheduled_jobs",
                                serde_json::json!({
                                    "job_count": jobs.len(),
                                    "enabled_job_count": jobs.iter().filter(|job| job.enabled).count(),
                                }),
                            );
                        }
                    });
                    if let Ok(directory) = directory {
                        install_template_catalog(&startup_services, directory.join("templates"));
                    }
                    let assistant = crate::assistant::service::AssistantService::new(
                        startup_services.database(),
                        startup_services.runtime.handle().clone(),
                    );
                    crate::assistant::service::install(assistant.clone());
                    // Off the startup path, as it asks the database and perhaps the providers.
                    gtk::glib::idle_add_local_once(move || assistant.start_upkeep());
                    let (events, receiver) = std::sync::mpsc::channel();
                    let task = startup_services
                        .runtime
                        .spawn(crate::scheduler::manager::run(
                            startup_services.database(),
                            startup_services.control.clone(),
                            events,
                        ));
                    *startup_services.scheduler.borrow_mut() = Some(task);
                    *startup_services.notifications.borrow_mut() = Some(install_notifications(
                        application,
                        startup_services.database(),
                        receiver,
                    ));
                }
                Err(error) => {
                    // Stop Relm4's later handler: no root model or schedule manager
                    // may start if another session owns this data or migration fails.
                    application.stop_signal_emission_by_name("startup");
                    show_startup_error(application, &error);
                }
            }
        });
        services
    }

    /// Returns the initialized pool for work owned by the primary application's UI.
    pub(crate) fn database(&self) -> SharedDatabase {
        self.database
            .get()
            .expect("Primary startup must initialize the database")
            .clone()
    }

    /// Exposes revocation only; windows cannot bypass the typed SQL approval boundary.
    pub(crate) fn scheduler_control(&self) -> crate::scheduler::manager::SchedulerControl {
        self.control.clone()
    }

    /// Attaches optional desktop support after the primary root component exists.
    pub(crate) fn attach_shell(
        &self,
        window: &gtk::ApplicationWindow,
        input: relm4::Sender<crate::app::AppInput>,
    ) {
        self.main_window.set(Some(window));
        *self.tray.borrow_mut() = Some(crate::system_tray::TrayController::install(
            &relm4::main_application(),
            window,
            input,
            self.autostart,
        ));
    }

    /// Restores normal launches while letting the first login launch choose its tray state.
    pub(crate) fn activate_main(&self) {
        if self.first_activation.replace(false) && self.autostart {
            return;
        }
        if let Some(window) = self.main_window.upgrade() {
            // Showing and presenting are not enough for a window the user minimized or sent to the tray: it has to be
            // brought back first, or it only blinks in the taskbar.
            window.set_visible(true);
            window.unminimize();
            window.present();
        }
    }

    /// Hiding is allowed only after native icon creation succeeds with a reachable host.
    pub(crate) fn tray_available(&self) -> bool {
        self.tray
            .borrow()
            .as_ref()
            .is_some_and(|tray| tray.available())
    }

    /// Closes pooled connections before the runtime or ownership lock can disappear.
    pub(crate) fn shutdown(&self) {
        self.control.stop();
        self.tray.borrow_mut().take();
        if let Some(source) = self.notifications.borrow_mut().take() {
            source.remove();
        }
        if let Some(mut task) = self.scheduler.borrow_mut().take() {
            self.runtime.block_on(async {
                if relm4::tokio::time::timeout(std::time::Duration::from_secs(5), &mut task)
                    .await
                    .is_err()
                {
                    task.abort();
                }
            });
        }
        if let Some(database) = self.database.get() {
            let result = self
                .runtime
                .block_on(async { database.lock().await.connection().clone().close().await });
            if let Err(error) = result {
                log::error!("Unable to close application database: {error}");
            }
        }
    }
}

/// Bridges lifecycle events onto GTK and registers a stable reveal-output application action.
/// Makes the template catalog available to the windows, and clears out deleted templates a few
/// minutes after startup, when the application is no longer busy starting.
fn install_template_catalog(services: &Rc<ApplicationServices>, directory: std::path::PathBuf) {
    let catalog = crate::template_catalog::TemplateCatalog::new(
        services.database(),
        services.runtime.handle().clone(),
        directory,
    );
    crate::template_catalog::install(catalog.clone());
    // Between two and ten minutes in, at a random moment, so launches do not all clean up together.
    let delay = gtk::glib::random_int_range(120, 601) as u32;
    gtk::glib::timeout_add_seconds_local_once(delay, move || {
        // A template with an editor open is kept, however long ago it was deleted.
        let open = crate::ui::template_editor_window::open_template_ids();
        match catalog.purge(&open) {
            Ok(0) => (),
            Ok(removed) => log::info!("Removed {removed} deleted template file(s)."),
            Err(error) => {
                log::warn!("Deleted templates could not be cleared out: {error}");
                crate::crash_reporting::report("templates.purge", "failed");
            }
        }
    });
}

fn install_notifications(
    application: &gtk::Application,
    database: SharedDatabase,
    events: std::sync::mpsc::Receiver<crate::scheduler::manager::SchedulerEvent>,
) -> gtk::glib::SourceId {
    use gtk::gio;
    use gtk::glib::variant::ToVariant;
    let reveal = gio::SimpleAction::new(
        "reveal-scheduled-output",
        Some(gtk::glib::VariantTy::STRING),
    );
    reveal.connect_activate(move |_, parameter| {
        let Some(id) = parameter.and_then(|value| value.str()).map(str::to_owned) else {
            return;
        };
        let database = database.clone();
        gtk::glib::spawn_future_local(async move {
            let result =
                relm4::spawn(async move { database.lock().await.run_record(&id).await }).await;
            if let Ok(Ok(Some(record))) = result {
                if let Some(json) = record.outputs_json {
                    if let Ok(paths) = serde_json::from_str::<Vec<std::path::PathBuf>>(&json) {
                        if let Some(path) = paths.first() {
                            let target = if path.exists() {
                                Some(path.as_path())
                            } else {
                                path.parent().filter(|parent| parent.is_dir())
                            };
                            if let Some(target) = target {
                                if target.is_file() {
                                    showfile::show_path_in_file_manager(target);
                                } else {
                                    // Revealing a directory selects it in its parent;
                                    // a missing export should open its folder instead.
                                    gio::AppInfo::launch_default_for_uri_async(
                                        &gio::File::for_path(target).uri(),
                                        None::<&gio::AppLaunchContext>,
                                        None::<&gio::Cancellable>,
                                        |result| {
                                            if let Err(error) = result {
                                                log::warn!("Unable to open scheduled export folder: {error}");
                                            }
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
            }
        });
    });
    application.add_action(&reveal);
    let application = application.downgrade();
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
        let Some(application) = application.upgrade() else {
            return gtk::glib::ControlFlow::Break;
        };
        for event in events.try_iter() {
            let Ok(store) = crate::app_settings::PreferenceStore::open() else {
                continue;
            };
            let preferences = &store.settings().notifications;
            use crate::scheduler::manager::SchedulerEvent;
            let (id, title, body, reveal) = match event {
                SchedulerEvent::Started { id, name } if preferences.job_started => {
                    (id, "Scheduled Report Started", name, false)
                }
                SchedulerEvent::Finished {
                    id,
                    name,
                    status,
                    message,
                    outputs,
                } if status == "completed" && preferences.job_completed => (
                    id,
                    "Scheduled Report Completed",
                    format!("{name}: {message}"),
                    !outputs.is_empty(),
                ),
                SchedulerEvent::Finished {
                    id,
                    name,
                    status,
                    message,
                    ..
                } if status == "failed" && preferences.job_failed => (
                    id,
                    "Scheduled Report Failed",
                    format!("{name}: {message}"),
                    false,
                ),
                _ => continue,
            };
            let notification = gio::Notification::new(title);
            notification.set_body(Some(&body));
            if reveal && !cfg!(target_os = "windows") {
                notification.add_button_with_target_value(
                    "Show in Folder",
                    "app.reveal-scheduled-output",
                    Some(&id.to_variant()),
                );
            }
            application.send_notification(Some(&format!("scheduled-{id}")), &notification);
        }
        gtk::glib::ControlFlow::Continue
    })
}

/// Presents an accessible error window without constructing a usable application shell.
fn show_startup_error(application: &gtk::Application, error: &str) {
    crate::crash_reporting::report("startup.database", "failed");
    let alert = adw::MessageDialog::new(
        None::<&gtk::Window>,
        Some("Unable to Start Akhsia"),
        Some(error),
    );
    alert.set_application(Some(application));
    alert.add_response("close", "Close");
    alert.set_default_response(Some("close"));
    alert.set_close_response("close");
    let application = application.clone();
    alert.connect_response(None, move |_, _| {
        crate::crash_reporting::flush();
        application.quit();
    });
    alert.present();
}
