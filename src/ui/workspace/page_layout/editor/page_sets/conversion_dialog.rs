//! Confirms page layout measurement conversions before changing units or paper size.

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::confirmation_dialog::{ConfirmationDialog, build_confirmation};
use adw::prelude::*;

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
) -> ConfirmationDialog {
    let body = message.split("\n\n").skip(1).collect::<Vec<_>>().join("\n\n");
    build_confirmation(Some(parent), &format!("Convert the page layout to {new_unit_system}?"),
        &body, "Convert", false, on_convert, on_keep_current)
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
    use std::{cell::Cell, rc::Rc};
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
        adw::init().unwrap();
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
            assert_eq!(dialog.alert.heading().as_deref(), Some("Convert the page layout to Metric?"));
            assert_eq!(dialog.alert.default_response().as_deref(), Some("cancel"));
            if confirm {
                let convert = crate::ui::confirmation_dialog::response_button(&dialog.window, "Convert");
                assert_eq!(convert.label().as_deref(), Some("Convert"));
                convert.emit_clicked();
            } else {
                crate::ui::confirmation_dialog::response_button(&dialog.window, "Cancel").emit_clicked();
            }
            assert_eq!(conversions.get(), u32::from(confirm));
            assert_eq!(cancellations.get(), u32::from(!confirm));
            assert!(!dialog.window.is_visible());
        }
    }
}
