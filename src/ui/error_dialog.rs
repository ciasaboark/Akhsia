use std::sync::OnceLock;

use relm4::gtk;

/// CSS class applied to shared opaque error-dialog roots.
pub(crate) const ERROR_DIALOG_STYLE_CLASS: &str = "akhsia-error-dialog";

/// Installs the shared opaque background used by simple error dialogs.
pub(crate) fn install_error_dialog_css(display: &gtk::gdk::Display) {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        let provider = gtk::CssProvider::new();
        provider.load_from_data(
            "
            .akhsia-error-dialog {
                background-color: @theme_bg_color;
            }
            ",
        );
        gtk::style_context_add_provider_for_display(
            display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
}
