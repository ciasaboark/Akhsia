mod akh_wrapper;
mod app;
mod app_settings;
mod appimage_desktop_integration;
mod build_info;
mod connection_storage;
mod odbc_properties;
mod export;
mod i18n;
mod icons;
mod locale_format;
mod image_render;
mod image_support;
mod import;
mod prompt_validation;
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

/// Starts the Akhsia desktop application using the Relm4 component tree.
fn main() {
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
    let application = RelmApp::new("com.akhsia.desktop");
    icons::register();
    application.run::<AppModel>(());
}
