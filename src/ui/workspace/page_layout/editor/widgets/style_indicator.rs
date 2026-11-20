//! The marker beside the title of a setting that the user has changed at this part of the chart.
//!
//! It is a small dot in the accent colour of the theme. While the pointer is over the row, or focus is
//! anywhere in it, the dot becomes an undo icon, and pressing it takes the user's value away so the
//! setting goes back to what it inherits. A setting with no value of its own has an invisible marker,
//! which keeps its place so that titles do not move when a value is set. The marker is a plain icon
//! button, with no border or raised look, and can be reached with the keyboard when it has something to undo.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

/// The width of the space the marker takes, in pixels, and its height, which is what there is to press.
const SLOT_WIDTH: i32 = 16;
const SLOT_HEIGHT: i32 = 24;
/// The size of the dot and of the undo icon, in pixels.
const DOT_SIZE: i32 = 8;
const UNDO_SIZE: i32 = 14;

/// Adds the styles of the marker to the display, once.
pub(crate) fn install_css() {
    thread_local! {
        static INSTALLED: Cell<bool> = const { Cell::new(false) };
    }
    if INSTALLED.with(|installed| installed.replace(true)) {
        return;
    }
    let Some(display) = gtk::gdk::Display::default() else { return };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        "
        button.akh-style-indicator {
            padding: 0;
            min-width: 16px;
            min-height: 24px;
            border: none;
            box-shadow: none;
            background: none;
        }
        button.akh-style-indicator.akh-set image {
            color: @accent_bg_color;
        }
        button.akh-style-indicator.akh-undo image {
            color: inherit;
        }
        row.akh-status-row label.subtitle {
            opacity: 1;
        }
        row.akh-status-row box.header {
            border-spacing: 4px;
        }
        /* libadwaita pads and spaces the contents of a row through a selector that no longer matches once the
           contents are in a box of ours, so the same is given here. */
        .akh-info-header {
            padding: 0 12px;
            border-spacing: 4px;
            min-height: 38px;
        }
        ",
    );
    gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
}

/// The marker of one setting.
#[derive(Clone)]
pub(crate) struct StyleIndicator {
    button: gtk::Button,
    image: gtk::Image,
    own: Rc<Cell<bool>>,
    near: Rc<Cell<bool>>,
}

impl StyleIndicator {
    /// Builds the marker for a setting. `own` is whether the part has a value of its own; `undo_tooltip`
    /// says what pressing the marker does; `on_reset` runs when it is pressed.
    pub(crate) fn new(own: bool, undo_tooltip: &str, on_reset: impl Fn() + 'static) -> Self {
        install_css();
        let image = gtk::Image::new();
        let button = gtk::Button::new();
        button.set_child(Some(&image));
        button.add_css_class("flat");
        button.add_css_class("akh-style-indicator");
        button.set_valign(gtk::Align::Center);
        button.set_size_request(SLOT_WIDTH, SLOT_HEIGHT);
        button.set_tooltip_text(Some(undo_tooltip));
        button.connect_clicked(move |_| on_reset());
        let indicator = Self { button, image, own: Rc::new(Cell::new(own)), near: Rc::new(Cell::new(false)) };
        indicator.refresh();
        indicator
    }

    /// The button to put beside the title.
    pub(crate) fn widget(&self) -> &gtk::Button {
        &self.button
    }

    /// Tells the marker whether the part has a value of its own now.
    pub(crate) fn set_own(&self, own: bool) {
        self.own.set(own);
        self.refresh();
    }

    /// Makes the marker an undo button while the pointer is over `row` or focus is inside it.
    pub(crate) fn watch(&self, row: &impl IsA<gtk::Widget>) {
        let motion = gtk::EventControllerMotion::new();
        motion.connect_enter({
            let this = self.clone();
            move |_, _, _| this.set_near(true)
        });
        motion.connect_leave({
            let this = self.clone();
            move |_| this.set_near(false)
        });
        row.add_controller(motion);
        let focus = gtk::EventControllerFocus::new();
        focus.connect_contains_focus_notify({
            let this = self.clone();
            move |controller| this.set_near(controller.contains_focus())
        });
        row.add_controller(focus);
    }

    fn set_near(&self, near: bool) {
        self.near.set(near);
        self.refresh();
    }

    /// Shows the dot, the undo icon or nothing, as the state calls for.
    fn refresh(&self) {
        let own = self.own.get();
        let undo = own && self.near.get();
        self.button.set_opacity(if own { 1.0 } else { 0.0 });
        self.button.set_sensitive(own);
        self.button.set_focusable(own);
        self.button.remove_css_class("akh-set");
        self.button.remove_css_class("akh-undo");
        if undo {
            self.button.add_css_class("akh-undo");
            self.image.set_icon_name(Some("edit-undo-symbolic"));
            self.image.set_pixel_size(UNDO_SIZE);
        } else {
            self.button.add_css_class("akh-set");
            self.image.set_icon_name(Some("media-record-symbolic"));
            self.image.set_pixel_size(DOT_SIZE);
        }
    }

    /// Whether the marker shows the undo icon, for tests.
    #[cfg(test)]
    fn shows_undo(&self) -> bool {
        self.button.has_css_class("akh-undo")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[relm4::gtk::test]
    fn the_marker_is_hidden_without_a_value_a_dot_with_one_and_undo_when_near() {
        adw::init().unwrap();
        let pressed = Rc::new(Cell::new(0));
        let sink = pressed.clone();
        let indicator = StyleIndicator::new(false, "Reset", move || sink.set(sink.get() + 1));
        assert_eq!(indicator.widget().opacity(), 0.0, "nothing to undo, so nothing shown");
        assert!(!indicator.widget().is_sensitive() && !indicator.widget().is_focusable());
        indicator.set_own(true);
        assert_eq!(indicator.widget().opacity(), 1.0);
        assert!(indicator.widget().is_focusable(), "can be reached with the keyboard");
        assert!(!indicator.shows_undo());
        indicator.set_near(true);
        assert!(indicator.shows_undo());
        indicator.widget().emit_clicked();
        assert_eq!(pressed.get(), 1);
        indicator.set_near(false);
        assert!(!indicator.shows_undo());
        indicator.set_own(false);
        indicator.set_near(true);
        assert!(!indicator.shows_undo(), "with no value there is nothing to undo");
    }
}
