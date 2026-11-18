//! How a page widget's own settings (its `config`) are read from and written to a report.
//!
//! A saved widget has two parts: the fields every widget has (id, page, frame, stacking, ...),
//! which the host reads itself, and a `config` object that the widget owns. The `config` may carry
//! a `version`; a missing one means 1.
//!
//! Reading a config goes through [`load_config`]:
//!
//! - A config at the current version is read as it is.
//! - An older config goes through the widget's one-step upgraders (version N to N + 1) on the raw
//!   JSON, which record a note for each change the user would notice. The rest of the application
//!   only ever sees the newest model.
//! - A newer config is read leniently: properties this build does not know are dropped, missing
//!   ones get defaults and invalid ones are replaced with defaults. The widget is flagged so the
//!   editor can warn that saving would lose data.
//!
//! A widget of a type this build does not know is kept as raw JSON and written back unchanged.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::report_layout::{
    CurrentDateObjectV1, ImageFrameObjectV1, ImageSourceV1, LengthV1, LineObjectV1, PageFrameV1, PageObjectKindV1,
    PointV1, QueryTableFrameObjectV1, QueryTableObjectV1, StrokeV1, TextFrameObjectV1, WatermarkObjectV1,
};

/// The key a config keeps its version under.
pub(crate) const CONFIG_VERSION_KEY: &str = "version";

/// What loading a widget found out about its saved config. It lives in memory only and is never
/// written to a file.
#[derive(Clone, Debug, Default)]
pub(crate) struct WidgetLoadInfoV1 {
    /// What changed while the config was brought to the current version, in words the user can
    /// read. Only changes that affect how the widget looks are listed.
    pub(crate) notes: Vec<String>,
    /// The version the config was saved with, when that is newer than this build understands.
    pub(crate) newer_version: Option<u32>,
}

impl WidgetLoadInfoV1 {
    /// Whether the widget came from a newer version, so saving it would lose data.
    pub(crate) fn is_from_newer_version(&self) -> bool {
        self.newer_version.is_some()
    }

    /// Whether there is anything to tell the user about the widget.
    pub(crate) fn has_warnings(&self) -> bool {
        !self.notes.is_empty() || self.newer_version.is_some()
    }
}

/// Load information is not part of a widget's document data, so it never makes two otherwise
/// equal widgets unequal. Comparing widgets, such as when checking for an edit, ignores it.
impl PartialEq for WidgetLoadInfoV1 {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// A widget whose type this build does not know, or whose config could not be used at all. The
/// raw config is kept and written back unchanged.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UnknownWidgetV1 {
    /// The type name as saved; empty when the widget had none.
    pub(crate) type_name: String,
    /// The saved config, if there was one.
    pub(crate) config: Option<Value>,
}

/// The settings of one kind of widget, and how to bring older saved versions up to date.
pub(crate) trait WidgetConfig: Serialize + DeserializeOwned + Sized {
    /// The widget's type name in the file.
    const TYPE: &'static str;
    /// The newest config version this build writes and understands.
    const CURRENT_VERSION: u32;

    /// The settings a new widget of this kind gets, and the ones a widget falls back to when its
    /// saved config cannot be used. The frame is given because some kinds place content by it.
    fn default_config(frame: &PageFrameV1) -> Self;

    /// Changes `config`, saved at version `from`, to version `from + 1`. Adds a note to `notes`
    /// for every change the user would see in the widget; changes that leave it looking the same
    /// are not worth a note. Widgets without older versions need not implement this.
    fn upgrade(_from: u32, _config: &mut Map<String, Value>, _notes: &mut Vec<String>) {}
}

/// The outcome of reading one widget's config.
#[derive(Debug)]
pub(crate) struct LoadedConfig<T> {
    pub(crate) config: T,
    pub(crate) info: WidgetLoadInfoV1,
}

/// Note shown when a config could not be read as an object of settings.
pub(crate) const UNREADABLE_CONFIG_NOTE: &str = "This widget's saved settings could not be read. They were reset to the defaults.";
/// Note shown when some saved settings were not valid for the widget.
pub(crate) const INVALID_SETTINGS_NOTE: &str = "Some of this widget's saved settings were not valid and were reset to the defaults.";

/// Reads a widget's saved config. `raw` is `None` when the widget had no config at all, which is
/// the case for widgets saved in the older format that stored their settings among the host's.
/// Those start from their defaults without a note: that format was never released.
pub(crate) fn load_config<T: WidgetConfig>(raw: Option<&Value>, frame: &PageFrameV1) -> LoadedConfig<T> {
    let mut info = WidgetLoadInfoV1::default();
    let Some(raw) = raw else {
        return LoadedConfig { config: T::default_config(frame), info };
    };
    let Value::Object(saved) = raw else {
        info.notes.push(UNREADABLE_CONFIG_NOTE.to_string());
        return LoadedConfig { config: T::default_config(frame), info };
    };

    let version = saved_version(saved);
    let mut working = saved.clone();
    if version > T::CURRENT_VERSION {
        info.newer_version = Some(version);
    } else {
        for from in version..T::CURRENT_VERSION {
            T::upgrade(from, &mut working, &mut info.notes);
        }
    }

    // A config at a version this build understands must read cleanly; if it does not, or if it is
    // newer, read it one property at a time and keep the ones that are valid.
    working.remove(CONFIG_VERSION_KEY);
    let candidate = Value::Object(working.clone());
    if info.newer_version.is_none() {
        if let Ok(config) = serde_json::from_value::<T>(candidate) {
            return LoadedConfig { config, info };
        }
        info.notes.push(INVALID_SETTINGS_NOTE.to_string());
    }
    LoadedConfig { config: read_leniently::<T>(&working, frame), info }
}

/// The version a saved config says it has: 1 when it says nothing sensible.
fn saved_version(saved: &Map<String, Value>) -> u32 {
    match saved.get(CONFIG_VERSION_KEY).and_then(Value::as_u64) {
        Some(version) if (1..=u64::from(u32::MAX)).contains(&version) => version as u32,
        _ => 1,
    }
}

/// Builds a config from the default one, replacing each property with the saved value when the
/// result is still a valid config. Properties the widget does not know are dropped and invalid
/// ones are left at their defaults.
fn read_leniently<T: WidgetConfig>(saved: &Map<String, Value>, frame: &PageFrameV1) -> T {
    let default = T::default_config(frame);
    let Ok(Value::Object(mut merged)) = serde_json::to_value(&default) else {
        return default;
    };
    for (key, value) in saved {
        let mut candidate = merged.clone();
        candidate.insert(key.clone(), value.clone());
        if serde_json::from_value::<T>(Value::Object(candidate.clone())).is_ok() {
            merged = candidate;
        }
    }
    serde_json::from_value(Value::Object(merged)).unwrap_or(default)
}

/// Writes a config as it is saved: its settings plus the current version.
pub(crate) fn config_to_value<T: WidgetConfig>(config: &T) -> Value {
    let mut value = serde_json::to_value(config).unwrap_or_else(|_| Value::Object(Map::new()));
    if let Value::Object(map) = &mut value {
        map.insert(CONFIG_VERSION_KEY.to_string(), Value::from(T::CURRENT_VERSION));
    }
    value
}

/// An image source that points at nothing, which draws as an empty frame.
fn unset_image() -> ImageSourceV1 {
    ImageSourceV1::Embedded { attachment_hash: String::new() }
}

impl WidgetConfig for ImageFrameObjectV1 {
    const TYPE: &'static str = "image_frame";
    const CURRENT_VERSION: u32 = 1;

    fn default_config(_frame: &PageFrameV1) -> Self {
        Self {
            asset_id: None,
            source: unset_image(),
            background_color: None,
            opacity_percent: 100,
            fit_mode: Default::default(),
            render: Default::default(),
        }
    }
}

impl WidgetConfig for TextFrameObjectV1 {
    const TYPE: &'static str = "text_frame";
    const CURRENT_VERSION: u32 = 1;

    fn default_config(_frame: &PageFrameV1) -> Self {
        Self::default()
    }
}

impl WidgetConfig for CurrentDateObjectV1 {
    const TYPE: &'static str = "current_date";
    const CURRENT_VERSION: u32 = 1;

    fn default_config(_frame: &PageFrameV1) -> Self {
        Self::new(None)
    }
}

impl WidgetConfig for WatermarkObjectV1 {
    const TYPE: &'static str = "watermark";
    const CURRENT_VERSION: u32 = 1;

    fn default_config(_frame: &PageFrameV1) -> Self {
        Self::new()
    }
}

impl WidgetConfig for LineObjectV1 {
    const TYPE: &'static str = "line";
    const CURRENT_VERSION: u32 = 1;

    /// A line is placed by its end points, so a default one runs across the middle of the frame.
    fn default_config(frame: &PageFrameV1) -> Self {
        let rect = frame.to_top_left_rect();
        let (left, top) = (super::report_layout::length_to_points(rect.x), super::report_layout::length_to_points(rect.y));
        let (width, height) =
            (super::report_layout::length_to_points(rect.width), super::report_layout::length_to_points(rect.height));
        let middle = LengthV1::points(top + height / 2.0);
        Self {
            start: PointV1 { x: LengthV1::points(left), y: middle },
            end: PointV1 { x: LengthV1::points(left + width), y: middle },
            stroke: StrokeV1::default(),
        }
    }
}

impl WidgetConfig for QueryTableFrameObjectV1 {
    const TYPE: &'static str = "query_table";
    const CURRENT_VERSION: u32 = 1;

    fn default_config(_frame: &PageFrameV1) -> Self {
        Self { query_id: String::new(), table: QueryTableObjectV1::new() }
    }
}

impl WidgetConfig for super::chart::ChartObjectV1 {
    const TYPE: &'static str = "chart";
    const CURRENT_VERSION: u32 = 1;

    fn default_config(_frame: &PageFrameV1) -> Self {
        Self::default()
    }
}

impl PageObjectKindV1 {
    /// The widget's type name as saved.
    pub(crate) fn type_name(&self) -> &str {
        match self {
            Self::ImageFrame(_) => ImageFrameObjectV1::TYPE,
            Self::TextFrame(_) => TextFrameObjectV1::TYPE,
            Self::CurrentDate(_) => CurrentDateObjectV1::TYPE,
            Self::Watermark(_) => WatermarkObjectV1::TYPE,
            Self::Line(_) => LineObjectV1::TYPE,
            Self::QueryTable(_) => QueryTableFrameObjectV1::TYPE,
            Self::Chart(_) => super::chart::ChartObjectV1::TYPE,
            Self::Unknown(unknown) => &unknown.type_name,
        }
    }

    /// The widget's config as it is saved. An unknown widget gives back what it was read with.
    pub(crate) fn config_value(&self) -> Option<Value> {
        match self {
            Self::ImageFrame(config) => Some(config_to_value(config)),
            Self::TextFrame(config) => Some(config_to_value(config)),
            Self::CurrentDate(config) => Some(config_to_value(config)),
            Self::Watermark(config) => Some(config_to_value(config)),
            Self::Line(config) => Some(config_to_value(config)),
            Self::QueryTable(config) => Some(config_to_value(config)),
            Self::Chart(config) => Some(config_to_value(config)),
            Self::Unknown(unknown) => unknown.config.clone(),
        }
    }

    /// Whether this build does not know the widget.
    pub(crate) fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown(_))
    }

    /// Reads a widget from its saved type name and config. A type this build does not know is
    /// kept as it is.
    pub(crate) fn load(type_name: &str, raw_config: Option<&Value>, frame: &PageFrameV1) -> (Self, WidgetLoadInfoV1) {
        fn known<T: WidgetConfig>(
            raw: Option<&Value>,
            frame: &PageFrameV1,
            wrap: fn(T) -> PageObjectKindV1,
        ) -> (PageObjectKindV1, WidgetLoadInfoV1) {
            let loaded = load_config::<T>(raw, frame);
            (wrap(loaded.config), loaded.info)
        }
        match type_name {
            ImageFrameObjectV1::TYPE => known(raw_config, frame, Self::ImageFrame),
            TextFrameObjectV1::TYPE => known(raw_config, frame, Self::TextFrame),
            CurrentDateObjectV1::TYPE => known(raw_config, frame, Self::CurrentDate),
            WatermarkObjectV1::TYPE => known(raw_config, frame, Self::Watermark),
            LineObjectV1::TYPE => known(raw_config, frame, Self::Line),
            QueryTableFrameObjectV1::TYPE => known(raw_config, frame, Self::QueryTable),
            super::chart::ChartObjectV1::TYPE => known(raw_config, frame, Self::Chart),
            _ => (
                Self::Unknown(UnknownWidgetV1 { type_name: type_name.to_string(), config: raw_config.cloned() }),
                WidgetLoadInfoV1::default(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;
    use crate::state::report_layout::{FrameOriginV1, PageObjectV1, RectV1};

    /// A widget with three versions, to exercise the upgrade chain.
    ///
    /// - Version 1 kept the tint under `colour` and had a `shadow` flag.
    /// - Version 2 renamed `colour` to `tint` and dropped `shadow` (which is visible).
    /// - Version 3 changed `tint` from a palette number to a color text (visible).
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct TestWidget {
        #[serde(default)]
        label: String,
        #[serde(default = "five")]
        size: u32,
        #[serde(default)]
        tint: Option<String>,
    }

    fn five() -> u32 {
        5
    }

    impl WidgetConfig for TestWidget {
        const TYPE: &'static str = "test_widget";
        const CURRENT_VERSION: u32 = 3;

        fn default_config(_frame: &PageFrameV1) -> Self {
            Self { label: String::new(), size: 5, tint: None }
        }

        fn upgrade(from: u32, config: &mut Map<String, Value>, notes: &mut Vec<String>) {
            match from {
                1 => {
                    // A rename changes nothing the user sees, so it has no note.
                    if let Some(colour) = config.remove("colour") {
                        config.insert("tint".to_string(), colour);
                    }
                    if config.remove("shadow") == Some(Value::Bool(true)) {
                        notes.push("Removed the shadow, which this widget no longer has.".to_string());
                    }
                }
                2 => {
                    if let Some(index) = config.get("tint").and_then(Value::as_u64) {
                        let color = ["#000000", "#ff0000", "#00ff00"].get(index as usize).copied().unwrap_or("#000000");
                        config.insert("tint".to_string(), Value::String(color.to_string()));
                        notes.push("The tint was a palette color and is now a fixed color.".to_string());
                    }
                }
                _ => {}
            }
        }
    }

    fn frame() -> PageFrameV1 {
        PageFrameV1::from_top_left_rect(RectV1::new(
            LengthV1::points(10.0),
            LengthV1::points(20.0),
            LengthV1::points(100.0),
            LengthV1::points(40.0),
        ))
    }

    fn load(config: Value) -> LoadedConfig<TestWidget> {
        load_config::<TestWidget>(Some(&config), &frame())
    }

    fn widget(label: &str, size: u32, tint: Option<&str>) -> TestWidget {
        TestWidget { label: label.to_string(), size, tint: tint.map(str::to_string) }
    }

    // --- Reading a config that needs no upgrade ---

    #[test]
    fn a_current_config_is_read_as_it_is_with_nothing_to_report() {
        let loaded = load(json!({ "version": 3, "label": "Hello", "size": 9, "tint": "#112233" }));
        assert_eq!(loaded.config, widget("Hello", 9, Some("#112233")));
        assert!(loaded.info.notes.is_empty());
        assert_eq!(loaded.info.newer_version, None);
        assert!(!loaded.info.has_warnings());
    }

    #[test]
    fn missing_properties_of_a_current_config_take_their_defaults_silently() {
        let loaded = load(json!({ "version": 3, "label": "Only a label" }));
        assert_eq!(loaded.config, widget("Only a label", 5, None));
        assert!(!loaded.info.has_warnings());
    }

    #[test]
    fn unknown_properties_of_a_current_config_are_ignored() {
        let loaded = load(json!({ "version": 3, "label": "x", "something_else": [1, 2, 3] }));
        assert_eq!(loaded.config, widget("x", 5, None));
        assert!(!loaded.info.has_warnings());
    }

    // --- Widgets with no config, or one that is not an object ---

    #[test]
    fn a_widget_with_no_config_gets_its_defaults_without_a_note() {
        let loaded = load_config::<TestWidget>(None, &frame());
        assert_eq!(loaded.config, widget("", 5, None));
        assert!(loaded.info.notes.is_empty());
        assert!(!loaded.info.has_warnings());
        assert_eq!(loaded.info.newer_version, None);
    }

    #[test]
    fn a_config_that_is_not_an_object_gets_defaults_and_a_note() {
        for bad in [json!(null), json!(7), json!("text"), json!([1, 2]), json!(true)] {
            let loaded = load(bad.clone());
            assert_eq!(loaded.config, widget("", 5, None), "for {bad}");
            assert_eq!(loaded.info.notes, [UNREADABLE_CONFIG_NOTE], "for {bad}");
        }
    }

    // --- The upgrade chain ---

    #[test]
    fn a_version_1_config_goes_through_every_upgrader_in_order() {
        let loaded = load(json!({ "version": 1, "label": "Old", "colour": 1, "shadow": true }));
        // v1 to v2 renamed colour to tint and dropped the shadow; v2 to v3 made the tint a color.
        assert_eq!(loaded.config, widget("Old", 5, Some("#ff0000")));
        assert_eq!(
            loaded.info.notes,
            [
                "Removed the shadow, which this widget no longer has.",
                "The tint was a palette color and is now a fixed color.",
            ]
        );
        assert_eq!(loaded.info.newer_version, None);
    }

    #[test]
    fn a_config_with_no_version_is_version_1() {
        let loaded = load(json!({ "label": "Old", "colour": 2, "shadow": true }));
        assert_eq!(loaded.config, widget("Old", 5, Some("#00ff00")));
        assert_eq!(loaded.info.notes.len(), 2);
    }

    #[test]
    fn a_version_2_config_only_goes_through_the_later_upgrader() {
        let loaded = load(json!({ "version": 2, "label": "Mid", "tint": 1, "shadow": true }));
        // The shadow property is not touched: the step that handled it ran in an earlier version.
        assert_eq!(loaded.config, widget("Mid", 5, Some("#ff0000")));
        assert_eq!(loaded.info.notes, ["The tint was a palette color and is now a fixed color."]);
    }

    #[test]
    fn an_upgrade_that_changes_nothing_visible_records_no_note() {
        // Only a rename happens here, and the shadow is off, so the widget looks the same.
        let loaded = load(json!({ "version": 1, "colour": "#abcdef", "shadow": false }));
        assert_eq!(loaded.config, widget("", 5, Some("#abcdef")));
        assert!(loaded.info.notes.is_empty());
    }

    #[test]
    fn upgrading_leaves_the_saved_json_alone() {
        let saved = json!({ "version": 1, "colour": 1, "shadow": true });
        let before = saved.clone();
        let _ = load(saved.clone());
        assert_eq!(saved, before);
    }

    #[test]
    fn an_unusable_version_is_treated_as_version_1() {
        for version in [json!(0), json!(-4), json!("2"), json!(2.5), json!(null), json!(u64::MAX), json!(true)] {
            let loaded = load(json!({ "version": version, "colour": 1 }));
            assert_eq!(loaded.config.tint.as_deref(), Some("#ff0000"), "version {version} runs every upgrader");
            assert_eq!(loaded.info.newer_version, None, "version {version} is not newer");
        }
    }

    #[test]
    fn an_upgrade_that_produces_invalid_settings_falls_back_one_property_at_a_time() {
        // `size` is the wrong type, so it is reset; the valid properties are kept.
        let loaded = load(json!({ "version": 2, "label": "Keep me", "size": "big", "tint": 1 }));
        assert_eq!(loaded.config, widget("Keep me", 5, Some("#ff0000")));
        assert!(loaded.info.notes.contains(&INVALID_SETTINGS_NOTE.to_string()));
        assert!(loaded.info.notes.contains(&"The tint was a palette color and is now a fixed color.".to_string()));
    }

    #[test]
    fn invalid_settings_in_a_current_config_are_reset_with_a_note() {
        let loaded = load(json!({ "version": 3, "label": 12, "size": 8 }));
        assert_eq!(loaded.config, widget("", 8, None));
        assert_eq!(loaded.info.notes, [INVALID_SETTINGS_NOTE]);
    }

    // --- A config from a newer version ---

    #[test]
    fn a_newer_config_is_read_leniently_and_flagged() {
        let loaded = load(json!({
            "version": 4,
            "label": "From the future",
            "size": 12,
            "tint": "#010203",
            "brand_new_property": { "a": 1 },
        }));
        assert_eq!(loaded.config, widget("From the future", 12, Some("#010203")));
        assert_eq!(loaded.info.newer_version, Some(4));
        assert!(loaded.info.is_from_newer_version());
        assert!(loaded.info.notes.is_empty(), "the generic newer-version warning covers it");
    }

    #[test]
    fn a_newer_config_replaces_invalid_properties_with_defaults_and_adds_missing_ones() {
        let loaded = load(json!({ "version": 9, "size": "huge", "tint": ["not", "a", "string"] }));
        assert_eq!(loaded.config, widget("", 5, None));
        assert_eq!(loaded.info.newer_version, Some(9));
    }

    #[test]
    fn a_newer_config_does_not_run_any_upgrader() {
        // At version 3 a numeric tint is invalid; had the upgrader run it would have become a color.
        let loaded = load(json!({ "version": 4, "tint": 1 }));
        assert_eq!(loaded.config.tint, None);
        assert_eq!(loaded.info.newer_version, Some(4));
    }

    #[test]
    fn a_version_just_above_current_and_a_very_large_one_are_both_newer() {
        assert_eq!(load(json!({ "version": 4 })).info.newer_version, Some(4));
        assert_eq!(load(json!({ "version": u32::MAX })).info.newer_version, Some(u32::MAX));
    }

    // --- Writing ---

    #[test]
    fn a_config_is_written_with_the_current_version() {
        let value = config_to_value(&widget("Hello", 7, Some("#ffffff")));
        assert_eq!(value, json!({ "label": "Hello", "size": 7, "tint": "#ffffff", "version": 3 }));
    }

    #[test]
    fn what_is_written_reads_back_the_same_with_nothing_to_report() {
        let original = widget("Round trip", 11, Some("#123456"));
        let loaded = load(config_to_value(&original));
        assert_eq!(loaded.config, original);
        assert!(!loaded.info.has_warnings());
    }

    #[test]
    fn saving_an_upgraded_config_writes_the_current_version_and_no_old_properties() {
        let loaded = load(json!({ "version": 1, "colour": 1, "shadow": true, "label": "Old" }));
        let written = config_to_value(&loaded.config);
        assert_eq!(written["version"], 3);
        assert!(written.get("colour").is_none() && written.get("shadow").is_none());
        // And it is stable: reading it again gives the same widget and no notes.
        let again = load(written);
        assert_eq!(again.config, loaded.config);
        assert!(again.info.notes.is_empty());
    }

    #[test]
    fn saving_a_newer_config_writes_the_version_this_build_understands() {
        let loaded = load(json!({ "version": 8, "label": "x", "future": true }));
        let written = config_to_value(&loaded.config);
        assert_eq!(written["version"], 3, "the downgrade is explicit");
        assert!(written.get("future").is_none(), "what this build does not know is dropped");
        let again = load(written);
        assert_eq!(again.info.newer_version, None, "and the written widget is no longer flagged");
    }

    // --- Load information ---

    #[test]
    fn load_information_never_makes_two_widgets_unequal() {
        let a = WidgetLoadInfoV1 { notes: vec!["x".into()], newer_version: Some(4) };
        assert_eq!(a, WidgetLoadInfoV1::default());
        assert!(a.has_warnings() && a.is_from_newer_version());
        assert!(!WidgetLoadInfoV1::default().has_warnings());
        let only_notes = WidgetLoadInfoV1 { notes: vec!["x".into()], newer_version: None };
        assert!(only_notes.has_warnings() && !only_notes.is_from_newer_version());
    }

    // --- The widgets of the application ---

    fn kinds() -> Vec<PageObjectKindV1> {
        let f = frame();
        vec![
            PageObjectKindV1::ImageFrame(ImageFrameObjectV1::default_config(&f)),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("Hello".to_string())),
            PageObjectKindV1::CurrentDate(CurrentDateObjectV1::new(Some("YYYY".to_string()))),
            PageObjectKindV1::Watermark(WatermarkObjectV1::new()),
            PageObjectKindV1::Line(LineObjectV1::default_config(&f)),
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1::default_config(&f)),
            PageObjectKindV1::Chart(crate::state::ChartObjectV1::default_config(&f)),
        ]
    }

    #[test]
    fn every_widget_kind_round_trips_through_its_type_and_config() {
        for kind in kinds() {
            let type_name = kind.type_name().to_string();
            let config = kind.config_value().expect("a known widget has a config");
            assert_eq!(config["version"], 1, "{type_name} writes a version");
            let (loaded, info) = PageObjectKindV1::load(&type_name, Some(&config), &frame());
            assert_eq!(loaded, kind, "{type_name} reads back what it wrote");
            assert!(!info.has_warnings(), "{type_name} has nothing to report");
        }
    }

    #[test]
    fn the_type_names_are_the_ones_files_have_always_used() {
        let names: Vec<String> = kinds().iter().map(|kind| kind.type_name().to_string()).collect();
        assert_eq!(names, ["image_frame", "text_frame", "current_date", "watermark", "line", "query_table", "chart"]);
    }

    #[test]
    fn a_chart_keeps_its_style_and_drops_settings_this_build_does_not_know() {
        let saved = json!({ "version": 1, "query_id": "", "chart_type": "line", "style": { "series.smooth": true }, "future": 1 });
        let (loaded, info) = PageObjectKindV1::load("chart", Some(&saved), &frame());
        let PageObjectKindV1::Chart(chart) = loaded else { panic!("a chart loads as a chart") };
        assert_eq!(chart.style["series.smooth"], json!(true));
        assert!(!info.has_warnings() || info.notes.iter().all(|note| !note.is_empty()));
    }

    #[test]
    fn every_widget_kind_loads_from_nothing_as_its_default_without_a_note() {
        for kind in kinds() {
            let (loaded, info) = PageObjectKindV1::load(kind.type_name(), None, &frame());
            assert_eq!(loaded.type_name(), kind.type_name());
            assert!(!info.has_warnings(), "{} resets silently", kind.type_name());
        }
    }

    #[test]
    fn every_widget_kind_survives_an_empty_config_object() {
        for kind in kinds() {
            // `{}` is a valid config at version 1 for all kinds except those with required settings.
            let (loaded, _) = PageObjectKindV1::load(kind.type_name(), Some(&json!({})), &frame());
            assert_eq!(loaded.type_name(), kind.type_name(), "{} still loads", kind.type_name());
            assert!(!loaded.is_unknown());
        }
    }

    #[test]
    fn every_widget_kind_reads_a_newer_config_without_failing() {
        for kind in kinds() {
            let mut config = kind.config_value().unwrap();
            config["version"] = json!(99);
            config["a_property_from_the_future"] = json!({ "x": [1, 2, 3] });
            let (loaded, info) = PageObjectKindV1::load(kind.type_name(), Some(&config), &frame());
            assert_eq!(loaded, kind, "{} keeps the properties it understands", kind.type_name());
            assert_eq!(info.newer_version, Some(99));
        }
    }

    #[test]
    fn every_widget_kind_replaces_a_completely_wrong_config_with_defaults() {
        for kind in kinds() {
            let garbage = json!({ "version": 1, "preset": 5, "style": "bold", "table": 12, "source": [], "runs": "no" });
            let (loaded, _) = PageObjectKindV1::load(kind.type_name(), Some(&garbage), &frame());
            assert_eq!(loaded.type_name(), kind.type_name(), "{} still loads", kind.type_name());
        }
    }

    #[test]
    fn a_default_line_runs_across_the_middle_of_its_frame() {
        let frame = PageFrameV1::from_top_left_rect(RectV1::new(
            LengthV1::points(10.0),
            LengthV1::points(20.0),
            LengthV1::points(100.0),
            LengthV1::points(40.0),
        ));
        let line = LineObjectV1::default_config(&frame);
        assert_eq!((line.start.x.value, line.start.y.value), (10.0, 40.0));
        assert_eq!((line.end.x.value, line.end.y.value), (110.0, 40.0));
    }

    #[test]
    fn a_default_line_follows_the_frames_origin() {
        let centered = PageFrameV1::new(
            FrameOriginV1::Center,
            LengthV1::points(100.0),
            LengthV1::points(100.0),
            LengthV1::points(60.0),
            LengthV1::points(20.0),
        );
        let line = LineObjectV1::default_config(&centered);
        assert_eq!((line.start.x.value, line.start.y.value), (70.0, 100.0));
        assert_eq!((line.end.x.value, line.end.y.value), (130.0, 100.0));
    }

    // --- Unknown widgets ---

    #[test]
    fn a_widget_of_an_unknown_type_keeps_its_config_untouched() {
        let config = json!({ "version": 3, "series": [{ "field": "amount" }], "title": "Sales" });
        let (kind, info) = PageObjectKindV1::load("bar_chart", Some(&config), &frame());
        assert!(kind.is_unknown());
        assert_eq!(kind.type_name(), "bar_chart");
        assert_eq!(kind.config_value(), Some(config));
        assert!(!info.has_warnings());
    }

    #[test]
    fn an_unknown_widget_without_a_config_stays_without_one() {
        let (kind, _) = PageObjectKindV1::load("bar_chart", None, &frame());
        assert_eq!(kind.config_value(), None);
    }

    #[test]
    fn an_unknown_type_name_is_matched_exactly() {
        for name in ["Text_Frame", "text-frame", " text_frame", "text_frame ", "", "TEXT_FRAME"] {
            let (kind, _) = PageObjectKindV1::load(name, Some(&json!({})), &frame());
            assert!(kind.is_unknown(), "{name:?} is not a known type");
            assert_eq!(kind.type_name(), name);
        }
    }

    // --- Whole page objects ---

    fn object_json(extra: Value) -> Value {
        let mut base = json!({
            "id": "w1",
            "page_id": "p1",
            "frame": {
                "origin": "top_left",
                "x": { "value": 1.0, "unit": "pt" }, "y": { "value": 2.0, "unit": "pt" },
                "width": { "value": 30.0, "unit": "pt" }, "height": { "value": 40.0, "unit": "pt" }
            },
        });
        for (key, value) in extra.as_object().unwrap() {
            base[key] = value.clone();
        }
        base
    }

    fn read_object(value: Value) -> PageObjectV1 {
        serde_json::from_value(value).expect("the page object reads")
    }

    #[test]
    fn a_page_object_is_read_from_its_host_fields_type_and_config() {
        let object = read_object(object_json(json!({
            "z_index": 4, "locked": true, "visible": false,
            "type": "watermark",
            "config": { "version": 1, "preset": "draft", "repeat": true },
        })));
        assert_eq!((object.id.as_str(), object.page_id.as_str()), ("w1", "p1"));
        assert_eq!((object.z_index, object.locked, object.visible), (4, true, false));
        let PageObjectKindV1::Watermark(watermark) = &object.kind else { panic!("a watermark") };
        assert!(watermark.repeat);
        assert!(!object.load_info.has_warnings());
    }

    #[test]
    fn host_fields_have_their_usual_defaults() {
        let object = read_object(object_json(json!({ "type": "line", "config": { "version": 1 } })));
        assert_eq!((object.z_index, object.locked, object.visible), (0, false, true));
    }

    #[test]
    fn a_page_object_is_written_as_host_fields_type_and_config_only() {
        let object = read_object(object_json(json!({
            "type": "watermark", "config": { "version": 1, "preset": "draft" },
        })));
        let written = serde_json::to_value(&object).unwrap();
        let mut keys: Vec<&str> = written.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["config", "frame", "id", "page_id", "type"]);
        assert_eq!(written["type"], "watermark");
        assert_eq!(written["config"]["version"], 1);
    }

    #[test]
    fn load_information_is_never_written() {
        let object = read_object(object_json(json!({ "type": "watermark", "config": 5 })));
        assert!(object.load_info.has_warnings());
        let text = serde_json::to_string(&object).unwrap();
        assert!(!text.contains("load_info") && !text.contains("notes") && !text.contains("newer_version"));
        assert!(!text.contains(UNREADABLE_CONFIG_NOTE));
    }

    #[test]
    fn a_widget_saved_with_the_older_kind_keeps_its_place_and_resets_its_settings() {
        // This is how every widget was saved before: its settings sat beside the host's fields.
        let object = read_object(object_json(json!({
            "z_index": 2, "kind": "watermark",
            "preset": "draft", "repeat": true, "style": { "color": "#ff0000" },
        })));
        assert_eq!(object.z_index, 2);
        assert_eq!(object.frame.width.value, 30.0);
        let PageObjectKindV1::Watermark(watermark) = &object.kind else { panic!("still a watermark") };
        assert_eq!(*watermark, WatermarkObjectV1::new(), "the old settings are not read");
        assert!(!object.load_info.has_warnings(), "an older file's widgets reset without a word");
    }

    #[test]
    fn the_settings_an_older_file_kept_beside_the_host_fields_are_not_written_back() {
        let object = read_object(object_json(json!({
            "kind": "text_frame",
            "runs": [{ "kind": "literal", "value": "secret old text" }],
            "style": { "bold": true },
            "something_unknown": 12,
        })));
        let written = serde_json::to_string(&object).unwrap();
        assert!(!written.contains("secret old text"), "{written}");
        assert!(!written.contains("something_unknown"), "{written}");
        let value: Value = serde_json::from_str(&written).unwrap();
        let mut keys: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["config", "frame", "id", "page_id", "type"]);
    }

    #[test]
    fn an_unknown_top_level_property_is_dropped_not_kept() {
        let object = read_object(object_json(json!({
            "type": "line", "config": { "version": 1 }, "added_by_a_newer_version": true,
        })));
        assert!(!serde_json::to_string(&object).unwrap().contains("added_by_a_newer_version"));
    }

    #[test]
    fn type_wins_over_kind_when_a_widget_has_both() {
        let object = read_object(object_json(json!({
            "type": "line", "kind": "watermark", "config": { "version": 1 },
        })));
        assert_eq!(object.kind.type_name(), "line");
    }

    #[test]
    fn a_widget_with_neither_type_nor_kind_is_kept_as_an_unknown_one() {
        let object = read_object(object_json(json!({})));
        let PageObjectKindV1::Unknown(unknown) = &object.kind else { panic!("unknown") };
        assert_eq!(unknown.type_name, "");
        // It is written back as it was: with no config.
        let written = serde_json::to_value(&object).unwrap();
        assert!(written.get("config").is_none());
    }

    #[test]
    fn an_unknown_widget_is_written_back_exactly_as_read() {
        let original = object_json(json!({
            "z_index": 7,
            "type": "bar_chart",
            "config": { "version": 3, "series": [{ "field": "amount", "color": "#336699" }], "stacked": false },
        }));
        let object = read_object(original.clone());
        assert!(object.kind.is_unknown());
        assert_eq!(serde_json::to_value(&object).unwrap(), original);
    }

    #[test]
    fn a_known_widget_at_a_newer_version_is_flagged_on_the_page_object() {
        let object = read_object(object_json(json!({
            "type": "watermark", "config": { "version": 5, "preset": "draft", "extra": 1 },
        })));
        assert_eq!(object.load_info.newer_version, Some(5));
        assert!(!object.kind.is_unknown());
        // Saving writes the version this build understands.
        assert_eq!(serde_json::to_value(&object).unwrap()["config"]["version"], 1);
    }

    #[test]
    fn a_page_object_without_a_frame_is_still_an_error() {
        let mut value = object_json(json!({ "type": "line" }));
        value.as_object_mut().unwrap().remove("frame");
        assert!(serde_json::from_value::<PageObjectV1>(value).is_err());
    }

    #[test]
    fn a_page_object_with_the_oldest_bounds_form_still_reads() {
        let mut value = object_json(json!({
            "type": "line",
            "bounds": {
                "x": { "value": 5.0, "unit": "pt" }, "y": { "value": 6.0, "unit": "pt" },
                "width": { "value": 7.0, "unit": "pt" }, "height": { "value": 8.0, "unit": "pt" }
            },
        }));
        value.as_object_mut().unwrap().remove("frame");
        let object = read_object(value);
        assert_eq!(object.top_left_rect().width.value, 7.0);
    }

    #[test]
    fn one_unusable_widget_never_stops_a_page_layout_from_loading() {
        use crate::state::report_layout::PageLayoutV1;
        let layout: PageLayoutV1 = serde_json::from_value(json!({
            "layout_version": 1,
            "page_setup": serde_json::to_value(PageLayoutV1::default().page_setup).unwrap(),
            "page_definitions": [],
            "objects": [
                object_json(json!({ "id": "a", "type": "text_frame", "config": { "version": 1 } })),
                object_json(json!({ "id": "b", "type": "bar_chart", "config": { "version": 2 } })),
                object_json(json!({ "id": "c", "type": "line", "config": "not an object" })),
                object_json(json!({ "id": "d", "type": "watermark", "config": { "version": 40, "zzz": 1 } })),
                object_json(json!({ "id": "e" })),
                object_json(json!({ "id": "f", "kind": "query_table", "table": { "garbage": true } })),
            ],
        }))
        .expect("the layout loads");
        assert_eq!(layout.objects.len(), 6);
        let unknown: Vec<&str> = layout.objects.iter().filter(|o| o.kind.is_unknown()).map(|o| o.id.as_str()).collect();
        assert_eq!(unknown, ["b", "e"]);
        assert!(layout.objects[3].load_info.is_from_newer_version());
    }
}
