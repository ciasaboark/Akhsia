//! The Data Type and Format controls for a value that has a data type: a column of a table, or a
//! field of a chart.
//!
//! A type is chosen from a list (Autodetect first, which has nothing more to set). Choosing one
//! shows the card of its formats, whose first choice, Default, inherits the application's format
//! for the type. The controls report each change as a complete [`ColumnDataFormatV1`].

use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::formatting::{ColumnDataFormatV1, DataKind, TemporalKind};
use crate::ui::format_preferences::{
    boolean_format_group, duration_format_group, number_format_group, string_format_group, temporal_format_group,
};
use crate::ui::workspace::page_layout::editor::panel_rows::choice_row;

/// The data types a column can be set to; Autodetect comes first.
const DATA_TYPES: [&str; 8] = ["Autodetect", "Number", "Date", "Time", "Date-Time", "Duration", "Boolean", "String"];

/// The format a freshly chosen data type starts with: its type, inheriting the application format.
pub(crate) fn data_format_for_type(index: u32) -> ColumnDataFormatV1 {
    match index {
        1 => ColumnDataFormatV1::Number { format: None },
        2 => ColumnDataFormatV1::Date { format: None },
        3 => ColumnDataFormatV1::Time { format: None },
        4 => ColumnDataFormatV1::DateTime { format: None },
        5 => ColumnDataFormatV1::Duration { format: None },
        6 => ColumnDataFormatV1::Boolean { format: None },
        7 => ColumnDataFormatV1::String { format: None },
        _ => ColumnDataFormatV1::Autodetect,
    }
}

/// The row of the data type list a column's format selects.
/// Returns the name of the data type a format asks for, as the Data Type list shows it.
pub(crate) fn data_type_name(format: &ColumnDataFormatV1) -> &'static str {
    DATA_TYPES[data_type_index(format) as usize]
}

pub(crate) fn data_type_index(format: &ColumnDataFormatV1) -> u32 {
    match format {
        ColumnDataFormatV1::Autodetect => 0,
        ColumnDataFormatV1::Number { .. } => 1,
        ColumnDataFormatV1::Date { .. } => 2,
        ColumnDataFormatV1::Time { .. } => 3,
        ColumnDataFormatV1::DateTime { .. } => 4,
        ColumnDataFormatV1::Duration { .. } => 5,
        ColumnDataFormatV1::Boolean { .. } => 6,
        ColumnDataFormatV1::String { .. } => 7,
    }
}

/// Builds the Format card for a data type, reporting each change as a complete column format.
///
/// Its first choice, Default, inherits the application's format for the type.
fn format_group_for(format: &ColumnDataFormatV1, apply: Rc<dyn Fn(ColumnDataFormatV1)>) -> Option<adw::PreferencesGroup> {
    let description = "";
    Some(match format {
        ColumnDataFormatV1::Autodetect => return None,
        ColumnDataFormatV1::Number { format } => number_format_group(
            "Format",
            description,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Number { format })),
        ),
        ColumnDataFormatV1::Date { format } => temporal_format_group(
            "Format",
            description,
            TemporalKind::Date,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Date { format })),
        ),
        ColumnDataFormatV1::Time { format } => temporal_format_group(
            "Format",
            description,
            TemporalKind::Time,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Time { format })),
        ),
        ColumnDataFormatV1::DateTime { format } => temporal_format_group(
            "Format",
            description,
            TemporalKind::DateTime,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::DateTime { format })),
        ),
        ColumnDataFormatV1::Duration { format } => duration_format_group(
            "Format",
            description,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Duration { format })),
        ),
        ColumnDataFormatV1::Boolean { format } => boolean_format_group(
            "Format",
            description,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Boolean { format })),
        ),
        ColumnDataFormatV1::String { format } => string_format_group(
            "Format",
            description,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::String { format })),
        ),
    })
}

/// Returns the format whose type is the one a column's declared data type names. A kind that is
/// not known leaves the type to be detected.
pub(crate) fn format_for_kind(kind: DataKind) -> ColumnDataFormatV1 {
    match kind {
        DataKind::Number => ColumnDataFormatV1::Number { format: None },
        DataKind::Date => ColumnDataFormatV1::Date { format: None },
        DataKind::Time => ColumnDataFormatV1::Time { format: None },
        DataKind::DateTime => ColumnDataFormatV1::DateTime { format: None },
        DataKind::Duration => ColumnDataFormatV1::Duration { format: None },
        DataKind::Boolean => ColumnDataFormatV1::Boolean { format: None },
        DataKind::Text => ColumnDataFormatV1::String { format: None },
        DataKind::Unknown => ColumnDataFormatV1::Autodetect,
    }
}

/// Builds the Data Type list and, under it, the Format card of the type chosen. Every change is
/// reported through `apply`.
pub(crate) fn column_format_controls(initial: &ColumnDataFormatV1, apply: Rc<dyn Fn(ColumnDataFormatV1)>) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let type_group = adw::PreferencesGroup::builder().title("Data").build();
    let type_row = choice_row("Data Type", &DATA_TYPES, data_type_index(initial));
    type_group.add(&type_row);
    root.append(&type_group);
    let format_slot = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&format_slot);

    let rebuild: Rc<dyn Fn(&ColumnDataFormatV1)> = {
        let (format_slot, apply) = (format_slot.clone(), apply.clone());
        Rc::new(move |format| {
            while let Some(child) = format_slot.first_child() {
                format_slot.remove(&child);
            }
            if let Some(group) = format_group_for(format, apply.clone()) {
                format_slot.append(&group);
            }
        })
    };
    rebuild(initial);
    let current = Rc::new(std::cell::Cell::new(data_type_index(initial)));
    type_row.connect_selected_notify(move |row| {
        // Setting the model reports the selection again; only a different type is a change.
        if row.selected() == current.get() {
            return;
        }
        current.set(row.selected());
        let format = data_format_for_type(row.selected());
        apply(format.clone());
        rebuild(&format);
    });
    root
}
