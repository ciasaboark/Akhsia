use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

/// Builds the warning text shown before converting a page layout to a different page size.
pub(crate) fn page_size_conversion_warning_text(
    current_unit_system: &str,
    new_page_size: &str,
    new_unit_system: &str,
) -> String {
    format!(
        "This page is currently using {current_unit_system} as the unit system. The {new_page_size} page size is typically used with the {new_unit_system} unit system.\n\nDo you want to convert the page layout to {new_unit_system}? Note, there may be small rounding errors in the layout after conversion."
    )
}

/// Builds the warning text shown before changing the unit system for one page layout.
pub(crate) fn unit_system_conversion_warning_text(
    current_page_size: &str,
    current_page_unit_system: &str,
    new_unit_system: &str,
) -> String {
    format!(
        "This page is currently using the {current_page_size} page size. This page size is typically used with the {current_page_unit_system} unit system.\n\nDo you want to convert the page layout to {new_unit_system}? Note, there may be small rounding errors in the layout after conversion."
    )
}

/// Shows the warning dialog used when a page size change implies a different unit system.
pub(crate) fn show_page_size_conversion_warning<W: IsA<gtk::Widget>>(
    source_widget: &W,
    current_unit_system: &str,
    new_page_size: &str,
    new_unit_system: &str,
    on_convert: impl Fn() + 'static,
    on_keep_current: impl Fn() + 'static,
) {
    let Some(parent) = source_widget
        .root()
        .and_then(|root| root.downcast::<gtk::Window>().ok())
    else {
        on_keep_current();
        return;
    };

    let dialog = build_warning_window(&parent, "Convert Page Layout");

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let message = gtk::Label::new(Some(&page_size_conversion_warning_text(
        current_unit_system,
        new_page_size,
        new_unit_system,
    )));
    message.set_xalign(0.0);
    message.set_wrap(true);
    root.append(&message);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    footer.append(&spacer);

    let cancel_button = gtk::Button::with_label("Cancel");
    let keep_current_button = gtk::Button::with_label("Keep Current");
    let convert_button = gtk::Button::with_label("Convert");
    convert_button.add_css_class("suggested-action");
    convert_button.set_receives_default(true);

    let dialog_for_cancel = dialog.clone();
    cancel_button.connect_clicked(move |_| {
        dialog_for_cancel.close();
    });

    let dialog_for_keep_current = dialog.clone();
    let on_keep_current = Rc::new(on_keep_current);
    let on_keep_current_for_button = on_keep_current.clone();
    keep_current_button.connect_clicked(move |_| {
        on_keep_current_for_button();
        dialog_for_keep_current.close();
    });

    let dialog_for_convert = dialog.clone();
    let on_convert = Rc::new(on_convert);
    let on_convert_for_button = on_convert.clone();
    convert_button.connect_clicked(move |_| {
        on_convert_for_button();
        dialog_for_convert.close();
    });

    footer.append(&cancel_button);
    footer.append(&keep_current_button);
    footer.append(&convert_button);
    root.append(&footer);
    dialog.set_child(Some(&root));
    dialog.set_default_widget(Some(&convert_button));
    dialog.present();
}

/// Shows the warning dialog used when a page layout's unit system is changed directly.
pub(crate) fn show_unit_system_conversion_warning<W: IsA<gtk::Widget>>(
    source_widget: &W,
    current_page_size: &str,
    current_page_unit_system: &str,
    new_unit_system: &str,
    on_convert: impl Fn() + 'static,
    on_keep_current: impl Fn() + 'static,
) {
    let Some(parent) = source_widget
        .root()
        .and_then(|root| root.downcast::<gtk::Window>().ok())
    else {
        on_keep_current();
        return;
    };

    let dialog = build_warning_window(&parent, "Convert Page Layout");

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let message = gtk::Label::new(Some(&unit_system_conversion_warning_text(
        current_page_size,
        current_page_unit_system,
        new_unit_system,
    )));
    message.set_xalign(0.0);
    message.set_wrap(true);
    root.append(&message);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    footer.append(&spacer);

    let cancel_button = gtk::Button::with_label("Cancel");
    let convert_button = gtk::Button::with_label("Convert");
    let keep_current_button = gtk::Button::with_label("Keep Current");
    keep_current_button.add_css_class("suggested-action");
    keep_current_button.set_receives_default(true);

    let dialog_for_cancel = dialog.clone();
    cancel_button.connect_clicked(move |_| {
        dialog_for_cancel.close();
    });

    let dialog_for_convert = dialog.clone();
    let on_convert = Rc::new(on_convert);
    let on_convert_for_button = on_convert.clone();
    convert_button.connect_clicked(move |_| {
        on_convert_for_button();
        dialog_for_convert.close();
    });

    let dialog_for_keep_current = dialog.clone();
    let on_keep_current = Rc::new(on_keep_current);
    let on_keep_current_for_button = on_keep_current.clone();
    keep_current_button.connect_clicked(move |_| {
        on_keep_current_for_button();
        dialog_for_keep_current.close();
    });

    footer.append(&cancel_button);
    footer.append(&convert_button);
    footer.append(&keep_current_button);
    root.append(&footer);
    dialog.set_child(Some(&root));
    dialog.set_default_widget(Some(&keep_current_button));
    dialog.present();
}

/// Builds one simple modal warning window with standard sizing.
fn build_warning_window(parent: &gtk::Window, title: &str) -> gtk::Window {
    let dialog = gtk::Window::builder()
        .application(&relm4::main_application())
        .title(title)
        .default_width(560)
        .default_height(220)
        .modal(true)
        .transient_for(parent)
        .build();

    dialog
}

#[cfg(test)]
mod tests {
    use super::{page_size_conversion_warning_text, unit_system_conversion_warning_text};

    /// Verifies the page-size warning text keeps the requested calm wording intact.
    #[test]
    fn page_size_conversion_warning_text_includes_units_and_primary_convert_copy() {
        let message = page_size_conversion_warning_text("US Customary System", "A4", "Metric");
        assert!(
            message
                .contains("This page is currently using US Customary System as the unit system."),
            "The warning must describe the current unit system in plain language."
        );
        assert!(
            message.contains("The A4 page size is typically used with the Metric unit system."),
            "The warning must explain why the selected page size and unit system are mismatched."
        );
        assert!(
            message.contains("Do you want to convert the page layout to Metric?"),
            "The primary action text must clearly say that the layout will be converted."
        );
        assert!(
            message.contains("there may be small rounding errors in the layout after conversion"),
            "The warning should mention that conversion may introduce minor rounding differences."
        );
    }

    /// Verifies the unit-system warning text keeps the requested calm wording intact.
    #[test]
    fn unit_system_conversion_warning_text_includes_page_size_and_keep_current_copy() {
        let message =
            unit_system_conversion_warning_text("US Letter", "US Customary System", "Metric");
        assert!(
            message.contains("This page is currently using the US Letter page size."),
            "The warning must name the current page size in plain language."
        );
        assert!(
            message.contains(
                "This page size is typically used with the US Customary System unit system."
            ),
            "The warning must explain why the current page size normally matches the existing unit system."
        );
        assert!(
            message.contains("Do you want to convert the page layout to Metric?"),
            "The warning must describe the requested unit-system change."
        );
        assert!(
            message.contains("there may be small rounding errors in the layout after conversion"),
            "The warning should mention the small precision risk without sounding alarming."
        );
    }
}
