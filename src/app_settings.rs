use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use directories::BaseDirs;
use directories::ProjectDirs;
use relm4::gtk::glib::{self, UserDirectory};
use serde::{Deserialize, Serialize};

use crate::export::format::ExportFormat;
use crate::formatting::{
    BooleanFormat, DurationFormat, FormatSettings, NumberFormat, StringFormat, TemporalFormat,
};
use crate::state::ConnectionProfile;
use crate::state::TextAlignmentV1;

/// Lowest allowed minimap diff sensitivity value.
pub(crate) const MINIMAP_DIFF_SENSITIVITY_MIN: f64 = 0.1;
/// Highest allowed minimap diff sensitivity value.
pub(crate) const MINIMAP_DIFF_SENSITIVITY_MAX: f64 = 1.0;

/// Stores all persisted application preferences.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct AppSettings {
    /// Controls automatic report dispatch; disabled for existing and new profiles.
    pub(crate) scheduler: SchedulerSettings,
    /// Independent scheduled-job notification preferences.
    pub(crate) notifications: NotificationSettings,
    /// Preferences used when creating or editing reports.
    pub(crate) reports: ReportsSettings,
    /// Preferences used when rendering report layouts.
    pub(crate) view: ViewSettings,
    /// Default formats for numbers, dates, times, durations, booleans, text and nulls.
    pub(crate) formats: FormatSettings,
    /// Optional visual theme (the Windows-style themes are offered on Windows only).
    pub(crate) appearance: AppearanceSettings,
    /// State recorded for optional desktop integration.
    pub(crate) desktop_integration: DesktopIntegrationSettings,
    /// Hidden file picker folder history.
    pub(crate) files: FileSettings,
    /// Persisted export dialog state.
    pub(crate) export_dialog: ExportDialogSettings,
    /// The colors the user saved or used, and where the color picker was left.
    pub(crate) colors: ColorSettings,
    /// Crash reports and other analytics, which the user has to turn on.
    pub(crate) analytics: AnalyticsSettings,
    /// Whether to look for newer versions, and what to do when one is found.
    pub(crate) updates: UpdateSettings,
    /// How the windows were left.
    pub(crate) window: WindowSettings,
    /// Stores the saved DSN-less connection definitions.
    pub(crate) connection_profiles: Vec<ConnectionProfile>,
}

/// What to do when a newer version is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum UpdateAction {
    /// Look for updates only when the user asks; say nothing about what is found.
    Ignore,
    /// Tell the user that a newer version is available.
    Notify,
    /// Download the newer version and install it.
    Install,
}

impl UpdateAction {
    /// The action when the user has not chosen one. A portable copy cannot be updated without the user's say-so, so it
    /// only notifies; an installed copy installs.
    pub(crate) fn build_default() -> Self {
        if cfg!(feature = "portable_config") {
            Self::Notify
        } else {
            Self::Install
        }
    }
}

/// Update checks. Nothing is downloaded or installed unless the action allows it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct UpdateSettings {
    /// Whether the program looks for a newer version when it starts.
    pub(crate) check_at_startup: bool,
    /// The chosen action. None means the default for this build, which is shown until the user chooses.
    pub(crate) when_available: Option<UpdateAction>,
}

impl UpdateSettings {
    /// The action in effect: the chosen one, or the build's default.
    pub(crate) fn action(&self) -> UpdateAction {
        self.when_available.unwrap_or_else(UpdateAction::build_default)
    }
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { check_at_startup: true, when_available: None }
    }
}

/// How the windows were left, to put them back the same at the next start.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct WindowSettings {
    /// The main window.
    pub(crate) main: MainWindowSettings,
    /// Where the AI assistant was last shown: beside the main window, or in its own window.
    pub(crate) assistant_panel: AssistantPlacement,
}

/// Where the AI assistant panel is shown. The assistant button opens it there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AssistantPlacement {
    /// Beside the contents of the main window.
    #[default]
    Docked,
    /// In a window of its own.
    Detached,
}

/// The size and the state of the main window when it was last used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct MainWindowSettings {
    /// The width of the window when it was not maximized, in logical pixels. Nothing is saved yet while it is 0.
    pub(crate) width: i32,
    /// The height of the window when it was not maximized, in logical pixels.
    pub(crate) height: i32,
    /// Whether the window was maximized.
    pub(crate) maximized: bool,
}

/// What the user has allowed to leave this machine. Nothing is sent until they turn it on.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct AnalyticsSettings {
    /// Whether crash reports and other analytics may be sent to the developers.
    pub(crate) enabled: bool,
    /// A random id that tells the reports of one installation from another's, and says nothing about who the user
    /// is. It is made when the program starts and has none yet, and the user can have a new one made.
    pub(crate) tracking_id: String,
    /// Whether the user has been asked, and answered, whether analytics may be sent. Only an answer sets it, so a
    /// question that was closed without one is asked again at the next start.
    pub(crate) prompt_shown: bool,
}

impl AnalyticsSettings {
    /// A new random id.
    pub(crate) fn new_tracking_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            scheduler: SchedulerSettings::default(),
            notifications: NotificationSettings::default(),
            reports: ReportsSettings::default(),
            view: ViewSettings::default(),
            formats: FormatSettings::default(),
            appearance: AppearanceSettings::default(),
            desktop_integration: DesktopIntegrationSettings::default(),
            files: FileSettings::default(),
            export_dialog: ExportDialogSettings::default(),
            colors: ColorSettings::default(),
            analytics: AnalyticsSettings::default(),
            updates: UpdateSettings::default(),
            window: WindowSettings::default(),
            connection_profiles: Vec::new(),
        }
    }
}

/// Stores the selected visual theme by its stable identifier.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct AppearanceSettings {
    /// Theme identifier: `default`, `windows11`, `windows10` or `windows98`.
    pub(crate) theme: String,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: String::from("default"),
        }
    }
}

/// Scheduler enablement is independent of login startup and tray availability.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct SchedulerSettings {
    pub(crate) enabled: bool,
    pub(crate) tray_enabled: bool,
    pub(crate) start_at_login: bool,
}

/// Notification opt-outs default to showing all three lifecycle events.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct NotificationSettings {
    pub(crate) job_started: bool,
    pub(crate) job_completed: bool,
    pub(crate) job_failed: bool,
}
impl Default for NotificationSettings {
    /// Existing profiles receive the same enabled defaults as new profiles.
    fn default() -> Self {
        Self {
            job_started: true,
            job_completed: true,
            job_failed: true,
        }
    }
}

/// The tabs of the color picker dialog.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ColorPickerTab {
    Saved,
    Standard,
    Custom,
}

/// A color the user saved or used, with when.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct SavedColor {
    /// The color as `#rrggbbaa`.
    pub(crate) color: String,
    /// When it was last saved or used, in milliseconds since the Unix epoch.
    pub(crate) used_at: u64,
}

/// The color spaces the color picker's number fields can show.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ColorSpaceSetting {
    Rgb,
    Hsl,
    Hsv,
}

/// What the color picker remembers between sessions, shared by every color row in the app.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct ColorSettings {
    /// Colors saved with "Save color", newest first.
    pub(crate) saved: Vec<SavedColor>,
    /// Colors chosen with Select, newest first.
    pub(crate) recent: Vec<SavedColor>,
    /// The tab used last, if any.
    pub(crate) last_tab: Option<ColorPickerTab>,
    /// The color space of the Custom tab's number fields when it was last used. It is recorded but
    /// not restored yet.
    pub(crate) last_colorspace: Option<ColorSpaceSetting>,
}

/// Stores report creation preferences.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct ReportsSettings {
    /// Default author information inserted into new reports.
    pub(crate) default_author: AuthorSettings,
}

impl Default for ReportsSettings {
    fn default() -> Self {
        Self {
            default_author: AuthorSettings::default(),
        }
    }
}

/// Stores default author identity used by new reports.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct AuthorSettings {
    /// Default report author name.
    pub(crate) name: String,
    /// Default report author contact information.
    pub(crate) contact: String,
}

impl Default for AuthorSettings {
    fn default() -> Self {
        Self {
            name: String::new(),
            contact: String::new(),
        }
    }
}

/// Stores report rendering preferences.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct ViewSettings {
    /// Preferences for the table-first report renderer.
    pub(crate) table_layout: TableLayoutSettings,
    /// What the Manage Templates window remembers.
    pub(crate) template_manager: TemplateManagerSettings,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            table_layout: TableLayoutSettings::default(),
            template_manager: TemplateManagerSettings::default(),
        }
    }
}

/// How the Manage Templates window lays its templates out.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum TemplateManagerLayout {
    /// Large thumbnails.
    #[default]
    Cards,
    /// A table with a row for each template.
    List,
}

impl TemplateManagerLayout {
    /// The name the layout is saved under.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Cards => "cards",
            Self::List => "list",
        }
    }

    /// The layout saved under `name`. A name that is not known is the cards layout, which is the
    /// default.
    pub(crate) fn from_name(name: &str) -> Self {
        match name {
            "list" => Self::List,
            _ => Self::Cards,
        }
    }
}

impl Serialize for TemplateManagerLayout {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for TemplateManagerLayout {
    /// Any saved value loads: one that is not a known layout, or not even text, is the default
    /// layout, so a preferences file written by another version never fails to load.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(value.as_str().map_or_else(Self::default, Self::from_name))
    }
}

/// Stores what the Manage Templates window remembers.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct TemplateManagerSettings {
    /// The layout it was last left in.
    pub(crate) layout: TemplateManagerLayout,
}

/// Stores preferences for the table-first report renderer.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct TableLayoutSettings {
    /// Whether the header row stays at the top of the table while the rows scroll.
    pub(crate) freeze_header: bool,
    /// Whether the gutter of the table shows each row's number.
    pub(crate) show_row_numbers: bool,
    /// Whether the table minimap rail should be shown beside table results.
    pub(crate) show_minimap: bool,
    /// Determines whether the minimap represents vertical scroll only or the full table surface.
    pub(crate) minimap_mode: TableMinimapMode,
    /// Whether the minimap should draw row-group diff highlight bands.
    pub(crate) minimap_show_diff: bool,
    /// Sensitivity for minimap row-group diff highlights.
    pub(crate) minimap_diff_sensitivity: f64,
    /// Header cell style preference.
    pub(crate) header: TableTextStylePreference,
    /// Body cell style preference.
    pub(crate) body: TableTextStylePreference,
    /// Whether alternating body row backgrounds should be applied.
    pub(crate) alternate_body_background_enabled: bool,
}

impl Default for TableLayoutSettings {
    fn default() -> Self {
        Self {
            freeze_header: true,
            show_row_numbers: false,
            show_minimap: false,
            minimap_mode: TableMinimapMode::Simplified,
            minimap_show_diff: false,
            minimap_diff_sensitivity: 0.8,
            header: TableTextStylePreference {
                enabled: false,
                style: TextStyleConfig {
                    background_color: String::from("#eeeeee"),
                    text_color: String::from("#222222"),
                    ..TextStyleConfig::default()
                },
            },
            body: TableTextStylePreference::default(),
            alternate_body_background_enabled: false,
        }
    }
}

/// Defines how the table minimap maps table content into its small viewport.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TableMinimapMode {
    /// Show a vertical-only overview where the highlighted viewport is always full width.
    Simplified,
    /// Show the visible viewport relative to both the full width and full height.
    TrueLayout,
}

impl Default for TableMinimapMode {
    fn default() -> Self {
        Self::Simplified
    }
}

/// Stores one enableable text style preference.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct TableTextStylePreference {
    /// Indicates whether the custom style should override the theme.
    pub(crate) enabled: bool,
    /// Style values selected by the user.
    pub(crate) style: TextStyleConfig,
}

impl Default for TableTextStylePreference {
    fn default() -> Self {
        Self {
            enabled: false,
            style: TextStyleConfig::default(),
        }
    }
}

/// Stores reusable font and color settings selected by the font style dialog.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct TextStyleConfig {
    /// Selected font family, or None to use the system/theme default.
    pub(crate) font_family: Option<String>,
    /// Selected font size in points, or None to use the system/theme default.
    pub(crate) size_pt: Option<f64>,
    /// Indicates whether bold text should be requested.
    pub(crate) bold: bool,
    /// Indicates whether italic text should be requested.
    pub(crate) italic: bool,
    /// Indicates whether underline decoration should be requested.
    pub(crate) underline: bool,
    /// Text color as a CSS hex string.
    pub(crate) text_color: String,
    /// Cell/background color as a CSS hex string.
    pub(crate) background_color: String,
    /// Text alignment used by table-style cells.
    pub(crate) alignment: TextAlignmentV1,
}

impl Default for TextStyleConfig {
    fn default() -> Self {
        Self {
            font_family: None,
            size_pt: None,
            bold: false,
            italic: false,
            underline: false,
            text_color: String::from("#111111"),
            background_color: String::from("#ffffff"),
            alignment: TextAlignmentV1::Left,
        }
    }
}

/// Defines how table null values are rendered.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NullDisplayMode {
    /// Render null values as the literal text NULL.
    LiteralNull,
    /// Render null values as blank cells.
    Blank,
}

impl Default for NullDisplayMode {
    fn default() -> Self {
        Self::LiteralNull
    }
}

/// Stores hidden file dialog folder history.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct FileSettings {
    /// Last folder used by File -> Open.
    pub(crate) last_open_report_dir: Option<String>,
    /// Last destination folder used by File -> Save As.
    pub(crate) last_save_report_dir: Option<String>,
    /// Last folder used by File -> Import.
    pub(crate) last_import_report_dir: Option<String>,
    /// Last folder used by File -> Export.
    pub(crate) last_export_dir: Option<String>,
    /// Last folder the chat's + button opened to add an image from. Kept apart from the other folders, so that the
    /// assistant's picker starts where the user last attached a file.
    #[serde(default)]
    pub(crate) last_assistant_attach_dir: Option<String>,
    /// Last folder a connection was exported to or imported from.
    pub(crate) last_connection_dir: Option<String>,
    /// Last folder a picture was added to a report from.
    pub(crate) last_picture_dir: Option<String>,
    /// Last folder a SQLite database was chosen from.
    pub(crate) last_database_dir: Option<String>,
}

impl Default for FileSettings {
    fn default() -> Self {
        Self {
            last_open_report_dir: None,
            last_save_report_dir: None,
            last_import_report_dir: None,
            last_export_dir: None,
            last_assistant_attach_dir: None,
            last_connection_dir: None,
            last_picture_dir: None,
            last_database_dir: None,
        }
    }
}

/// Stores one typed export-dialog setting value.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub(crate) enum ExportSettingValue {
    /// Boolean export setting value.
    Bool(bool),
    /// String export setting value.
    String(String),
    /// Integer export setting value.
    Integer(i64),
    /// Floating-point export setting value.
    Float(f64),
    /// Optional string export setting value.
    OptionalString(Option<String>),
}

impl ExportSettingValue {
    /// Returns the value as a boolean when the stored type matches.
    pub(crate) fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns the value as a string slice when the stored type matches.
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value.as_str()),
            Self::OptionalString(Some(value)) => Some(value.as_str()),
            _ => None,
        }
    }

    /// Returns the value as an integer when the stored type matches.
    pub(crate) fn as_integer(&self) -> Option<i64> {
        match self {
            Self::Integer(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns the value as a floating-point number when the stored type matches.
    pub(crate) fn as_float(&self) -> Option<f64> {
        match self {
            Self::Float(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns the value as an optional string when the stored type matches.
    pub(crate) fn as_optional_string(&self) -> Option<Option<&str>> {
        match self {
            Self::OptionalString(value) => Some(value.as_deref()),
            _ => None,
        }
    }
}

/// Stores one export panel's keyed settings.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct ExportPanelSettings {
    /// Typed values owned by the export panel.
    pub(crate) values: HashMap<String, ExportSettingValue>,
}

impl ExportPanelSettings {
    /// Returns a keyed setting when it exists.
    pub(crate) fn get(&self, key: &str) -> Option<&ExportSettingValue> {
        self.values.get(key)
    }

    /// Stores or replaces one keyed setting.
    pub(crate) fn set(&mut self, key: impl Into<String>, value: ExportSettingValue) {
        self.values.insert(key.into(), value);
    }
}

/// Stores the persisted export dialog state.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct ExportDialogSettings {
    /// Last export format selected by the user.
    pub(crate) last_format: ExportFormat,
    /// Whether the reveal checkbox was last enabled.
    pub(crate) reveal_enabled: bool,
    /// Last export folder selected in the dialog.
    pub(crate) last_export_dir: Option<String>,
    /// Saved CSV panel keyed settings.
    pub(crate) csv_panel: ExportPanelSettings,
    /// Saved XLSX panel keyed settings.
    pub(crate) xlsx_panel: ExportPanelSettings,
}

impl Default for ExportDialogSettings {
    fn default() -> Self {
        Self {
            last_format: ExportFormat::Csv,
            reveal_enabled: true,
            last_export_dir: None,
            csv_panel: ExportPanelSettings::default(),
            xlsx_panel: ExportPanelSettings::default(),
        }
    }
}

/// Stores the persisted state used by optional AppImage desktop integration.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct DesktopIntegrationSettings {
    /// UTC timestamp for when the integration was last successfully installed.
    pub(crate) last_ran_utc: Option<String>,
    /// Per-user desktop file path written by the integration command.
    pub(crate) desktop_file_path: Option<String>,
    /// Per-user MIME XML path written by the integration command.
    pub(crate) mime_file_path: Option<String>,
}

impl Default for DesktopIntegrationSettings {
    fn default() -> Self {
        Self {
            last_ran_utc: None,
            desktop_file_path: None,
            mime_file_path: None,
        }
    }
}

/// Stores one typed preference value passed through the preference store API.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub(crate) enum PreferenceValue {
    /// Boolean preference value.
    Bool(bool),
    /// String preference value.
    String(String),
    /// Optional string preference value.
    OptionalString(Option<String>),
    /// Text style preference value.
    TextStyle(TextStyleConfig),
    /// Null display mode preference value.
    NullDisplay(NullDisplayMode),
    /// Number format preference value.
    NumberFormat(NumberFormat),
    /// Date, time or date-time format preference value.
    TemporalFormat(TemporalFormat),
    /// Duration format preference value.
    DurationFormat(DurationFormat),
    /// Boolean format preference value.
    BooleanFormat(BooleanFormat),
    /// String format preference value.
    StringFormat(StringFormat),
    /// Table minimap mode preference value.
    TableMinimapMode(TableMinimapMode),
    /// Floating point preference value.
    Float(f64),
}

/// Owns the loaded preferences and persists changes back to disk.
pub(crate) struct PreferenceStore {
    path: PathBuf,
    settings: AppSettings,
}

impl PreferenceStore {
    /// Opens the preference store from the default application preference path.
    pub(crate) fn open() -> Result<Self, String> {
        Self::open_at(preferences_file_path()?)
    }

    /// Opens the default store, falling back to an in-memory default store on failure.
    pub(crate) fn open_or_default() -> Self {
        match Self::open() {
            Ok(store) => store,
            Err(error) => {
                eprintln!("{error}");
                let mut settings = AppSettings::default();
                // Nothing can be saved, so the id is for this run only.
                settings.analytics.tracking_id = AnalyticsSettings::new_tracking_id();
                Self {
                    path: PathBuf::from("preferences.json"),
                    settings,
                }
            }
        }
    }

    /// Opens the preference store from one explicit path.
    pub(crate) fn open_at(path: PathBuf) -> Result<Self, String> {
        let settings = load_settings_from_path(&path)?;
        crate::connection_storage::remember_connections(&settings.connection_profiles);
        let mut store = Self { path, settings };
        store.ensure_analytics_id();
        Ok(store)
    }

    /// Makes the analytics ID if there is none, and keeps it. A preferences file that cannot be written leaves the
    /// program with an id for this run only.
    fn ensure_analytics_id(&mut self) {
        if self.settings.analytics.tracking_id.trim().is_empty() {
            self.settings.analytics.tracking_id = AnalyticsSettings::new_tracking_id();
            if let Err(error) = self.persist() {
                eprintln!("{error}");
            }
        }
    }

    /// Returns an immutable snapshot of the typed settings tree.
    pub(crate) fn settings(&self) -> &AppSettings {
        &self.settings
    }

    /// Returns whether the supplied preference key is supported.
    #[allow(dead_code)]
    pub(crate) fn has(&self, key: &str) -> bool {
        is_known_preference_key(key)
    }

    /// Returns one preference value by dotted key.
    #[allow(dead_code)]
    pub(crate) fn get(&self, key: &str) -> Option<PreferenceValue> {
        get_preference_value(&self.settings, key)
    }

    /// Sets one preference value and immediately writes the preferences file.
    pub(crate) fn set(&mut self, key: &str, value: PreferenceValue) -> Result<(), String> {
        apply_preference_value(&mut self.settings, key, value)?;
        self.persist()
    }

    /// Replaces the stored connection profiles and immediately writes the preferences file.
    pub(crate) fn set_connection_profiles(
        &mut self,
        connection_profiles: Vec<ConnectionProfile>,
    ) -> Result<(), String> {
        crate::connection_storage::remember_connections(&connection_profiles);
        self.settings.connection_profiles = connection_profiles;
        self.persist()
    }

    /// Records the desktop integration state and immediately writes the preferences file.
    pub(crate) fn set_desktop_integration_state(
        &mut self,
        last_ran_utc: Option<String>,
        desktop_file_path: Option<String>,
        mime_file_path: Option<String>,
    ) -> Result<(), String> {
        self.settings.desktop_integration.last_ran_utc = last_ran_utc;
        self.settings.desktop_integration.desktop_file_path = desktop_file_path;
        self.settings.desktop_integration.mime_file_path = mime_file_path;
        self.persist()
    }

    /// Replaces the persisted export-dialog state and immediately writes the preferences file.
    pub(crate) fn set_export_dialog_settings(
        &mut self,
        export_dialog: ExportDialogSettings,
    ) -> Result<(), String> {
        self.settings.export_dialog = export_dialog;
        self.persist()
    }

    /// Replaces the saved colors state and immediately writes the preferences file.
    pub(crate) fn set_color_settings(&mut self, colors: ColorSettings) -> Result<(), String> {
        self.settings.colors = colors;
        self.persist()
    }

    /// Replaces how the main window was left and immediately writes the preferences file.
    pub(crate) fn set_main_window(&mut self, main: MainWindowSettings) -> Result<(), String> {
        self.settings.window.main = main;
        self.persist()
    }

    /// Replaces where the AI assistant was last shown, and writes the preferences file when that changed.
    pub(crate) fn set_assistant_placement(&mut self, placement: AssistantPlacement) -> Result<(), String> {
        if self.settings.window.assistant_panel == placement {
            return Ok(());
        }
        self.settings.window.assistant_panel = placement;
        self.persist()
    }

    /// Writes the current settings tree to the configured preferences path.
    fn persist(&self) -> Result<(), String> {
        let Some(settings_dir) = self.path.parent() else {
            return Err(format!(
                "Unable to determine the parent directory for {}.",
                self.path.display()
            ));
        };

        fs::create_dir_all(settings_dir).map_err(|error| {
            crate::crash_reporting::report_io("preferences.save", &error);
            format!(
                "Unable to create the application preferences directory {}: {error}",
                settings_dir.display()
            )
        })?;

        let json = serde_json::to_string_pretty(&self.settings)
            .map_err(|error| format!("Unable to serialize application preferences: {error}"))?;
        fs::write(&self.path, json).map_err(|error| {
            crate::crash_reporting::report_io("preferences.save", &error);
            format!(
                "Unable to write application preferences to {}: {error}",
                self.path.display()
            )
        })
    }
}

/// One setting as it is written in the preferences file, found by its key.
pub(crate) fn preference_json(settings: &AppSettings, key: &str) -> Option<serde_json::Value> {
    let tree = serde_json::to_value(settings).ok()?;
    tree.pointer(&format!("/{}", key.replace('.', "/"))).cloned()
}

/// The settings with one of them replaced by `value`, written as in the preferences file, together with the change
/// that brings the saved settings there.
pub(crate) fn with_preference_json(settings: &AppSettings, key: &str, value: &serde_json::Value) -> Result<(AppSettings, PreferenceValue), String> {
    let mut tree = serde_json::to_value(settings).map_err(|error| error.to_string())?;
    *tree.pointer_mut(&format!("/{}", key.replace('.', "/"))).ok_or("there is no such setting")? = value.clone();
    let mut new: AppSettings = serde_json::from_value(tree).map_err(|error| error.to_string())?;
    let change = get_preference_value(&new, key).ok_or("this setting cannot be changed")?;
    // Some settings keep a value within bounds.
    apply_preference_value(&mut new, key, change.clone())?;
    Ok((new, change))
}

/// Returns one preference value from the typed settings tree.
fn get_preference_value(settings: &AppSettings, key: &str) -> Option<PreferenceValue> {
    match key {
        "scheduler.enabled" => Some(PreferenceValue::Bool(settings.scheduler.enabled)),
        "scheduler.tray_enabled" => Some(PreferenceValue::Bool(settings.scheduler.tray_enabled)),
        "scheduler.start_at_login" => {
            Some(PreferenceValue::Bool(settings.scheduler.start_at_login))
        }
        "updates.check_at_startup" => Some(PreferenceValue::Bool(settings.updates.check_at_startup)),
        "updates.when_available" => Some(PreferenceValue::String(
            match settings.updates.when_available {
                None => "default",
                Some(UpdateAction::Ignore) => "ignore",
                Some(UpdateAction::Notify) => "notify",
                Some(UpdateAction::Install) => "install",
            }
            .to_owned(),
        )),
        "analytics.enabled" => Some(PreferenceValue::Bool(settings.analytics.enabled)),
        "analytics.prompt_shown" => Some(PreferenceValue::Bool(settings.analytics.prompt_shown)),
        "analytics.tracking_id" => Some(PreferenceValue::String(settings.analytics.tracking_id.clone())),
        "notifications.job_started" => {
            Some(PreferenceValue::Bool(settings.notifications.job_started))
        }
        "notifications.job_completed" => {
            Some(PreferenceValue::Bool(settings.notifications.job_completed))
        }
        "notifications.job_failed" => {
            Some(PreferenceValue::Bool(settings.notifications.job_failed))
        }
        "reports.default_author.name" => Some(PreferenceValue::String(
            settings.reports.default_author.name.clone(),
        )),
        "reports.default_author.contact" => Some(PreferenceValue::String(
            settings.reports.default_author.contact.clone(),
        )),
        "view.table_layout.header.enabled" => Some(PreferenceValue::Bool(
            settings.view.table_layout.header.enabled,
        )),
        "view.table_layout.header.style" => Some(PreferenceValue::TextStyle(
            settings.view.table_layout.header.style.clone(),
        )),
        "view.table_layout.body.enabled" => Some(PreferenceValue::Bool(
            settings.view.table_layout.body.enabled,
        )),
        "view.table_layout.body.style" => Some(PreferenceValue::TextStyle(
            settings.view.table_layout.body.style.clone(),
        )),
        "view.table_layout.freeze_header" => Some(PreferenceValue::Bool(
            settings.view.table_layout.freeze_header,
        )),
        "view.template_manager.layout" => Some(PreferenceValue::String(
            settings.view.template_manager.layout.name().to_string(),
        )),
        "view.table_layout.show_row_numbers" => Some(PreferenceValue::Bool(
            settings.view.table_layout.show_row_numbers,
        )),
        "view.table_layout.show_minimap" => Some(PreferenceValue::Bool(
            settings.view.table_layout.show_minimap,
        )),
        "view.table_layout.minimap_mode" => Some(PreferenceValue::TableMinimapMode(
            settings.view.table_layout.minimap_mode,
        )),
        "view.table_layout.minimap_show_diff" => Some(PreferenceValue::Bool(
            settings.view.table_layout.minimap_show_diff,
        )),
        "view.table_layout.minimap_diff_sensitivity" => Some(PreferenceValue::Float(
            settings.view.table_layout.minimap_diff_sensitivity,
        )),
        "view.table_layout.alternate_body_background_enabled" => Some(PreferenceValue::Bool(
            settings.view.table_layout.alternate_body_background_enabled,
        )),
        "appearance.theme" => Some(PreferenceValue::String(settings.appearance.theme.clone())),
        "formats.null_display" => Some(PreferenceValue::NullDisplay(settings.formats.null_display)),
        "formats.numbers" => Some(PreferenceValue::NumberFormat(settings.formats.numbers.clone())),
        "formats.dates" => Some(PreferenceValue::TemporalFormat(settings.formats.dates.clone())),
        "formats.times" => Some(PreferenceValue::TemporalFormat(settings.formats.times.clone())),
        "formats.date_times" => {
            Some(PreferenceValue::TemporalFormat(settings.formats.date_times.clone()))
        }
        "formats.durations" => {
            Some(PreferenceValue::DurationFormat(settings.formats.durations.clone()))
        }
        "formats.booleans" => Some(PreferenceValue::BooleanFormat(settings.formats.booleans.clone())),
        "formats.strings" => Some(PreferenceValue::StringFormat(settings.formats.strings.clone())),
        "files.last_open_report_dir" => Some(PreferenceValue::OptionalString(
            settings.files.last_open_report_dir.clone(),
        )),
        "files.last_save_report_dir" => Some(PreferenceValue::OptionalString(
            settings.files.last_save_report_dir.clone(),
        )),
        "files.last_import_report_dir" => Some(PreferenceValue::OptionalString(
            settings.files.last_import_report_dir.clone(),
        )),
        "files.last_assistant_attach_dir" => Some(PreferenceValue::OptionalString(
            settings.files.last_assistant_attach_dir.clone(),
        )),
        "files.last_connection_dir" => Some(PreferenceValue::OptionalString(
            settings.files.last_connection_dir.clone(),
        )),
        "files.last_picture_dir" => Some(PreferenceValue::OptionalString(
            settings.files.last_picture_dir.clone(),
        )),
        "files.last_database_dir" => Some(PreferenceValue::OptionalString(
            settings.files.last_database_dir.clone(),
        )),
        "files.last_export_dir" => Some(PreferenceValue::OptionalString(
            settings.files.last_export_dir.clone(),
        )),
        _ => None,
    }
}

/// Applies one preference value to the typed settings tree.
fn apply_preference_value(
    settings: &mut AppSettings,
    key: &str,
    value: PreferenceValue,
) -> Result<(), String> {
    match (key, value) {
        ("scheduler.enabled", PreferenceValue::Bool(value)) => {
            settings.scheduler.enabled = value;
            Ok(())
        }
        ("scheduler.tray_enabled", PreferenceValue::Bool(value)) => {
            settings.scheduler.tray_enabled = value;
            Ok(())
        }
        ("scheduler.start_at_login", PreferenceValue::Bool(value)) => {
            settings.scheduler.start_at_login = value;
            Ok(())
        }
        ("updates.check_at_startup", PreferenceValue::Bool(value)) => {
            settings.updates.check_at_startup = value;
            Ok(())
        }
        ("updates.when_available", PreferenceValue::String(value)) => {
            settings.updates.when_available = match value.as_str() {
                "default" => None,
                "ignore" => Some(UpdateAction::Ignore),
                "notify" => Some(UpdateAction::Notify),
                "install" => Some(UpdateAction::Install),
                _ => return Err(String::from("That is not an update choice.")),
            };
            Ok(())
        }
        ("analytics.enabled", PreferenceValue::Bool(value)) => {
            settings.analytics.enabled = value;
            Ok(())
        }
        ("analytics.prompt_shown", PreferenceValue::Bool(value)) => {
            settings.analytics.prompt_shown = value;
            Ok(())
        }
        // Only an id of the kind the program makes is taken, so that nothing a person typed can end up as the id.
        ("analytics.tracking_id", PreferenceValue::String(value)) => {
            uuid::Uuid::parse_str(&value).map_err(|_| String::from("The analytics ID is not a valid ID."))?;
            settings.analytics.tracking_id = value;
            Ok(())
        }
        ("notifications.job_started", PreferenceValue::Bool(value)) => {
            settings.notifications.job_started = value;
            Ok(())
        }
        ("notifications.job_completed", PreferenceValue::Bool(value)) => {
            settings.notifications.job_completed = value;
            Ok(())
        }
        ("notifications.job_failed", PreferenceValue::Bool(value)) => {
            settings.notifications.job_failed = value;
            Ok(())
        }
        ("reports.default_author.name", PreferenceValue::String(value)) => {
            settings.reports.default_author.name = value;
            Ok(())
        }
        ("reports.default_author.contact", PreferenceValue::String(value)) => {
            settings.reports.default_author.contact = value;
            Ok(())
        }
        ("view.table_layout.header.enabled", PreferenceValue::Bool(value)) => {
            settings.view.table_layout.header.enabled = value;
            Ok(())
        }
        ("view.table_layout.header.style", PreferenceValue::TextStyle(value)) => {
            settings.view.table_layout.header.style = value;
            Ok(())
        }
        ("view.table_layout.body.enabled", PreferenceValue::Bool(value)) => {
            settings.view.table_layout.body.enabled = value;
            Ok(())
        }
        ("view.table_layout.body.style", PreferenceValue::TextStyle(value)) => {
            settings.view.table_layout.body.style = value;
            Ok(())
        }
        ("view.table_layout.freeze_header", PreferenceValue::Bool(value)) => {
            settings.view.table_layout.freeze_header = value;
            Ok(())
        }
        ("view.template_manager.layout", PreferenceValue::String(value)) => {
            settings.view.template_manager.layout = TemplateManagerLayout::from_name(&value);
            Ok(())
        }
        ("view.table_layout.show_row_numbers", PreferenceValue::Bool(value)) => {
            settings.view.table_layout.show_row_numbers = value;
            Ok(())
        }
        ("view.table_layout.show_minimap", PreferenceValue::Bool(value)) => {
            settings.view.table_layout.show_minimap = value;
            Ok(())
        }
        ("view.table_layout.minimap_mode", PreferenceValue::TableMinimapMode(value)) => {
            settings.view.table_layout.minimap_mode = value;
            Ok(())
        }
        ("view.table_layout.minimap_show_diff", PreferenceValue::Bool(value)) => {
            settings.view.table_layout.minimap_show_diff = value;
            Ok(())
        }
        ("view.table_layout.minimap_diff_sensitivity", PreferenceValue::Float(value)) => {
            settings.view.table_layout.minimap_diff_sensitivity =
                value.clamp(MINIMAP_DIFF_SENSITIVITY_MIN, MINIMAP_DIFF_SENSITIVITY_MAX);
            Ok(())
        }
        ("view.table_layout.alternate_body_background_enabled", PreferenceValue::Bool(value)) => {
            settings.view.table_layout.alternate_body_background_enabled = value;
            Ok(())
        }
        ("appearance.theme", PreferenceValue::String(value)) => {
            settings.appearance.theme = value;
            Ok(())
        }
        ("formats.null_display", PreferenceValue::NullDisplay(value)) => {
            settings.formats.null_display = value;
            Ok(())
        }
        ("formats.numbers", PreferenceValue::NumberFormat(value)) => {
            settings.formats.numbers = value;
            Ok(())
        }
        ("formats.dates", PreferenceValue::TemporalFormat(value)) => {
            settings.formats.dates = value;
            Ok(())
        }
        ("formats.times", PreferenceValue::TemporalFormat(value)) => {
            settings.formats.times = value;
            Ok(())
        }
        ("formats.date_times", PreferenceValue::TemporalFormat(value)) => {
            settings.formats.date_times = value;
            Ok(())
        }
        ("formats.durations", PreferenceValue::DurationFormat(value)) => {
            settings.formats.durations = value;
            Ok(())
        }
        ("formats.booleans", PreferenceValue::BooleanFormat(value)) => {
            settings.formats.booleans = value;
            Ok(())
        }
        ("formats.strings", PreferenceValue::StringFormat(value)) => {
            settings.formats.strings = value;
            Ok(())
        }
        ("files.last_open_report_dir", PreferenceValue::OptionalString(value)) => {
            settings.files.last_open_report_dir = value;
            Ok(())
        }
        ("files.last_save_report_dir", PreferenceValue::OptionalString(value)) => {
            settings.files.last_save_report_dir = value;
            Ok(())
        }
        ("files.last_import_report_dir", PreferenceValue::OptionalString(value)) => {
            settings.files.last_import_report_dir = value;
            Ok(())
        }
        ("files.last_assistant_attach_dir", PreferenceValue::OptionalString(value)) => {
            settings.files.last_assistant_attach_dir = value;
            Ok(())
        }
        ("files.last_connection_dir", PreferenceValue::OptionalString(value)) => {
            settings.files.last_connection_dir = value;
            Ok(())
        }
        ("files.last_picture_dir", PreferenceValue::OptionalString(value)) => {
            settings.files.last_picture_dir = value;
            Ok(())
        }
        ("files.last_database_dir", PreferenceValue::OptionalString(value)) => {
            settings.files.last_database_dir = value;
            Ok(())
        }
        ("files.last_export_dir", PreferenceValue::OptionalString(value)) => {
            settings.files.last_export_dir = value;
            Ok(())
        }
        (key, _) => Err(format!("Unknown or mismatched preference key: {key}")),
    }
}

/// Resolves the best initial export folder for the dialog from the saved path and user defaults.
pub(crate) fn resolve_export_dialog_initial_dir(saved_export_dir: Option<&str>) -> Option<PathBuf> {
    saved_export_dir
        .and_then(|path| openable_directory(Path::new(path)))
        .or_else(|| glib::user_special_dir(UserDirectory::Documents))
        .or_else(user_home_dir)
}

/// The folder a file window starts in: the remembered one when it can still be opened, otherwise the home folder.
pub(crate) fn remembered_dir_or_home(remembered: Option<&str>) -> Option<PathBuf> {
    remembered
        .and_then(|path| openable_directory(Path::new(path)))
        .or_else(user_home_dir)
}

/// Returns the current user's home directory for export-dialog fallbacks.
fn user_home_dir() -> Option<PathBuf> {
    BaseDirs::new().map(|dirs| dirs.home_dir().to_path_buf())
}

/// The path, when it is an absolute path to a folder that exists and can be opened.
pub(crate) fn openable_directory(path: &Path) -> Option<PathBuf> {
    (path.is_absolute() && fs::read_dir(path).is_ok()).then(|| path.to_path_buf())
}

/// Returns whether a dotted preference key is supported by the store.
#[allow(dead_code)]
fn is_known_preference_key(key: &str) -> bool {
    matches!(
        key,
        "scheduler.enabled"
            | "scheduler.tray_enabled"
            | "scheduler.start_at_login"
            | "analytics.enabled"
            | "analytics.prompt_shown"
            | "analytics.tracking_id"
            | "notifications.job_started"
            | "notifications.job_completed"
            | "notifications.job_failed"
            | "reports.default_author.name"
            | "reports.default_author.contact"
            | "view.table_layout.header.enabled"
            | "view.table_layout.header.style"
            | "view.table_layout.body.enabled"
            | "view.table_layout.body.style"
            | "view.table_layout.freeze_header"
            | "view.template_manager.layout"
            | "view.table_layout.show_row_numbers"
            | "view.table_layout.show_minimap"
            | "view.table_layout.minimap_mode"
            | "view.table_layout.minimap_show_diff"
            | "view.table_layout.minimap_diff_sensitivity"
            | "view.table_layout.alternate_body_background_enabled"
            | "appearance.theme"
            | "formats.null_display"
            | "formats.numbers"
            | "formats.dates"
            | "formats.times"
            | "formats.date_times"
            | "formats.durations"
            | "formats.booleans"
            | "formats.strings"
            | "files.last_open_report_dir"
            | "files.last_save_report_dir"
            | "files.last_import_report_dir"
            | "files.last_export_dir"
            | "files.last_assistant_attach_dir"
            | "files.last_connection_dir"
            | "files.last_picture_dir"
            | "files.last_database_dir"
    )
}

/// Saves the current connection profiles to the per-user preferences file.
pub(crate) fn save_connection_profiles(
    connection_profiles: &[ConnectionProfile],
) -> Result<(), String> {
    let mut preference_store = PreferenceStore::open()?;
    preference_store.set_connection_profiles(connection_profiles.to_vec())
}

/// Returns the JSON preferences file path used by the application.
pub(crate) fn preferences_file_path() -> Result<PathBuf, String> {
    if cfg!(feature = "portable_config") {
        let executable_path = std::env::current_exe()
            .map_err(|error| format!("Unable to resolve the executable path: {error}"))?;
        let executable_dir = executable_path.parent().ok_or_else(|| {
            format!(
                "Unable to determine the executable directory for {}.",
                executable_path.display()
            )
        })?;

        return Ok(executable_dir.join("preferences.json"));
    }

    /*
     * Use the platform-specific config directory for normal installs. Portable
     * builds are compiled with the portable_config feature and deliberately keep
     * preferences beside the executable instead.
     */
    let project_dirs = ProjectDirs::from("com", "Akhsia", "Akhsia")
        .ok_or_else(|| String::from("Unable to resolve the per-user preferences directory."))?;
    Ok(project_dirs.config_dir().join("preferences.json"))
}

/// Loads settings from disk, falling back to defaults when no file exists.
fn load_settings_from_path(path: &Path) -> Result<AppSettings, String> {
    if path.exists() {
        return read_settings_file(path);
    }

    /*
     * Earlier builds stored connection definitions in settings.json. Read that
     * file as a migration source so users do not lose existing connections the
     * first time preferences.json is introduced.
     */
    if let Some(legacy_path) = legacy_settings_file_path(path)
        && legacy_path.exists()
    {
        return read_legacy_settings_file(&legacy_path);
    }

    Ok(AppSettings::default())
}

/// Reads the current preferences file format from disk.
fn read_settings_file(path: &Path) -> Result<AppSettings, String> {
    let json = fs::read_to_string(path).map_err(|error| {
        format!(
            "Unable to read application preferences from {}: {error}",
            path.display()
        )
    })?;
    parse_settings_json(&json).map_err(|error| {
        format!(
            "Unable to parse application preferences from {}: {error}",
            path.display()
        )
    })
}

/// Parses the preferences JSON, carrying forward settings that moved to a new place.
fn parse_settings_json(json: &str) -> Result<AppSettings, serde_json::Error> {
    let mut value: serde_json::Value = serde_json::from_str(json)?;

    /*
     * The Null Values choice used to live under view.table_layout. It now belongs to the
     * formats settings, so copy the saved choice across unless the new location already has one.
     */
    let old_null_display = value
        .pointer("/view/table_layout/null_display")
        .cloned();
    if let Some(old_null_display) = old_null_display
        && value.pointer("/formats/null_display").is_none()
        && let Some(root) = value.as_object_mut()
    {
        let formats = root
            .entry("formats")
            .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
        if let Some(formats) = formats.as_object_mut() {
            formats.insert(String::from("null_display"), old_null_display);
        }
    }
    serde_json::from_value(value)
}

/// Reads the legacy settings payload used before preferences were generalized.
fn read_legacy_settings_file(path: &Path) -> Result<AppSettings, String> {
    let json = fs::read_to_string(path).map_err(|error| {
        format!(
            "Unable to read legacy application settings from {}: {error}",
            path.display()
        )
    })?;
    let settings: LegacySettingsFile = serde_json::from_str(&json).map_err(|error| {
        format!(
            "Unable to parse legacy application settings from {}: {error}",
            path.display()
        )
    })?;

    Ok(AppSettings {
        scheduler: SchedulerSettings::default(),
        notifications: NotificationSettings::default(),
        reports: ReportsSettings::default(),
        view: ViewSettings::default(),
        formats: FormatSettings::default(),
        appearance: AppearanceSettings::default(),
        desktop_integration: DesktopIntegrationSettings::default(),
        files: FileSettings::default(),
        export_dialog: ExportDialogSettings::default(),
        colors: ColorSettings::default(),
        analytics: AnalyticsSettings::default(),
        updates: UpdateSettings::default(),
        window: WindowSettings::default(),
        connection_profiles: settings.connection_profiles,
    })
}

/// Returns the old settings.json path next to the new preferences file.
fn legacy_settings_file_path(path: &Path) -> Option<PathBuf> {
    Some(path.parent()?.join("settings.json"))
}

/// Stores the legacy settings file shape used by earlier builds.
#[derive(Debug, Default, Deserialize)]
struct LegacySettingsFile {
    /// Stores the saved DSN-less connection definitions.
    #[serde(default)]
    connection_profiles: Vec<ConnectionProfile>,
}

#[cfg(test)]
mod tests {
    /// Saving scheduler values must retain formatting, and formatting saves must retain scheduler values.
    #[test]
    fn scheduler_and_formats_survive_each_others_updates() {
        let path=temp_preferences_path("scheduler-and-formats");
        let _=fs::remove_file(&path);
        let mut store=PreferenceStore::open_at(path.clone()).unwrap();
        // Seed the moved null preference as well as a non-default string rule;
        // defaults would hide an accidental reset by either preference page.
        let strings=crate::formatting::StringFormat{case:crate::formatting::StringCase::Upper,trim:true};
        store.set("formats.strings",PreferenceValue::StringFormat(strings.clone())).unwrap();
        store.set("formats.null_display",PreferenceValue::NullDisplay(NullDisplayMode::Blank)).unwrap();
        store.set("scheduler.enabled",PreferenceValue::Bool(true)).unwrap();
        store.set("notifications.job_failed",PreferenceValue::Bool(false)).unwrap();
        let mut store=PreferenceStore::open_at(path.clone()).unwrap();
        assert_eq!(store.settings().formats.strings,strings);
        assert_eq!(store.settings().formats.null_display,NullDisplayMode::Blank);
        store.set("formats.booleans",PreferenceValue::BooleanFormat(crate::formatting::BooleanFormat::YesNo)).unwrap();
        let store=PreferenceStore::open_at(path.clone()).unwrap();
        assert!(store.settings().scheduler.enabled);
        assert!(!store.settings().notifications.job_failed);
        assert_eq!(store.settings().formats.strings,strings);
        fs::remove_file(path).unwrap();
    }

    /// Nothing is sent off the machine until the user has said so, and what they said is kept.
    #[test]
    fn analytics_are_off_until_the_user_turns_them_on() {
        assert!(!super::AppSettings::default().analytics.enabled);
        assert!(!super::AppSettings::default().analytics.prompt_shown, "nobody has been asked yet");
        assert!(!super::parse_settings_json("{}").expect("loads").analytics.enabled);
        assert!(!super::parse_settings_json(r#"{"analytics":{"enabled":"yes"}}"#).map_or(false, |settings| settings.analytics.enabled));
        let path = std::env::temp_dir().join(format!("akhsia-analytics-{}.json", uuid::Uuid::new_v4()));
        let mut store = PreferenceStore::open_at(path.clone()).unwrap();
        assert!(store.has("analytics.enabled"));
        assert_eq!(store.get("analytics.enabled"), Some(PreferenceValue::Bool(false)));
        assert_eq!(store.get("analytics.prompt_shown"), Some(PreferenceValue::Bool(false)));
        store.set("analytics.prompt_shown", PreferenceValue::Bool(true)).unwrap();
        assert!(PreferenceStore::open_at(path.clone()).unwrap().settings().analytics.prompt_shown, "the answer is kept");
        store.set("analytics.enabled", PreferenceValue::Bool(true)).unwrap();
        let store = PreferenceStore::open_at(path.clone()).unwrap();
        assert!(store.settings().analytics.enabled);
        fs::remove_file(path).unwrap();
    }

    /// The size and state of the main window are kept across runs, and nothing is saved until the window is used.
    #[test]
    fn the_main_window_is_remembered() {
        assert_eq!(super::AppSettings::default().window.main, super::MainWindowSettings::default());
        assert_eq!(super::parse_settings_json("{}").expect("loads").window.main, super::MainWindowSettings::default());
        let path = std::env::temp_dir().join(format!("akhsia-window-{}.json", uuid::Uuid::new_v4()));
        let mut store = PreferenceStore::open_at(path.clone()).unwrap();
        let left = super::MainWindowSettings { width: 1234, height: 765, maximized: true };
        store.set_main_window(left).unwrap();
        assert_eq!(PreferenceStore::open_at(path.clone()).unwrap().settings().window.main, left);
        fs::remove_file(path).unwrap();
    }

    /// The assistant opens where it was last shown, docked beside the window unless it was detached.
    #[test]
    fn the_assistant_placement_is_remembered() {
        assert_eq!(super::AppSettings::default().window.assistant_panel, super::AssistantPlacement::Docked);
        let json = r#"{"window": {"assistant_panel": "detached"}}"#;
        assert_eq!(super::parse_settings_json(json).expect("loads").window.assistant_panel, super::AssistantPlacement::Detached);
        let path = std::env::temp_dir().join(format!("akhsia-assistant-window-{}.json", uuid::Uuid::new_v4()));
        let mut store = PreferenceStore::open_at(path.clone()).unwrap();
        store.set_assistant_placement(super::AssistantPlacement::Detached).unwrap();
        assert_eq!(PreferenceStore::open_at(path.clone()).unwrap().settings().window.assistant_panel, super::AssistantPlacement::Detached);
        store.set_assistant_placement(super::AssistantPlacement::Docked).unwrap();
        assert_eq!(PreferenceStore::open_at(path.clone()).unwrap().settings().window.assistant_panel, super::AssistantPlacement::Docked);
        fs::remove_file(path).unwrap();
    }

    /// The analytics ID is made once, kept, and replaced only when the user asks for a new one.
    #[test]
    fn the_analytics_id_is_made_at_the_start_kept_and_replaced_on_request() {
        let path = std::env::temp_dir().join(format!("akhsia-analytics-id-{}.json", uuid::Uuid::new_v4()));
        let mut store = PreferenceStore::open_at(path.clone()).unwrap();
        let first = store.settings().analytics.tracking_id.clone();
        assert!(uuid::Uuid::parse_str(&first).is_ok(), "a random UUID: {first}");
        assert_eq!(PreferenceStore::open_at(path.clone()).unwrap().settings().analytics.tracking_id, first, "kept across runs");
        // A file that has an id keeps it, and one that has an empty id gets a new one.
        std::fs::write(&path, r#"{"analytics":{"tracking_id":"  "}}"#).unwrap();
        let regenerated = PreferenceStore::open_at(path.clone()).unwrap().settings().analytics.tracking_id.clone();
        assert!(uuid::Uuid::parse_str(&regenerated).is_ok() && regenerated != first);

        let replacement = super::AnalyticsSettings::new_tracking_id();
        let mut store = PreferenceStore::open_at(path.clone()).unwrap();
        store.set("analytics.tracking_id", PreferenceValue::String(replacement.clone())).unwrap();
        assert_eq!(PreferenceStore::open_at(path.clone()).unwrap().settings().analytics.tracking_id, replacement);
        assert!(store.set("analytics.tracking_id", PreferenceValue::String("jordan@example.com".into())).is_err(), "only an ID of the kind made here");
        assert_eq!(store.settings().analytics.tracking_id, replacement);
        assert_ne!(super::AnalyticsSettings::new_tracking_id(), super::AnalyticsSettings::new_tracking_id());
        fs::remove_file(path).unwrap();
    }

    /// The template manager opens in the cards layout unless the list was saved, and a saved layout
    /// that is not known, or not even text, is the cards too.
    #[test]
    fn the_template_manager_layout_is_cards_unless_the_list_was_saved() {
        assert_eq!(super::AppSettings::default().view.template_manager.layout, super::TemplateManagerLayout::Cards);
        let load = |json: &str| super::parse_settings_json(json).expect("loads").view.template_manager.layout;
        assert_eq!(load(r#"{"view":{"template_manager":{"layout":"list"}}}"#), super::TemplateManagerLayout::List);
        assert_eq!(load(r#"{"view":{"template_manager":{"layout":"cards"}}}"#), super::TemplateManagerLayout::Cards);
        assert_eq!(load(r#"{"view":{"template_manager":{"layout":"hologram"}}}"#), super::TemplateManagerLayout::Cards);
        assert_eq!(load(r#"{"view":{"template_manager":{"layout":5}}}"#), super::TemplateManagerLayout::Cards);
        assert_eq!(load(r#"{"view":{"template_manager":{"layout":null}}}"#), super::TemplateManagerLayout::Cards);
        assert_eq!(load(r#"{"view":{"template_manager":{}}}"#), super::TemplateManagerLayout::Cards);
        assert_eq!(load(r#"{"view":{}}"#), super::TemplateManagerLayout::Cards);
        // It is saved as its name.
        let mut settings = super::AppSettings::default();
        settings.view.template_manager.layout = super::TemplateManagerLayout::List;
        let json = serde_json::to_string(&settings).expect("serializes");
        assert!(json.contains(r#""layout":"list""#), "{json}");
    }

    /// The layout is a preference like the others: it can be read and set by its key, and a name
    /// that is not known sets the cards.
    #[test]
    fn the_template_manager_layout_is_set_and_read_by_its_key() {
        let mut settings = super::AppSettings::default();
        let key = "view.template_manager.layout";
        assert!(super::is_known_preference_key(key));
        super::apply_preference_value(&mut settings, key, super::PreferenceValue::String("list".to_string())).expect("set");
        assert_eq!(super::get_preference_value(&settings, key), Some(super::PreferenceValue::String("list".to_string())));
        super::apply_preference_value(&mut settings, key, super::PreferenceValue::String("grid".to_string())).expect("set");
        assert_eq!(super::get_preference_value(&settings, key), Some(super::PreferenceValue::String("cards".to_string())));
    }

    /// The theme defaults to the standard look, is read and set by its key, and files saved
    /// before the setting existed still load.
    #[test]
    fn the_theme_defaults_to_standard_and_round_trips_by_its_key() {
        let mut settings = super::AppSettings::default();
        assert_eq!(settings.appearance.theme, "default");
        let key = "appearance.theme";
        assert!(super::is_known_preference_key(key));
        super::apply_preference_value(&mut settings, key, super::PreferenceValue::String("windows98".to_string())).expect("set");
        assert_eq!(super::get_preference_value(&settings, key), Some(super::PreferenceValue::String("windows98".to_string())));
        let json = serde_json::to_string(&settings).expect("serializes");
        assert_eq!(super::parse_settings_json(&json).expect("loads").appearance.theme, "windows98");
        // An older file with no appearance section keeps the default theme.
        assert_eq!(super::parse_settings_json(r#"{"view":{}}"#).expect("loads").appearance.theme, "default");
    }

    /// A preferences file written when the page editor asked before deleting a widget still loads.
    #[test]
    fn a_preferences_file_with_the_removed_delete_confirmation_still_loads() {
        let settings = super::parse_settings_json(r#"{"view":{"page_editor":{"confirm_widget_delete":false}}}"#)
            .expect("the unknown setting is ignored");
        assert!(settings.view.table_layout.freeze_header);
    }

    use super::{
        AppSettings, ColorPickerTab, ColorSettings, ColorSpaceSetting, ExportDialogSettings,
        ExportFormat, ExportPanelSettings, ExportSettingValue, NullDisplayMode, PreferenceStore,
        PreferenceValue, SavedColor, TableMinimapMode, TextStyleConfig, UpdateAction,
        remembered_dir_or_home, resolve_export_dialog_initial_dir,
    };
    use std::fs;
    use std::path::Path;

    /// The Updates choices: the startup check is on, the action is the build's default until chosen, and a choice made
    /// is stored and can be returned to the default. Anything else is refused.
    #[test]
    fn update_choices_default_per_build_and_round_trip() {
        let settings = AppSettings::default();
        assert!(settings.updates.check_at_startup);
        assert_eq!(settings.updates.when_available, None);
        let expected = if cfg!(feature = "portable_config") { UpdateAction::Notify } else { UpdateAction::Install };
        assert_eq!(settings.updates.action(), expected);

        let (chosen, _) =
            super::with_preference_json(&settings, "updates.when_available", &serde_json::json!("ignore")).unwrap();
        assert_eq!(chosen.updates.when_available, Some(UpdateAction::Ignore));
        // In the preferences file an unset choice is null; the typed setter accepts "default" for the same thing.
        let (back, _) =
            super::with_preference_json(&chosen, "updates.when_available", &serde_json::Value::Null).unwrap();
        assert_eq!(back.updates.when_available, None);
        let mut typed = chosen.clone();
        super::apply_preference_value(&mut typed, "updates.when_available", PreferenceValue::String("default".into()))
            .unwrap();
        assert_eq!(typed.updates.when_available, None);

        let (off, _) =
            super::with_preference_json(&settings, "updates.check_at_startup", &serde_json::json!(false)).unwrap();
        assert!(!off.updates.check_at_startup);
        assert!(super::with_preference_json(&settings, "updates.when_available", &serde_json::json!("sometimes")).is_err());
    }

    /// Returns a unique preferences path in the system temp directory.
    fn temp_preferences_path(test_name: &str) -> std::path::PathBuf {
        std::env::temp_dir()
            .join(format!("akhsia-{test_name}-{}", std::process::id()))
            .join("preferences.json")
    }

    #[test]
    fn preference_store_uses_defaults_when_file_is_missing() {
        /*
         * The first launch on a new machine should not require a preferences
         * file. Missing settings must use stable defaults so later settings can
         * be added without migration code for every new field.
         */
        let path = temp_preferences_path("defaults");
        let _ = std::fs::remove_file(&path);

        let store = PreferenceStore::open_at(path)
            .expect("Missing preferences should load with default values.");

        assert!(
            store.settings().connection_profiles.is_empty(),
            "The default preferences should not create any connection profiles."
        );
        assert_eq!(
            store.settings().formats.null_display,
            NullDisplayMode::LiteralNull,
            "Table cells should show NULL text until the user chooses blank null cells."
        );
        assert!(
            store.settings().view.table_layout.freeze_header,
            "Table headers should stay in view while scrolling unless the user turns that off."
        );
        assert!(
            !store.settings().view.table_layout.show_row_numbers,
            "Row numbers should stay hidden until the user turns them on."
        );
        assert!(
            !store.settings().view.table_layout.show_minimap,
            "The table minimap should start hidden so the default table view keeps all horizontal space for data."
        );
        assert_eq!(
            store.settings().view.table_layout.minimap_mode,
            TableMinimapMode::Simplified,
            "The table minimap should default to the simplified vertical overview."
        );
        assert!(
            !store.settings().view.table_layout.minimap_show_diff,
            "The minimap diff overlay should start disabled because it adds visual emphasis only when the user asks for it."
        );
        assert_eq!(
            store.settings().view.table_layout.minimap_diff_sensitivity,
            0.8,
            "The stored diff sensitivity should default to a moderately high threshold before the user adjusts it."
        );
    }

    #[test]
    fn preference_store_persists_connection_profiles_to_disk() {
        /*
         * PreferenceStore owns persistence. Callers should not need to remember
         * a separate save step after replacing stored connection profiles.
         */
        let path = temp_preferences_path("set-persists");
        let _ = std::fs::remove_file(&path);

        let mut store = PreferenceStore::open_at(path.clone())
            .expect("A new preference store should open with default values.");
        store
            .set_connection_profiles(Vec::new())
            .expect("Replacing connection profiles should persist the file.");

        let reloaded = PreferenceStore::open_at(path)
            .expect("The preferences file written by set_connection_profiles() should reload.");

        // The only thing a new store adds to the defaults is the analytics ID that it makes.
        let mut expected = AppSettings::default();
        expected.analytics.tracking_id = reloaded.settings().analytics.tracking_id.clone();
        assert!(!expected.analytics.tracking_id.is_empty());
        assert_eq!(
            serde_json::to_value(reloaded.settings()).expect("settings should serialize"),
            serde_json::to_value(expected).expect("default settings should serialize"),
            "The persisted settings should reload as the same typed default tree."
        );
    }

    #[test]
    fn preference_store_sets_and_persists_typed_values() {
        /*
         * Settings are exposed through dotted keys so UI code can be generic
         * while the persisted data remains a typed tree. Verify a string,
         * boolean, enum, and structured text style all round-trip.
         */
        let path = temp_preferences_path("typed-values");
        let _ = std::fs::remove_file(&path);
        let mut style = TextStyleConfig::default();
        style.font_family = Some(String::from("Serif"));
        style.bold = true;
        style.background_color = String::from("#abcdef");

        let mut store = PreferenceStore::open_at(path.clone())
            .expect("A new preference store should open with default values.");
        store
            .set(
                "reports.default_author.name",
                PreferenceValue::String(String::from("Jonathan Nelson")),
            )
            .expect("Author name should be a supported string preference.");
        store
            .set(
                "view.table_layout.header.enabled",
                PreferenceValue::Bool(true),
            )
            .expect("Header style enablement should be a supported boolean preference.");
        store
            .set(
                "view.table_layout.header.style",
                PreferenceValue::TextStyle(style.clone()),
            )
            .expect("Header text style should be a supported structured preference.");
        store
            .set(
                "formats.null_display",
                PreferenceValue::NullDisplay(NullDisplayMode::Blank),
            )
            .expect("Null display should be a supported enum preference.");
        store
            .set(
                "view.table_layout.freeze_header",
                PreferenceValue::Bool(false),
            )
            .expect("Frozen headers should be a supported boolean preference.");
        store
            .set(
                "view.table_layout.show_row_numbers",
                PreferenceValue::Bool(true),
            )
            .expect("Row numbers should be a supported boolean preference.");
        store
            .set(
                "view.table_layout.show_minimap",
                PreferenceValue::Bool(true),
            )
            .expect("Table minimap visibility should be a supported boolean preference.");
        store
            .set(
                "view.table_layout.minimap_mode",
                PreferenceValue::TableMinimapMode(TableMinimapMode::TrueLayout),
            )
            .expect("Table minimap mode should be a supported enum preference.");
        store
            .set(
                "view.table_layout.minimap_show_diff",
                PreferenceValue::Bool(true),
            )
            .expect("Table minimap diff visibility should be a supported boolean preference.");
        store
            .set(
                "view.table_layout.minimap_diff_sensitivity",
                PreferenceValue::Float(0.35),
            )
            .expect(
                "Table minimap diff sensitivity should be a supported floating-point preference.",
            );
        store
            .set(
                "files.last_import_report_dir",
                PreferenceValue::OptionalString(Some(String::from("/tmp/imports"))),
            )
            .expect("Import folder history should be a supported optional string preference.");

        let reloaded = PreferenceStore::open_at(path)
            .expect("The preferences file written by set() should reload.");

        assert_eq!(
            reloaded.get("reports.default_author.name"),
            Some(PreferenceValue::String(String::from("Jonathan Nelson"))),
            "String preferences should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("view.table_layout.header.enabled"),
            Some(PreferenceValue::Bool(true)),
            "Boolean preferences should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("view.table_layout.header.style"),
            Some(PreferenceValue::TextStyle(style)),
            "Structured text style preferences should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("formats.null_display"),
            Some(PreferenceValue::NullDisplay(NullDisplayMode::Blank)),
            "Enum preferences should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("view.table_layout.freeze_header"),
            Some(PreferenceValue::Bool(false)),
            "The frozen header choice should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("view.table_layout.show_row_numbers"),
            Some(PreferenceValue::Bool(true)),
            "The row numbers choice should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("view.table_layout.show_minimap"),
            Some(PreferenceValue::Bool(true)),
            "Table minimap visibility should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("view.table_layout.minimap_mode"),
            Some(PreferenceValue::TableMinimapMode(
                TableMinimapMode::TrueLayout
            )),
            "Table minimap mode should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("view.table_layout.minimap_show_diff"),
            Some(PreferenceValue::Bool(true)),
            "Table minimap diff visibility should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("view.table_layout.minimap_diff_sensitivity"),
            Some(PreferenceValue::Float(0.35)),
            "Table minimap diff sensitivity should round-trip through preferences.json."
        );
        assert_eq!(
            reloaded.get("files.last_import_report_dir"),
            Some(PreferenceValue::OptionalString(Some(String::from(
                "/tmp/imports"
            )))),
            "Hidden file chooser folder history should round-trip through preferences.json."
        );
    }

    #[test]
    fn preference_store_persists_desktop_integration_state() {
        /*
         * The desktop integration workflow writes its own per-user metadata
         * after a successful install. That state needs to survive reloads so
         * the app can hide the first-run prompt on later launches.
         */
        let path = temp_preferences_path("desktop-integration");
        let _ = std::fs::remove_file(&path);

        let mut store = PreferenceStore::open_at(path.clone())
            .expect("A new preference store should open with default values.");
        store
            .set_desktop_integration_state(
                Some(String::from("2026-06-02T12:34:56Z")),
                Some(String::from(
                    "/home/user/.local/share/applications/io.phobotic.akhsia.desktop",
                )),
                Some(String::from(
                    "/home/user/.local/share/mime/packages/application-vnd.akhsia.akh.xml",
                )),
            )
            .expect("Desktop integration state should persist successfully.");

        let reloaded = PreferenceStore::open_at(path)
            .expect("The preferences file written by desktop integration should reload.");

        assert_eq!(
            reloaded
                .settings()
                .desktop_integration
                .last_ran_utc
                .as_deref(),
            Some("2026-06-02T12:34:56Z"),
            "The last successful integration timestamp should round-trip."
        );
        assert_eq!(
            reloaded
                .settings()
                .desktop_integration
                .desktop_file_path
                .as_deref(),
            Some("/home/user/.local/share/applications/io.phobotic.akhsia.desktop"),
            "The installed desktop file path should round-trip."
        );
        assert_eq!(
            reloaded
                .settings()
                .desktop_integration
                .mime_file_path
                .as_deref(),
            Some("/home/user/.local/share/mime/packages/application-vnd.akhsia.akh.xml"),
            "The installed MIME XML path should round-trip."
        );
    }

    /// Checks that the saved and recent colors round-trip, under a `colors` section of the file.
    #[test]
    fn preference_store_persists_the_saved_and_recent_colors() {
        let path = temp_preferences_path("colors");
        let _ = fs::remove_file(&path);
        let colors = ColorSettings {
            saved: vec![SavedColor {
                color: String::from("#336699ff"),
                used_at: 7,
            }],
            recent: vec![SavedColor {
                color: String::from("#ff000080"),
                used_at: 9,
            }],
            last_tab: Some(ColorPickerTab::Custom),
            last_colorspace: Some(ColorSpaceSetting::Hsl),
        };

        let mut store = PreferenceStore::open_at(path.clone()).expect("A new store should open.");
        store
            .set_color_settings(colors.clone())
            .expect("Colors should persist.");

        let text = fs::read_to_string(&path).expect("The preferences file should exist.");
        assert!(
            text.contains("\"colors\""),
            "The colors are in their own section: {text}"
        );
        assert!(text.contains("\"last_colorspace\": \"hsl\""), "{text}");
        let reloaded = PreferenceStore::open_at(path).expect("The file should reload.");
        assert_eq!(reloaded.settings().colors, colors);
    }

    /// Checks that the export-dialog settings tree round-trips through the preference store.
    #[test]
    fn preference_store_persists_export_dialog_settings() {
        /*
         * Export dialog defaults should persist as a coherent tree so the
         * dialog can reopen with the most recently used settings.
         */
        let path = temp_preferences_path("export-dialog");
        let _ = fs::remove_file(&path);

        let mut csv_panel = ExportPanelSettings::default();
        csv_panel.set(
            "delimiter_choice",
            ExportSettingValue::String(String::from("tab")),
        );
        csv_panel.set(
            "custom_delimiter",
            ExportSettingValue::OptionalString(Some(String::from(";"))),
        );
        csv_panel.set("include_headers", ExportSettingValue::Bool(false));
        csv_panel.set(
            "quote_style",
            ExportSettingValue::String(String::from("always")),
        );
        csv_panel.set(
            "encoding",
            ExportSettingValue::String(String::from("UTF-16")),
        );
        csv_panel.set("include_bom", ExportSettingValue::Bool(true));

        let mut xlsx_panel = ExportPanelSettings::default();
        xlsx_panel.set("autofit_columns", ExportSettingValue::Bool(false));
        xlsx_panel.set("apply_basic_formatting", ExportSettingValue::Bool(false));
        xlsx_panel.set("include_data_types", ExportSettingValue::Bool(false));

        let export_dialog = ExportDialogSettings {
            last_format: ExportFormat::Xlsx,
            reveal_enabled: false,
            last_export_dir: Some(String::from("/tmp/exports")),
            csv_panel,
            xlsx_panel,
        };

        let mut store = PreferenceStore::open_at(path.clone())
            .expect("A new preference store should open with default values.");
        store
            .set_export_dialog_settings(export_dialog.clone())
            .expect("Export dialog settings should persist successfully.");

        let reloaded = PreferenceStore::open_at(path)
            .expect("The preferences file written by export dialog settings should reload.");

        assert_eq!(
            reloaded.settings().export_dialog,
            export_dialog,
            "The persisted export-dialog settings should round-trip without losing typed key/value data."
        );
    }

    /// Checks that missing export-dialog fields fall back to the built-in defaults.
    #[test]
    fn preference_store_uses_default_export_dialog_settings_when_fields_are_missing() {
        /*
         * Older preferences.json files will not contain export-dialog data.
         * The deserializer must still load them by falling back to defaults
         * instead of rejecting the whole settings file.
         */
        let path = temp_preferences_path("export-dialog-missing-fields");
        let _ = fs::remove_file(&path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .expect("The test should be able to create the temp preferences directory.");
        }
        fs::write(&path, "{}").expect("The test should be able to write a minimal settings file.");

        let store = PreferenceStore::open_at(path)
            .expect("Missing export-dialog fields should load with default values.");

        assert_eq!(
            store.settings().export_dialog,
            ExportDialogSettings::default(),
            "Missing export-dialog fields should deserialize as the default tree."
        );
    }

    /// Checks that the export-dialog folder helper respects existing saved folders first.
    #[test]
    fn export_dialog_initial_dir_prefers_saved_folder_when_it_exists() {
        /*
         * The export dialog should reopen where the user last exported from
         * when that folder still exists so repeated exports stay frictionless.
         */
        let temp_dir =
            std::env::temp_dir().join(format!("akhsia-export-dialog-dir-{}", std::process::id()));
        fs::create_dir_all(&temp_dir).expect("The test should be able to create a temp dir.");

        let resolved = resolve_export_dialog_initial_dir(Some(temp_dir.to_str().unwrap()));

        assert_eq!(
            resolved.as_deref(),
            Some(temp_dir.as_path()),
            "An existing saved export folder should be preferred over the fallback folders."
        );

        let _ = fs::remove_dir_all(&temp_dir);
    }

    /// Checks that the export-dialog folder helper falls back when the saved folder is gone.
    #[test]
    fn export_dialog_initial_dir_falls_back_when_saved_folder_is_missing() {
        /*
         * If the saved export folder disappears, the dialog should still open
         * in a sensible location instead of starting with a dead path.
         */
        let missing_dir = std::env::temp_dir().join(format!(
            "akhsia-missing-export-dialog-dir-{}",
            std::process::id()
        ));
        let resolved = resolve_export_dialog_initial_dir(Some(missing_dir.to_str().unwrap()));

        assert!(
            resolved.is_some(),
            "The helper should fall back to a usable existing directory."
        );
        assert_ne!(
            resolved.as_deref(),
            Some(missing_dir.as_path()),
            "A missing saved folder should not be used as the initial export directory."
        );
    }

    /// Checks that a relative saved export folder is ignored in favor of a safe fallback.
    #[test]
    fn export_dialog_initial_dir_ignores_relative_saved_folder() {
        /*
         * Relative folders depend on the current process working directory and
         * therefore are not stable enough to restore as a user-facing export target.
         */
        let resolved = resolve_export_dialog_initial_dir(Some("./"));

        assert!(
            resolved.is_some(),
            "The helper should still return a usable fallback directory."
        );
        assert_ne!(
            resolved.as_deref(),
            Some(Path::new("./")),
            "Relative saved export folders should never be reused verbatim."
        );
    }
    /// Writes a preferences file and opens a store on it.
    fn store_with_file(test_name: &str, json: &str) -> PreferenceStore {
        let path = temp_preferences_path(test_name);
        fs::create_dir_all(path.parent().expect("temp path has a parent"))
            .expect("the temp folder should be created");
        fs::write(&path, json).expect("the preferences file should be written");
        PreferenceStore::open_at(path).expect("the preferences file should load")
    }

    #[test]
    fn the_saved_null_values_choice_moves_to_the_formats_settings() {
        /*
         * Null Values used to be a Table Layout preference. A user who chose blank cells must
         * still get blank cells after the setting moved to Formats.
         */
        let store = store_with_file(
            "null-migration",
            r#"{ "view": { "table_layout": { "null_display": "blank", "freeze_header": false } } }"#,
        );

        assert_eq!(store.settings().formats.null_display, NullDisplayMode::Blank);
        assert!(
            !store.settings().view.table_layout.freeze_header,
            "Other Table Layout preferences should be untouched by the migration."
        );
    }

    #[test]
    fn a_null_values_choice_already_in_formats_wins_over_the_old_location() {
        let store = store_with_file(
            "null-migration-existing",
            r#"{
                "view": { "table_layout": { "null_display": "blank" } },
                "formats": { "null_display": "literal_null" }
            }"#,
        );

        assert_eq!(store.settings().formats.null_display, NullDisplayMode::LiteralNull);
    }

    #[test]
    fn format_preferences_round_trip_through_the_store() {
        use crate::formatting::{
            BooleanFormat, DurationFormat, DurationMode, NumberFormat, NumberMode, StringCase,
            StringFormat, TemporalFormat,
        };

        let path = temp_preferences_path("format-round-trip");
        let _ = fs::remove_file(&path);
        let mut store = PreferenceStore::open_at(path.clone()).expect("a new store should open");
        let numbers = NumberFormat {
            mode: NumberMode::Currency,
            template: String::from("#.##0,00"),
            currency: String::from("EUR"),
            ..NumberFormat::default()
        };
        let dates = TemporalFormat::Custom { pattern: String::from("dddd, MMMM Do") };
        let durations = DurationFormat {
            mode: DurationMode::Custom,
            template: String::from("d[d] hh:mm"),
            ..DurationFormat::default()
        };
        let strings = StringFormat { case: StringCase::Title, trim: true };
        store.set("formats.numbers", PreferenceValue::NumberFormat(numbers.clone())).unwrap();
        store.set("formats.dates", PreferenceValue::TemporalFormat(dates.clone())).unwrap();
        store.set("formats.durations", PreferenceValue::DurationFormat(durations.clone())).unwrap();
        store.set("formats.booleans", PreferenceValue::BooleanFormat(BooleanFormat::YesNo)).unwrap();
        store.set("formats.strings", PreferenceValue::StringFormat(strings.clone())).unwrap();

        let reloaded = PreferenceStore::open_at(path).expect("the saved file should reload");
        assert_eq!(reloaded.get("formats.numbers"), Some(PreferenceValue::NumberFormat(numbers)));
        assert_eq!(reloaded.get("formats.dates"), Some(PreferenceValue::TemporalFormat(dates)));
        assert_eq!(reloaded.get("formats.durations"), Some(PreferenceValue::DurationFormat(durations)));
        assert_eq!(reloaded.get("formats.booleans"), Some(PreferenceValue::BooleanFormat(BooleanFormat::YesNo)));
        assert_eq!(reloaded.get("formats.strings"), Some(PreferenceValue::StringFormat(strings)));
        assert!(reloaded.has("formats.times") && reloaded.has("formats.date_times"));
    }

    #[test]
    fn a_format_value_of_the_wrong_kind_is_rejected() {
        let path = temp_preferences_path("format-mismatch");
        let _ = fs::remove_file(&path);
        let mut store = PreferenceStore::open_at(path).expect("a new store should open");

        assert!(store.set("formats.numbers", PreferenceValue::Bool(true)).is_err());
    }
    #[test]
    fn a_preferences_file_with_an_unsupported_format_still_loads_everything_else() {
        /*
         * A file written by a newer build can hold a format this build does not know. That must
         * not throw away the whole file: only that format returns to its built-in default.
         */
        let store = store_with_file(
            "unsupported-format",
            r#"{
                "reports": { "default_author": { "name": "Jane" } },
                "formats": { "numbers": { "mode": "astral" }, "null_display": "blank" }
            }"#,
        );

        assert_eq!(store.settings().reports.default_author.name, "Jane");
        assert_eq!(store.settings().formats.null_display, NullDisplayMode::Blank);
        assert_eq!(store.settings().formats.numbers, crate::formatting::NumberFormat::default());
    }

    #[test]
    fn a_remembered_folder_that_has_gone_falls_back_to_home() {
        let existing = std::env::temp_dir();
        assert_eq!(remembered_dir_or_home(Some(existing.to_str().unwrap())), Some(existing));
        let gone = std::env::temp_dir().join(format!("akhsia-gone-{}", uuid::Uuid::new_v4()));
        assert_eq!(remembered_dir_or_home(Some(gone.to_str().unwrap())), super::user_home_dir());
        assert_eq!(remembered_dir_or_home(None), super::user_home_dir());
    }

    #[cfg(unix)]
    #[test]
    fn a_remembered_folder_that_cannot_be_opened_falls_back_to_home() {
        use std::os::unix::fs::PermissionsExt;
        let locked = std::env::temp_dir().join(format!("akhsia-locked-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        // An administrator can open every folder.
        if fs::read_dir(&locked).is_err() {
            assert_eq!(remembered_dir_or_home(locked.to_str()), super::user_home_dir());
        }
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir(&locked).unwrap();
    }
}
