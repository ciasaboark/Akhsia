use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::app_settings::{TableTextStylePreference, TextStyleConfig};
use crate::state::{EditHistory, PageObjectV1};
use crate::ui::font_style_widget::{
    TextStyleWidgetCapabilities, apply_text_style_patch_with_capabilities, build_text_style_widget,
};
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;
use crate::ui::workspace::page_layout::editor::PageEditorEdit;
use crate::ui::workspace::page_layout::editor::color_section::{
    background_color_row, colors_section, font_color_row,
};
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
        // The font color is in the "Colors" section below, next to the background color.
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

    let font = font_color_row(&initial_style.style.text_color);
    {
        let (objects, history, history_changed, objects_changed, object_id, selection, canvas) = (
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            selection.clone(),
            canvas.clone(),
        );
        font.connect_hex_changed(move |hex| {
            let Some(color) = hex else {
                return;
            };
            update_query_table_child_styles(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                &selection,
                move |style| {
                    style.enabled = true;
                    style.style.text_color = color.clone();
                },
            );
            canvas.queue_draw();
        });
    }

    let background = build_query_table_background_row(background_color_state);
    background.connect_hex_changed(move |value| {
        // A cleared background is stored as an empty color, which draws nothing.
        let color = value.unwrap_or_default();
        update_query_table_child_styles(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            &selection,
            move |style| {
                style.style.background_color = color.clone();
            },
        );
        canvas.queue_draw();
    });
    root.append(&colors_section(&[&font, &background]));
}

/// Converts a table-text style preference into the reusable widget's style model.
fn text_style_config_from_table_style(style: &TableTextStylePreference) -> TextStyleConfig {
    style.style.clone()
}

/// Builds the background color row for a selection of query-table cells.
///
/// When the selected cells differ, the row shows no color and says so in its sub-title.
fn build_query_table_background_row(state: SelectionPropertyStateV1<String>) -> AkhColorSettingRow {
    let row = background_color_row(None);
    match state {
        SelectionPropertyStateV1::Exact(value) => row.set_hex(Some(&value)),
        SelectionPropertyStateV1::Mixed => row.set_subtitle("Varies across the selection"),
        SelectionPropertyStateV1::Unsupported => row.set_sensitive(false),
    }
    row
}
