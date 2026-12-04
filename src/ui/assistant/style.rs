//! The styles of the assistant's windows.

use relm4::gtk;
use relm4::gtk::gdk;

const CSS: &str = "
.ai-light { min-width: 10px; min-height: 10px; border-radius: 5px; }
.ai-light.unknown { background-color: #b8b8b8; }
.ai-light.good { background-color: #2ec27e; }
.ai-light.warning { background-color: #ff9800; }
.ai-light.problem { background-color: #e01b24; }
.ai-pill { border-radius: 999px; padding: 2px 10px; font-size: 85%; background-color: alpha(currentColor, 0.08); }
";

/// Adds the styles to the display, once.
pub(super) fn install() {
    thread_local! {
        static INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if INSTALLED.with(|installed| installed.get()) {
        return;
    }
    let Some(display) = gdk::Display::default() else { return };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    INSTALLED.with(|installed| installed.set(true));
}
