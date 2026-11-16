mod akh_wrapper;
mod app;
mod app_settings;
mod appimage_desktop_integration;
mod build_info;
mod connection_storage;
mod odbc_properties;
mod export;
mod fonts;
mod formatting;
mod i18n;
mod icons;
mod locale_format;
mod image_render;
mod image_support;
mod import;
mod prompt_validation;
mod platform;
mod query_execution;
mod report_storage;
mod sql_completion;
mod state;
mod template_storage;
mod ui;
#[cfg(test)]
mod uat_data;

use app::AppModel;
use relm4::RelmApp;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

/// Delivers document-open requests even when they arrive before the root model exists.
static DOCUMENT_MESSAGES: relm4::MessageBroker<app::AppInput> = relm4::MessageBroker::new();

/// Starts the Akhsia desktop application using the Relm4 component tree.
fn main() {
    if let Err(error) = platform::initialize_runtime() {
        eprintln!("Unable to initialize bundled runtime: {error}");
        std::process::exit(1);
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
    let application = RelmApp::new("com.akhsia.desktop").with_broker(&DOCUMENT_MESSAGES);
    if let Err(error) = fonts::initialize() {
        eprintln!("Unable to initialize report fonts: {error}");
        std::process::exit(1);
    }
    let gtk_application = relm4::main_application();
    gtk_application.set_flags(relm4::gtk::gio::ApplicationFlags::HANDLES_OPEN);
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
    application.run::<AppModel>(());
}
