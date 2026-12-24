//! The windows of the optional AI assistant.

mod approval_card;
mod audit_window;
mod changes;
mod chat_view;
mod completion;
mod connection_draft;
mod connection_window;
mod copied;
mod diff;
mod drop_veil;
pub(crate) mod dock;
mod gate_strip;
mod heights;
mod tag_flow;

/// Marks the focused widget as one that Escape is meant for, so that the main window leaves it the key.
pub(crate) const TAKES_ESCAPE: &str = "ai-takes-escape";
mod items;
mod markdown;
mod panel;
mod selecting;
pub(crate) mod settings_page;
mod signin_rows;
pub(crate) mod style;
pub(crate) mod times;
mod usage_chart;
mod usage_series;

/// What is said about privacy where a conversation starts.
pub(crate) const PRIVACY_SHORT: &str = "What you type, and what you let the assistant read, is sent to the provider you choose.";

/// What is said about privacy where the assistant is turned on.
pub(crate) const PRIVACY_FULL: &str = "The assistant is off unless you turn it on. When you use it, your messages, the names of your open reports and anything you let it read are sent to the provider you choose, and that provider's terms apply. Choose Ollama on this computer to keep them here. Connection fields that hold passwords or other secrets are never sent. The app also tries to strip secrets written elsewhere in a connection, but cannot promise to catch every one. It cannot use the web, and it asks before it changes or runs anything, unless you choose to allow some kinds of work for a few minutes. A record of conversations is kept on this computer for three months.";

/// Copies what is selected in the assistant's chat when the keyboard is in it. Returns whether it is, also when nothing
/// is selected there.
pub(crate) fn copied_in_chat() -> bool {
    use relm4::gtk::prelude::*;
    let focus = relm4::main_application().active_window().and_then(|window| relm4::gtk::prelude::GtkWindowExt::focus(&window));
    focus.is_some_and(|focus| focus.activate_action("chat.copy", None).is_ok())
}
