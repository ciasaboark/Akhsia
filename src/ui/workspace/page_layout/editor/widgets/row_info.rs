//! The block under a libadwaita settings row that holds the hint of the setting and the line that says where
//! its value comes from.
//!
//! The block spans the width of the row, so a long hint wraps late, and it slides in and out when the line
//! appears or goes. libadwaita's rows have no place for it, so the row's own contents are put in a box with
//! the block under them. Only the public child of the row is used.

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

/// How long the block takes to slide, in milliseconds.
const SLIDE_MS: u32 = 150;
/// How far in from the left edge the block starts, so that its text lines up under the title: the row's own
/// padding, the marker, and the little space after it.
const INDENT: i32 = 32;

/// The block under a row.
#[derive(Clone)]
pub(crate) struct RowInfo {
    revealer: gtk::Revealer,
    hint: gtk::Label,
    status: gtk::Label,
    hint_text: Rc<str>,
}

impl RowInfo {
    /// Puts a block under the contents of `row`, showing `hint` and `status`. Returns `None`, and leaves the
    /// row as it was, when the row has no contents to put it under.
    pub(crate) fn attach(row: &impl IsA<gtk::ListBoxRow>, hint: &str, status: Option<&str>) -> Option<Self> {
        let row = row.upcast_ref::<gtk::ListBoxRow>();
        let contents = row.child()?;
        let label = || {
            let label = gtk::Label::new(None);
            label.set_xalign(0.0);
            label.set_wrap(true);
            label.add_css_class("caption");
            label
        };
        let (hint_label, status_label) = (label(), label());
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
        lines.set_margin_start(INDENT);
        lines.set_margin_end(12);
        lines.set_margin_bottom(8);
        lines.append(&hint_label);
        lines.append(&status_label);
        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
        revealer.set_transition_duration(SLIDE_MS);
        revealer.set_child(Some(&lines));
        super::style_indicator::install_css();
        contents.add_css_class("akh-info-header");
        row.set_child(None::<&gtk::Widget>);
        let wrapper = gtk::Box::new(gtk::Orientation::Vertical, 0);
        wrapper.append(&contents);
        wrapper.append(&revealer);
        row.set_child(Some(&wrapper));
        let info = Self { revealer, hint: hint_label, status: status_label, hint_text: Rc::from(hint) };
        info.set_status(status);
        Some(info)
    }

    /// Shows the line that says where the value comes from, or takes it away with the block if the hint is
    /// empty too.
    pub(crate) fn set_status(&self, status: Option<&str>) {
        self.hint.set_label(&self.hint_text);
        self.hint.set_visible(!self.hint_text.is_empty());
        self.status.set_label(status.unwrap_or_default());
        self.status.set_visible(status.is_some_and(|text| !text.is_empty()));
        self.revealer.set_reveal_child(self.hint.is_visible() || self.status.is_visible());
    }

    /// Whether the block is shown, for tests.
    #[cfg(test)]
    fn is_revealed(&self) -> bool {
        self.revealer.reveals_child()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use adw::prelude::*;

    #[relm4::gtk::test]
    fn a_block_goes_under_the_contents_of_a_row_and_shows_what_it_is_given() {
        adw::init().unwrap();
        let row = adw::SpinRow::with_range(0.0, 10.0, 1.0);
        row.set_title("Padding");
        let before = row.child().expect("the row has contents");
        let info = RowInfo::attach(&row, "Space around the chart", Some("Theme default")).expect("the row can take it");
        let wrapper = row.child().unwrap();
        assert!(wrapper.is::<gtk::Box>() && wrapper.first_child().as_ref() == Some(&before), "the contents are first, unchanged");
        assert!(info.is_revealed());
        assert_eq!(info.status.label(), "Theme default");
        info.set_status(None);
        assert!(info.is_revealed(), "the hint is still there");
        let bare = RowInfo::attach(&adw::SpinRow::with_range(0.0, 1.0, 1.0), "", None).unwrap();
        assert!(!bare.is_revealed(), "nothing to say, so nothing shown");
        bare.set_status(Some("Set by Axes"));
        assert!(bare.is_revealed());
    }
}
