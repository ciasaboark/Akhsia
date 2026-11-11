use crate::state::{
    EditHistory, LengthV1, PageFrameV1, PageObjectKindV1, PageObjectV1, StrokeV1,
    TextFrameObjectV1, TextRunV1, TextStyleV1,
};
use relm4::gtk;
use relm4::gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::app_settings::TextStyleConfig;
use crate::ui::font_style_widget::{
    TextStylePatch, TextStyleWidgetCapabilities, build_text_style_widget,
};
use crate::ui::workspace::page_layout::common::color::parse_hex_color;
use crate::ui::workspace::page_layout::common::geometry::length_to_points;
use crate::ui::workspace::page_layout::editor::color_section::{
    background_color_row, colors_section, font_color_row,
};
use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{
    build_delete_object_button, pinned_footer, field_label,
};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::selection::SelectionState;
use crate::ui::workspace::page_layout::editor::{
    EditorViewportState, MIN_OBJECT_SIZE_PT, PageEditorEdit, record_page_editor_edit,
};

/// Applies one text-frame update and returns the before/after snapshots when the value changed.
///
/// This stays separate from the undo/redo plumbing so the editor can reuse the same mutation
/// path for both direct UI changes and future text-frame tools.
pub(crate) fn update_text_frame_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, TextFrameObjectV1, TextFrameObjectV1)>
where
    F: FnOnce(&mut TextFrameObjectV1),
{
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::TextFrame(text_frame) = &mut object.kind {
        let before = text_frame.clone();
        update(text_frame);
        if before != *text_frame {
            return Some((page_id, before, text_frame.clone()));
        }
    }
    None
}

/// Replaces the text-frame payload for one object when it is still a text frame.
pub(crate) fn set_text_frame_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    text_frame: TextFrameObjectV1,
) {
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return;
    };
    if let PageObjectKindV1::TextFrame(saved_text_frame) = &mut object.kind {
        *saved_text_frame = text_frame;
    }
}

/// Returns the stored date format for a generated-date text frame.
///
/// The editor uses this to keep the inline preview aligned with the format that will be saved
/// into the report object.
pub(crate) fn generated_date_format(text_frame: &TextFrameObjectV1) -> Option<String> {
    text_frame.runs.iter().find_map(|run| match run {
        TextRunV1::GeneratedDate { format } => Some(
            format
                .clone()
                .unwrap_or_else(|| "%Y-%m-%d %H:%M".to_string()),
        ),
        _ => None,
    })
}

/// Returns the editable text for a text frame, flattening generated runs to their visible labels.
///
/// This gives the editor a deterministic text field even when the underlying widget contains
/// non-literal runs.
pub(crate) fn editable_text_value(text_frame: &TextFrameObjectV1) -> String {
    text_frame
        .runs
        .iter()
        .map(|run| match run {
            TextRunV1::Literal { value } => value.clone(),
            TextRunV1::ReportTitle => "Report Title".to_string(),
            TextRunV1::GeneratedDate { .. } => "Generated Date".to_string(),
            TextRunV1::DatabaseName { .. } => "Database Name".to_string(),
            TextRunV1::PageNumber { .. } => "Page Number".to_string(),
        })
        .collect()
}

/// Validates a generated-date format before saving it into the page object.
///
/// The helper intentionally leans on GTK's local date-time formatting support so the editor uses
/// the same validation path that the runtime renderer already expects.
pub(crate) fn date_format_is_valid(format: &str) -> bool {
    gtk::glib::DateTime::now_local()
        .and_then(|date_time| date_time.format(format))
        .is_ok()
}

/// Builds the inspector controls for a text frame object.
pub(crate) fn build_text_frame_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    text_frame: TextFrameObjectV1,
    canvas: gtk::DrawingArea,
) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(14);
    root.set_margin_end(14);
    scroller.set_child(Some(&root));

    let title = gtk::Label::new(Some(if text_frame.page_number_parts().is_some() {
        "Page Number"
    } else if text_frame.is_report_title() {
        "Report Title"
    } else if text_frame.is_database_name() {
        "Database Name"
    } else {
        "Text Frame"
    }));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    root.append(&title);

    let geometry_object_id = object_id.clone();
    let geometry_objects = objects.clone();
    let geometry_history = history.clone();
    let geometry_history_changed = history_changed.clone();
    let geometry_objects_changed = objects_changed.clone();
    let geometry_canvas = canvas.clone();
    let alignment = geometry_controls::build(
        &object_frame,
        MIN_OBJECT_SIZE_PT,
        move |frame| {
            update_object_frame_from_inspector(
                &geometry_objects,
                &geometry_history,
                &geometry_history_changed,
                &geometry_objects_changed,
                &geometry_object_id,
                frame,
            );
            geometry_canvas.queue_draw();
        },
    );

    if let Some((prefix, number_format, suffix)) = text_frame.page_number_parts() {
        append_page_number_controls(
            &root,
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            prefix,
            number_format,
            suffix,
            text_frame.page_number_includes_set_name(),
            text_frame.page_number_includes_total(),
            canvas.clone(),
        );
    } else if let Some(format) = generated_date_format(&text_frame) {
        append_date_format_controls(
            &root,
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            format,
            canvas.clone(),
        );
    } else if text_frame.is_database_name() {
        append_database_query_controls(
            &root,
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            text_frame.database_query_id().unwrap_or_default().to_string(),
            canvas.clone(),
        );
    } else if text_frame.is_report_title() {
        // The text is the report's title, which is changed in the report's own settings.
        let note = gtk::Label::new(Some("Shows the report title. Change it in Edit Report."));
        note.set_xalign(0.0);
        note.set_wrap(true);
        note.add_css_class("dim-label");
        root.append(&note);
    } else {
        append_literal_text_controls(
            &root,
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            &text_frame,
            canvas.clone(),
        );
    }

    append_text_style_widget(
        &root,
        &text_frame.style,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
    );
    root.append(&alignment);
    append_colors_section(
        &root,
        &text_frame,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
    );
    append_border_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id,
        text_frame.border,
        canvas.clone(),
    );

    content.append(&scroller);
    let footer = pinned_footer();
    footer.append(&build_delete_object_button(
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        host.clone(),
        canvas,
    ));
    content.append(&footer);
    host.append(&content);
}

/// Appends the query selector of a database name widget.
///
/// A stored query that no longer exists is reported in red and the selector falls back to
/// "No query assigned", which clears the reference.
fn append_database_query_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    current_query_id: String,
    canvas: gtk::DrawingArea,
) {
    use crate::ui::workspace::page_layout::common::layout_adapter::{available_queries, query_key};
    let queries = available_queries();
    root.append(&field_label("Query"));
    let current = crate::state::parse_query_id(&current_query_id);
    let exists = queries.iter().any(|query| Some(query.uuid) == current);
    if !current_query_id.trim().is_empty() && !exists {
        let warning = gtk::Label::new(Some("Assigned query no longer exists"));
        warning.add_css_class("error");
        warning.set_xalign(0.0);
        root.append(&warning);
    }
    let mut names: Vec<&str> = vec!["No query assigned"];
    names.extend(queries.iter().map(|query| query.name.as_str()));
    let drop = gtk::DropDown::from_strings(&names);
    let selected = queries
        .iter()
        .position(|query| Some(query.uuid) == current)
        .map_or(0, |position| position + 1);
    drop.set_selected(selected as u32);
    drop.set_tooltip_text(Some("The report query whose database connection this widget names"));
    let previous = Rc::new(std::cell::Cell::new(selected));
    drop.connect_selected_notify(move |drop| {
        let index = drop.selected() as usize;
        if index == previous.replace(index) {
            return;
        }
        let value = index
            .checked_sub(1)
            .and_then(|position| queries.get(position))
            .map(|query| query_key(query.uuid))
            .unwrap_or_default();
        update_text_frame(&objects, &history, &history_changed, &objects_changed, &object_id, |frame| {
            frame.set_database_query_id(value.clone());
        });
        canvas.queue_draw();
        // The warning, if there was one, goes away with the old reference.
        crate::ui::workspace::page_layout::editor::request_sidebar_refresh();
    });
    root.append(&drop);
}

/// Appends text content controls for literal text frames.
fn append_literal_text_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    text_frame: &TextFrameObjectV1,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Text"));
    let entry = gtk::Entry::new();
    entry.set_text(&editable_text_value(text_frame));
    entry.connect_changed(move |entry| {
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                frame.runs = vec![TextRunV1::Literal {
                    value: entry.text().to_string(),
                }];
            },
        );
        canvas.queue_draw();
    });
    root.append(&entry);
}

/// Appends the prefix, suffix and numbering style controls of a page number widget.
fn append_page_number_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    prefix: String,
    number_format: crate::state::PageNumberFormatV1,
    suffix: String,
    include_set_name: bool,
    include_total: bool,
    canvas: gtk::DrawingArea,
) {
    use crate::state::PageNumberFormatV1;
    let current = Rc::new(RefCell::new((prefix.clone(), number_format, suffix.clone(), include_set_name, include_total)));
    let total_check = gtk::CheckButton::with_label("Show total page count");
    total_check.set_active(include_total);
    let set_name_check = gtk::CheckButton::with_label("Show the page set name before the number");
    set_name_check.set_active(include_set_name);
    let prefix_entry = gtk::Entry::new();
    prefix_entry.set_text(&prefix);
    prefix_entry.set_placeholder_text(Some("Text before the number"));
    let suffix_entry = gtk::Entry::new();
    suffix_entry.set_text(&suffix);
    suffix_entry.set_placeholder_text(Some("Text after the number"));
    let labels: Vec<&str> = PageNumberFormatV1::ALL.iter().map(|format| format.label()).collect();
    let format_drop = gtk::DropDown::from_strings(&labels);
    format_drop.set_selected(
        PageNumberFormatV1::ALL
            .iter()
            .position(|format| *format == number_format)
            .unwrap_or(0) as u32,
    );

    // Any control rebuilds the runs from the three current values, keeping the text style.
    let apply = Rc::new({
        let current = current.clone();
        move || {
            let (prefix, format, suffix, include_set_name, include_total) = current.borrow().clone();
            update_text_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.runs = TextFrameObjectV1::page_number(&prefix, &suffix, format)
                        .with_page_set_name(include_set_name)
                        .with_total_pages(include_total)
                        .runs
                },
            );
            canvas.queue_draw();
        }
    });
    {
        let (current, apply) = (current.clone(), apply.clone());
        prefix_entry.connect_changed(move |entry| {
            current.borrow_mut().0 = entry.text().to_string();
            apply();
        });
    }
    {
        let (current, apply) = (current.clone(), apply.clone());
        suffix_entry.connect_changed(move |entry| {
            current.borrow_mut().2 = entry.text().to_string();
            apply();
        });
    }
    {
        let (current, apply) = (current.clone(), apply.clone());
        set_name_check.connect_toggled(move |check| {
            current.borrow_mut().3 = check.is_active();
            apply();
        });
    }
    {
        let (current, apply) = (current.clone(), apply.clone());
        total_check.connect_toggled(move |check| {
            current.borrow_mut().4 = check.is_active();
            apply();
        });
    }
    {
        let (current, apply) = (current.clone(), apply.clone());
        format_drop.connect_selected_notify(move |drop| {
            if let Some(format) = PageNumberFormatV1::ALL.get(drop.selected() as usize) {
                current.borrow_mut().1 = *format;
                apply();
            }
        });
    }
    root.append(&field_label("Text Before"));
    root.append(&prefix_entry);
    root.append(&field_label("Number Style"));
    root.append(&format_drop);
    root.append(&field_label("Text After"));
    root.append(&suffix_entry);
    root.append(&set_name_check);
    root.append(&total_check);
}

/// Appends date format controls for generated date frames.
fn append_date_format_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    format: String,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Date Format"));
    let entry = gtk::Entry::new();
    entry.set_text(&format);
    let error = gtk::Label::new(None);
    error.set_xalign(0.0);
    error.add_css_class("page-layout-validation-error");
    let error_for_change = error.clone();
    entry.connect_changed(move |entry| {
        let format = entry.text().to_string();
        if !date_format_is_valid(&format) {
            error_for_change.set_text("Invalid date format");
            return;
        }

        error_for_change.set_text("");
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                if let Some(TextRunV1::GeneratedDate {
                    format: saved_format,
                }) = frame
                    .runs
                    .iter_mut()
                    .find(|run| matches!(run, TextRunV1::GeneratedDate { .. }))
                {
                    *saved_format = Some(format.clone());
                }
            },
        );
        canvas.queue_draw();
    });
    root.append(&entry);
    root.append(&error);
}

/// Appends the reusable font-style widget for text frames.
fn append_text_style_widget(
    root: &gtk::Box,
    style: &TextStyleV1,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
) {
    let style_widget = build_text_style_widget(
        root,
        text_style_config_from_frame_style(style),
        // The font color is in the panel's "Colors" section, next to the background color.
        TextStyleWidgetCapabilities {
            text_color: false,
            ..TextStyleWidgetCapabilities::all()
        },
        {
            let objects = objects.clone();
            let history = history.clone();
            let history_changed = history_changed.clone();
            let objects_changed = objects_changed.clone();
            let object_id = object_id.clone();
            let canvas = canvas.clone();
            move |patch| {
                update_text_frame(
                    &objects,
                    &history,
                    &history_changed,
                    &objects_changed,
                    &object_id,
                    |frame| {
                        apply_text_style_patch_to_frame_style(&mut frame.style, &patch);
                    },
                );
                canvas.queue_draw();
            }
        },
    );
    root.append(&style_widget);
}

/// Appends the font and background color rows for text frames under one "Colors" heading.
fn append_colors_section(
    root: &gtk::Box,
    text_frame: &TextFrameObjectV1,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
) {
    let font = font_color_row(&text_frame.style.color);
    let background = background_color_row(text_frame.background_color.as_deref());
    {
        let (objects, history, history_changed, objects_changed, object_id, canvas) = (
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            canvas.clone(),
        );
        font.connect_hex_changed(move |hex| {
            let Some(color) = hex else {
                return;
            };
            update_text_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| frame.style.color = color.clone(),
            );
            canvas.queue_draw();
        });
    }
    background.connect_hex_changed(move |color| {
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| frame.background_color = color.clone(),
        );
        canvas.queue_draw();
    });
    root.append(&colors_section(&[&font, &background]));
}

/// Converts a saved frame style into the reusable widget's style model.
fn text_style_config_from_frame_style(style: &TextStyleV1) -> TextStyleConfig {
    TextStyleConfig {
        font_family: Some(style.font_family.clone()),
        size_pt: Some(length_to_points(style.font_size)),
        bold: style.bold,
        italic: style.italic,
        underline: style.underline,
        text_color: style.color.clone(),
        background_color: String::from("#ffffff"),
        alignment: style.alignment,
    }
}

/// Applies a reusable widget patch back onto the concrete frame style.
fn apply_text_style_patch_to_frame_style(style: &mut TextStyleV1, patch: &TextStylePatch) {
    let defaults = TextStyleV1::default();
    if let Some(font_family) = &patch.font_family {
        style.font_family = font_family.clone().unwrap_or(defaults.font_family);
    }
    if let Some(size_pt) = patch.size_pt {
        style.font_size = size_pt.map(LengthV1::points).unwrap_or(defaults.font_size);
    }
    if let Some(bold) = patch.bold {
        style.bold = bold;
    }
    if let Some(italic) = patch.italic {
        style.italic = italic;
    }
    if let Some(underline) = patch.underline {
        style.underline = underline;
    }
    if let Some(text_color) = &patch.text_color {
        style.color = text_color.clone();
    }
    if let Some(alignment) = patch.alignment {
        style.alignment = alignment;
    }
}

/// Appends controls for toggling and styling a text frame border.
fn append_border_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    border: Option<StrokeV1>,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Border"));
    let enabled = gtk::CheckButton::with_label("Show border");
    enabled.set_active(border.is_some());
    let color = gtk::Entry::new();
    color.set_text(
        border
            .as_ref()
            .map(|border| border.color.as_str())
            .unwrap_or("#000000"),
    );
    let width = gtk::SpinButton::with_range(0.5, 12.0, 0.5);
    width.set_value(
        border
            .as_ref()
            .map(|border| length_to_points(border.width))
            .unwrap_or(1.0),
    );
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        let color = color.clone();
        let width = width.clone();
        enabled.connect_toggled(move |enabled| {
            update_text_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.border = if enabled.is_active() {
                        let mut border = StrokeV1::default();
                        border.color = color.text().to_string();
                        border.width = LengthV1::points(width.value());
                        Some(border)
                    } else {
                        None
                    };
                },
            );
            canvas.queue_draw();
        });
    }
    connect_border_change(
        &color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        width.clone(),
    );
    connect_border_width_change(
        &width,
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        canvas,
        color.clone(),
    );
    root.append(&enabled);
    root.append(&color);
    root.append(&width);
}

/// Connects the border color entry to the selected text frame border.
fn connect_border_change(
    entry: &gtk::Entry,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    width: gtk::SpinButton,
) {
    entry.connect_changed(move |entry| {
        let value = entry.text().to_string();
        if parse_hex_color(&value).is_none() {
            return;
        }
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                let border = frame.border.get_or_insert_with(StrokeV1::default);
                border.color = value.clone();
                border.width = LengthV1::points(width.value());
            },
        );
        canvas.queue_draw();
    });
}

/// Connects the border width control to the selected text frame border.
fn connect_border_width_change(
    width: &gtk::SpinButton,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    color: gtk::Entry,
) {
    width.connect_value_changed(move |width| {
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                let border = frame.border.get_or_insert_with(StrokeV1::default);
                border.width = LengthV1::points(width.value());
                if parse_hex_color(color.text().as_str()).is_some() {
                    border.color = color.text().to_string();
                }
            },
        );
        canvas.queue_draw();
    });
}

/// Updates one selected text frame and records a reversible text-frame edit.
fn update_text_frame<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut TextFrameObjectV1),
{
    let edit = update_text_frame_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateTextFrame {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Builds a one-line settings row with a label on the left and the control area on the right.
fn inspector_setting_row(label: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    row.append(&label);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::state::{LengthV1, RectV1, TextAlignmentV1};

    /// Confirms the generated-date helper falls back to the editor's default format.
    #[test]
    fn generated_date_format_uses_default_when_missing() {
        let text_frame = TextFrameObjectV1 {
            runs: vec![TextRunV1::GeneratedDate { format: None }],
            ..TextFrameObjectV1::literal(String::new())
        };

        assert_eq!(
            generated_date_format(&text_frame),
            Some("%Y-%m-%d %H:%M".to_string())
        );
    }

    /// Confirms editable text flattens generated runs into the labels the editor shows.
    #[test]
    fn editable_text_value_flattens_generated_runs() {
        let text_frame = TextFrameObjectV1 {
            runs: vec![
                TextRunV1::Literal {
                    value: "Alpha".to_string(),
                },
                TextRunV1::ReportTitle,
                TextRunV1::GeneratedDate { format: None },
                TextRunV1::PageNumber { format: Default::default(), include_set_name: false, include_total: false },
            ],
            ..TextFrameObjectV1::literal(String::new())
        };

        assert_eq!(
            editable_text_value(&text_frame),
            "AlphaReport TitleGenerated DatePage Number"
        );
    }

    /// Confirms the update helper returns a before/after snapshot when the text frame changes.
    #[test]
    fn update_text_frame_without_recording_returns_changed_snapshot() {
        let objects = Rc::new(RefCell::new(vec![PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(3.0),
                LengthV1::points(4.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("before".to_string())),
        )]));

        let edit = update_text_frame_without_recording(&objects, "object-1", |frame| {
            frame.runs = vec![TextRunV1::Literal {
                value: "after".to_string(),
            }];
        });

        let Some((page_id, before, after)) = edit else {
            panic!("expected a text-frame change to produce a snapshot");
        };
        assert_eq!(page_id, "page-1");
        assert_eq!(
            before.runs,
            vec![TextRunV1::Literal {
                value: "before".to_string(),
            }]
        );
        assert_eq!(
            after.runs,
            vec![TextRunV1::Literal {
                value: "after".to_string(),
            }]
        );
    }

    /// Confirms the snapshot setter replaces the saved text frame in place.
    #[test]
    fn set_text_frame_snapshot_replaces_saved_value() {
        let objects = Rc::new(RefCell::new(vec![PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(3.0),
                LengthV1::points(4.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("before".to_string())),
        )]));

        set_text_frame_snapshot(
            &objects,
            "object-1",
            TextFrameObjectV1::literal("after".to_string()),
        );

        let objects = objects.borrow();
        let PageObjectKindV1::TextFrame(text_frame) = &objects[0].kind else {
            panic!("expected text frame after snapshot replacement");
        };
        assert_eq!(
            text_frame.runs,
            vec![TextRunV1::Literal {
                value: "after".to_string(),
            }]
        );
    }

    /// Confirms the reusable widget mapping preserves the concrete frame style values.
    #[test]
    fn text_style_config_from_frame_style_preserves_frame_values() {
        let frame_style = TextStyleV1 {
            font_family: "Montserrat".to_string(),
            font_size: LengthV1::points(18.0),
            bold: true,
            italic: false,
            underline: true,
            color: "#224466".to_string(),
            alignment: TextAlignmentV1::Center,
        };

        let style = text_style_config_from_frame_style(&frame_style);
        assert_eq!(style.font_family.as_deref(), Some("Montserrat"));
        assert_eq!(style.size_pt, Some(18.0));
        assert!(style.bold);
        assert!(!style.italic);
        assert!(style.underline);
        assert_eq!(style.text_color, "#224466");
        assert_eq!(style.alignment, TextAlignmentV1::Center);
    }

    /// Confirms the reusable widget patch writes back to the concrete frame style.
    #[test]
    fn apply_text_style_patch_to_frame_style_updates_frame_values() {
        let mut frame_style = TextStyleV1::default();

        apply_text_style_patch_to_frame_style(
            &mut frame_style,
            &TextStylePatch {
                font_family: Some(Some("Caudex".to_string())),
                size_pt: Some(Some(24.0)),
                bold: Some(true),
                italic: Some(true),
                underline: Some(true),
                text_color: Some("#abcdef".to_string()),
                alignment: Some(TextAlignmentV1::Right),
            },
        );

        assert_eq!(frame_style.font_family, "Caudex");
        assert_eq!(length_to_points(frame_style.font_size), 24.0);
        assert!(frame_style.bold);
        assert!(frame_style.italic);
        assert!(frame_style.underline);
        assert_eq!(frame_style.color, "#abcdef");
        assert_eq!(frame_style.alignment, TextAlignmentV1::Right);
    }
}
