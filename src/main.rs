mod app;
mod app_settings;
mod connection_storage;
mod export;
mod import;
mod prompt_validation;
mod query_execution;
mod report_storage;
mod sql_completion;
mod state;
mod ui;

use app::AppModel;
use relm4::RelmApp;

/// Starts the Akhsia desktop application using the Relm4 component tree.
fn main() {
    let application = RelmApp::new("com.akhsia.desktop");
    application.run::<AppModel>(());
}
