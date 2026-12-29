//! The styles of the assistant's windows.

use relm4::gtk;
use relm4::gtk::gdk;

const CSS: &str = "
.assistant-highlight { background-color: alpha(@accent_bg_color, 0.28); }
.ai-light { min-width: 10px; min-height: 10px; border-radius: 5px; }
.ai-light.unknown { background-color: #b8b8b8; }
.ai-light.good { background-color: #2ec27e; }
.ai-light.warning { background-color: #ff9800; }
.ai-light.problem { background-color: #e01b24; }
.ai-pill { border-radius: 999px; padding: 2px 10px; font-size: 85%; background-color: alpha(currentColor, 0.08); }
.ai-panel { border-left: 1px solid alpha(currentColor, 0.15); }
.ai-user { padding: 8px 12px; border-radius: 12px; background-color: alpha(@accent_bg_color, 0.16); }
.ai-queued { padding: 6px 6px 8px 12px; border-radius: 12px; border: 1px dashed alpha(currentColor, 0.4); background-color: alpha(@accent_bg_color, 0.08); }
.ai-thinking { opacity: 0.65; font-style: italic; }
.ai-quote { border-left: 3px solid alpha(currentColor, 0.25); padding-left: 8px; opacity: 0.85; }
.ai-code { padding: 6px 8px; border-radius: 8px; background-color: alpha(currentColor, 0.06); }
.ai-copy { min-width: 22px; min-height: 22px; padding: 2px; opacity: 0.6; }
.ai-copy:hover { opacity: 1; }
.ai-tool-pill { border-radius: 999px; padding: 2px 10px; font-size: 90%; min-height: 24px; }
.ai-tool-pill.approved { background-color: alpha(#2ec27e, 0.22); }
.ai-tool-pill.rejected { background-color: alpha(#e01b24, 0.2); }
.ai-tool-pill.failed { background-color: alpha(#ff9800, 0.24); }
.ai-tool-pill.approved:hover { background-color: alpha(#2ec27e, 0.32); }
.ai-tool-pill.rejected:hover { background-color: alpha(#e01b24, 0.3); }
.ai-tool-pill.failed:hover { background-color: alpha(#ff9800, 0.34); }
.ai-tool-card { padding: 10px; border: 1px solid alpha(currentColor, 0.18); }
.ai-tool-card.approved { background-color: alpha(#2ec27e, 0.18); }
.ai-tool-card.rejected { background-color: alpha(#e01b24, 0.15); }
.ai-tool-card.failed { background-color: alpha(#ff9800, 0.18); }
.ai-tool-text { font-size: 90%; }
button.ai-link { padding: 0 2px; min-height: 22px; color: @accent_color; text-decoration: underline; font-weight: normal; }
.ai-notice { opacity: 0.65; font-size: 90%; }
.ai-warning { padding: 8px 10px; border-radius: 8px; background-color: alpha(#ff9800, 0.18); }
.ai-error { padding: 8px 10px; border-radius: 8px; background-color: alpha(#e01b24, 0.15); }
dropdown.ai-chooser > button, menubutton.ai-chooser > button { min-height: 22px; padding-top: 1px; padding-bottom: 1px; font-size: 85%; font-weight: normal; }
dropdown.ai-chooser > button { padding-left: 6px; padding-right: 4px; }
menubutton.ai-chooser > button { min-width: 22px; padding-left: 3px; padding-right: 3px; }
.ai-chooser-text { font-size: 85%; }
.ai-input { border-radius: 10px; border: 1px solid alpha(currentColor, 0.2); background-color: @view_bg_color; }
.ai-input textview, .ai-input textview text { background: transparent; }
.ai-choices-box { background-color: @theme_base_color; border: 1px solid alpha(currentColor, 0.14); border-radius: 6px; box-shadow: 0 6px 18px alpha(black, 0.22); padding: 2px; }
.ai-choices row { border-radius: 4px; }
.ai-approval { padding: 12px; }
.ai-permissions { background-color: alpha(currentColor, 0.04); }
.ai-gate { padding: 2px 4px 2px 12px; font-size: 85%; }
button.ai-gate-close { min-width: 20px; min-height: 20px; padding: 0; }
.ai-approval.approved { background-color: alpha(#2ec27e, 0.2); }
.ai-approval.denied { background-color: alpha(#e01b24, 0.17); }
.ai-approval.failed { background-color: alpha(#ff9800, 0.2); }
.ai-approval.expired { background-color: alpha(currentColor, 0.07); }
.ai-diff-line { font-family: monospace; font-size: 90%; padding: 0 4px; }
.ai-diff-line.added { background-color: alpha(#2ec27e, 0.25); }
.ai-diff-line.removed { background-color: alpha(#e01b24, 0.22); }
.ai-diff-line.skipped { opacity: 0.6; }
.ai-mark { min-width: 16px; min-height: 16px; border-radius: 9px; padding: 1px; color: white; }
.ai-mark.add { background-color: #26a269; }
.ai-mark.delete { background-color: #c01c28; }
.ai-mark.modify { background-color: #e66100; }
.ai-jump-fade { background-image: linear-gradient(to top, alpha(@window_bg_color, 0.97) 0%, alpha(@window_bg_color, 0.7) 40%, alpha(@window_bg_color, 0) 100%); }
button.ai-jump { border-radius: 999px; padding: 4px 16px; min-height: 0; background-image: none; background-color: @card_bg_color; box-shadow: 0 2px 8px alpha(black, 0.22); animation: ai-jump-pulse 2.4s ease-in-out infinite; }
@keyframes ai-jump-pulse {
  0%, 100% { background-color: @card_bg_color; }
  50% { background-color: shade(@card_bg_color, 0.9); }
}
button.ai-jump.ai-jump-prompt { background-color: #ff9800; color: #1e1e1e; animation: ai-jump-pulse-prompt 2.4s ease-in-out infinite; }
button.ai-jump.ai-jump-error { background-color: #e01b24; color: white; animation: ai-jump-pulse-error 2.4s ease-in-out infinite; }
@keyframes ai-jump-pulse-prompt {
  0%, 100% { background-color: #ff9800; }
  50% { background-color: shade(#ff9800, 0.9); }
}
@keyframes ai-jump-pulse-error {
  0%, 100% { background-color: #e01b24; }
  50% { background-color: shade(#e01b24, 0.9); }
}
.ai-copied { padding: 4px 14px; border-radius: 999px; font-size: 90%; font-weight: bold; color: @window_fg_color; background-color: mix(@window_bg_color, @success_bg_color, 0.35); border: 1px solid alpha(@success_bg_color, 0.8); box-shadow: 0 2px 8px alpha(black, 0.22); }
/* The same for what GTK selects in a paragraph and what the chat selects across them. */
.ai-text > selection { background-color: alpha(@accent_bg_color, 0.35); color: inherit; }
.ai-selection { color: alpha(@accent_bg_color, 0.35); }
.ai-typing { padding: 10px 12px 8px 12px; border-radius: 14px 14px 14px 4px; background-color: alpha(currentColor, 0.09); }
@keyframes ai-bounce {
  0%, 60%, 100% { transform: translateY(0); opacity: 0.35; }
  30% { transform: translateY(-4px); opacity: 0.9; }
}
.ai-dot { min-width: 7px; min-height: 7px; border-radius: 4px; background-color: currentColor; animation: ai-bounce 1.2s ease-in-out infinite; }
.ai-dot.second { animation-delay: 0.15s; }
.ai-dot.third { animation-delay: 0.3s; }
.ai-drop-hint { margin: 6px; border-radius: 12px; border: 2px dashed alpha(@accent_bg_color, 0.7); }
.ai-drop-hint.ai-drop-full { border-color: alpha(#f66151, 0.9); }
.ai-drop-label { font-weight: bold; padding: 12px; }
/* A card clips its picture to its rounded corners. The corner region with the remove button is white and rounded only at its bottom left. */
.ai-card { overflow: hidden; }
.ai-card-corner { background-color: rgba(255, 255, 255, 0.7); border-bottom-left-radius: 8px; padding: 2px; }
";

/// Adds the styles to the display, once.
pub(crate) fn install() {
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
