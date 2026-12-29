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
mod formatted;
mod gate_strip;
mod heights;
mod tag_flow;

/// Marks the focused widget as one that Escape is meant for, so that the main window leaves it the key.
pub(crate) const TAKES_ESCAPE: &str = "ai-takes-escape";
mod items;
mod markdown;
mod panel;
mod reading;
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

/// The assistant's chat, when the keyboard is in it.
fn chat_with_keyboard(window: &relm4::gtk::Widget) -> Option<chat_view::ChatView> {
    use relm4::gtk::prelude::*;
    let focus = window.downcast_ref::<relm4::gtk::Window>().and_then(GtkWindowExt::focus)?;
    let own = focus.downcast_ref::<chat_view::ChatView>().cloned();
    own.or_else(|| focus.ancestor(chat_view::ChatView::static_type()).and_downcast())
}

/// Whether the keyboard is in the assistant's chat, where the keys for selecting everything are meant for it.
pub(crate) fn has_keyboard_in_chat(window: &relm4::gtk::Widget) -> bool {
    chat_with_keyboard(window).is_some()
}

/// Whether the keyboard is in the assistant's chat and Escape would give up what is selected there.
pub(crate) fn chat_takes_escape(window: &relm4::gtk::Widget) -> bool {
    chat_with_keyboard(window).is_some_and(|chat| chat.has_selected())
}

/// Copies what is selected in the assistant's chat when the keyboard is in it, with or without its formatting. Returns whether it is, also when nothing
/// is selected there.
pub(crate) fn copied_in_chat(formatted: bool) -> bool {
    use relm4::gtk::prelude::*;
    let focus = relm4::main_application().active_window().and_then(|window| relm4::gtk::prelude::GtkWindowExt::focus(&window));
    focus.is_some_and(|focus| focus.activate_action(if formatted { "chat.copy-formatted" } else { "chat.copy" }, None).is_ok())
}
