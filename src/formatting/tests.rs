use super::*;

fn settings() -> FormatSettings {
    FormatSettings::default()
}

fn resolve(app: &FormatSettings, overrides: Option<&ColumnDataFormatV1>, metadata: DataKind, samples: &[&str]) -> ColumnFormatter {
    ColumnFormatter::resolve(app, overrides, metadata, samples.iter().copied())
}

fn number_app(mode: NumberMode, template: &str) -> FormatSettings {
    FormatSettings {
        numbers: NumberFormat { mode, template: template.to_string(), currency: "USD".to_string(), ..NumberFormat::default() },
        ..settings()
    }
}

#[test]
fn defaults_leave_numbers_text_and_nulls_as_they_are() {
    let formatter = resolve(&settings(), None, DataKind::Unknown, &["1.50", "2"]);
    assert_eq!(formatter.kind(), DataKind::Number);
    assert_eq!(formatter.text(Some("1.50")), "1.50");
    assert_eq!(formatter.text(None), "NULL");
    let text = resolve(&settings(), None, DataKind::Unknown, &["abc"]);
    assert_eq!(text.text(Some(" abc ")), " abc ");
}

#[test]
fn nulls_follow_the_preference_and_stay_distinct_from_empty_and_zero() {
    let blank = FormatSettings { null_display: NullDisplayMode::Blank, ..number_app(NumberMode::Number, "0.00") };
    let formatter = resolve(&blank, None, DataKind::Number, &[]);
    assert_eq!(formatter.text(None), "");
    assert_eq!(formatter.text(Some("")), "");
    assert_eq!(formatter.text(Some("0")), "0.00");
    let literal = resolve(&settings(), None, DataKind::Text, &[]);
    assert_eq!(literal.text(None), "NULL");
    assert_eq!(literal.text(Some("")), "");
    assert_eq!(literal.text(Some("NULL")), "NULL");
}

#[test]
fn application_defaults_apply_to_autodetected_columns() {
    let app = number_app(NumberMode::Currency, "#,##0.00");
    let formatter = resolve(&app, None, DataKind::Unknown, &["1234.5", "2"]);
    assert_eq!(formatter.text(Some("1234.5")), "$1,234.50");
}

#[test]
fn a_local_override_beats_the_application_default() {
    let app = number_app(NumberMode::Currency, "#,##0.00");
    let local = ColumnDataFormatV1::Number {
        format: Some(NumberFormat { mode: NumberMode::Percentage, template: "0.0%".into(), currency: "USD".into(), ..NumberFormat::default() }),
    };
    let formatter = resolve(&app, Some(&local), DataKind::Unknown, &[]);
    assert_eq!(formatter.text(Some("0.256")), "25.6%");
}

#[test]
fn default_means_inherit_the_application_format() {
    let app = number_app(NumberMode::Number, "0.0");
    let inherit = ColumnDataFormatV1::Number { format: None };
    let formatter = resolve(&app, Some(&inherit), DataKind::Unknown, &[]);
    assert_eq!(formatter.text(Some("2")), "2.0");
}

#[test]
fn an_invalid_local_template_falls_back_to_the_application_format() {
    let app = number_app(NumberMode::Number, "0.0");
    let local = ColumnDataFormatV1::Number {
        format: Some(NumberFormat { mode: NumberMode::Number, template: "oops".into(), currency: "USD".into(), ..NumberFormat::default() }),
    };
    let formatter = resolve(&app, Some(&local), DataKind::Unknown, &[]);
    assert_eq!(formatter.text(Some("2")), "2.0");
}

#[test]
fn invalid_local_and_application_templates_fall_back_to_the_built_in_default() {
    let app = number_app(NumberMode::Number, "also bad");
    let local = ColumnDataFormatV1::Number {
        format: Some(NumberFormat { mode: NumberMode::Number, template: "oops".into(), currency: "USD".into(), ..NumberFormat::default() }),
    };
    let formatter = resolve(&app, Some(&local), DataKind::Unknown, &[]);
    assert_eq!(formatter.text(Some("2.50")), "2.50");
}

#[test]
fn a_value_that_does_not_fit_the_type_is_shown_as_it_came() {
    let app = number_app(NumberMode::Number, "0.00");
    let explicit = ColumnDataFormatV1::Number { format: None };
    let formatter = resolve(&app, Some(&explicit), DataKind::Unknown, &[]);
    assert_eq!(formatter.text(Some("12")), "12.00");
    assert_eq!(formatter.text(Some("abc")), "abc");

    let formatter = resolve(&app, None, DataKind::Unknown, &["1", "2", "3"]);
    assert_eq!(formatter.text(Some("n/a")), "n/a");
    assert_eq!(formatter.text(Some("4")), "4.00");
}

#[test]
fn explicit_type_beats_metadata_and_metadata_beats_inference() {
    let app = number_app(NumberMode::Number, "0.00");
    let text = ColumnDataFormatV1::String { format: None };
    assert_eq!(resolve(&app, Some(&text), DataKind::Number, &["1"]).kind(), DataKind::Text);
    assert_eq!(resolve(&app, None, DataKind::Date, &["1"]).kind(), DataKind::Date);
    assert_eq!(resolve(&app, None, DataKind::Unknown, &["1"]).kind(), DataKind::Number);
}

#[test]
fn identifiers_with_leading_zeros_are_not_reformatted() {
    let app = number_app(NumberMode::Number, "0.00");
    let formatter = resolve(&app, None, DataKind::Unknown, &["00123", "00456"]);
    assert_eq!(formatter.text(Some("00123")), "00123");
}

#[test]
fn dates_times_and_date_times_use_their_own_settings() {
    let app = FormatSettings {
        dates: TemporalFormat::Preset { pattern: "DD/MM/YYYY".into() },
        times: TemporalFormat::Custom { pattern: "h:mm A".into() },
        date_times: TemporalFormat::Custom { pattern: "YYYY-MM-DD HH:mm Z".into() },
        ..settings()
    };
    assert_eq!(resolve(&app, None, DataKind::Date, &[]).text(Some("2024-03-05")), "05/03/2024");
    assert_eq!(resolve(&app, None, DataKind::Time, &[]).text(Some("14:30:00")), "2:30 PM");
    let date_time = resolve(&app, None, DataKind::DateTime, &[]);
    assert_eq!(date_time.text(Some("2024-03-05 14:30:00+02:00")), "2024-03-05 14:30 +02:00");
    assert_eq!(date_time.text(Some("not a date")), "not a date");
}

#[test]
fn system_format_follows_the_locale_and_never_returns_the_raw_text() {
    let formatter = resolve(&settings(), None, DataKind::Date, &[]);
    let text = formatter.text(Some("2024-03-05"));
    assert!(!text.is_empty());
    assert_ne!(text, "2024-03-05");
}

#[test]
fn a_time_value_in_a_date_column_falls_back_to_the_raw_text() {
    let formatter = resolve(&settings(), None, DataKind::Date, &[]);
    assert_eq!(formatter.text(Some("12:30:00")), "12:30:00");
}

#[test]
fn durations_use_the_source_unit_and_template() {
    let app = FormatSettings {
        durations: DurationFormat { mode: DurationMode::Custom, template: "h[h] mm[m]".into(), source_unit: DurationUnit::Minutes },
        ..settings()
    };
    let formatter = resolve(&app, None, DataKind::Duration, &[]);
    assert_eq!(formatter.text(Some("90")), "1h 30m");
    assert_eq!(formatter.text(Some("36:00:00")), "36h 00m");
    assert_eq!(formatter.text(Some("soon")), "soon");
}

#[test]
fn booleans_use_the_chosen_labels() {
    let yes_no = FormatSettings { booleans: BooleanFormat::YesNo, ..settings() };
    let formatter = resolve(&yes_no, None, DataKind::Boolean, &[]);
    assert_eq!(formatter.text(Some("TRUE")), "Yes");
    assert_eq!(formatter.text(Some("0")), "No");
    assert_eq!(formatter.text(Some("maybe")), "maybe");

    let custom = ColumnDataFormatV1::Boolean {
        format: Some(BooleanFormat::Custom { true_label: "On".into(), false_label: "Off".into() }),
    };
    assert_eq!(resolve(&yes_no, Some(&custom), DataKind::Unknown, &[]).text(Some("t")), "On");

    let empty_label = BooleanFormat::Custom { true_label: String::new(), false_label: "Off".into() };
    assert!(empty_label.validate().is_err());
    let invalid = ColumnDataFormatV1::Boolean { format: Some(empty_label) };
    assert_eq!(resolve(&yes_no, Some(&invalid), DataKind::Unknown, &[]).text(Some("t")), "Yes");
}

#[test]
fn strings_change_case_and_trim_independently() {
    let case = |case, trim| FormatSettings { strings: StringFormat { case, trim }, ..settings() };
    let run = |app: &FormatSettings, text: &str| resolve(app, None, DataKind::Text, &[]).text(Some(text)).into_owned();
    assert_eq!(run(&case(StringCase::Upper, false), " ab c "), " AB C ");
    assert_eq!(run(&case(StringCase::Lower, false), "AB C"), "ab c");
    assert_eq!(run(&case(StringCase::Title, false), "hELLO wORLD o'neil"), "Hello World O'neil");
    assert_eq!(run(&case(StringCase::AsIs, true), "  keep case  "), "keep case");
    assert_eq!(run(&case(StringCase::Title, true), "  two words "), "Two Words");
}

#[test]
fn column_overrides_round_trip_and_keep_default_distinct_from_a_local_format() {
    for value in [
        ColumnDataFormatV1::Autodetect,
        ColumnDataFormatV1::Number { format: None },
        ColumnDataFormatV1::Number { format: Some(NumberFormat::default()) },
        ColumnDataFormatV1::DateTime { format: Some(TemporalFormat::Custom { pattern: "L".into() }) },
        ColumnDataFormatV1::Duration { format: None },
        ColumnDataFormatV1::Boolean { format: Some(BooleanFormat::YesNo) },
        ColumnDataFormatV1::String { format: Some(StringFormat { case: StringCase::Title, trim: true }) },
    ] {
        let json = serde_json::to_string(&value).unwrap();
        assert_eq!(serde_json::from_str::<ColumnDataFormatV1>(&json).unwrap(), value, "{json}");
    }
    let inherit = serde_json::to_string(&ColumnDataFormatV1::Number { format: None }).unwrap();
    let local = serde_json::to_string(&ColumnDataFormatV1::Number { format: Some(NumberFormat::default()) }).unwrap();
    assert_ne!(inherit, local);
    assert!(!inherit.contains("format"));
}

#[test]
fn settings_round_trip_and_missing_fields_use_defaults() {
    let app = FormatSettings {
        numbers: NumberFormat { mode: NumberMode::Currency, template: "#.##0,00".into(), currency: "EUR".into(), ..NumberFormat::default() },
        dates: TemporalFormat::Preset { pattern: "YYYY-MM-DD".into() },
        null_display: NullDisplayMode::Blank,
        ..settings()
    };
    let json = serde_json::to_string(&app).unwrap();
    assert_eq!(serde_json::from_str::<FormatSettings>(&json).unwrap(), app);
    assert_eq!(serde_json::from_str::<FormatSettings>("{}").unwrap(), settings());
}

#[test]
fn every_preset_and_default_template_is_valid() {
    for pattern in DATE_PRESETS {
        assert!(TemporalFormat::Preset { pattern: pattern.to_string() }.validate(TemporalKind::Date).is_ok(), "{pattern}");
    }
    for pattern in TIME_PRESETS {
        assert!(TemporalFormat::Preset { pattern: pattern.to_string() }.validate(TemporalKind::Time).is_ok(), "{pattern}");
    }
    for pattern in DATE_TIME_PRESETS {
        assert!(TemporalFormat::Preset { pattern: pattern.to_string() }.validate(TemporalKind::DateTime).is_ok(), "{pattern}");
    }
    for mode in [NumberMode::Number, NumberMode::Currency, NumberMode::Percentage] {
        let format = NumberFormat { mode, template: NumberFormat::default_template(mode, "USD"), currency: "USD".into(), ..NumberFormat::default() };
        assert!(format.validate().is_ok(), "{mode:?}");
    }
    assert!(NumberFormat { mode: NumberMode::Currency, currency: "XXX".into(), ..NumberFormat::default() }.validate().is_err());
    assert!(TemporalFormat::System.validate(TemporalKind::DateTime).is_ok());
}

fn column_format(json: &str) -> ColumnDataFormatV1 {
    serde_json::from_str(json).expect("a column format is never an error to read")
}

#[test]
fn an_unknown_data_type_is_read_as_autodetect() {
    for json in [
        r#"{ "data_type": "hologram" }"#,
        r#"{ "data_type": "hologram", "format": { "mode": "astral" } }"#,
        r#"{ "data_type": 7 }"#,
        r#"{ "format": { "mode": "yes_no" } }"#,
        r#"{}"#,
        r#""number""#,
        "42",
        "null",
        "[]",
    ] {
        assert_eq!(column_format(json), ColumnDataFormatV1::Autodetect, "{json}");
    }
}

#[test]
fn a_format_that_is_not_supported_is_read_as_default_on_the_same_data_type() {
    let default_on = |data_type: &str, format: &str| column_format(&format!(r#"{{ "data_type": "{data_type}", "format": {format} }}"#));
    // Unsupported values, objects with none of the format's fields, and things that are not objects.
    let bad_formats = [
        r#"{ "mode": "astral" }"#,
        r#"{ "case": "sparkly" }"#,
        r#"{ "mystery": 1 }"#,
        "{}",
        r#""hh:mm""#,
        "7",
        "null",
        "[]",
    ];
    for format in bad_formats {
        assert_eq!(default_on("number", format), ColumnDataFormatV1::Number { format: None }, "{format}");
        assert_eq!(default_on("date", format), ColumnDataFormatV1::Date { format: None }, "{format}");
        assert_eq!(default_on("time", format), ColumnDataFormatV1::Time { format: None }, "{format}");
        assert_eq!(default_on("date_time", format), ColumnDataFormatV1::DateTime { format: None }, "{format}");
        assert_eq!(default_on("duration", format), ColumnDataFormatV1::Duration { format: None }, "{format}");
        assert_eq!(default_on("boolean", format), ColumnDataFormatV1::Boolean { format: None }, "{format}");
        assert_eq!(default_on("string", format), ColumnDataFormatV1::String { format: None }, "{format}");
    }
}

#[test]
fn a_known_format_with_extra_fields_from_a_newer_build_is_still_understood() {
    let format = column_format(r#"{ "data_type": "boolean", "format": { "mode": "yes_no", "emoji": true }, "sparkle": 1 }"#);
    assert_eq!(format, ColumnDataFormatV1::Boolean { format: Some(BooleanFormat::YesNo) });
    let format = column_format(r#"{ "data_type": "number" }"#);
    assert_eq!(format, ColumnDataFormatV1::Number { format: None }, "no format means Default");
}

#[test]
fn a_column_that_falls_back_still_formats_with_the_defaults() {
    let app = number_app(NumberMode::Number, "0.00");
    let unknown_type = column_format(r#"{ "data_type": "hologram" }"#);
    let formatter = resolve(&app, Some(&unknown_type), DataKind::Unknown, &["1", "2"]);
    assert_eq!(formatter.kind(), DataKind::Number, "Autodetect looks at the values");
    assert_eq!(formatter.text(Some("1")), "1.00");

    let unknown_format = column_format(r#"{ "data_type": "number", "format": { "mode": "astral" } }"#);
    let formatter = resolve(&app, Some(&unknown_format), DataKind::Unknown, &[]);
    assert_eq!(formatter.text(Some("5")), "5.00", "Default means the application's format");
}

#[test]
fn application_settings_with_unsupported_values_keep_everything_else() {
    let settings: FormatSettings = serde_json::from_str(
        r#"{
            "numbers": { "mode": "astral", "template": "0.000" },
            "strings": { "case": "upper", "trim": true },
            "dates": { "mode": "preset", "pattern": "YYYY" },
            "booleans": { "mode": "maybe" },
            "null_display": "sparkly"
        }"#,
    )
    .expect("unsupported values are never an error");
    assert_eq!(settings.numbers, NumberFormat::default(), "an unsupported number format becomes the built-in default");
    assert_eq!(settings.strings, StringFormat { case: StringCase::Upper, trim: true });
    assert_eq!(settings.dates, TemporalFormat::Preset { pattern: "YYYY".into() });
    assert_eq!(settings.booleans, BooleanFormat::default());
    assert_eq!(settings.null_display, NullDisplayMode::default());
    for json in ["5", "null", "[]", r#""x""#] {
        assert_eq!(serde_json::from_str::<FormatSettings>(json).unwrap(), FormatSettings::default(), "{json}");
    }
}

#[test]
fn date_time_and_date_time_patterns_accept_any_text_that_is_not_blank() {
    use crate::formatting::TemporalKind;
    let custom = |pattern: &str| TemporalFormat::Custom { pattern: pattern.to_string() };
    for kind in [TemporalKind::Date, TemporalKind::Time, TemporalKind::DateTime] {
        // No tokens at all, letters that happen to be tokens, bracketed text and digits.
        for pattern in ["[asdf]", "asdf", " 90 ", "90", "-", "[x]", "L", "YYYY"] {
            assert!(custom(pattern).validate(kind).is_ok(), "{pattern:?} should be accepted for {kind:?}");
        }
        // Blank is judged after trimming.
        for pattern in ["", " ", "   ", "\t"] {
            assert!(custom(pattern).validate(kind).is_err(), "{pattern:?} should be refused for {kind:?}");
        }
        // Still refused: a bracket that is never closed.
        assert!(custom("[oops").validate(kind).is_err());
    }
}

#[test]
fn a_pattern_without_tokens_writes_its_own_text_with_its_spaces() {
    let mut app = settings();
    app.dates = TemporalFormat::Custom { pattern: " 90 ".into() };
    app.times = TemporalFormat::Custom { pattern: "[asdf]".into() };
    app.date_times = TemporalFormat::Custom { pattern: "[at]".into() };
    let date = resolve(&app, None, DataKind::Date, &[]);
    assert_eq!(date.text(Some("2024-03-05")), " 90 ");
    let time = resolve(&app, None, DataKind::Time, &[]);
    assert_eq!(time.text(Some("14:07:09")), "asdf");
    let date_time = resolve(&app, None, DataKind::DateTime, &[]);
    assert_eq!(date_time.text(Some("2024-03-05 14:07:09")), "at");
}

// --- Epoch values ---------------------------------------------------------------------------

fn epoch(mode: NumberMode, timezone: &str, pattern: &str) -> NumberFormat {
    NumberFormat { mode, timezone: timezone.to_string(), pattern: pattern.to_string(), ..NumberFormat::default() }
}

fn shown(format: &NumberFormat, text: &str) -> Option<String> {
    format.compile().expect("the format is valid").apply(text)
}

#[test]
fn an_epoch_in_seconds_is_shown_as_a_date_and_time_in_the_zone_chosen() {
    let utc = epoch(NumberMode::EpochSeconds, "UTC", "YYYY-MM-DD HH:mm:ss");
    assert_eq!(shown(&utc, "1765152000").as_deref(), Some("2025-12-08 00:00:00"));
    assert_eq!(shown(&utc, "1765170061").as_deref(), Some("2025-12-08 05:01:01"));
    let new_york = epoch(NumberMode::EpochSeconds, "America/New_York", "YYYY-MM-DD HH:mm");
    assert_eq!(shown(&new_york, "1765152000").as_deref(), Some("2025-12-07 19:00"), "the same moment, five hours earlier on the wall clock");
    let tokyo = epoch(NumberMode::EpochSeconds, "Asia/Tokyo", "MMM D, YYYY h:mm A");
    assert_eq!(shown(&tokyo, "1765152000").as_deref(), Some("Dec 8, 2025 9:00 AM"));
}

#[test]
fn an_epoch_in_milliseconds_is_the_same_moment_and_keeps_the_fraction() {
    let seconds = epoch(NumberMode::EpochSeconds, "UTC", "YYYY-MM-DD HH:mm:ss.SSS");
    let milliseconds = epoch(NumberMode::EpochMilliseconds, "UTC", "YYYY-MM-DD HH:mm:ss.SSS");
    assert_eq!(shown(&seconds, "1765152000").as_deref(), Some("2025-12-08 00:00:00.000"));
    assert_eq!(shown(&milliseconds, "1765152000000").as_deref(), Some("2025-12-08 00:00:00.000"));
    assert_eq!(shown(&milliseconds, "1765152000123").as_deref(), Some("2025-12-08 00:00:00.123"));
    assert_eq!(shown(&seconds, "1765152000.5").as_deref(), Some("2025-12-08 00:00:00.500"), "fractions of a second are kept");
}

#[test]
fn a_moment_before_1970_is_shown_too() {
    let utc = epoch(NumberMode::EpochSeconds, "UTC", "YYYY-MM-DD HH:mm:ss");
    assert_eq!(shown(&utc, "-1").as_deref(), Some("1969-12-31 23:59:59"));
}

#[test]
fn what_is_not_a_number_or_cannot_be_a_moment_is_left_as_it_is() {
    let utc = epoch(NumberMode::EpochMilliseconds, "UTC", "YYYY-MM-DD");
    assert_eq!(shown(&utc, "abc"), None);
    assert_eq!(shown(&utc, ""), None);
    assert_eq!(shown(&utc, "NaN"), None);
    assert_eq!(shown(&utc, "9999999999999999999"), None, "far beyond any date");
}

#[test]
fn an_epoch_format_with_a_bad_zone_or_pattern_says_why() {
    assert!(epoch(NumberMode::EpochSeconds, "Mars/Olympus", "YYYY").validate().unwrap_err().contains("Mars/Olympus"));
    assert!(epoch(NumberMode::EpochSeconds, "UTC", "YYYY [oops").validate().is_err());
    assert!(epoch(NumberMode::EpochSeconds, "", "YYYY-MM-DD").validate().is_ok(), "no zone is the computer's own");
    assert!(epoch(NumberMode::EpochSeconds, "UTC", "YYYY-MM-DD").validate().is_ok());
}

#[test]
fn a_format_saved_before_epochs_existed_still_reads_and_a_new_one_round_trips() {
    let old: NumberFormat = serde_json::from_str(r##"{"mode":"currency","template":"#,##0.00","currency":"EUR"}"##).unwrap();
    assert_eq!((old.mode, old.timezone.as_str(), old.pattern.as_str()), (NumberMode::Currency, "", DEFAULT_EPOCH_PATTERN));
    let format = epoch(NumberMode::EpochMilliseconds, "Europe/Paris", "DD/MM/YYYY");
    let again: NumberFormat = serde_json::from_str(&serde_json::to_string(&format).unwrap()).unwrap();
    assert_eq!(again, format);
    assert!(NumberMode::EpochSeconds.is_epoch() && !NumberMode::Number.is_epoch());
}

#[test]
fn a_column_shows_its_numbers_as_dates_when_asked() {
    let column = ColumnDataFormatV1::Number { format: Some(epoch(NumberMode::EpochMilliseconds, "UTC", "YYYY-MM-DD")) };
    let formatter = resolve(&settings(), Some(&column), DataKind::Number, &["1765152000000"]);
    assert_eq!(formatter.text(Some("1765152000000")), "2025-12-08");
    assert_eq!(formatter.text(Some("not a number")), "not a number");
}
