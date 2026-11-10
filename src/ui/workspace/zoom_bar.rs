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
    pub(crate) custom: Rc<dyn Fn()>,
}

/// The zoom controls as one widget.
pub(crate) struct ZoomBar {
    root: gtk::Box,
    actual: gtk::ToggleButton,
    fit: gtk::ToggleButton,
    custom: gtk::ToggleButton,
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
        fit.set_tooltip_text(Some("Zoom to fit the available width"));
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

        let bar = Rc::new(Self { root, actual, fit, custom, mode: Cell::new(mode), syncing: Cell::new(false) });
        bar.set_mode(mode);

        {
            let action = actions.zoom_in;
            zoom_in.connect_clicked(move |_| action());
        }
        {
            let action = actions.zoom_out;
            zoom_out.connect_clicked(move |_| action());
        }
        for (button, action) in [
            (bar.actual.clone(), actions.actual),
            (bar.fit.clone(), actions.fit),
            (bar.custom.clone(), actions.custom),
        ] {
            let bar = Rc::downgrade(&bar);
            button.connect_toggled(move |button| {
                let Some(bar) = bar.upgrade() else { return };
                if bar.syncing.get() {
                    return;
                }
                if button.is_active() {
                    action();
                } else {
                    // Clicking the one that is on does not turn it off; another choice does.
                    bar.set_mode(bar.mode.get());
                }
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

/// Parses what was typed into the custom zoom prompt as a percentage, accepting a trailing `%`.
pub(crate) fn parse_zoom_percent(text: &str, min: f64, max: f64) -> Option<f64> {
    let value: f64 = text.trim().trim_end_matches('%').trim().parse().ok()?;
    (value.is_finite() && value >= min && value <= max).then_some(value)
}

/// Shows the custom zoom prompt over `overlay`: an entry for the zoom level with Cancel and Apply.
///
/// `on_apply` gets the percentage; `on_cancel` runs when the prompt is dismissed without one.
pub(crate) fn show_zoom_prompt(
    overlay: &gtk::Overlay,
    current_percent: f64,
    (min, max): (f64, f64),
    on_apply: impl Fn(f64) + 'static,
    on_cancel: impl Fn() + 'static,
) {
    let card = gtk::Frame::new(None);
    card.add_css_class("card");
    card.add_css_class("akh-overlay-card");
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(20);
    content.set_margin_bottom(20);
    content.set_margin_start(20);
    content.set_margin_end(20);
    content.set_width_request(320);

    let title = gtk::Label::new(Some("Custom Zoom"));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    let hint = gtk::Label::new(Some(&format!("Enter a zoom level between {min:.0}% and {max:.0}%.")));
    hint.add_css_class("dimmed");
    hint.set_halign(gtk::Align::Start);
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    let entry = gtk::Entry::new();
    entry.set_text(&format!("{current_percent:.0}%"));
    entry.set_activates_default(false);
    let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
    separator.set_margin_top(4);
    let cancel = gtk::Button::with_label("Cancel");
    let apply = gtk::Button::with_label("Apply");
    apply.add_css_class("suggested-action");
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.append(&cancel);
    buttons.append(&apply);
    content.append(&title);
    content.append(&hint);
    content.append(&entry);
    content.append(&separator);
    content.append(&buttons);
    card.set_child(Some(&content));
    overlay.add_overlay(&card);
    entry.grab_focus();
    entry.select_region(0, -1);

    let finished = Rc::new(Cell::new(false));
    let close = {
        let (overlay, card, finished) = (overlay.clone(), card.clone(), finished.clone());
        Rc::new(move || {
            finished.set(true);
            overlay.remove_overlay(&card);
        })
    };
    let on_cancel = Rc::new(on_cancel);
    let on_apply = Rc::new(on_apply);

    let submit = {
        let (entry, close, finished) = (entry.clone(), close.clone(), finished.clone());
        Rc::new(move || {
            if finished.get() {
                return;
            }
            match parse_zoom_percent(&entry.text(), min, max) {
                Some(percent) => {
                    close();
                    on_apply(percent);
                }
                None => entry.add_css_class("error"),
            }
        })
    };
    let dismiss = {
        let (close, finished) = (close.clone(), finished.clone());
        Rc::new(move || {
            if finished.get() {
                return;
            }
            close();
            on_cancel();
        })
    };
    {
        let submit = submit.clone();
        apply.connect_clicked(move |_| submit());
    }
    {
        let submit = submit.clone();
        entry.connect_activate(move |_| submit());
    }
    entry.connect_changed(|entry| entry.remove_css_class("error"));
    {
        let dismiss = dismiss.clone();
        cancel.connect_clicked(move |_| dismiss());
    }
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            dismiss();
            gtk::glib::Propagation::Stop
        } else {
            gtk::glib::Propagation::Proceed
        }
    });
    card.add_controller(keys);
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
