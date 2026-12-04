//! The settings the assistant may know of. A setting is only listed here once somebody decides it should be, so that
//! new settings are not exposed by accident. The assistant's own settings and the analytics consent are never listed.

/// One setting, and where the Preferences window shows it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingKey {
    pub(crate) key: &'static str,
    /// The page of the Preferences window.
    pub(crate) section: &'static str,
    /// The title of the row or group that holds it.
    pub(crate) title: &'static str,
    pub(crate) about: &'static str,
}

const fn key(key: &'static str, section: &'static str, title: &'static str, about: &'static str) -> SettingKey {
    SettingKey { key, section, title, about }
}

const KEYS: &[SettingKey] = &[
    key("reports.default_author.name", "Reports", "Author Name", "The author filled in for new reports."),
    key("reports.default_author.contact", "Reports", "Author Contact", "The contact filled in for new reports."),
    key("view.table_layout.header.enabled", "Table Layout", "Custom Header Font", "Whether table headers use a custom style."),
    key("view.table_layout.header.style", "Table Layout", "Custom Header Font", "The custom style of table headers."),
    key("view.table_layout.body.enabled", "Table Layout", "Custom Body Font", "Whether table rows use a custom style."),
    key("view.table_layout.body.style", "Table Layout", "Custom Body Font", "The custom style of table rows."),
    key(
        "view.table_layout.alternate_body_background_enabled",
        "Table Layout",
        "Alternate background colors",
        "Whether every other table row is shaded.",
    ),
    key("view.table_layout.minimap_mode", "Table Layout", "Type", "How the table minimap is drawn."),
    key("view.table_layout.minimap_show_diff", "Table Layout", "Show Diff", "Whether the minimap marks where rows change."),
    key("view.table_layout.minimap_diff_sensitivity", "Table Layout", "Sensitivity", "How readily the minimap marks a change."),
    key("formats.null_display", "Formats", "Null Values", "How SQL null is shown."),
    key("formats.numbers", "Formats", "Numbers", "How numbers are shown."),
    key("formats.dates", "Formats", "Dates", "How dates are shown."),
    key("formats.times", "Formats", "Times", "How times of day are shown."),
    key("formats.date_times", "Formats", "Date-Times", "How dates with times are shown."),
    key("formats.durations", "Formats", "Durations", "How lengths of time are shown."),
    key("formats.booleans", "Formats", "Booleans", "How true and false are shown."),
    key("formats.strings", "Formats", "Strings", "How text is shown."),
    key("scheduler.enabled", "Scheduler", "Enable scheduler", "Whether scheduled reports run."),
    key("scheduler.tray_enabled", "Scheduler", "Enable system tray icon", "Whether the app keeps an icon in the system tray."),
    key("scheduler.start_at_login", "Scheduler", "Start Akhsia at login", "Whether the app starts when the user logs in."),
    key("notifications.job_started", "Notifications", "When a scheduled job starts", "Whether a starting job is announced."),
    key("notifications.job_completed", "Notifications", "When a scheduled job completes", "Whether a finished job is announced."),
    key("notifications.job_failed", "Notifications", "When a scheduled job fails", "Whether a failed job is announced."),
];

/// Only on Windows can the theme be chosen.
const WINDOWS_KEYS: &[SettingKey] = &[key("appearance.theme", "Appearance", "Visual theme", "How the app's controls look.")];

pub(crate) fn all() -> impl Iterator<Item = &'static SettingKey> {
    KEYS.iter().chain(if cfg!(windows) { WINDOWS_KEYS } else { &[] })
}

pub(crate) fn find(name: &str) -> Option<&'static SettingKey> {
    all().find(|setting| setting.key == name)
}
