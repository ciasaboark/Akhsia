//! The widgets of the chat's items. Each one can take the item's newer form without being rebuilt where that would
//! lose the reader's place.

use std::rc::Rc;

use adw::prelude::*;
use akhsia_ai::agent::CallStatus;
use akhsia_ai::model::ToolCall;
use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::pango;

use super::approval_card::{self, keep_unselected, label};
use crate::assistant::session::Reply;

/// Answers the request for approval of a call.
type Decide = Rc<dyn Fn(&str, Reply)>;
use super::markdown::{self, Block};
use super::selecting::{self, Piece};
use crate::assistant::transcript::{Item, NoticeKind};

/// What the items can ask for.
pub(super) struct Actions {
    pub(super) decide: Decide,
    /// What the request for approval of a call offers besides allowing it.
    pub(super) offer: Rc<dyn Fn(&str) -> approval_card::Extra>,
    pub(super) continue_turn: Rc<dyn Fn()>,
    pub(super) open_link: Rc<dyn Fn(&str)>,
    pub(super) revert: super::changes::Revert,
}

/// What the user did to an item that its widgets are not the place to keep, as they can be built again.
#[derive(Clone, Default)]
pub(super) struct Kept {
    /// A tool call or an error that is shown in full.
    open: Rc<std::cell::Cell<bool>>,
    /// The item's button has been pressed, and works only once.
    used: Rc<std::cell::Cell<bool>>,
}

impl Kept {
    pub(super) fn is_open(&self) -> bool {
        self.open.get()
    }
}

enum Kind {
    Response { body: gtk::Box, blocks: Vec<Block>, text: Rc<std::cell::RefCell<String>> },
    Thinking(gtk::Label),
    Other,
}

pub(super) struct ItemView {
    pub(super) widget: gtk::Box,
    /// What the item itself is shown in, above its times.
    content: gtk::Box,
    /// When it was written and how long it took.
    time: gtk::Label,
    /// How long the turn took that ended with it.
    turn: gtk::Label,
    kind: Kind,
    kept: Kept,
}

/// A small line for times. It is not part of what is copied from the chat.
fn time_label() -> gtk::Label {
    gtk::Label::builder().visible(false).xalign(0.0).wrap(true).css_classes(["dim-label", "caption", "numeric", "ai-time"]).build()
}

/// Shows `text`, or nothing, without a new layout when it is shown already.
fn show_line(label: &gtk::Label, text: Option<&str>) {
    label.set_visible(text.is_some());
    if let Some(text) = text
        && label.text() != text
    {
        label.set_text(text);
    }
}

fn copy_button(tooltip: &str, text: impl Fn() -> String + 'static) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .tooltip_text(tooltip)
        .halign(gtk::Align::End)
        .css_classes(["flat", "ai-copy"])
        .build();
    button.connect_clicked(move |button| {
        let text = text();
        button.clipboard().set_text(&text);
        selecting::tell_copied(button, &text);
    });
    button
}

/// A label with text of the conversation, which can be selected together with that of others.
fn text_label(text: &str) -> gtk::Label {
    let label = label(text);
    label.add_css_class(selecting::TEXT);
    label
}

/// The texts of an item as they are shown, one for each of its labels made by `text_label`, in the same order.
pub(super) fn pieces(item: &Item, kept: &Kept) -> Vec<Piece> {
    match item {
        Item::User(text) | Item::Thinking(text) | Item::Notice { text, .. } | Item::Continue(text) => vec![Piece::plain(text)],
        Item::Error { short, full } => vec![Piece::plain(if kept.open.get() { full } else { short })],
        Item::Response(markdown) => markdown::parse(markdown).iter().filter_map(piece).collect(),
        // Cards for something the user can do or look into, not part of what was said.
        Item::Tool { .. } | Item::Approval { .. } | Item::Changes(_) => Vec::new(),
    }
}

/// Markup without its links, which labels know and Pango does not. What is written in it cannot be taken for one, as its
/// angle brackets are escaped.
fn without_links(markup: &str) -> String {
    let mut parts = markup.split("<a ");
    let mut left = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        left.push_str(part.split_once('>').map_or("", |(_, text)| text));
    }
    left.replace("</a>", "")
}

fn piece(block: &Block) -> Option<Piece> {
    let shown = |markup: &str| {
        let markup = without_links(markup);
        pango::parse_markup(&markup, '\0').map_or_else(|_| markup.clone(), |(_, text, _)| text.to_string())
    };
    match block {
        Block::Text(markup) | Block::Quote(markup) | Block::Heading { markup, .. } => Some(Piece::plain(shown(markup))),
        Block::Item { depth, marker, markup } => Some(Piece { marker: format!("{}{marker} ", "    ".repeat(*depth)), text: shown(markup) }),
        Block::Code { code: text, .. } | Block::Table { text, .. } => Some(Piece::plain(text)),
        Block::Rule => None,
    }
}

fn markup_label(markup: &str, actions: &Rc<Actions>) -> gtk::Label {
    let label = text_label("");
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
            let marker = label(marker);
            // Beside a long text it would otherwise be made so narrow that "5." takes two lines.
            marker.set_wrap(false);
            // Selected with its text, by the chat.
            marker.set_selectable(false);
            marker.add_css_class(selecting::MARKER);
            marker.set_valign(gtk::Align::Start);
            row.append(&marker);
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
            let name = label(language);
            name.set_selectable(false);
            name.set_hexpand(true);
            name.add_css_class("caption");
            name.add_css_class("dim-label");
            header.append(&name);
            let copied = code.clone();
            header.append(&copy_button("Copy code", move || copied.clone()));
            column.append(&header);
            let text = text_label(code);
            text.add_css_class("monospace");
            column.append(&text);
            column.upcast()
        }
        Block::Table { text, .. } => {
            let text = gtk::Label::builder().label(text).xalign(0.0).selectable(true).css_classes(["monospace", selecting::TEXT]).build();
            keep_unselected(&text);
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

/// JSON laid out to be read: the line breaks inside its texts, such as those of a query, are real ones.
fn readable(json: &str) -> String {
    let mut shown = String::with_capacity(json.len());
    for line in json.lines() {
        if !shown.is_empty() {
            shown.push('\n');
        }
        let indent = line.len() - line.trim_start().len();
        let mut characters = line.chars();
        while let Some(character) = characters.next() {
            if character != '\\' {
                shown.push(character);
                continue;
            }
            match characters.next() {
                Some('n') => {
                    shown.push('\n');
                    shown.push_str(&" ".repeat(indent + 4));
                }
                Some('r') => {}
                Some('t') => shown.push_str("    "),
                Some(other) => {
                    shown.push('\\');
                    shown.push(other);
                }
                None => shown.push('\\'),
            }
        }
    }
    shown
}

pub(super) fn pretty(value: &serde_json::Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

/// The icon, words and style of a tool call. One that needed no approval and worked looks like any other.
pub(super) fn tool_state(status: Option<CallStatus>, approved: Option<&'static str>) -> (&'static str, &'static str, Option<&'static str>) {
    match status {
        None => ("content-loading-symbolic", "Waiting", None),
        Some(CallStatus::Succeeded) if approved.is_some() => ("object-select-symbolic", approved.unwrap_or_default(), Some("approved")),
        Some(status @ CallStatus::Succeeded) => ("object-select-symbolic", status.label(), None),
        Some(status @ (CallStatus::Rejected | CallStatus::Denied)) => ("process-stop-symbolic", status.label(), Some("rejected")),
        Some(status @ CallStatus::Failed) => ("dialog-warning-symbolic", status.label(), Some("failed")),
        Some(status @ (CallStatus::Expired | CallStatus::Cancelled | CallStatus::Superseded | CallStatus::Held)) => ("dialog-warning-symbolic", status.label(), None),
    }
}

/// One part of an opened tool call: a heading, a button that copies the part, and its text, which scrolls when long.
fn section(card: &gtk::Box, title: &str, shown: &str, copied: String) {
    card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let heading = label(title);
    heading.add_css_class("caption-heading");
    heading.set_hexpand(true);
    header.append(&heading);
    header.append(&copy_button(&format!("Copy {}", title.to_lowercase()), move || copied.clone()));
    card.append(&header);
    let text = label(shown);
    text.add_css_class("monospace");
    text.add_css_class("ai-tool-text");
    text.set_valign(gtk::Align::Start);
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&text)
        .propagate_natural_height(true)
        .min_content_height(i32::try_from(shown.lines().count().min(5)).unwrap_or(1) * 17)
        .max_content_height(260)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    card.append(&scrolled);
}

/// A tool call as a card of its own: what was called and how it ended, what it was given, what came back, and what
/// the model was told to do about it.
fn tool_card(call: &ToolCall, outcome: Option<&(CallStatus, String)>, approved: Option<&'static str>, advice: &str, close: &gtk::Button) -> gtk::Box {
    let (icon, state, style) = tool_state(outcome.map(|(status, _)| *status), approved);
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["card", "ai-tool-card"]).build();
    if let Some(style) = style {
        card.add_css_class(style);
    }
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.append(&gtk::Image::builder().icon_name(icon).valign(gtk::Align::Start).margin_top(2).build());
    let titles = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).build();
    let name = label(&format!("Tool: {}", call.name));
    name.add_css_class("heading");
    titles.append(&name);
    titles.append(&label(&format!("Status: {state}")));
    header.append(&titles);
    header.append(close);
    card.append(&header);
    let arguments = pretty(&call.input);
    section(&card, "Arguments", &readable(&arguments), arguments);
    if let Some((_, result)) = outcome {
        let laid_out = serde_json::from_str::<serde_json::Value>(result).map_or_else(|_| result.clone(), |value| readable(&pretty(&value)));
        section(&card, "Result", &laid_out, result.clone());
    }
    if !advice.is_empty() {
        section(&card, "Instructions to the model", advice, advice.to_owned());
    }
    card
}

fn tool_pill(call: &ToolCall, outcome: Option<&(CallStatus, String)>, approved: Option<&'static str>, advice: &str, expanded: &Rc<std::cell::Cell<bool>>) -> gtk::Box {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let (icon, state, style) = tool_state(outcome.map(|(status, _)| *status), approved);
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.append(&gtk::Image::from_icon_name(icon));
    content.append(&gtk::Label::builder().label(&call.name).ellipsize(pango::EllipsizeMode::End).build());
    content.append(&gtk::Label::builder().label(state).css_classes(["dim-label", "caption"]).ellipsize(pango::EllipsizeMode::End).build());
    let pill = gtk::Button::builder().child(&content).halign(gtk::Align::Start).tooltip_text("Show the call").css_classes(["ai-tool-pill"]).build();
    if let Some(style) = style {
        pill.add_css_class(style);
    }
    column.append(&pill);
    // The pill gives way to the card, and comes back when the card is closed. The card is built when it is first
    // opened: most never are, and one takes many more widgets than the pill.
    let build = {
        let (call, outcome, advice) = (call.clone(), outcome.cloned(), advice.to_owned());
        let (column, pill, expanded) = (column.downgrade(), pill.downgrade(), expanded.clone());
        move || {
            let close = gtk::Button::builder().icon_name("pan-up-symbolic").tooltip_text("Hide the call").valign(gtk::Align::Start).css_classes(["flat", "ai-copy"]).build();
            let card = tool_card(&call, outcome.as_ref(), approved, &advice, &close);
            close.connect_clicked({
                let (card, pill, expanded) = (card.downgrade(), pill.clone(), expanded.clone());
                move |_| {
                    expanded.set(false);
                    if let (Some(card), Some(pill)) = (card.upgrade(), pill.upgrade()) {
                        card.set_visible(false);
                        pill.set_visible(true);
                    }
                }
            });
            if let Some(column) = column.upgrade() {
                column.append(&card);
            }
        }
    };
    let open = {
        let (column, expanded) = (column.downgrade(), expanded.clone());
        move |pill: &gtk::Button| {
            expanded.set(true);
            match column.upgrade().and_then(|column| column.last_child()).filter(|last| last != pill) {
                Some(card) => card.set_visible(true),
                None => build(),
            }
            pill.set_visible(false);
        }
    };
    if expanded.get() {
        open(&pill);
    }
    pill.connect_clicked(open);
    column
}

fn clear(widget: &gtk::Box) {
    while let Some(child) = widget.first_child() {
        widget.remove(&child);
    }
}

/// Fills a widget with an item that is built afresh each time it changes.
fn fill(widget: &gtk::Box, item: &Item, kept: &Kept, actions: &Rc<Actions>) {
    clear(widget);
    match item {
        Item::User(text) => {
            let text = text_label(text);
            text.add_css_class("ai-user");
            text.set_halign(gtk::Align::End);
            text.set_margin_start(32);
            widget.append(&text);
        }
        Item::Tool { call, outcome, approved, advice } => widget.append(&tool_pill(call, outcome.as_ref(), *approved, advice, &kept.open)),
        Item::Approval { call, preview, state } => {
            let (actions, id) = (actions.clone(), call.id.clone());
            let extra = (actions.offer)(&id);
            let decide: Rc<dyn Fn(Reply)> = Rc::new(move |reply| {
                let (actions, id) = (actions.clone(), id.clone());
                // After the button has finished with the click, as answering replaces it.
                glib::idle_add_local_once(move || (actions.decide)(&id, reply));
            });
            widget.append(&approval_card::build(preview, state, &extra, decide));
        }
        Item::Notice { kind, text } => {
            let text = text_label(text);
            text.add_css_class(match kind {
                NoticeKind::Information => "ai-notice",
                NoticeKind::Warning => "ai-warning",
            });
            widget.append(&text);
        }
        Item::Error { short, full } => {
            let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["ai-error"]).build();
            let words = |open: bool| if open { "Show less" } else { "Show more" };
            let message = text_label(if kept.open.get() { full } else { short });
            column.append(&message);
            if full != short {
                let more = gtk::Button::builder().label(words(kept.open.get())).halign(gtk::Align::Start).css_classes(["flat"]).build();
                let (short, full, kept) = (short.clone(), full.clone(), kept.open.clone());
                more.connect_clicked(move |button| {
                    let open = !kept.get();
                    kept.set(open);
                    message.set_text(if open { &full } else { &short });
                    button.set_label(words(open));
                });
                column.append(&more);
            }
            widget.append(&column);
        }
        Item::Continue(reason) => {
            let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["ai-warning"]).build();
            column.append(&text_label(reason));
            let button = gtk::Button::builder().label("Continue").halign(gtk::Align::Start).sensitive(!kept.used.get()).build();
            let (actions, used) = (actions.clone(), kept.used.clone());
            button.connect_clicked(move |button| {
                used.set(true);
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
    pub(super) fn new(item: &Item, kept: &Kept, actions: &Rc<Actions>) -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let (time, turn) = (time_label(), time_label());
        widget.append(&content);
        let kind = match item {
            Item::Response(_) => {
                let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
                let text = Rc::new(std::cell::RefCell::new(String::new()));
                content.append(&body);
                let copied = text.clone();
                let copy = copy_button("Copy response", move || copied.borrow().clone());
                copy.set_hexpand(true);
                // Beside the button, which has the rest of its line to itself.
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                line.append(&time);
                line.append(&copy);
                content.append(&line);
                Kind::Response { body, blocks: Vec::new(), text }
            }
            Item::Thinking(_) => {
                let text = text_label("");
                text.add_css_class("ai-thinking");
                let heading = label("Thinking");
                heading.set_selectable(false);
                heading.add_css_class("caption-heading");
                heading.add_css_class("dim-label");
                content.append(&heading);
                content.append(&text);
                Kind::Thinking(text)
            }
            _ => Kind::Other,
        };
        if time.parent().is_none() {
            widget.append(&time);
        }
        if matches!(item, Item::User(_)) {
            time.set_halign(gtk::Align::End);
        }
        widget.append(&turn);
        let mut view = Self { widget, content, time, turn, kind, kept: kept.clone() };
        view.update(item, actions);
        view
    }

    /// Shows when the item was written and how long it and its turn took, each only when there is something to show.
    pub(super) fn show_times(&self, item: Option<&(String, String)>, turn: Option<&str>) {
        show_line(&self.time, item.map(|(text, _)| text.as_str()));
        self.time.set_tooltip_text(item.map(|(_, tooltip)| tooltip.as_str()));
        show_line(&self.turn, turn);
    }

    pub(super) fn update(&mut self, item: &Item, actions: &Rc<Actions>) {
        match (&mut self.kind, item) {
            (Kind::Response { body, blocks, text }, Item::Response(markdown)) => {
                text.borrow_mut().clone_from(markdown);
                show_blocks(body, blocks, markdown::parse(markdown), actions);
            }
            (Kind::Thinking(label), Item::Thinking(thinking)) => label.set_text(thinking),
            (_, item) => fill(&self.content, item, &self.kept, actions),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all<T: IsA<gtk::Widget>>(widget: &gtk::Widget, found: &mut Vec<T>) {
        if let Some(widget) = widget.downcast_ref::<T>() {
            found.push(widget.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            all(&widget, found);
            child = widget.next_sibling();
        }
    }

    #[gtk::test]
    fn an_opened_call_is_one_card_with_all_of_its_text_selectable() {
        adw::init().unwrap();
        let call = ToolCall { id: "1".into(), name: "edit_query".into(), input: serde_json::json!({ "sql": "select 1" }) };
        let expanded = Rc::new(std::cell::Cell::new(false));
        let outcome = (CallStatus::Denied, String::from("The user denied this request."));
        let column = tool_pill(&call, Some(&outcome), None, "Do not call edit_query again.", &expanded);
        let pill = column.first_child().and_downcast::<gtk::Button>().unwrap();
        assert!(pill.is_visible() && pill.has_css_class("rejected") && pill.next_sibling().is_none(), "the card is not built until it is opened");
        pill.emit_clicked();
        let card = column.last_child().unwrap();
        assert!(expanded.get() && !pill.is_visible() && card.is_visible() && card.has_css_class("rejected"));
        let mut labels = Vec::<gtk::Label>::new();
        all(&card, &mut labels);
        let texts: Vec<String> = labels.iter().filter(|label| label.is_selectable()).map(|label| label.text().to_string()).collect();
        for wanted in ["Tool: edit_query", "Status: Denied by user", "Arguments", "Result", "The user denied this request.", "Instructions to the model", "Do not call edit_query again."] {
            assert!(texts.iter().any(|text| text == wanted), "{wanted}: {texts:?}");
        }
        let mut buttons = Vec::<gtk::Button>::new();
        all(&card, &mut buttons);
        let close = buttons.iter().find(|button| button.tooltip_text().is_some_and(|text| text == "Hide the call")).unwrap();
        close.emit_clicked();
        assert!(!expanded.get() && pill.is_visible() && !card.is_visible());
        pill.emit_clicked();
        assert!(card.is_visible() && card.next_sibling().is_none(), "the same card is shown again");
        // Built again, as after a change to the call, it is still open.
        let again = tool_pill(&call, Some(&outcome), None, "", &expanded);
        assert!(!again.first_child().unwrap().is_visible() && again.last_child().unwrap().has_css_class("ai-tool-card"));
    }

    #[gtk::test]
    fn what_is_copied_of_an_item_is_what_its_labels_show() {
        adw::init().unwrap();
        let actions = Rc::new(Actions { decide: Rc::new(|_, _| {}), offer: Rc::new(|_| approval_card::Extra::Nothing), continue_turn: Rc::new(|| {}), open_link: Rc::new(|_| {}), revert: Rc::new(|_| {}) });
        let markdown = "# Title & more\n\nSome **bold** `x < y` and [a link](akhsia:x).\n\n- one\n  - deeper\n\n    second paragraph\n- two\n\n3. three\n\n> quoted\n\n---\n\n```sql\nselect 1\n\nfrom t\n```\n\n|a|b|\n|-|-|\n|1|2|\n\nEnd";
        let items = [
            Item::User("Two\nlines <b>".into()),
            Item::Response(markdown.into()),
            Item::Response(String::new()),
            Item::Thinking("Hm".into()),
            Item::Notice { kind: NoticeKind::Warning, text: "Careful".into() },
            Item::Error { short: "Short".into(), full: "Short and long".into() },
            Item::Continue("A limit".into()),
        ];
        for item in items {
            for open in [false, true] {
                let kept = Kept::default();
                kept.open.set(open);
                let view = ItemView::new(&item, &kept, &actions);
                let mut labels: Vec<gtk::Label> = Vec::new();
                all(view.widget.upcast_ref(), &mut labels);
                let shown: Vec<String> = labels.iter().filter(|label| label.has_css_class(selecting::TEXT)).map(|label| label.text().to_string()).collect();
                let pieces = pieces(&item, &kept);
                assert_eq!(pieces.iter().map(|piece| piece.text.clone()).collect::<Vec<_>>(), shown, "{item:?}");
                let markers = labels.iter().filter(|label| label.has_css_class(selecting::MARKER)).count();
                assert_eq!(pieces.iter().filter(|piece| !piece.marker.is_empty()).count(), markers);
                // What can be selected with the mouse and is not copied is only in cards.
                assert!(labels.iter().all(|label| !label.is_selectable() || label.has_css_class(selecting::TEXT)));
            }
        }
    }

    #[gtk::test]
    fn what_the_user_did_to_an_item_outlasts_its_widgets() {
        adw::init().unwrap();
        let actions = Rc::new(Actions {
            decide: Rc::new(|_, _| {}),
            offer: Rc::new(|_| approval_card::Extra::Nothing),
            continue_turn: Rc::new(|| {}),
            open_link: Rc::new(|_| {}),
            revert: Rc::new(|_| {}),
        });
        let button = |view: &ItemView| {
            let mut buttons = Vec::<gtk::Button>::new();
            all(view.widget.upcast_ref(), &mut buttons);
            buttons.remove(0)
        };
        let (error, kept) = (Item::Error { short: "Short".into(), full: "In full".into() }, Kept::default());
        button(&ItemView::new(&error, &kept, &actions)).emit_clicked();
        let again = ItemView::new(&error, &kept, &actions);
        assert_eq!(button(&again).label().unwrap(), "Show less");
        let mut labels = Vec::<gtk::Label>::new();
        all(again.widget.upcast_ref(), &mut labels);
        assert!(labels.iter().any(|label| label.text() == "In full"));
        let (limit, kept) = (Item::Continue("A limit was reached.".into()), Kept::default());
        button(&ItemView::new(&limit, &kept, &actions)).emit_clicked();
        assert!(!button(&ItemView::new(&limit, &kept, &actions)).is_sensitive(), "it can be continued only once");
    }

    #[test]
    fn line_breaks_inside_texts_are_shown_as_such_and_other_escapes_kept() {
        let json = pretty(&serde_json::json!({ "sql": "select 1\nfrom \"t\"", "path": "a\\nb" }));
        let shown = readable(&json);
        assert!(shown.contains("select 1\n      from \\\"t\\\""), "{shown}");
        assert!(shown.contains("a\\\\nb"), "{shown}");
    }
}
