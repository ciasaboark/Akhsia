//! The widgets of the chat's items. Each one can take the item's newer form without being rebuilt where that would
//! lose the reader's place.

use std::rc::Rc;

use adw::prelude::*;
use akhsia_ai::agent::CallStatus;
use akhsia_ai::model::ToolCall;
use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::pango;

use super::approval_card::{self, label};
use super::markdown::{self, Block};
use crate::assistant::transcript::{Item, NoticeKind};

/// What the items can ask for.
pub(super) struct Actions {
    pub(super) decide: Rc<dyn Fn(&str, bool)>,
    pub(super) continue_turn: Rc<dyn Fn()>,
    pub(super) open_link: Rc<dyn Fn(&str)>,
    pub(super) revert: super::changes::Revert,
}

enum Kind {
    Response { body: gtk::Box, blocks: Vec<Block>, text: Rc<std::cell::RefCell<String>> },
    Thinking(gtk::Label),
    Tool { expanded: Rc<std::cell::Cell<bool>> },
    Other,
}

pub(super) struct ItemView {
    pub(super) widget: gtk::Box,
    kind: Kind,
}

fn copy_button(tooltip: &str, text: impl Fn() -> String + 'static) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .tooltip_text(tooltip)
        .halign(gtk::Align::End)
        .css_classes(["flat", "ai-copy"])
        .build();
    button.connect_clicked(move |button| button.clipboard().set_text(&text()));
    button
}

fn markup_label(markup: &str, actions: &Rc<Actions>) -> gtk::Label {
    let label = label("");
    label.set_markup(markup);
    let actions = actions.clone();
    label.connect_activate_link(move |_, target| {
        // Nothing the assistant writes is ever opened outside the app.
        if target.starts_with(markdown::APP_LINK) {
            (actions.open_link)(target);
        }
        glib::Propagation::Stop
    });
    label
}

fn block_widget(block: &Block, actions: &Rc<Actions>) -> gtk::Widget {
    match block {
        Block::Text(markup) => markup_label(markup, actions).upcast(),
        Block::Heading { level, markup } => {
            let label = markup_label(markup, actions);
            label.add_css_class(if *level <= 2 { "title-4" } else { "heading" });
            label.upcast()
        }
        Block::Item { depth, marker, markup } => {
            let row = gtk::Box::builder().spacing(6).margin_start(4 + 16 * i32::try_from(*depth).unwrap_or(0)).build();
            row.append(&gtk::Label::builder().label(marker).valign(gtk::Align::Start).build());
            let text = markup_label(markup, actions);
            text.set_hexpand(true);
            row.append(&text);
            row.upcast()
        }
        Block::Quote(markup) => {
            let label = markup_label(markup, actions);
            label.add_css_class("ai-quote");
            label.upcast()
        }
        Block::Code { language, code } => {
            let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["ai-code"]).build();
            let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let name = gtk::Label::builder().label(language).hexpand(true).xalign(0.0).css_classes(["caption", "dim-label"]).build();
            header.append(&name);
            let copied = code.clone();
            header.append(&copy_button("Copy code", move || copied.clone()));
            column.append(&header);
            let text = label(code);
            text.add_css_class("monospace");
            column.append(&text);
            column.upcast()
        }
        Block::Table(table) => {
            let text = gtk::Label::builder().label(table).xalign(0.0).selectable(true).css_classes(["monospace"]).build();
            gtk::ScrolledWindow::builder()
                .child(&text)
                .vscrollbar_policy(gtk::PolicyType::Never)
                .propagate_natural_height(true)
                .css_classes(["ai-code"])
                .build()
                .upcast()
        }
        Block::Rule => gtk::Separator::new(gtk::Orientation::Horizontal).upcast(),
    }
}

/// Brings a response up to date, replacing only the blocks that changed. Text usually grows only in the last one.
fn show_blocks(body: &gtk::Box, shown: &mut Vec<Block>, blocks: Vec<Block>, actions: &Rc<Actions>) {
    let mut widgets = Vec::new();
    let mut child = body.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        widgets.push(widget);
    }
    for (index, block) in blocks.iter().enumerate() {
        match (shown.get(index), widgets.get(index)) {
            (Some(old), Some(_)) if old == block => {}
            (Some(Block::Text(_)), Some(widget)) if matches!(block, Block::Text(_)) => {
                if let (Block::Text(markup), Some(label)) = (block, widget.downcast_ref::<gtk::Label>()) {
                    label.set_markup(markup);
                }
            }
            (Some(_), Some(widget)) => {
                let replacement = block_widget(block, actions);
                body.insert_child_after(&replacement, Some(widget));
                body.remove(widget);
            }
            _ => body.append(&block_widget(block, actions)),
        }
    }
    for widget in widgets.iter().skip(blocks.len()) {
        body.remove(widget);
    }
    *shown = blocks;
}

fn pretty(call: &ToolCall) -> String {
    serde_json::to_string_pretty(&call.input).unwrap_or_else(|_| call.input.to_string())
}

/// The icon, words and style of a tool call. One that needed no approval and worked looks like any other.
fn tool_state(status: Option<CallStatus>, approved: bool) -> (&'static str, &'static str, Option<&'static str>) {
    match status {
        None => ("content-loading-symbolic", "Waiting", None),
        Some(CallStatus::Succeeded) if approved => ("object-select-symbolic", "Approved", Some("approved")),
        Some(status @ CallStatus::Succeeded) => ("object-select-symbolic", status.label(), None),
        Some(status @ (CallStatus::Rejected | CallStatus::Denied)) => ("process-stop-symbolic", status.label(), Some("rejected")),
        Some(status @ CallStatus::Failed) => ("dialog-warning-symbolic", status.label(), Some("failed")),
        Some(status @ (CallStatus::Expired | CallStatus::Cancelled)) => ("dialog-warning-symbolic", status.label(), None),
    }
}

fn tool_pill(call: &ToolCall, outcome: Option<&(CallStatus, String)>, approved: bool, expanded: &Rc<std::cell::Cell<bool>>) -> gtk::Box {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let (icon, state, style) = tool_state(outcome.map(|(status, _)| *status), approved);
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.append(&gtk::Image::from_icon_name(icon));
    content.append(&gtk::Label::builder().label(&call.name).ellipsize(pango::EllipsizeMode::End).build());
    content.append(&gtk::Label::builder().label(state).css_classes(["dim-label", "caption"]).ellipsize(pango::EllipsizeMode::End).build());
    let pill = gtk::ToggleButton::builder()
        .child(&content)
        .halign(gtk::Align::Start)
        .active(expanded.get())
        .tooltip_text("Show the call")
        .css_classes(["ai-tool-pill"])
        .build();
    if let Some(style) = style {
        pill.add_css_class(style);
    }
    let details = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["ai-code"]).build();
    let caption = |text: &str| gtk::Label::builder().label(text).xalign(0.0).css_classes(["caption-heading"]).build();
    details.append(&caption("Arguments"));
    let arguments = label(&pretty(call));
    arguments.add_css_class("monospace");
    details.append(&arguments);
    if let Some((_, result)) = outcome {
        details.append(&caption("Result"));
        let result = label(result);
        result.add_css_class("monospace");
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&result)
            .propagate_natural_height(true)
            .max_content_height(220)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        details.append(&scrolled);
    }
    details.set_visible(expanded.get());
    pill.connect_toggled({
        let (details, expanded) = (details.clone(), expanded.clone());
        move |pill| {
            expanded.set(pill.is_active());
            details.set_visible(pill.is_active());
        }
    });
    column.append(&pill);
    column.append(&details);
    column
}

fn clear(widget: &gtk::Box) {
    while let Some(child) = widget.first_child() {
        widget.remove(&child);
    }
}

/// Fills a widget with an item that is built afresh each time it changes.
fn fill(widget: &gtk::Box, item: &Item, expanded: &Rc<std::cell::Cell<bool>>, actions: &Rc<Actions>) {
    clear(widget);
    match item {
        Item::User(text) => {
            let text = label(text);
            text.add_css_class("ai-user");
            text.set_halign(gtk::Align::End);
            text.set_margin_start(32);
            widget.append(&text);
        }
        Item::Tool { call, outcome, approved } => widget.append(&tool_pill(call, outcome.as_ref(), *approved, expanded)),
        Item::Approval { call, preview, state } => {
            let (actions, id) = (actions.clone(), call.id.clone());
            let decide: Rc<dyn Fn(bool)> = Rc::new(move |approved| {
                let (actions, id) = (actions.clone(), id.clone());
                // After the button has finished with the click, as answering replaces it.
                glib::idle_add_local_once(move || (actions.decide)(&id, approved));
            });
            widget.append(&approval_card::build(preview, state, decide));
        }
        Item::Notice { kind, text } => {
            let text = label(text);
            text.add_css_class(match kind {
                NoticeKind::Information => "ai-notice",
                NoticeKind::Warning => "ai-warning",
            });
            widget.append(&text);
        }
        Item::Error { short, full } => {
            let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["ai-error"]).build();
            let message = label(short);
            column.append(&message);
            if full != short {
                let more = gtk::Button::builder().label("Show more").halign(gtk::Align::Start).css_classes(["flat"]).build();
                let (short, full) = (short.clone(), full.clone());
                more.connect_clicked(move |button| {
                    let showing = button.label().is_some_and(|label| label == "Show less");
                    message.set_text(if showing { &short } else { &full });
                    button.set_label(if showing { "Show more" } else { "Show less" });
                });
                column.append(&more);
            }
            widget.append(&column);
        }
        Item::Continue(reason) => {
            let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["ai-warning"]).build();
            column.append(&label(reason));
            let button = gtk::Button::builder().label("Continue").halign(gtk::Align::Start).build();
            let actions = actions.clone();
            button.connect_clicked(move |button| {
                button.set_sensitive(false);
                let actions = actions.clone();
                glib::idle_add_local_once(move || (actions.continue_turn)());
            });
            column.append(&button);
            widget.append(&column);
        }
        Item::Changes(rows) => widget.append(&super::changes::card(rows, &actions.revert)),
        Item::Response(_) | Item::Thinking(_) => {}
    }
}

impl ItemView {
    pub(super) fn new(item: &Item, actions: &Rc<Actions>) -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let kind = match item {
            Item::Response(_) => {
                let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
                let text = Rc::new(std::cell::RefCell::new(String::new()));
                widget.append(&body);
                let copied = text.clone();
                widget.append(&copy_button("Copy response", move || copied.borrow().clone()));
                Kind::Response { body, blocks: Vec::new(), text }
            }
            Item::Thinking(_) => {
                let text = label("");
                text.add_css_class("ai-thinking");
                widget.append(&gtk::Label::builder().label("Thinking").xalign(0.0).css_classes(["caption-heading", "dim-label"]).build());
                widget.append(&text);
                Kind::Thinking(text)
            }
            Item::Tool { .. } => Kind::Tool { expanded: Rc::default() },
            _ => Kind::Other,
        };
        let mut view = Self { widget, kind };
        view.update(item, actions);
        view
    }

    pub(super) fn update(&mut self, item: &Item, actions: &Rc<Actions>) {
        match (&mut self.kind, item) {
            (Kind::Response { body, blocks, text }, Item::Response(markdown)) => {
                text.borrow_mut().clone_from(markdown);
                show_blocks(body, blocks, markdown::parse(markdown), actions);
            }
            (Kind::Thinking(label), Item::Thinking(thinking)) => label.set_text(thinking),
            (Kind::Tool { expanded }, item) => fill(&self.widget, item, expanded, actions),
            (_, item) => fill(&self.widget, item, &Rc::default(), actions),
        }
    }
}
