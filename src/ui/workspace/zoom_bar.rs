//! Zoom controls shared by the table layout and the page set viewer.
//!
//! `(zoom out | zoom in) (100% | fit | custom)`: the first group steps the zoom, and the second
//! acts like exclusive toggles. Choosing one switches the others off, and so does zooming by any
//! other means (Ctrl + wheel, a pinch, the keys), which the owner reports with `set_mode`.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

/// How the current zoom came about, which decides what the toggles show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZoomMode {
    /// The original size, 100%.
    Actual,
    /// Sized to the available space, and kept that way as the window changes.
    Fit,
    /// A level typed into the custom zoom prompt.
    Custom,
    /// Zoomed in steps, by wheel or by pinch; none of the toggles is on.
    Manual,
}

/// What each control does; the owner decides.
pub(crate) struct ZoomActions {
    pub(crate) zoom_in: Rc<dyn Fn()>,
    pub(crate) zoom_out: Rc<dyn Fn()>,
    pub(crate) actual: Rc<dyn Fn()>,
    pub(crate) fit: Rc<dyn Fn()>,
    /// Applies a zoom level typed into the custom zoom popover, as a percentage.
    pub(crate) custom: Rc<dyn Fn(f64)>,
    /// The zoom level now showing, as a percentage; the popover starts from it.
    pub(crate) current_percent: Rc<dyn Fn() -> f64>,
    /// The lowest and highest percentage the popover accepts.
    pub(crate) range: (f64, f64),
    /// What the fit button does here, for its tooltip.
    pub(crate) fit_tooltip: &'static str,
}

/// The zoom controls as one widget.
pub(crate) struct ZoomBar {
    root: gtk::Box,
    actual: gtk::ToggleButton,
    fit: gtk::ToggleButton,
    custom: gtk::ToggleButton,
    /// Asks for a zoom level; anchored to the custom button.
    popover: gtk::Popover,
    entry: gtk::Entry,
    /// Set while the popover is open once a level was applied, so closing it is not a cancel.
    applied: Cell<bool>,
    mode: Cell<ZoomMode>,
    /// Set while the toggles are being brought in line with the mode, so that does not count as
    /// the user choosing one.
    syncing: Cell<bool>,
}

impl ZoomBar {
    pub(crate) fn new(actions: ZoomActions, mode: ZoomMode) -> Rc<Self> {
        let zoom_out = gtk::Button::from_icon_name("zoom-out-symbolic");
        zoom_out.set_tooltip_text(Some("Zoom out"));
        let zoom_in = gtk::Button::from_icon_name("zoom-in-symbolic");
        zoom_in.set_tooltip_text(Some("Zoom in"));
        let steps = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        steps.add_css_class("linked");
        steps.append(&zoom_out);
        steps.append(&zoom_in);

        let actual = gtk::ToggleButton::new();
        actual.set_icon_name("zoom-100-symbolic");
        actual.set_tooltip_text(Some("Zoom to the original size"));
        let fit = gtk::ToggleButton::new();
        fit.set_icon_name("zoom-fit-symbolic");
        fit.set_tooltip_text(Some(actions.fit_tooltip));
        let custom = gtk::ToggleButton::new();
        custom.set_icon_name("zoom-custom-symbolic");
        custom.set_tooltip_text(Some("Enter a zoom level"));
        let levels = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        levels.add_css_class("linked");
        levels.append(&actual);
        levels.append(&fit);
        levels.append(&custom);

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        root.append(&steps);
        root.append(&levels);

        let (popover, entry, apply) = build_custom_popover(&custom, actions.range);
        let bar = Rc::new(Self {
            root,
            actual,
            fit,
            custom,
            popover,
            entry,
            applied: Cell::new(false),
            mode: Cell::new(mode),
            syncing: Cell::new(false),
        });
        bar.set_mode(mode);
        {
            let (weak, apply_level, range) = (Rc::downgrade(&bar), actions.custom.clone(), actions.range);
            let submit = move || {
                let Some(bar) = weak.upgrade() else { return };
                match parse_zoom_percent(&bar.entry.text(), range.0, range.1) {
                    Some(percent) => {
                        bar.applied.set(true);
                        bar.popover.popdown();
                        bar.set_mode(ZoomMode::Custom);
                        apply_level(percent);
                    }
                    None => bar.entry.add_css_class("error"),
                }
            };
            let submit = Rc::new(submit);
            {
                let submit = submit.clone();
                apply.connect_clicked(move |_| submit());
            }
            let submit = submit.clone();
            bar.entry.connect_activate(move |_| submit());
        }
        {
            // Dismissing the popover without applying puts the previous toggle back.
            let weak = Rc::downgrade(&bar);
            bar.popover.connect_closed(move |_| {
                let Some(bar) = weak.upgrade() else { return };
                if !bar.applied.replace(false) {
                    bar.set_mode(bar.mode.get());
                }
            });
        }

        {
            let action = actions.zoom_in;
            zoom_in.connect_clicked(move |_| action());
        }
        {
            let action = actions.zoom_out;
            zoom_out.connect_clicked(move |_| action());
        }
        {
            let weak = Rc::downgrade(&bar);
            let current = actions.current_percent;
            bar.custom.connect_toggled(move |button| {
                let Some(bar) = weak.upgrade() else { return };
                if bar.syncing.get() {
                    return;
                }
                if !button.is_active() {
                    // Clicking the one that is on keeps it on, and asks again.
                    bar.set_mode(bar.mode.get());
                    if bar.mode.get() != ZoomMode::Custom {
                        return;
                    }
                }
                bar.entry.set_text(&format!("{:.0}", current()));
                bar.entry.remove_css_class("error");
                bar.applied.set(false);
                bar.popover.popup();
                bar.entry.grab_focus();
                bar.entry.select_region(0, -1);
            });
        }
        for (button, action) in [
            (bar.actual.clone(), actions.actual),
            (bar.fit.clone(), actions.fit),
        ] {
            let bar = Rc::downgrade(&bar);
            button.connect_toggled(move |button| {
                let Some(bar) = bar.upgrade() else { return };
                if bar.syncing.get() {
                    return;
                }
                if !button.is_active() {
                    // Clicking the one that is on does not turn it off; another choice does. It is applied again, as
                    // what is in view may have another size than what was fitted before.
                    bar.set_mode(bar.mode.get());
                }
                action();
            });
        }
        bar
    }

    pub(crate) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Shows which toggle matches the mode; `Manual` switches all of them off.
    pub(crate) fn set_mode(&self, mode: ZoomMode) {
        self.mode.set(mode);
        self.syncing.set(true);
        self.actual.set_active(mode == ZoomMode::Actual);
        self.fit.set_active(mode == ZoomMode::Fit);
        self.custom.set_active(mode == ZoomMode::Custom);
        self.syncing.set(false);
    }

    pub(crate) fn mode(&self) -> ZoomMode {
        self.mode.get()
    }
}

/// Builds the popover for the custom zoom level: a title, the level with its percent sign, and an
/// Apply button. Returns it with the entry and the Apply button.
fn build_custom_popover(anchor: &gtk::ToggleButton, (min, max): (f64, f64)) -> (gtk::Popover, gtk::Entry, gtk::Button) {
    let popover = gtk::Popover::new();
    popover.set_parent(anchor);
    // A popover must leave its parent before the parent is finalized.
    {
        let popover = popover.clone();
        anchor.connect_destroy(move |_| popover.unparent());
    }
    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let title = gtk::Label::new(Some("Custom Zoom"));
    title.add_css_class("heading");
    let entry = gtk::Entry::new();
    entry.set_width_chars(6);
    entry.set_max_width_chars(6);
    gtk::prelude::EntryExt::set_alignment(&entry, 1.0);
    entry.set_input_purpose(gtk::InputPurpose::Digits);
    entry.set_tooltip_text(Some(&format!("A zoom level between {min:.0}% and {max:.0}%")));
    let level = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    level.set_halign(gtk::Align::Center);
    level.append(&entry);
    level.append(&gtk::Label::new(Some("%")));
    let apply = gtk::Button::with_label("Apply");
    apply.add_css_class("suggested-action");
    apply.set_halign(gtk::Align::Center);
    entry.connect_changed(|entry| entry.remove_css_class("error"));
    content.append(&title);
    content.append(&level);
    content.append(&apply);
    popover.set_child(Some(&content));
    (popover, entry, apply)
}

/// Parses what was typed into the custom zoom prompt as a percentage, accepting a trailing `%`.
pub(crate) fn parse_zoom_percent(text: &str, min: f64, max: f64) -> Option<f64> {
    let value: f64 = text.trim().trim_end_matches('%').trim().parse().ok()?;
    (value.is_finite() && value >= min && value <= max).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::parse_zoom_percent;

    #[test]
    fn typed_zoom_levels_are_parsed_and_limited() {
        assert_eq!(parse_zoom_percent("150", 5.0, 500.0), Some(150.0));
        assert_eq!(parse_zoom_percent(" 75 % ", 5.0, 500.0), Some(75.0));
        assert_eq!(parse_zoom_percent("2", 5.0, 500.0), None);
        assert_eq!(parse_zoom_percent("900%", 5.0, 500.0), None);
        assert_eq!(parse_zoom_percent("abc", 5.0, 500.0), None);
        assert_eq!(parse_zoom_percent("", 5.0, 500.0), None);
    }
}
