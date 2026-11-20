//! The list of segments of the scale of a gauge, which the user adds to and removes from.
//!
//! The first segment is the one below the first threshold, and has a colour only. Each segment after
//! it starts where the user says and has a colour. A segment's colour is the theme's for its place in
//! the list until the user chooses one. The list is saved whole, as [`write_segments`] writes it,
//! every time anything in it changes.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use serde_json::Value;

use super::chart_style_panel::{Look, OnStyleChange};
use crate::chart_style::{Segment, read_segments, theme_series_color, write_segments};
use crate::ui::workspace::page_layout::common::color::{hex_alpha_from_rgba, new_color_button, rgba_from_hex};

/// The scale of the dial, which decides where a new segment starts.
#[derive(Clone, Copy)]
struct Scale {
    low: f64,
    high: f64,
}

/// Builds the list for the id it is saved under, showing `current`, and the scale of the dial in
/// `style`.
pub(crate) fn segments_editor(
    id: &'static str,
    current: Option<&Value>,
    style: &std::collections::BTreeMap<String, Value>,
    on_change: OnStyleChange,
    look: &Look,
) -> gtk::Widget {
    let read = |id: &str, default: f64| style.get(id).and_then(Value::as_f64).unwrap_or(default);
    let scale = Scale { low: read("gauge.min", 0.0), high: read("gauge.max", 100.0) };
    let mut segments = current.map(read_segments).unwrap_or_default();
    if segments.is_empty() {
        segments.push(Segment { start: None, color: None });
    }
    let container = gtk::Box::new(gtk::Orientation::Vertical, 8);
    fill(&container, Rc::new(RefCell::new(segments)), id, scale, on_change, look.clone());
    container.upcast()
}

/// Saves the segments the way the style keeps them: nothing at all when there is only a first
/// segment with the theme's colour.
fn save(id: &'static str, segments: &[Segment], on_change: &OnStyleChange) {
    if segments.len() == 1 && segments[0].color.is_none() {
        on_change(id, None);
    } else {
        on_change(id, Some(write_segments(segments)));
    }
}

/// Shows the segments in the container, replacing what it shows.
fn fill(container: &gtk::Box, segments: Rc<RefCell<Vec<Segment>>>, id: &'static str, scale: Scale, on_change: OnStyleChange, look: Look) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
    let count = segments.borrow().len();
    let hint = gtk::Label::new(Some(if count == 1 {
        "The whole scale is one colour. Add a threshold to divide it into segments."
    } else {
        "Each segment runs from where it starts to where the next one starts, and the last to the top of the scale."
    }));
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    hint.add_css_class("dim-label");
    hint.add_css_class("caption");
    container.append(&hint);

    // The widgets are built again (after the current handler has finished) when the list changes shape.
    let refill = {
        let (container, segments, on_change, look) = (container.clone(), segments.clone(), on_change.clone(), look.clone());
        Rc::new(move || {
            let (container, segments, on_change, look) = (container.clone(), segments.clone(), on_change.clone(), look.clone());
            gtk::glib::idle_add_local_once(move || fill(&container, segments, id, scale, on_change, look));
        })
    };

    for index in 0..count {
        let segment = segments.borrow()[index].clone();
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let swatch = new_color_button(true);
        swatch.set_valign(gtk::Align::Center);
        swatch.set_tooltip_text(Some("The colour of this segment"));
        swatch.set_rgba(&rgba_from_hex(&segment.color.clone().unwrap_or_else(|| theme_series_color(look.theme(), index))));
        swatch.connect_rgba_notify({
            let (segments, on_change) = (segments.clone(), on_change.clone());
            move |button| {
                if let Some(segment) = segments.borrow_mut().get_mut(index) {
                    segment.color = Some(hex_alpha_from_rgba(&button.rgba()));
                }
                save(id, &segments.borrow(), &on_change);
            }
        });
        let label = gtk::Label::new(Some("Starts at:"));
        label.add_css_class("dim-label");
        let entry = gtk::Entry::new();
        entry.set_hexpand(true);
        entry.set_input_purpose(gtk::InputPurpose::Number);
        let delete = gtk::Button::from_icon_name("user-trash-symbolic");
        delete.add_css_class("flat");
        line.append(&swatch);
        line.append(&label);
        line.append(&entry);
        line.append(&delete);
        container.append(&line);

        let Some(start) = segment.start else {
            // The first segment starts at the foot of the scale, which is a setting of the dial, so it is
            // shown and not edited. Its bin is there, unseen, to keep the lines the same.
            entry.set_text(&format!("{}", scale.low));
            entry.set_sensitive(false);
            entry.set_tooltip_text(Some("The smallest value of the scale"));
            delete.set_sensitive(false);
            delete.set_opacity(0.0);
            continue;
        };
        entry.set_text(&format!("{start}"));
        delete.set_tooltip_text(Some("Remove this threshold"));
        entry.connect_changed({
            let (segments, on_change) = (segments.clone(), on_change.clone());
            move |entry| match entry.text().trim().parse::<f64>().ok().filter(|number| number.is_finite()) {
                Some(number) => {
                    entry.remove_css_class("error");
                    if let Some(segment) = segments.borrow_mut().get_mut(index) {
                        segment.start = Some(number);
                    }
                    save(id, &segments.borrow(), &on_change);
                }
                None => entry.add_css_class("error"),
            }
        });
        // Once the number is settled the segments are put in order, which may move this one.
        let settle = {
            let (segments, refill) = (segments.clone(), refill.clone());
            Rc::new(move || {
                let mut list = segments.borrow_mut();
                let sorted = read_segments(&write_segments(&list));
                if sorted != *list {
                    *list = sorted;
                    drop(list);
                    refill();
                }
            })
        };
        entry.connect_activate({
            let settle = settle.clone();
            move |_| settle()
        });
        let focus = gtk::EventControllerFocus::new();
        focus.connect_leave(move |_| settle());
        entry.add_controller(focus);
        delete.connect_clicked({
            let (segments, on_change, refill) = (segments.clone(), on_change.clone(), refill.clone());
            move |_| {
                segments.borrow_mut().remove(index);
                save(id, &segments.borrow(), &on_change);
                refill();
            }
        });
    }

    let add = gtk::Button::new();
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.set_halign(gtk::Align::Center);
    content.append(&gtk::Image::from_icon_name("list-add-symbolic"));
    content.append(&gtk::Label::new(Some("Add a threshold")));
    add.set_child(Some(&content));
    add.connect_clicked({
        let (segments, on_change, refill) = (segments.clone(), on_change.clone(), refill.clone());
        move |_| {
            let start = {
                let list = segments.borrow();
                new_start(list.last().and_then(|last| last.start), scale)
            };
            segments.borrow_mut().push(Segment { start: Some(start), color: None });
            save(id, &segments.borrow(), &on_change);
            refill();
        }
    });
    container.append(&add);
}

/// Returns where a new segment starts: halfway between the start of the last segment (or the foot
/// of the scale) and the top of the scale, rounded to a few digits.
fn new_start(last: Option<f64>, scale: Scale) -> f64 {
    let from = last.unwrap_or(scale.low).max(scale.low);
    let half = if scale.high > from { (from + scale.high) / 2.0 } else { from + 1.0 };
    (half * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use relm4::gtk::prelude::*;

    #[test]
    fn a_new_segment_starts_halfway_up_the_rest_of_the_scale() {
        let scale = Scale { low: 0.0, high: 100.0 };
        assert_eq!(new_start(None, scale), 50.0);
        assert_eq!(new_start(Some(50.0), scale), 75.0);
        let unit = Scale { low: 0.0, high: 1.0 };
        assert_eq!(new_start(None, unit), 0.5);
        assert_eq!(new_start(Some(0.9), unit), 0.95);
        // Past the top, the library draws nothing of it, but there is still a number to edit.
        assert_eq!(new_start(Some(120.0), scale), 121.0);
    }

    /// Returns the buttons in a widget and what is inside it, first to last.
    fn buttons_in(widget: &gtk::Widget, found: &mut Vec<gtk::Button>) {
        if let Ok(button) = widget.clone().downcast::<gtk::Button>() {
            found.push(button);
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            buttons_in(&current, found);
            child = current.next_sibling();
        }
    }

    fn colour_rows_in(widget: &gtk::Widget) -> usize {
        let mut count = usize::from(widget.is::<gtk::ColorDialogButton>());
        let mut child = widget.first_child();
        while let Some(current) = child {
            count += colour_rows_in(&current);
            child = current.next_sibling();
        }
        count
    }

    #[relm4::gtk::test]
    fn thresholds_are_added_and_removed_and_each_change_is_saved() {
        adw::init().unwrap();
        let saved: Rc<RefCell<Vec<Option<Value>>>> = Rc::default();
        let on_change: OnStyleChange = {
            let saved = saved.clone();
            Rc::new(move |_, value| saved.borrow_mut().push(value))
        };
        let look = Look::of(&crate::state::ChartObjectV1::default());
        let editor = segments_editor("gauge.segments", None, &Default::default(), on_change, &look);
        let pump = || while gtk::glib::MainContext::default().iteration(false) {};
        let buttons = |editor: &gtk::Widget| {
            let mut found = Vec::new();
            buttons_in(editor, &mut found);
            found
        };
        assert_eq!(colour_rows_in(&editor), 1, "a scale of one colour to begin with");
        let found = buttons(&editor);
        found.last().expect("the button that adds a threshold").emit_clicked();
        pump();
        let saved_now = saved.borrow().last().cloned().flatten().expect("the list is saved");
        assert_eq!(saved_now, serde_json::json!([{}, {"at": 50.0}]));
        assert_eq!(colour_rows_in(&editor), 2);
        // Another goes halfway up the rest of the scale.
        buttons(&editor).last().unwrap().emit_clicked();
        pump();
        assert_eq!(saved.borrow().last().cloned().flatten().unwrap(), serde_json::json!([{}, {"at": 50.0}, {"at": 75.0}]));
        assert_eq!(colour_rows_in(&editor), 3);
        // Removing the first threshold leaves the other, and removing it too leaves nothing to save.
        let remove = |editor: &gtk::Widget| buttons(editor).into_iter().find(|button| button.tooltip_text().as_deref() == Some("Remove this threshold")).unwrap();
        remove(&editor).emit_clicked();
        pump();
        assert_eq!(saved.borrow().last().cloned().flatten().unwrap(), serde_json::json!([{}, {"at": 75.0}]));
        remove(&editor).emit_clicked();
        pump();
        assert_eq!(saved.borrow().last().cloned().unwrap(), None);
        assert_eq!(colour_rows_in(&editor), 1);
    }

    /// Shows the list in a window and saves a picture of the screen when `AKHSIA_SEGMENTS_SHOT` names a file.
    #[relm4::gtk::test]
    fn shows_the_list_for_inspection() {
        let Ok(path) = std::env::var("AKHSIA_SEGMENTS_SHOT") else { return };
        adw::init().unwrap();
        let saved = serde_json::json!([{}, {"at": 0.05}, {"at": 0.2, "color": "#f5c542"}, {"at": 0.5}, {"at": 0.9}]);
        let style = [("gauge.max".to_string(), serde_json::json!(1.0))].into();
        let look = Look::of(&crate::state::ChartObjectV1::default());
        let editor = segments_editor("gauge.segments", Some(&saved), &style, Rc::new(|_, _| {}), &look);
        let group = adw::PreferencesGroup::builder().title("Segments").build();
        group.add(&crate::ui::workspace::page_layout::editor::panel_rows::card_row(&editor));
        let window = gtk::Window::builder().default_width(360).default_height(640).child(&group).build();
        window.present();
        let until = std::time::Instant::now() + std::time::Duration::from_millis(1500);
        while std::time::Instant::now() < until {
            gtk::glib::MainContext::default().iteration(false);
        }
        let _ = std::process::Command::new("import").args(["-window", "root", &path]).status();
    }
}
