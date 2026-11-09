use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::app_settings::{TableTextStylePreference, TextStyleConfig};
use crate::state::{EditHistory, PageObjectV1};
use crate::ui::font_style_widget::{
    TextStyleWidgetCapabilities, apply_text_style_patch_with_capabilities, build_text_style_widget,
};
use crate::ui::workspace::page_layout::common::color::{hex_alpha_from_rgba, rgba_from_hex};
use crate::ui::workspace::page_layout::editor::PageEditorEdit;
use crate::ui::workspace::page_layout::editor::inspector::field_label;
use crate::ui::workspace::page_layout::editor::selection::SelectionPropertyStateV1;
use crate::ui::workspace::page_layout::editor::widgets::query_table::child::{
    QueryTableChildSelectionV1, update_query_table_child_styles,
};

/// Builds the query-table text styling controls and the background color row.
pub(crate) fn append_query_table_style_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selection: QueryTableChildSelectionV1,
    initial_style: TableTextStylePreference,
    background_color_state: SelectionPropertyStateV1<String>,
    canvas: gtk::DrawingArea,
) {
    root.append(&build_text_style_widget(
        root,
        text_style_config_from_table_style(&initial_style),
        TextStyleWidgetCapabilities::all(),
        {
            let objects = objects.clone();
            let history = history.clone();
            let history_changed = history_changed.clone();
            let objects_changed = objects_changed.clone();
            let object_id = object_id.clone();
            let selection = selection.clone();
            let canvas = canvas.clone();
            move |patch| {
                update_query_table_child_styles(
                    &objects,
                    &history,
                    &history_changed,
                    &objects_changed,
                    &object_id,
                    &selection,
                    move |style| {
                        style.enabled = true;
                        apply_text_style_patch_with_capabilities(
                            &mut style.style,
                            &patch,
                            TextStyleWidgetCapabilities::all(),
                        );
                    },
                );
                canvas.queue_draw();
            }
        },
    ));

    root.append(&field_label("Background Color"));
    let background_color_objects = objects.clone();
    let background_color_history = history.clone();
    let background_color_history_changed = history_changed.clone();
    let background_color_objects_changed = objects_changed.clone();
    let background_color_object_id = object_id.clone();
    let background_color_selection = selection.clone();
    let background_color_canvas = canvas.clone();
    root.append(&build_query_table_color_entry(
        background_color_state,
        "varies",
        move |value| {
            update_query_table_child_styles(
                &background_color_objects,
                &background_color_history,
                &background_color_history_changed,
                &background_color_objects_changed,
                &background_color_object_id,
                &background_color_selection,
                move |style| {
                    style.style.background_color = value.clone();
                },
            );
            background_color_canvas.queue_draw();
        },
    ));
}

/// Converts a table-text style preference into the reusable widget's style model.
fn text_style_config_from_table_style(style: &TableTextStylePreference) -> TextStyleConfig {
    style.style.clone()
}

/// Builds a color picker with an alpha channel for a nested query-table child property.
fn build_query_table_color_entry(
    state: SelectionPropertyStateV1<String>,
    mixed_placeholder: &'static str,
    on_changed: impl Fn(String) + Clone + 'static,
) -> gtk::ColorDialogButton {
    let button = crate::ui::workspace::page_layout::common::color::new_color_button(true);
    button.set_halign(gtk::Align::Start);
    match state {
        SelectionPropertyStateV1::Exact(value) => button.set_rgba(&rgba_from_hex(&value)),
        SelectionPropertyStateV1::Mixed => {
            button.set_tooltip_text(Some(mixed_placeholder));
        }
        SelectionPropertyStateV1::Unsupported => {
            button.set_tooltip_text(Some("unsupported"));
            button.set_sensitive(false);
        }
    }
    button.connect_rgba_notify(move |button| {
        on_changed(hex_alpha_from_rgba(&button.rgba()));
    });
    button
}
