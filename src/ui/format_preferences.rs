//! The data format cards: one card per data type, built from libadwaita rows.
//!
//! The same cards serve two places. The Preferences dialog shows one for each type as the
//! application's default format. The page editor's column inspector shows the card for the
//! column's data type, with a first choice of "Default" that inherits the application's format.
//!
//! Each card is an `AdwPreferencesGroup` of rows: a combo row for the format, entry rows for
//! templates, and a sample row that also shows why a template is not valid.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::app_settings::{NullDisplayMode, PreferenceValue};
use crate::formatting::currency::CURRENCIES;
use crate::formatting::duration::{DURATION_PRESETS, DurationUnit};
use crate::formatting::{
    BooleanFormat, ColumnFormatter, DATE_PRESETS, DATE_TIME_PRESETS, DataKind, DurationFormat, DurationMode,
    FormatSettings, NumberFormat, NumberMode, StringCase, StringFormat, TIME_PRESETS, TemporalFormat, TemporalKind,
};
use crate::ui::date_format_reference::reference_button;

/// Receives the edited format; `None` means "Default" (use the application's format).
type OnChange<F> = Rc<dyn Fn(Option<F>)>;

/// Receives a changed preference: its key and the new value.
type OnPreferenceChange = Rc<dyn Fn(String, PreferenceValue)>;

/// Formats one sample value the way a column of this kind would show it.
pub(crate) fn sample_text(kind: DataKind, settings: &FormatSettings, text: &str) -> String {
    ColumnFormatter::resolve(settings, None, kind, std::iter::empty()).text(Some(text)).into_owned()
}

/// The pattern a new Custom date, time or date-time format starts with: the application's own
/// format when it is a valid pattern, otherwise the built-in default.
pub(crate) fn starting_pattern(kind: TemporalKind) -> String {
    let app = crate::formatting::app_formats();
    let format = match kind {
        TemporalKind::Date => app.dates,
        TemporalKind::Time => app.times,
        TemporalKind::DateTime => app.date_times,
    };
    match format {
        TemporalFormat::Preset { pattern } | TemporalFormat::Custom { pattern }
            if TemporalFormat::Custom { pattern: pattern.clone() }.validate(kind).is_ok() =>
        {
            pattern
        }
        _ => kind.system_pattern().to_string(),
    }
}

/// Adapts a preference change to the cards' result: only a chosen format is saved.
fn saved<F: 'static>(
    key: &'static str,
    on_change: &OnPreferenceChange,
    wrap: fn(F) -> PreferenceValue,
) -> OnChange<F> {
    let on_change = on_change.clone();
    Rc::new(move |format| {
        if let Some(format) = format {
            on_change(key.to_string(), wrap(format));
        }
    })
}

/// Builds the Formats page with a card for every data type; Null Values comes last.
pub(crate) fn build_formats_page(settings: &FormatSettings, on_change: OnPreferenceChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder().title("Formats").icon_name("preferences-other-symbolic").build();
    page.add(&number_format_group(
        "Numbers",
        "How numeric values are shown in Table Layout and in Page Layout tables.",
        Some(&settings.numbers),
        false,
        saved("formats.numbers", &on_change, PreferenceValue::NumberFormat),
    ));
    page.add(&temporal_format_group(
        "Dates",
        "How date values are shown. System follows your locale.",
        TemporalKind::Date,
        Some(&settings.dates),
        false,
        saved("formats.dates", &on_change, PreferenceValue::TemporalFormat),
    ));
    page.add(&temporal_format_group(
        "Times",
        "How time-of-day values are shown. System follows your locale.",
        TemporalKind::Time,
        Some(&settings.times),
        false,
        saved("formats.times", &on_change, PreferenceValue::TemporalFormat),
    ));
    page.add(&temporal_format_group(
        "Date-Times",
        "How values with both a date and a time are shown. System follows your locale.",
        TemporalKind::DateTime,
        Some(&settings.date_times),
        false,
        saved("formats.date_times", &on_change, PreferenceValue::TemporalFormat),
    ));
    page.add(&duration_format_group(
        "Durations",
        "How lengths of time are shown, including values of more than 24 hours.",
        Some(&settings.durations),
        false,
        saved("formats.durations", &on_change, PreferenceValue::DurationFormat),
    ));
    page.add(&boolean_format_group(
        "Booleans",
        "How true and false values are shown.",
        Some(&settings.booleans),
        false,
        saved("formats.booleans", &on_change, PreferenceValue::BooleanFormat),
    ));
    page.add(&string_format_group(
        "Strings",
        "How text values are shown.",
        Some(&settings.strings),
        false,
        saved("formats.strings", &on_change, PreferenceValue::StringFormat),
    ));
    page.add(&null_group(settings, &on_change));
    page
}

fn group(title: &str, description: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder().title(title).description(gtk::glib::markup_escape_text(description)).build()
}

fn combo_row(title: &str, labels: &[&str], selected: usize) -> adw::ComboRow {
    let row = adw::ComboRow::builder().title(title).model(&gtk::StringList::new(labels)).build();
    row.set_selected(selected as u32);
    row
}

fn entry_row(title: &str, text: &str) -> adw::EntryRow {
    let row = adw::EntryRow::builder().title(title).build();
    row.set_text(text);
    row
}

/// The labels of a format list, with "Default" first when the format can be inherited.
fn with_default<'a>(inheritable: bool, labels: &[&'a str]) -> Vec<&'a str> {
    inheritable.then_some("Default").into_iter().chain(labels.iter().copied()).collect()
}

/// The row of the format list to select: "Default" is row 0 whenever it is offered and chosen.
fn selected_row(is_default: bool, offset: usize, index: usize) -> usize {
    if is_default { 0 } else { offset + index }
}

/// A read-only row showing a sample of the format, or why the format is not valid.
fn sample_row() -> adw::ActionRow {
    let row = adw::ActionRow::builder().title("Sample").build();
    row.set_use_markup(false);
    row.add_css_class("property");
    row
}

/// Fills the sample row: the sample, or a warning with the fallback that is in use.
fn show_sample(row: &adw::ActionRow, problem: Option<String>, input: &str, result: &str, inheritable: bool) {
    match problem {
        Some(problem) => {
            let mut problem = problem;
            if let Some(first) = problem.get(..1) {
                problem = format!("{}{}", first.to_uppercase(), &problem[1..]);
            }
            let fallback = if inheritable { "the application format" } else { "the built-in default" };
            row.set_subtitle(&format!("⚠ {problem}. Until it is fixed, {fallback} is used. {input} → {result}"));
            row.add_css_class("warning");
        }
        None => {
            row.set_subtitle(&format!("{input} → {result}"));
            row.remove_css_class("warning");
        }
    }
}

/// Marks an entry row as invalid.
fn mark_invalid(row: &adw::EntryRow, invalid: bool) {
    if invalid {
        row.add_css_class("error");
    } else {
        row.remove_css_class("error");
    }
}

/// Builds the number format card.
pub(crate) fn number_format_group(
    title: &str,
    description: &str,
    initial: Option<&NumberFormat>,
    inheritable: bool,
    on_change: OnChange<NumberFormat>,
) -> adw::PreferencesGroup {
    // The epoch formats show a number as a date and time. They only make sense for a column that
    // holds such numbers, so they are offered where a format is chosen for one column, and not
    // as the application's default for every number.
    let modes: Rc<Vec<(NumberMode, &'static str)>> = Rc::new(
        [
            (NumberMode::AsIs, "As is"),
            (NumberMode::Number, "Number"),
            (NumberMode::Currency, "Currency"),
            (NumberMode::Percentage, "Percentage"),
            (NumberMode::EpochSeconds, "Epoch seconds"),
            (NumberMode::EpochMilliseconds, "Epoch milliseconds"),
        ]
        .into_iter()
        .filter(|(mode, _)| inheritable || !mode.is_epoch())
        .collect(),
    );
    let offset = usize::from(inheritable);
    let state = Rc::new(RefCell::new(initial.cloned().unwrap_or_default()));
    let is_default = Rc::new(Cell::new(inheritable && initial.is_none()));
    let updating = Rc::new(Cell::new(false));
    let group = group(title, description);
    let mode_row = combo_row(
        "Format",
        &with_default(inheritable, &modes.iter().map(|(_, label)| *label).collect::<Vec<_>>()),
        selected_row(
            is_default.get(),
            offset,
            modes.iter().position(|(mode, _)| *mode == state.borrow().mode).unwrap_or(0),
        ),
    );
    let template_row = entry_row("Template", &state.borrow().template);
    template_row.add_suffix(&crate::ui::number_format_reference::reference_button());
    let currency_labels: Vec<String> = CURRENCIES.iter().map(|currency| format!("{} – {}", currency.code, currency.name)).collect();
    let currency_row = combo_row(
        "Currency",
        &currency_labels.iter().map(String::as_str).collect::<Vec<_>>(),
        CURRENCIES.iter().position(|currency| currency.code == state.borrow().currency).unwrap_or(0),
    );
    // An epoch is shown in a time zone, with a date and time pattern like a real date column.
    let zone_names: Vec<&'static str> = chrono_tz::TZ_VARIANTS.iter().map(|zone| zone.name()).collect();
    let zone_labels: Vec<&str> = std::iter::once("Local time zone").chain(zone_names.iter().copied()).collect();
    let zone_row = combo_row(
        "Epoch timezone",
        &zone_labels,
        zone_names.iter().position(|name| *name == state.borrow().timezone).map_or(0, |position| position + 1),
    );
    zone_row.set_enable_search(true);
    zone_row.set_expression(Some(&gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")));
    let pattern_row = entry_row("Pattern", &state.borrow().pattern);
    pattern_row.add_suffix(&reference_button());
    let sample = sample_row();
    for row in [
        mode_row.upcast_ref::<gtk::Widget>(),
        currency_row.upcast_ref(),
        template_row.upcast_ref(),
        zone_row.upcast_ref(),
        pattern_row.upcast_ref(),
        sample.upcast_ref(),
    ] {
        group.add(row);
    }

    let refresh = {
        let (state, is_default, template_row, currency_row, zone_row, pattern_row, sample) = (
            state.clone(),
            is_default.clone(),
            template_row.clone(),
            currency_row.clone(),
            zone_row.clone(),
            pattern_row.clone(),
            sample.clone(),
        );
        Rc::new(move || {
            let format = state.borrow().clone();
            let active = !is_default.get() && format.mode != NumberMode::AsIs;
            let epoch = active && format.mode.is_epoch();
            template_row.set_visible(active && !epoch);
            currency_row.set_visible(!is_default.get() && format.mode == NumberMode::Currency);
            zone_row.set_visible(epoch);
            pattern_row.set_visible(epoch);
            sample.set_visible(active);
            let problem = format.validate().err().filter(|_| active);
            mark_invalid(&template_row, problem.is_some() && !epoch);
            mark_invalid(&pattern_row, problem.is_some() && epoch);
            let input = match format.mode {
                NumberMode::Percentage => "0.256",
                NumberMode::EpochSeconds => "1765152000",
                NumberMode::EpochMilliseconds => "1765152000000",
                _ => "-1234.5",
            };
            let shown = FormatSettings { numbers: format, ..FormatSettings::default() };
            show_sample(&sample, problem, input, &sample_text(DataKind::Number, &shown, input), inheritable);
        })
    };
    let emit = {
        let (state, is_default) = (state.clone(), is_default.clone());
        Rc::new(move || on_change((!is_default.get()).then(|| state.borrow().clone())))
    };
    {
        let (modes, state, is_default, updating, template_row, refresh, emit) =
            (modes.clone(), state.clone(), is_default.clone(), updating.clone(), template_row.clone(), refresh.clone(), emit.clone());
        mode_row.connect_selected_notify(move |row| {
            let selected = row.selected() as usize;
            is_default.set(inheritable && selected == 0);
            if !is_default.get() {
                if let Some((mode, _)) = modes.get(selected - offset) {
                    let mut format = state.borrow_mut();
                    format.mode = *mode;
                    format.template = NumberFormat::default_template(*mode, &format.currency);
                    updating.set(true);
                    template_row.set_text(&format.template);
                    updating.set(false);
                }
            }
            refresh();
            emit();
        });
    }
    {
        let (state, updating, template_row, refresh, emit) =
            (state.clone(), updating.clone(), template_row.clone(), refresh.clone(), emit.clone());
        currency_row.connect_selected_notify(move |row| {
            if let Some(currency) = CURRENCIES.get(row.selected() as usize) {
                {
                    let mut format = state.borrow_mut();
                    format.currency = currency.code.to_string();
                    format.template = currency.template.to_string();
                    updating.set(true);
                    template_row.set_text(&format.template);
                    updating.set(false);
                }
                refresh();
                emit();
            }
        });
    }
    {
        let (state, updating, refresh, emit) = (state.clone(), updating.clone(), refresh.clone(), emit.clone());
        template_row.connect_changed(move |row| {
            if updating.get() {
                return;
            }
            state.borrow_mut().template = row.text().to_string();
            refresh();
            emit();
        });
    }
    {
        let (state, refresh, emit) = (state.clone(), refresh.clone(), emit.clone());
        zone_row.connect_selected_notify(move |row| {
            let selected = row.selected() as usize;
            state.borrow_mut().timezone = selected.checked_sub(1).and_then(|index| zone_names.get(index)).map_or_else(String::new, |name| name.to_string());
            refresh();
            emit();
        });
    }
    {
        let (state, refresh, emit) = (state.clone(), refresh.clone(), emit.clone());
        pattern_row.connect_changed(move |row| {
            state.borrow_mut().pattern = row.text().to_string();
            refresh();
            emit();
        });
    }
    refresh();
    group
}

/// Builds the card for dates, times or date-times.
pub(crate) fn temporal_format_group(
    title: &str,
    description: &str,
    kind: TemporalKind,
    initial: Option<&TemporalFormat>,
    inheritable: bool,
    on_change: OnChange<TemporalFormat>,
) -> adw::PreferencesGroup {
    let presets: &'static [&'static str] = match kind {
        TemporalKind::Date => DATE_PRESETS,
        TemporalKind::Time => TIME_PRESETS,
        TemporalKind::DateTime => DATE_TIME_PRESETS,
    };
    let (data_kind, input) = match kind {
        TemporalKind::Date => (DataKind::Date, "2024-03-05"),
        TemporalKind::Time => (DataKind::Time, "14:07:09"),
        TemporalKind::DateTime => (DataKind::DateTime, "2024-03-05 14:07:09+02:00"),
    };
    let offset = usize::from(inheritable);
    let custom_index = presets.len() + 1;
    let state = Rc::new(RefCell::new(initial.cloned().unwrap_or_default()));
    let is_default = Rc::new(Cell::new(inheritable && initial.is_none()));
    let updating = Rc::new(Cell::new(false));
    let group = group(title, description);
    let labels: Vec<&str> = std::iter::once("System").chain(presets.iter().copied()).chain(std::iter::once("Custom")).collect();
    let current = match &*state.borrow() {
        TemporalFormat::System => 0,
        TemporalFormat::Preset { pattern } => presets.iter().position(|preset| preset == pattern).map_or(custom_index, |index| index + 1),
        TemporalFormat::Custom { .. } => custom_index,
    };
    let mode_row = combo_row("Format", &with_default(inheritable, &labels), selected_row(is_default.get(), offset, current));
    let pattern_row = entry_row(
        "Pattern",
        match &*state.borrow() {
            TemporalFormat::System => "",
            TemporalFormat::Preset { pattern } | TemporalFormat::Custom { pattern } => pattern,
        },
    );
    pattern_row.add_suffix(&reference_button());
    let sample = sample_row();
    for row in [mode_row.upcast_ref::<gtk::Widget>(), pattern_row.upcast_ref(), sample.upcast_ref()] {
        group.add(row);
    }

    let refresh = {
        let (state, is_default, pattern_row, sample) = (state.clone(), is_default.clone(), pattern_row.clone(), sample.clone());
        Rc::new(move || {
            let format = state.borrow().clone();
            let custom = !is_default.get() && matches!(format, TemporalFormat::Custom { .. });
            pattern_row.set_visible(custom);
            sample.set_visible(!is_default.get());
            let problem = format.validate(kind).err().filter(|_| !is_default.get());
            mark_invalid(&pattern_row, problem.is_some());
            let shown = match kind {
                TemporalKind::Date => FormatSettings { dates: format, ..FormatSettings::default() },
                TemporalKind::Time => FormatSettings { times: format, ..FormatSettings::default() },
                TemporalKind::DateTime => FormatSettings { date_times: format, ..FormatSettings::default() },
            };
            show_sample(&sample, problem, input, &sample_text(data_kind, &shown, input), inheritable);
        })
    };
    let emit = {
        let (state, is_default) = (state.clone(), is_default.clone());
        Rc::new(move || on_change((!is_default.get()).then(|| state.borrow().clone())))
    };
    {
        let (state, is_default, updating, pattern_row, refresh, emit) =
            (state.clone(), is_default.clone(), updating.clone(), pattern_row.clone(), refresh.clone(), emit.clone());
        mode_row.connect_selected_notify(move |row| {
            let selected = row.selected() as usize;
            is_default.set(inheritable && selected == 0);
            if !is_default.get() {
                let index = selected - offset;
                let previous = match &*state.borrow() {
                    TemporalFormat::System => String::new(),
                    TemporalFormat::Preset { pattern } | TemporalFormat::Custom { pattern } => pattern.clone(),
                };
                // Custom starts from a pattern that works, so there is something to edit and no
                // error at first: what the pattern was, or else the application's own format.
                let start = if previous.trim().is_empty() { starting_pattern(kind) } else { previous };
                *state.borrow_mut() = match index {
                    0 => TemporalFormat::System,
                    index if index == custom_index => TemporalFormat::Custom { pattern: start.clone() },
                    index => TemporalFormat::Preset { pattern: presets[index - 1].to_string() },
                };
                updating.set(true);
                pattern_row.set_text(&start);
                updating.set(false);
            }
            refresh();
            emit();
        });
    }
    {
        let (state, updating, refresh, emit) = (state.clone(), updating.clone(), refresh.clone(), emit.clone());
        pattern_row.connect_changed(move |row| {
            if updating.get() {
                return;
            }
            *state.borrow_mut() = TemporalFormat::Custom { pattern: row.text().to_string() };
            refresh();
            emit();
        });
    }
    refresh();
    group
}

/// Builds the duration format card.
pub(crate) fn duration_format_group(
    title: &str,
    description: &str,
    initial: Option<&DurationFormat>,
    inheritable: bool,
    on_change: OnChange<DurationFormat>,
) -> adw::PreferencesGroup {
    let offset = usize::from(inheritable);
    let custom_index = DURATION_PRESETS.len() + 1;
    let state = Rc::new(RefCell::new(initial.cloned().unwrap_or_default()));
    let is_default = Rc::new(Cell::new(inheritable && initial.is_none()));
    let updating = Rc::new(Cell::new(false));
    let group = group(title, description);
    let labels: Vec<&str> = std::iter::once("As is").chain(DURATION_PRESETS.iter().copied()).chain(std::iter::once("Custom")).collect();
    let current = {
        let format = state.borrow();
        match format.mode {
            DurationMode::AsIs => 0,
            DurationMode::Preset => DURATION_PRESETS.iter().position(|preset| *preset == format.template).map_or(custom_index, |index| index + 1),
            DurationMode::Custom => custom_index,
        }
    };
    let mode_row = combo_row("Format", &with_default(inheritable, &labels), selected_row(is_default.get(), offset, current));
    let template_row = entry_row("Template", &state.borrow().template);
    template_row.add_suffix(&crate::ui::duration_format_reference::reference_button());
    let unit_labels: Vec<&str> = DurationUnit::ALL.iter().map(|unit| unit.label()).collect();
    let unit_row = combo_row(
        "A plain number counts",
        &unit_labels,
        DurationUnit::ALL.iter().position(|unit| *unit == state.borrow().source_unit).unwrap_or(1),
    );
    let sample = sample_row();
    for row in [mode_row.upcast_ref::<gtk::Widget>(), template_row.upcast_ref(), unit_row.upcast_ref(), sample.upcast_ref()] {
        group.add(row);
    }

    let refresh = {
        let (state, is_default, template_row, unit_row, sample) =
            (state.clone(), is_default.clone(), template_row.clone(), unit_row.clone(), sample.clone());
        Rc::new(move || {
            let format = state.borrow().clone();
            let active = !is_default.get() && format.mode != DurationMode::AsIs;
            template_row.set_visible(!is_default.get() && format.mode == DurationMode::Custom);
            unit_row.set_visible(active);
            sample.set_visible(active);
            let problem = format.validate().err().filter(|_| active);
            mark_invalid(&template_row, problem.is_some());
            let shown = FormatSettings { durations: format, ..FormatSettings::default() };
            show_sample(&sample, problem, "36:05:07", &sample_text(DataKind::Duration, &shown, "36:05:07"), inheritable);
        })
    };
    let emit = {
        let (state, is_default) = (state.clone(), is_default.clone());
        Rc::new(move || on_change((!is_default.get()).then(|| state.borrow().clone())))
    };
    {
        let (state, is_default, updating, template_row, refresh, emit) =
            (state.clone(), is_default.clone(), updating.clone(), template_row.clone(), refresh.clone(), emit.clone());
        mode_row.connect_selected_notify(move |row| {
            let selected = row.selected() as usize;
            is_default.set(inheritable && selected == 0);
            if !is_default.get() {
                let index = selected - offset;
                let mut format = state.borrow_mut();
                match index {
                    0 => format.mode = DurationMode::AsIs,
                    index if index == custom_index => format.mode = DurationMode::Custom,
                    index => {
                        format.mode = DurationMode::Preset;
                        format.template = DURATION_PRESETS[index - 1].to_string();
                    }
                }
                updating.set(true);
                template_row.set_text(&format.template);
                updating.set(false);
            }
            refresh();
            emit();
        });
    }
    {
        let (state, updating, refresh, emit) = (state.clone(), updating.clone(), refresh.clone(), emit.clone());
        template_row.connect_changed(move |row| {
            if updating.get() {
                return;
            }
            {
                let mut format = state.borrow_mut();
                format.mode = DurationMode::Custom;
                format.template = row.text().to_string();
            }
            refresh();
            emit();
        });
    }
    {
        let (state, refresh, emit) = (state.clone(), refresh.clone(), emit.clone());
        unit_row.connect_selected_notify(move |row| {
            if let Some(unit) = DurationUnit::ALL.get(row.selected() as usize) {
                state.borrow_mut().source_unit = *unit;
                refresh();
                emit();
            }
        });
    }
    refresh();
    group
}

/// Builds the boolean format card.
pub(crate) fn boolean_format_group(
    title: &str,
    description: &str,
    initial: Option<&BooleanFormat>,
    inheritable: bool,
    on_change: OnChange<BooleanFormat>,
) -> adw::PreferencesGroup {
    let offset = usize::from(inheritable);
    let state = Rc::new(RefCell::new(initial.cloned().unwrap_or_default()));
    let is_default = Rc::new(Cell::new(inheritable && initial.is_none()));
    let group = group(title, description);
    let current = match &*state.borrow() {
        BooleanFormat::AsIs => 0,
        BooleanFormat::TrueFalse => 1,
        BooleanFormat::YesNo => 2,
        BooleanFormat::Custom { .. } => 3,
    };
    let mode_row = combo_row(
        "Format",
        &with_default(inheritable, &["As is", "True / False", "Yes / No", "Custom"]),
        selected_row(is_default.get(), offset, current),
    );
    let (true_row, false_row) = (entry_row("Label for true", ""), entry_row("Label for false", ""));
    if let BooleanFormat::Custom { true_label, false_label } = &*state.borrow() {
        true_row.set_text(true_label);
        false_row.set_text(false_label);
    }
    let sample = sample_row();
    for row in [mode_row.upcast_ref::<gtk::Widget>(), true_row.upcast_ref(), false_row.upcast_ref(), sample.upcast_ref()] {
        group.add(row);
    }

    let refresh = {
        let (state, is_default, true_row, false_row, sample) =
            (state.clone(), is_default.clone(), true_row.clone(), false_row.clone(), sample.clone());
        Rc::new(move || {
            let format = state.borrow().clone();
            let custom = !is_default.get() && matches!(format, BooleanFormat::Custom { .. });
            true_row.set_visible(custom);
            false_row.set_visible(custom);
            sample.set_visible(!is_default.get());
            let problem = format.validate().err().filter(|_| custom);
            mark_invalid(&true_row, problem.is_some());
            mark_invalid(&false_row, problem.is_some());
            let shown = FormatSettings { booleans: format, ..FormatSettings::default() };
            show_sample(&sample, problem, "true", &sample_text(DataKind::Boolean, &shown, "true"), inheritable);
        })
    };
    let emit = {
        let (state, is_default) = (state.clone(), is_default.clone());
        Rc::new(move || on_change((!is_default.get()).then(|| state.borrow().clone())))
    };
    {
        let (state, is_default, true_row, false_row, refresh, emit) =
            (state.clone(), is_default.clone(), true_row.clone(), false_row.clone(), refresh.clone(), emit.clone());
        mode_row.connect_selected_notify(move |row| {
            let selected = row.selected() as usize;
            is_default.set(inheritable && selected == 0);
            if !is_default.get() {
                *state.borrow_mut() = match selected - offset {
                    0 => BooleanFormat::AsIs,
                    1 => BooleanFormat::TrueFalse,
                    2 => BooleanFormat::YesNo,
                    _ => BooleanFormat::Custom { true_label: true_row.text().to_string(), false_label: false_row.text().to_string() },
                };
            }
            refresh();
            emit();
        });
    }
    let labels_changed = {
        let (state, true_row, false_row, refresh, emit) = (state.clone(), true_row.clone(), false_row.clone(), refresh.clone(), emit.clone());
        Rc::new(move || {
            *state.borrow_mut() = BooleanFormat::Custom { true_label: true_row.text().to_string(), false_label: false_row.text().to_string() };
            refresh();
            emit();
        })
    };
    {
        let labels_changed = labels_changed.clone();
        true_row.connect_changed(move |_| labels_changed());
    }
    false_row.connect_changed(move |_| labels_changed());
    refresh();
    group
}

/// Builds the string format card.
pub(crate) fn string_format_group(
    title: &str,
    description: &str,
    initial: Option<&StringFormat>,
    inheritable: bool,
    on_change: OnChange<StringFormat>,
) -> adw::PreferencesGroup {
    const CASES: [(StringCase, &str); 4] = [
        (StringCase::AsIs, "As is"),
        (StringCase::Upper, "Upper case"),
        (StringCase::Lower, "Lower case"),
        (StringCase::Title, "Title case"),
    ];
    let offset = usize::from(inheritable);
    let state = Rc::new(RefCell::new(initial.cloned().unwrap_or_default()));
    let is_default = Rc::new(Cell::new(inheritable && initial.is_none()));
    let group = group(title, description);
    let case_row = combo_row(
        "Case",
        &with_default(inheritable, &CASES.map(|(_, label)| label)),
        selected_row(is_default.get(), offset, CASES.iter().position(|(case, _)| *case == state.borrow().case).unwrap_or(0)),
    );
    let trim_row = adw::SwitchRow::builder()
        .title("Trim whitespace")
        .subtitle("Remove leading and trailing spaces")
        .active(state.borrow().trim)
        .build();
    let sample = sample_row();
    for row in [case_row.upcast_ref::<gtk::Widget>(), trim_row.upcast_ref(), sample.upcast_ref()] {
        group.add(row);
    }
    let refresh = {
        let (state, is_default, trim_row, sample) = (state.clone(), is_default.clone(), trim_row.clone(), sample.clone());
        Rc::new(move || {
            trim_row.set_visible(!is_default.get());
            sample.set_visible(!is_default.get());
            let shown = FormatSettings { strings: state.borrow().clone(), ..FormatSettings::default() };
            show_sample(&sample, None, "“  hello WORLD  ”", &format!("“{}”", sample_text(DataKind::Text, &shown, "  hello WORLD  ")), inheritable);
        })
    };
    let emit = {
        let (state, is_default) = (state.clone(), is_default.clone());
        Rc::new(move || on_change((!is_default.get()).then(|| state.borrow().clone())))
    };
    {
        let (state, is_default, refresh, emit) = (state.clone(), is_default.clone(), refresh.clone(), emit.clone());
        case_row.connect_selected_notify(move |row| {
            let selected = row.selected() as usize;
            is_default.set(inheritable && selected == 0);
            if !is_default.get() {
                if let Some((case, _)) = CASES.get(selected - offset) {
                    state.borrow_mut().case = *case;
                }
            }
            refresh();
            emit();
        });
    }
    {
        let (state, refresh, emit) = (state.clone(), refresh.clone(), emit.clone());
        trim_row.connect_active_notify(move |row| {
            state.borrow_mut().trim = row.is_active();
            refresh();
            emit();
        });
    }
    refresh();
    group
}

fn null_group(settings: &FormatSettings, on_change: &OnPreferenceChange) -> adw::PreferencesGroup {
    let group = group("Null Values", "How SQL null is shown. Empty text and zero are never treated as null.");
    let row = combo_row(
        "Show null as",
        &["NULL", "Blank"],
        match settings.null_display {
            NullDisplayMode::LiteralNull => 0,
            NullDisplayMode::Blank => 1,
        },
    );
    let on_change = on_change.clone();
    row.connect_selected_notify(move |row| {
        let value = if row.selected() == 1 { NullDisplayMode::Blank } else { NullDisplayMode::LiteralNull };
        on_change("formats.null_display".to_string(), PreferenceValue::NullDisplay(value));
    });
    group.add(&row);
    group
}
