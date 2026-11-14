//! Confirms page layout measurement conversions before changing units or paper size.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::icon_dialog::{IconDialog, build_icon_dialog, dialog_question, dialog_text};

/// Artwork for measurement conversions.
const CONVERSION_ARTWORK: &[u8] = include_bytes!("../../../../../../assets/units-conversion.png");
/// Explains the small precision risk without implying that conversion is irreversible.
const ROUNDING_WARNING: &str = "Conversion may introduce small rounding differences in the layout.";

/// Builds the warning shown when a new page size normally uses different measurement units.
pub(crate) fn page_size_conversion_warning_text(
    current_unit_system: &str,
    new_page_size: &str,
    new_unit_system: &str,
) -> String {
    format!(
        "Convert the page layout to {new_unit_system}?\n\n{new_page_size} pages typically use {new_unit_system} measurements. This layout currently uses {current_unit_system} measurements.\n\n{ROUNDING_WARNING}"
    )
}

/// Builds the warning shown when the user changes a layout's measurement units directly.
pub(crate) fn unit_system_conversion_warning_text(
    current_page_size: &str,
    current_page_unit_system: &str,
    new_unit_system: &str,
) -> String {
    format!(
        "Convert the page layout to {new_unit_system}?\n\nThis layout uses {current_page_size} paper, which typically uses {current_page_unit_system} measurements.\n\n{ROUNDING_WARNING}"
    )
}

/// Builds the shared conversion confirmation. Every dismissal keeps the current units; only
/// Convert requests conversion. The callbacks run once even if the window is closed again.
fn build_conversion_dialog(
    parent: &gtk::Window,
    new_unit_system: &str,
    message: &str,
    on_convert: impl Fn() + 'static,
    on_keep_current: impl Fn() + 'static,
) -> IconDialog {
    let dialog = build_icon_dialog(Some(parent), "Convert Page Layout", CONVERSION_ARTWORK);
    let question = dialog_question("");
    question.set_markup(&format!(
        "Convert the page layout to <b>{}</b>?",
        gtk::glib::markup_escape_text(new_unit_system),
    ));
    dialog.content.append(&question);
    // The first paragraph is rendered separately so only the destination units are bold.
    for paragraph in message.split("\n\n").skip(1) {
        dialog.content.append(&dialog_text(paragraph));
    }

    let convert = gtk::Button::with_label("Convert");
    convert.add_css_class("suggested-action");
    dialog.actions.append(&convert);
    let converting = Rc::new(Cell::new(false));
    let resolved = Cell::new(false);
    let converting_for_button = converting.clone();
    let window = dialog.window.clone();
    convert.connect_clicked(move |_| {
        converting_for_button.set(true);
        window.close();
    });
    dialog.window.connect_close_request(move |_| {
        if !resolved.replace(true) {
            if converting.get() {
                on_convert();
            } else {
                on_keep_current();
            }
        }
        gtk::glib::Propagation::Proceed
    });
    dialog
}

/// Shows the warning used when a page size change implies a different unit system.
pub(crate) fn show_page_size_conversion_warning<W: IsA<gtk::Widget>>(
    source_widget: &W,
    current_unit_system: &str,
    new_page_size: &str,
    new_unit_system: &str,
    on_convert: impl Fn() + 'static,
    on_keep_current: impl Fn() + 'static,
) {
    let Some(parent) = source_widget.root().and_then(|root| root.downcast::<gtk::Window>().ok())
    else {
        on_keep_current();
        return;
    };
    build_conversion_dialog(
        &parent, new_unit_system,
        &page_size_conversion_warning_text(current_unit_system, new_page_size, new_unit_system),
        on_convert, on_keep_current,
    ).window.present();
}

/// Shows the warning used when a page layout's unit system is changed directly.
pub(crate) fn show_unit_system_conversion_warning<W: IsA<gtk::Widget>>(
    source_widget: &W,
    current_page_size: &str,
    current_page_unit_system: &str,
    new_unit_system: &str,
    on_convert: impl Fn() + 'static,
    on_keep_current: impl Fn() + 'static,
) {
    let Some(parent) = source_widget.root().and_then(|root| root.downcast::<gtk::Window>().ok())
    else {
        on_keep_current();
        return;
    };
    build_conversion_dialog(
        &parent, new_unit_system,
        &unit_system_conversion_warning_text(current_page_size, current_page_unit_system, new_unit_system),
        on_convert, on_keep_current,
    ).window.present();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each trigger needs its own context, but both must explain the destination and rounding risk.
    #[test]
    fn conversion_warning_text_describes_both_triggers() {
        let size = page_size_conversion_warning_text("US Customary System", "A4", "Metric");
        assert!(size.starts_with("Convert the page layout to Metric?"));
        assert!(size.contains("A4 pages typically use Metric measurements."));
        assert!(size.contains("This layout currently uses US Customary System measurements."));
        assert!(size.ends_with(ROUNDING_WARNING));

        let units = unit_system_conversion_warning_text("US Letter", "US Customary System", "Metric");
        assert!(units.starts_with("Convert the page layout to Metric?"));
        assert!(units.contains("This layout uses US Letter paper, which typically uses US Customary System measurements."));
        assert!(units.ends_with(ROUNDING_WARNING));
    }

    /// Cancel must restore the current choice, whereas Convert must invoke only conversion.
    /// Checking both paths protects the selector callbacks that depend on this distinction.
    #[gtk::test]
    fn conversion_requires_confirmation_and_dismissal_keeps_current_units() {
        let parent = gtk::Window::new();
        for confirm in [false, true] {
            let conversions = Rc::new(Cell::new(0));
            let cancellations = Rc::new(Cell::new(0));
            let converted = conversions.clone();
            let kept = cancellations.clone();
            let dialog = build_conversion_dialog(
                &parent, "Metric", &page_size_conversion_warning_text("US Customary System", "A4", "Metric"),
                move || converted.set(converted.get() + 1),
                move || kept.set(kept.get() + 1),
            );
            dialog.window.present();
            assert_eq!(dialog.window.transient_for().as_ref(), Some(&parent));
            let question = dialog.content.first_child().unwrap().downcast::<gtk::Label>().unwrap();
            assert_eq!(question.label(), "Convert the page layout to <b>Metric</b>?");
            if confirm {
                let convert = dialog.actions.first_child().unwrap().downcast::<gtk::Button>().unwrap();
                assert_eq!(convert.label().as_deref(), Some("Convert"));
                convert.emit_clicked();
            } else {
                dialog.cancel.emit_clicked();
            }
            assert_eq!(conversions.get(), u32::from(confirm));
            assert_eq!(cancellations.get(), u32::from(!confirm));
            assert!(!dialog.window.is_visible());
        }
    }
}
