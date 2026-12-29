//! The chat sidebar: the conversation, what the assistant is doing, and where the user writes.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use adw::prelude::*;
use akhsia_ai::agent::Activity;
use akhsia_ai::model::ReasoningLevel;
use relm4::gtk;
use relm4::gtk::{gdk, gio, glib, pango};

use super::chat_view::ChatView;
use super::copied::CopiedNote;
use super::completion;
use super::items::{Actions, ItemView, Kept};
use super::times::{self, Showing};
use super::approval_card::Extra;
use super::gate_strip::GateStrip;
use crate::assistant::chat_images::{self, ChatImage};
use crate::assistant::commands;
use crate::assistant::status::grouped;
use crate::assistant::gates::{NEW_REPORT_GATES, Offer};
use crate::application_database::assistant::StoredConnection;
use crate::assistant::session::{ChatSession, Update};
use crate::assistant::transcript::{ApprovalState, Item};

/// The narrowest the panel gets: room for about 25 characters.
pub(super) const MIN_WIDTH: i32 = 270;
/// Below these widths the reasoning level, then the model, move into the overflow menu.
/// How many characters of the chosen entry each chooser always shows.
const PROVIDER_CHARS: i32 = 15;
const MODEL_CHARS: i32 = 15;
const REASONING_CHARS: i32 = 8;
const CHOOSER_SPACING: i32 = 4;
/// The space above and below the buttons beside the message, and how long one takes to appear.
const BUTTON_MARGIN: i32 = 2;
const BUTTON_MOVE: u32 = 150;

const NOT_SENT: &str = "Not sent yet";
const SENDING: &str = "Sending as soon as the current step ends";

const CANCEL_HINT: &str = "Esc to cancel";
const SEND_NOW_HINT: &str = "Esc to send queued messages now";

/// The size of a picture attached to the message being written, in pixels.

/// An image attached to the message being written, and its picture.
struct Staged {
    image: ChatImage,
    picture: gdk::Texture,
    /// The picture cropped to the size of its card.
    thumbnail: gdk::Texture,
}

/// The most choices listed under the composer at once; the rest scroll.
const MAX_CHOICES_LISTED: i32 = 8;
/// The space the frame and its padding take around the rows of the list.
const FRAME_HEIGHT: i32 = 10;
/// The space between the bottom of the list and the line it is listed above.
const CHOICE_GAP: i32 = 6;

const COMPOSER_MARGIN: i32 = 8;
/// What a chooser's button takes besides the text: its padding, border and arrow.
const CHOOSER_CHROME: i32 = 38;
const OVERFLOW_WIDTH: i32 = 30;
const DEFAULT_REASONING: &str = "Default";

/// What the activity is called while it goes on.
fn activity_text(activity: &Activity) -> String {
    match activity {
        Activity::Thinking => "Thinking...".to_owned(),
        Activity::Working => "Working...".to_owned(),
        Activity::AwaitingApproval => "Waiting for your approval".to_owned(),
        Activity::RunningTool(name) => format!("Running {name}..."),
        Activity::Summarizing => "Summarizing earlier messages...".to_owned(),
    }
}

/// A small drop down that shows at least `chars` characters of its entry, and shortens a longer one rather than
/// widening the panel.
fn chooser(tooltip: &str, chars: i32) -> gtk::DropDown {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            item.set_child(Some(&gtk::Label::builder().xalign(0.0).ellipsize(pango::EllipsizeMode::End).width_chars(chars).max_width_chars(chars).build()));
        }
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        if let (Some(label), Some(text)) = (item.child().and_downcast::<gtk::Label>(), item.item().and_downcast::<gtk::StringObject>()) {
            label.set_text(&text.string());
        }
    });
    let list = gtk::SignalListItemFactory::new();
    list.connect_setup(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            item.set_child(Some(&gtk::Label::builder().xalign(0.0).build()));
        }
    });
    list.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        if let (Some(label), Some(text)) = (item.child().and_downcast::<gtk::Label>(), item.item().and_downcast::<gtk::StringObject>()) {
            label.set_text(&text.string());
        }
    });
    let drop = gtk::DropDown::builder().factory(&factory).list_factory(&list).tooltip_text(tooltip).css_classes(["ai-chooser"]).build();
    // The entry's label only exists once the window is shown, so the room it needs is set aside here.
    // Two more than asked for, as GTK counts in average characters and many names are wider than that.
    let room = gtk::Label::builder().width_chars(chars + 2).css_classes(["ai-chooser-text"]).build();
    drop.set_width_request(room.measure(gtk::Orientation::Horizontal, -1).0 + CHOOSER_CHROME);
    drop
}

/// The provider, model and reasoning level choosers, and the menu beside them.
struct ChooserRow {
    row: gtk::Box,
    /// Attaches an image to the message being written.
    attach: gtk::Button,
    connection: gtk::DropDown,
    model: gtk::DropDown,
    reasoning: gtk::DropDown,
    overflow: gtk::MenuButton,
    /// The narrowest panel with room for all of them, and for all but the reasoning level.
    all: i32,
    without_reasoning: i32,
}

fn chooser_row() -> ChooserRow {
    let connection = chooser("Provider", PROVIDER_CHARS);
    let model = chooser("Model", MODEL_CHARS);
    let reasoning = chooser("Reasoning level", REASONING_CHARS);
    connection.set_hexpand(true);
    model.set_hexpand(true);
    let overflow = gtk::MenuButton::builder().icon_name("view-more-symbolic").tooltip_text("More").css_classes(["flat", "ai-chooser"]).build();
    let attach = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text("Attach an image").css_classes(["flat", "ai-chooser"]).build();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, CHOOSER_SPACING);
    row.append(&attach);
    row.append(&connection);
    row.append(&model);
    row.append(&reasoning);
    row.append(&overflow);
    let attach_width = attach.measure(gtk::Orientation::Horizontal, -1).1;
    let all = [&connection, &model, &reasoning].iter().map(|drop| drop.width_request() + CHOOSER_SPACING).sum::<i32>() + OVERFLOW_WIDTH + attach_width + CHOOSER_SPACING + 2 * COMPOSER_MARGIN;
    let without_reasoning = all - reasoning.width_request() - CHOOSER_SPACING;
    ChooserRow { row, attach, connection, model, reasoning, overflow, all, without_reasoning }
}

/// What the choosers list, in their order.
#[derive(Default)]
struct Choices {
    connections: Vec<String>,
    models: Vec<String>,
    levels: Vec<ReasoningLevel>,
}

struct Widgets {
    gates: GateStrip,
    /// The + button that attaches an image, which is off while the message is full.
    attach: gtk::Button,
    /// The images attached to the message being written, above the text.
    staged: gtk::Box,
    items: ChatView,
    scrolled: gtk::ScrolledWindow,
    /// The control at the bottom of the conversation, shown while messages the user has not seen are below the view.
    jump: gtk::Revealer,
    jump_button: gtk::Button,
    empty: gtk::Box,
    set_up: gtk::Button,
    progress: gtk::Box,
    dots: gtk::Box,
    status: gtk::Label,
    /// How long the running turn has taken, beside what it is doing.
    elapsed: gtk::Label,
    connection: gtk::DropDown,
    model: gtk::DropDown,
    reasoning: gtk::DropDown,
    overflow: gtk::MenuButton,
    input: gtk::TextView,
    /// The choices for what is being typed, listed over the composer at the cursor and hidden when there are none.
    choice_box: gtk::Box,
    choice_list: gtk::ListBox,
    choice_scroll: gtk::ScrolledWindow,
    /// The layer over the whole panel, over which the choices are drawn.
    choice_layer: gtk::Overlay,
    /// The box the message is written in, which the choices are as wide as.
    composer: gtk::ScrolledWindow,
    send: gtk::Button,
    send_shown: gtk::Revealer,
    stop_shown: gtk::Revealer,
    /// What Esc does, told below the message while it is being written during a turn.
    hint: gtk::Label,
    hint_shown: gtk::Revealer,
    focus: gtk::EventControllerFocus,
    queued: gtk::Box,
    queued_heading: gtk::Label,
    queued_text: gtk::Label,
}

/// The tokens a connection has used today and this month, and its limits.
fn usage_text(stored: &StoredConnection, used: akhsia_ai::limits::TokenTotals) -> String {
    let limits = stored.connection.limits;
    let line = |period: &str, used: u64, limit: Option<u64>| match limit {
        Some(limit) => format!("{period}: {} of {} tokens", grouped(used), grouped(limit)),
        None => format!("{period}: {} tokens", grouped(used)),
    };
    format!(
        "Tokens used by {}\n{}\n{}",
        stored.connection.title(),
        line("Today", used.today, limits.daily),
        line("This month", used.this_month, limits.monthly)
    )
}

struct Panel {
    session: ChatSession,
    widgets: Widgets,
    /// The items near the view, which are the only ones with widgets.
    views: RefCell<BTreeMap<usize, ItemView>>,
    /// What the user did to each item, which outlasts its widgets.
    kept: RefCell<Vec<Kept>>,
    /// The items whose text has grown since it was last shown, and what shows it.
    grown: RefCell<BTreeSet<usize>>,
    grown_due: RefCell<Option<glib::SourceId>>,
    /// Which times the user wants to see.
    showing: Cell<Showing>,
    /// Runs when a time shown in the chat reads differently next. Only while the chat is on screen.
    times_due: RefCell<Option<glib::SourceId>>,
    /// Counts the seconds of the running turn. Only while the chat is on screen.
    counting: RefCell<Option<glib::SourceId>>,
    actions: RefCell<Option<Rc<Actions>>>,
    choices: RefCell<Choices>,
    refreshing: Cell<bool>,
    /// Whether the view stays at the end as text arrives. Reading further up stops it.
    follow: Cell<bool>,
    /// The most urgent kind of message the user has not seen, which colours the control.
    unseen: Cell<Option<Unseen>>,
    /// The choices listed for what is being typed, when some are listed.
    completion: RefCell<Option<completion::Completions>>,
    /// Set by Escape, so that the choices stay hidden until the text changes.
    completion_dismissed: Cell<bool>,
    /// The open reports, by id and title, as last asked for when a `@` was typed.
    reports: RefCell<Vec<(u64, String)>>,
    /// The images attached to the message being written.
    staged: RefCell<Vec<Staged>>,
    model_action: gio::SimpleAction,
    reasoning_action: gio::SimpleAction,
    thinking_action: gio::SimpleAction,
}

impl Panel {
    /// Brings the times of one item up to date.
    fn show_item_times(&self, index: usize) {
        let (showing, now) = (self.showing.get(), self.session.now());
        let item = self.session.times(index).and_then(|item| times::item(&item, showing, now));
        let turn = self.session.turn_ended_at(index).filter(|_| showing.durations).map(times::turn);
        if let Some(view) = self.views.borrow().get(&index) {
            view.show_times(item.as_ref(), turn.as_deref());
        }
        // A response shows its own time beside its button, on a line that is always there.
        let own = item.is_some() && !self.session.is_response(index);
        self.widgets.items.set_lines(index, i32::from(own) + i32::from(turn.is_some()));
    }

    /// Brings every time in the chat up to date, and keeps them so while the chat is on screen.
    fn show_times(self: &Rc<Self>) {
        for index in 0..self.session.item_count() {
            self.show_item_times(index);
        }
        self.time_next_change();
        self.count();
    }

    /// Waits for the moment at which a time in the chat reads differently.
    fn time_next_change(self: &Rc<Self>) {
        if let Some(due) = self.times_due.borrow_mut().take() {
            due.remove();
        }
        if !self.showing.get().timestamps || !self.widgets.scrolled.is_mapped() {
            return;
        }
        let items = (0..self.session.item_count()).filter_map(|index| self.session.times(index));
        let Some(wait) = times::next_change(items, self.session.now()) else { return };
        let panel = Rc::downgrade(self);
        // A little late rather than early, when nothing would have changed yet.
        let due = glib::timeout_add_local_once(wait + std::time::Duration::from_millis(50), move || {
            if let Some(panel) = panel.upgrade() {
                panel.times_due.borrow_mut().take();
                panel.show_times();
            }
        });
        *self.times_due.borrow_mut() = Some(due);
    }

    /// Shows how long the running turn has taken, and counts on every second.
    fn count(self: &Rc<Self>) {
        let took = self.session.turn_running().filter(|_| self.showing.get().durations);
        self.widgets.elapsed.set_visible(took.is_some());
        if let Some(took) = took {
            self.widgets.elapsed.set_text(&times::running(took));
        }
        if took.is_none() || !self.widgets.scrolled.is_mapped() {
            if let Some(counting) = self.counting.borrow_mut().take() {
                counting.remove();
            }
            return;
        }
        if self.counting.borrow().is_some() {
            return;
        }
        let panel = Rc::downgrade(self);
        let counting = glib::timeout_add_local(std::time::Duration::from_secs(1), move || {
            let Some(panel) = panel.upgrade() else { return glib::ControlFlow::Break };
            if let Some(took) = panel.session.turn_running() {
                panel.widgets.elapsed.set_text(&times::running(took));
            }
            glib::ControlFlow::Continue
        });
        *self.counting.borrow_mut() = Some(counting);
    }

    /// Takes over which times the user wants to see.
    fn show_chosen_times(self: &Rc<Self>) {
        let preferences = self.session.service().preferences();
        let showing = Showing { timestamps: preferences.show_timestamps, durations: preferences.show_durations };
        if self.showing.replace(showing) != showing {
            self.show_times();
        }
    }

    fn scroll_to_end(&self) {
        let adjustment = self.widgets.scrolled.vadjustment();
        adjustment.set_value(adjustment.upper() - adjustment.page_size());
    }

    /// Whether the view is at the end, within the few pixels that count as the end.
    fn at_end(adjustment: &gtk::Adjustment) -> bool {
        adjustment.value() + adjustment.page_size() >= adjustment.upper() - AT_END_PX
    }

    /// Records whether the view is at the end. Being at the end has seen everything, so the control goes.
    fn set_following(&self, following: bool) {
        self.follow.set(following);
        self.widgets.items.stay_at_end(following);
        if following {
            self.unseen.set(None);
            self.widgets.jump.set_reveal_child(false);
        }
    }

    /// Shows the control for something new below the view, coloured for the most urgent thing not yet seen.
    fn show_jump(&self, kind: Unseen) {
        let worst = self.unseen.get().map_or(kind, |seen| seen.max(kind));
        self.unseen.set(Some(worst));
        let button = &self.widgets.jump_button;
        for class in ["ai-jump-prompt", "ai-jump-error"] {
            button.remove_css_class(class);
        }
        match worst {
            Unseen::Prompt => button.add_css_class("ai-jump-prompt"),
            Unseen::Error => button.add_css_class("ai-jump-error"),
            Unseen::Reply => {}
        }
        self.widgets.jump.set_reveal_child(true);
    }

    /// Shows text that has grown a little later, together with what arrives until then. Text comes in many small
    /// pieces, and each time it is shown all of it is read and laid out again.
    fn show_grown_soon(self: &Rc<Self>, index: usize) {
        self.grown.borrow_mut().insert(index);
        if self.grown_due.borrow().is_some() {
            return;
        }
        let panel = Rc::downgrade(self);
        let due = glib::timeout_add_local_once(GROWN_EVERY, move || {
            if let Some(panel) = panel.upgrade() {
                panel.grown_due.borrow_mut().take();
                panel.show_grown();
            }
        });
        *self.grown_due.borrow_mut() = Some(due);
    }

    fn show_grown(self: &Rc<Self>) {
        if let Some(due) = self.grown_due.borrow_mut().take() {
            due.remove();
        }
        for index in std::mem::take(&mut *self.grown.borrow_mut()) {
            self.show_item(crate::assistant::transcript::Change::Updated(index));
            self.show_item_times(index);
        }
    }

    fn update(self: &Rc<Self>, update: &Update) {
        match update {
            Update::Transcript(change) => {
                use crate::assistant::transcript::Change;
                if let Change::Updated(index) = *change
                    && self.session.grows(index)
                {
                    self.show_grown_soon(index);
                    return;
                }
                self.show_grown();
                self.show_item(*change);
                match *change {
                    Change::Updated(index) => self.show_item_times(index),
                    Change::Added(index) => {
                        // What came before it may have ended with it.
                        if let Some(before) = index.checked_sub(1) {
                            self.show_item_times(before);
                        }
                        self.show_item_times(index);
                        self.time_next_change();
                    }
                }
            }
            Update::Cleared => {
                self.staged.borrow_mut().clear();
                self.empty_staged_row();
                self.grown.borrow_mut().clear();
                self.show_grown();
                self.widgets.items.clear();
                self.views.borrow_mut().clear();
                self.kept.borrow_mut().clear();
                self.set_following(true);
                self.show_empty();
                self.show_times();
            }
            Update::Activity => {
                // Among others when a turn ends, which must not leave the end of its text waiting.
                self.show_grown();
                self.show_activity();
                self.show_times();
            }
            Update::Steering => {
                self.show_queued();
                self.update_send();
            }
            Update::Unsent { words, images } => self.put_back(words, images),
            Update::Selection => self.show_choices(),
            Update::Gates => self.widgets.gates.show(&self.session.open_gates()),
        }
    }

    fn show_item(self: &Rc<Self>, change: crate::assistant::transcript::Change) {
        use crate::assistant::transcript::Change;
        match change {
            Change::Added(index) => {
                let Some(item) = self.session.item(index) else { return };
                // The user's own message brings the view back to the end.
                if matches!(item, Item::User(_)) {
                    self.set_following(true);
                } else if !self.follow.get() {
                    // Something new arrived below what the user is reading.
                    self.show_jump(unseen_of(&item));
                }
                self.kept.borrow_mut().push(Kept::default());
                self.widgets.items.add();
                self.show_empty();
            }
            Change::Updated(index) => {
                // One that is not loaded is built from the item's newest form when it is.
                self.widgets.items.adopt(index);
                if let Some(view) = self.views.borrow_mut().get_mut(&index)
                    && let (Some(item), Some(actions)) = (self.session.item(index), self.actions.borrow().clone())
                {
                    view.update(&item, &actions);
                }
            }
        }
    }

    /// Builds the widget of an item that comes near the view.
    fn build_item(&self, index: usize) -> gtk::Widget {
        let (item, kept, actions) = (self.session.item(index), self.kept.borrow().get(index).cloned(), self.actions.borrow().clone());
        let (Some(item), Some(kept), Some(actions)) = (item, kept, actions) else {
            return gtk::Box::new(gtk::Orientation::Vertical, 0).upcast();
        };
        let view = ItemView::new(&item, &kept, &actions);
        let widget = view.widget.clone().upcast();
        let (showing, now) = (self.showing.get(), self.session.now());
        let item = self.session.times(index).and_then(|item| times::item(&item, showing, now));
        let turn = self.session.turn_ended_at(index).filter(|_| showing.durations).map(times::turn);
        view.show_times(item.as_ref(), turn.as_deref());
        self.views.borrow_mut().insert(index, view);
        widget
    }

    fn show_empty(&self) {
        let empty = self.session.item_count() == 0;
        self.widgets.empty.set_visible(empty);
        self.widgets.set_up.set_visible(self.choices.borrow().connections.is_empty());
    }

    fn show_activity(&self) {
        let activity = self.session.activity();
        self.widgets.progress.set_visible(activity.is_some());
        if let Some(activity) = &activity {
            self.widgets.status.set_text(&activity_text(activity));
            self.widgets.dots.set_visible(*activity != Activity::AwaitingApproval);
        }
        let running = activity.is_some();
        self.widgets.send.set_tooltip_text(Some(if running { "Send While It Works" } else { "Send" }));
        self.update_send();
    }

    /// The message that waits for the running turn stays below the conversation until it is sent.
    fn show_queued(&self) {
        // Waiting, though the turn can no longer be interrupted for it: that has been done.
        let sending = self.session.queued().is_some() && !self.session.can_send_now();
        self.widgets.queued_heading.set_label(if sending { SENDING } else { NOT_SENT });
        let queued = self.session.queued();
        self.widgets.queued.set_visible(queued.is_some());
        self.widgets.queued_text.set_text(queued.as_deref().unwrap_or_default());
    }

    /// Puts a message that was not sent back in front of what is being written, with its images.
    fn put_back(self: &Rc<Self>, text: &str, images: &[ChatImage]) {
        let buffer = self.widgets.input.buffer();
        let written = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        if written.trim().is_empty() {
            buffer.set_text(text);
        } else if !text.is_empty() {
            buffer.set_text(&format!("{text}\n\n{written}"));
        }
        let back = images.iter().filter_map(|image| {
            let png = self.session.service().images().png(&image.id).ok()?;
            let picture = gdk::Texture::from_bytes(&glib::Bytes::from(&png)).ok()?;
            Some(Staged { image: image.clone(), thumbnail: card_thumbnail(&picture, &png), picture })
        });
        self.staged.borrow_mut().splice(..0, back);
        self.show_staged();
        self.update_send();
    }

    fn update_send(&self) {
        let buffer = self.widgets.input.buffer();
        let written = !buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).trim().is_empty() || !self.staged.borrow().is_empty();
        let ready = !self.choices.borrow().connections.is_empty();
        self.widgets.send.set_sensitive(written && ready);
        // A message that already carries the most images takes no more, so the + button says so.
        let full = self.staged.borrow().len() >= chat_images::MAX_PER_MESSAGE;
        self.widgets.attach.set_sensitive(!full);
        self.widgets.attach.set_tooltip_text(Some(&if full {
            format!("A message can carry up to {} images", chat_images::MAX_PER_MESSAGE)
        } else {
            String::from("Attach an image")
        }));
        // While a turn runs, Stop takes the place of Send, which joins it once something is written.
        let running = self.session.is_running();
        self.widgets.stop_shown.set_reveal_child(running);
        self.widgets.send_shown.set_reveal_child(!running || written);
        self.widgets.hint.set_label(if self.session.can_send_now() { SEND_NOW_HINT } else { CANCEL_HINT });
        self.widgets.hint_shown.set_reveal_child(running && self.widgets.focus.contains_focus());
        self.claim_escape();
    }

    /// Tells the window whether the composer has a use for Escape now: to hide the choices listed at the cursor, or to
    /// send what is waiting or stop the turn that runs. Otherwise the window keeps Escape for its own use.
    fn claim_escape(&self) {
        if self.session.is_running() || self.choices_shown() {
            self.widgets.input.add_css_class(super::TAKES_ESCAPE);
        } else {
            self.widgets.input.remove_css_class(super::TAKES_ESCAPE);
        }
    }

    fn show_choices(&self) {
        self.refreshing.set(true);
        let connections = self.session.service().connections();
        let selection = self.session.selection();
        let chosen: Option<&StoredConnection> =
            connections.iter().find(|stored| Some(&stored.connection.id) == selection.connection.as_ref());
        let model = chosen.and_then(|stored| selection.model_id(stored));
        let mut models: Vec<String> = chosen.map(|stored| stored.models.iter().map(|model| model.id.clone()).collect()).unwrap_or_default();
        if let Some(model) = &model
            && !models.contains(model)
        {
            models.insert(0, model.clone());
        }
        let levels = chosen.and_then(|stored| selection.model_info(stored)).map(|info| info.reasoning_levels.clone()).unwrap_or_default();

        let fill = |drop: &gtk::DropDown, names: &[&str], selected: Option<usize>| {
            drop.set_model(Some(&gtk::StringList::new(names)));
            drop.set_selected(selected.and_then(|index| u32::try_from(index).ok()).unwrap_or(0));
            drop.set_sensitive(!names.is_empty());
        };
        let titles: Vec<String> = connections.iter().map(|stored| stored.connection.title()).collect();
        let ids: Vec<String> = connections.iter().map(|stored| stored.connection.id.clone()).collect();
        let connection_at = selection.connection.as_ref().and_then(|id| ids.iter().position(|other| other == id));
        fill(&self.widgets.connection, &titles.iter().map(String::as_str).collect::<Vec<_>>(), connection_at);
        let model_at = model.as_ref().and_then(|model| models.iter().position(|other| other == model));
        fill(&self.widgets.model, &models.iter().map(String::as_str).collect::<Vec<_>>(), model_at);
        let mut names = vec![DEFAULT_REASONING];
        names.extend(levels.iter().map(|level| level.label()));
        let level_at = selection.reasoning.and_then(|level| levels.iter().position(|other| *other == level)).map(|index| index + 1);
        fill(&self.widgets.reasoning, &names, level_at);
        self.widgets.reasoning.set_sensitive(!levels.is_empty());

        self.model_action.set_state(&model.unwrap_or_default().to_variant());
        self.reasoning_action.set_state(&selection.reasoning.map_or("", ReasoningLevel::id).to_variant());
        self.thinking_action.set_state(&selection.show_thinking.to_variant());
        *self.choices.borrow_mut() = Choices { connections: ids, models, levels };
        self.refreshing.set(false);
        self.show_overflow();
        self.show_empty();
        self.update_send();
    }

    /// The overflow menu holds what no longer fits beside it, and the rest.
    fn show_overflow(&self) {
        let menu = gio::Menu::new();
        let choices = self.choices.borrow();
        if !self.widgets.model.is_visible() && !choices.models.is_empty() {
            let models = gio::Menu::new();
            for model in &choices.models {
                let item = gio::MenuItem::new(Some(model), None);
                item.set_action_and_target_value(Some("chat.model"), Some(&model.to_variant()));
                models.append_item(&item);
            }
            menu.append_submenu(Some("Model"), &models);
        }
        // Whenever its chooser is hidden, even for a model without levels, where it holds only the default; otherwise
        // the choice would vanish from the panel instead of moving here.
        if !self.widgets.reasoning.is_visible() {
            let levels = gio::Menu::new();
            for (id, name) in std::iter::once(("", DEFAULT_REASONING)).chain(choices.levels.iter().map(|level| (level.id(), level.label()))) {
                let item = gio::MenuItem::new(Some(name), None);
                item.set_action_and_target_value(Some("chat.reasoning"), Some(&id.to_variant()));
                levels.append_item(&item);
            }
            menu.append_submenu(Some("Reasoning Level"), &levels);
        }
        menu.append(Some("Show Thinking"), Some("chat.thinking"));
        menu.append(Some("Review Changes…"), Some("chat.changes"));
        self.widgets.overflow.set_menu_model(Some(&menu));
    }

    /// Sends what is written: as a new message, or to the turn that is running.
    fn send_written(&self) {
        let buffer = self.widgets.input.buffer();
        let text = self.typed_text();
        if let Some(command) = commands::parse(&text) {
            buffer.set_text("");
            self.run_command(command);
            return;
        }
        let images: Vec<ChatImage> = self.staged.borrow().iter().map(|staged| staged.image.clone()).collect();
        let text = commands::resolve_mentions(&text, &self.reports.borrow());
        let sent = if self.session.is_running() { self.session.steer_with(&text, &images) } else { self.session.send_with(&text, &images) };
        if sent {
            buffer.set_text("");
            self.staged.borrow_mut().clear();
            self.empty_staged_row();
        }
    }

    /// Takes the images off the message being written, and empties their row.
    fn empty_staged_row(&self) {
        self.widgets.staged.set_visible(false);
        while let Some(child) = self.widgets.staged.first_child() {
            self.widgets.staged.remove(&child);
        }
    }

    /// Adds a picture to the message being written, once it is kept in the chat's store.
    /// `source` is the hash of the file the picture came from; a picture with no file is its own source.
    fn stage(self: &Rc<Self>, texture: gdk::Texture, name: &str, source: Option<String>) {
        if self.staged.borrow().len() >= chat_images::MAX_PER_MESSAGE {
            self.session.warning(format!("A message can carry up to {} images.", chat_images::MAX_PER_MESSAGE));
            return;
        }
        let png = texture.save_to_png_bytes().to_vec();
        let thumbnail = card_thumbnail(&texture, &png);
        let (width, height) = (texture.width().max(0) as u32, texture.height().max(0) as u32);
        let source = source.unwrap_or_else(|| crate::image_support::image_source_hash(&png));
        match self.session.add_image(name, &source, &png, width, height) {
            Ok(image) => {
                self.staged.borrow_mut().push(Staged { image, picture: texture, thumbnail });
                self.show_staged();
                self.update_send();
            }
            Err(reason) => self.session.warning(reason),
        }
    }

    /// Adds picked files to the message being written: the images that fit, and a notice for the others.
    /// Adds picked files to the message being written, one at a time, so that the chat can show that it is busy. The
    /// refusals are shown together in one alert after the last file, and `done` runs then.
    fn add_files(self: &Rc<Self>, files: Vec<gio::File>, parent: Option<gtk::Window>, done: impl FnOnce() + 'static) {
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let mut refused = Vec::new();
            for file in files {
                // Each file has a turn of the main loop of its own, so that a spinner keeps turning while they are read.
                glib::timeout_future(std::time::Duration::from_millis(1)).await;
                let Some(panel) = weak.upgrade() else { break };
                let picked = PickedFile::read(&file);
                let verdict = picked.verdict.as_ref().map(|_| ()).map_err(|refusal| *refusal);
                let choice = chat_images::choose_attachments(&[(picked.name.clone(), verdict)], panel.staged.borrow().len());
                if !choice.accepted.is_empty()
                    && let Ok((texture, source)) = &picked.verdict
                {
                    panel.stage(texture.clone(), &picked.name, Some(source.clone()));
                }
                refused.extend(choice.refused);
            }
            if !refused.is_empty() {
                show_refusals(parent.as_ref(), &refused);
            }
            done();
        });
    }

    /// Takes one picture off the message being written.
    fn unstage(self: &Rc<Self>, id: &str) {
        self.staged.borrow_mut().retain(|staged| staged.image.id != id);
        self.show_staged();
        self.update_send();
    }

    /// Shows the pictures of the message being written, each with a control that takes it off.
    fn show_staged(self: &Rc<Self>) {
        self.empty_staged_row();
        let staged = self.staged.borrow();
        for item in staged.iter() {
            // A card: the thumbnail at the top, with a button to take the image off over its corner, and the name below,
            // cut short to fit, with the whole of it on hover.
            let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
            card.add_css_class("card");
            card.add_css_class("ai-card");
            card.set_halign(gtk::Align::Start);
            card.set_margin_top(2);
            card.set_margin_bottom(2);
            let picture = gtk::Picture::for_paintable(&item.thumbnail);
            picture.set_content_fit(gtk::ContentFit::Cover);
            picture.set_can_shrink(false);
            let thumb = gtk::Overlay::new();
            thumb.set_child(Some(&picture));
            let remove = gtk::Button::builder()
                .icon_name("window-close-symbolic")
                .tooltip_text("Take this image off the message")
                .css_classes(["flat", "circular"])
                .build();
            let id = item.image.id.clone();
            let weak = Rc::downgrade(self);
            remove.connect_clicked(move |_| {
                if let Some(panel) = weak.upgrade() {
                    panel.unstage(&id);
                }
            });
            // The button sits on a white region in the card's top right corner, so that it shows over a dark picture too.
            let corner = gtk::Box::builder().css_classes(["ai-card-corner"]).halign(gtk::Align::End).valign(gtk::Align::Start).build();
            corner.append(&remove);
            thumb.add_overlay(&corner);
            let label = gtk::Label::builder()
                .label(&item.image.name)
                .tooltip_text(&item.image.name)
                .ellipsize(pango::EllipsizeMode::End)
                .max_width_chars(12)
                .margin_start(6)
                .margin_end(6)
                .margin_bottom(4)
                .build();
            card.append(&thumb);
            card.append(&label);
            self.widgets.staged.append(&card);
        }
        self.widgets.staged.set_visible(!staged.is_empty());
    }

    /// An item, or a part of it, as Markdown that says what it is.
    fn formatted(&self, index: usize, part: super::formatted::Part) -> Option<String> {
        let times = self.session.times(index).and_then(|times| times::copied(&times, self.showing.get()));
        Some(super::formatted::item(&self.session.item(index)?, self.kept.borrow().get(index)?, part, times.as_deref()))
    }

    /// Copies what is selected in the message being written when the keyboard is there, and else in the chat. The chat's
    /// selection can be copied from the message too, as long as nothing is selected in it.
    fn copy(&self, formatted: bool) {
        let input = &self.widgets.input;
        if input.has_focus() && input.buffer().has_selection() {
            input.emit_copy_clipboard();
        } else {
            self.widgets.items.copy(formatted);
        }
    }

    /// Pastes from the clipboard into the message. A picture is attached, files, or paths to files, are added, and
    /// anything else is pasted as text. Returns whether the paste was taken over, so the composer does not paste it too.
    fn paste_from_clipboard(self: &Rc<Self>) -> bool {
        if self.widgets.input.clipboard().formats().contains_type(gdk::Texture::static_type()) {
            return self.staged_clipboard_picture();
        }
        let clipboard = self.widgets.input.clipboard();
        let formats = clipboard.formats();
        if !(formats.contains_type(gdk::FileList::static_type()) || formats.contain_mime_type("text/uri-list") || formats.contains_type(String::static_type())) {
            return false;
        }
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let Some(panel) = weak.upgrade() else { return };
            match clipboard_files(&clipboard).await {
                Some(files) => {
                    let window = panel.widgets.input.root().and_downcast::<gtk::Window>();
                    panel.add_files(files, window, || {});
                }
                None => panel.widgets.input.buffer().paste_clipboard(&clipboard, None, true),
            }
        });
        true
    }

    /// Attaches a picture from the clipboard, when the clipboard holds one. Returns whether it did.
    fn staged_clipboard_picture(self: &Rc<Self>) -> bool {
        let clipboard = self.widgets.input.clipboard();
        if !clipboard.formats().contains_type(gdk::Texture::static_type()) {
            return false;
        }
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            if let Ok(Some(texture)) = clipboard.read_texture_future().await
                && let Some(panel) = weak.upgrade()
            {
                panel.stage(texture, "pasted image.png", None);
            }
        });
        true
    }

    /// Carries out a command of the composer, in place of sending it.
    fn run_command(&self, command: &commands::Command) {
        let session = &self.session;
        match command.name {
            "/new" => session.new_conversation(),
            "/stop" => session.stop(),
            "/retry" => {
                session.retry();
            }
            "/compact" => {
                session.compact_now();
            }
            "/continue" => {
                session.send("Continue.");
            }
            "/reports" => session.list_reports(),
            "/model" => self.open_picker(self.model_picker(), "There are no models to choose from. Set up a connection first."),
            "/connection" => self.open_picker(self.connection_picker(), "There are no connections. Set one up first."),
            "/reasoning" => self.open_picker(self.reasoning_picker(), "This model has no reasoning levels to choose from."),
            "/thinking" => self.open_picker(completion::thinking_picker(session.selection().show_thinking), ""),
            "/usage" => self.tell_usage(),
            "/revoke" => {
                if session.open_gates().is_empty() {
                    session.information("No approvals are remembered.");
                } else {
                    session.revoke_all();
                    session.information("Every remembered approval was forgotten. The assistant asks again next time.");
                }
            }
            "/copy" => match session.last_reply() {
                Some(text) => {
                    if let Some(display) = gdk::Display::default() {
                        display.clipboard().set_text(&text);
                        super::selecting::tell_copied(&self.widgets.items, &text);
                    }
                }
                None => session.information("There is no reply to copy yet."),
            },
            "/help" => session.information(
                commands::COMMANDS.iter().map(|command| format!("{} : {}", command.name, command.summary)).collect::<Vec<_>>().join("\n"),
            ),
            _ => {}
        }
    }

    /// What is written in the composer.
    fn typed_text(&self) -> String {
        let buffer = self.widgets.input.buffer();
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string()
    }

    /// Lists a picker at the cursor, or says why there is nothing to choose from.
    fn open_picker(&self, picker: Option<completion::Completions>, nothing: &str) {
        let Some(picker) = picker else {
            self.session.information(nothing);
            return;
        };
        let buffer = self.widgets.input.buffer();
        let cursor = buffer.iter_at_offset(buffer.cursor_position());
        self.list_choices(picker, &cursor);
    }

    /// The connections that can be chosen, with the current one checked.
    fn connection_picker(&self) -> Option<completion::Completions> {
        let connections: Vec<(String, String)> = self
            .session
            .service()
            .connections()
            .iter()
            .map(|stored| (stored.connection.id.clone(), stored.connection.title()))
            .collect();
        completion::connection_picker(&connections, self.session.selection().connection.as_deref())
    }

    /// The models of the current connection, as the model chooser lists them, with the current one checked.
    fn model_picker(&self) -> Option<completion::Completions> {
        let selection = self.session.selection();
        let current = self
            .session
            .service()
            .connections()
            .into_iter()
            .find(|stored| Some(&stored.connection.id) == selection.connection.as_ref())
            .and_then(|stored| selection.model_id(&stored));
        completion::model_picker(&self.choices.borrow().models, current.as_deref())
    }

    /// The reasoning levels of the current model, with the current one checked.
    fn reasoning_picker(&self) -> Option<completion::Completions> {
        completion::reasoning_picker(DEFAULT_REASONING, &self.choices.borrow().levels, self.session.selection().reasoning)
    }

    /// Says how many tokens the current connection has used today and this month, and its limits.
    fn tell_usage(&self) {
        let selection = self.session.selection();
        let session = self.session.clone();
        let Some(stored) = selection.connection.as_deref().and_then(|id| session.service().connection(id)) else {
            return session.information("There is no connection, so no tokens have been used.");
        };
        glib::spawn_future_local(async move {
            session.information(match session.service().usage(&stored.connection.id).await {
                Ok(used) => usage_text(&stored, used),
                Err(_) => String::from("The tokens used could not be read. Try again."),
            });
        });
    }

    /// Takes a choice of a picker: it changes the chat's selection the same way the choosers do.
    fn apply_pick(&self, pick: completion::Pick) {
        use completion::Pick;
        let session = &self.session;
        match pick {
            Pick::Connection(id) => session.choose_connection(&id),
            Pick::Model(model) => session.adjust(|selection| selection.model = Some(model)),
            Pick::Reasoning(level) => session.adjust(|selection| selection.reasoning = level),
            Pick::Thinking(shown) => session.adjust(|selection| selection.show_thinking = shown),
        }
    }

    /// Works out what is listed for what is typed at the cursor. The choices are offered only where the text before
    /// the cursor completes a command or a report, and the text after the cursor is empty or starts with a space: a
    /// choice is not offered over a word. Escape hides them until the text changes.
    fn refresh_completion(&self) {
        let buffer = self.widgets.input.buffer();
        // A picker stays listed until something is typed.
        if self.completion.borrow().as_ref().is_some_and(|completions| completions.picker) && buffer.char_count() == 0 {
            return;
        }
        let cursor = buffer.iter_at_offset(buffer.cursor_position());
        let after = buffer.text(&cursor, &buffer.end_iter(), false);
        let completions = if self.completion_dismissed.get() || !(after.is_empty() || after.starts_with(char::is_whitespace)) {
            None
        } else {
            let before = buffer.text(&buffer.start_iter(), &cursor, false);
            completion::complete(&before, &self.reports.borrow())
        };
        match completions {
            Some(completions) => self.list_choices(completions, &cursor),
            None => self.hide_choices(),
        }
    }

    /// Lists the choices at the cursor, with the first one highlighted. Up to eight show; the rest scroll.
    fn list_choices(&self, completions: completion::Completions, cursor: &gtk::TextIter) {
        // The same choices as are listed already are left as they are, so that the rows are not rebuilt under them.
        let unchanged = self.completion.borrow().as_ref() == Some(&completions);
        if !unchanged {
            let list = &self.widgets.choice_list;
            while let Some(row) = list.row_at_index(0) {
                list.remove(&row);
            }
            for choice in &completions.choices {
                list.append(&choice_row(choice));
            }
            let start = completions.choices.iter().position(|choice| choice.checked == Some(true)).unwrap_or(0);
            list.select_row(list.row_at_index(start as i32).as_ref());
            // The height of the rows that are listed at most, measured from a row, so that it follows the text size.
            let row_height = list.row_at_index(0).map_or(0, |row| row.measure(gtk::Orientation::Vertical, -1).1);
            let rows = (completions.choices.len() as i32).min(MAX_CHOICES_LISTED);
            // Exactly as tall as the rows listed, so that a short list has no empty room under its rows.
            self.widgets.choice_scroll.set_min_content_height(-1);
            self.widgets.choice_scroll.set_max_content_height(if row_height > 0 { row_height * MAX_CHOICES_LISTED } else { -1 });
            self.widgets.choice_scroll.set_min_content_height(if row_height > 0 { row_height * rows } else { -1 });
            // A scroll bar wants room for its own least length, which would leave a short list taller than its rows.
            let scrolls = completions.choices.len() > MAX_CHOICES_LISTED as usize;
            self.widgets.choice_scroll.set_vscrollbar_policy(if scrolls { gtk::PolicyType::Automatic } else { gtk::PolicyType::Never });
            self.centre_choice(start as i32, row_height);
            *self.completion.borrow_mut() = Some(completions);
        }
        self.place_choices();
    }

    /// Scrolls the list so that the choice at `index` is in the middle of what shows, or as near the middle as the ends
    /// of the list allow. It is done once the list has its size, which it does not have yet while it is being filled.
    fn centre_choice(&self, index: i32, row_height: i32) {
        let scroll = &self.widgets.choice_scroll;
        let adjustment = scroll.vadjustment();
        adjustment.set_value(0.0);
        if index == 0 || row_height <= 0 {
            return;
        }
        let middle = f64::from(index * row_height) + f64::from(row_height) / 2.0;
        scroll.add_tick_callback(move |_, _| {
            let page = adjustment.page_size();
            // Not laid out yet: try again at the next frame.
            if page <= 0.0 {
                return glib::ControlFlow::Continue;
            }
            adjustment.set_value((middle - page / 2.0).clamp(adjustment.lower(), adjustment.upper() - page));
            glib::ControlFlow::Break
        });
    }

    /// Places the list as wide as the composer and lined up with its left edge. It sits above the composer, held by its
    /// bottom edge just above the composer's top, so that it grows upward whatever height it takes and never covers the
    /// box being typed in; where there is no room above, it goes below the composer instead.
    fn place_choices(&self) {
        let layer = &self.widgets.choice_layer;
        let composer = &self.widgets.composer;
        let Some((left, top)) = composer.translate_coordinates(layer, 0.0, 0.0) else {
            return;
        };
        let width = composer.width().min((f64::from(layer.width()) - left).max(0.0) as i32).max(0);
        self.widgets.choice_box.set_size_request(width, -1);
        self.widgets.choice_box.set_margin_start(left.round().max(0.0) as i32);
        self.widgets.choice_box.set_visible(true);
        self.claim_escape();
        let top = top.round() as i32;
        let choices = &self.widgets.choice_box;
        // A small gap keeps the list off the line's glyphs.
        if top - self.choices_height() - CHOICE_GAP >= 0 {
            choices.set_valign(gtk::Align::End);
            choices.set_margin_top(0);
            choices.set_margin_bottom((layer.height() - top + CHOICE_GAP).max(0));
        } else {
            choices.set_valign(gtk::Align::Start);
            choices.set_margin_bottom(0);
            choices.set_margin_top(top + composer.height() + CHOICE_GAP);
        }
    }

    /// The height the list takes: its rows, up to eight of them, with the frame around them.
    fn choices_height(&self) -> i32 {
        let list = &self.widgets.choice_list;
        let count = self.completion.borrow().as_ref().map_or(0, |completions| completions.choices.len()).min(MAX_CHOICES_LISTED as usize) as i32;
        let row_height = list.row_at_index(0).map_or(0, |row| row.measure(gtk::Orientation::Vertical, -1).1);
        count * row_height + FRAME_HEIGHT
    }

    fn hide_choices(&self) {
        self.widgets.choice_box.set_visible(false);
        *self.completion.borrow_mut() = None;
        self.claim_escape();
    }

    /// Closes the list for a click on `picked`, unless it is in the list or in the composer, where a click moves the
    /// cursor or takes a choice.
    fn clicked(&self, picked: Option<&gtk::Widget>) {
        let inside = |widget: &gtk::Widget| {
            picked.is_some_and(|picked| picked == widget || picked.is_ancestor(widget))
        };
        if self.choices_shown() && !inside(self.widgets.choice_box.upcast_ref()) && !inside(self.widgets.composer.upcast_ref()) {
            self.hide_choices();
        }
    }

    fn choices_shown(&self) -> bool {
        self.widgets.choice_box.is_visible()
    }

    /// Moves the highlight up or down the choices, and keeps the highlighted one in view.
    fn move_choice(&self, step: i32) {
        let list = &self.widgets.choice_list;
        let count = self.completion.borrow().as_ref().map_or(0, |completions| completions.choices.len()) as i32;
        if count == 0 {
            return;
        }
        let current = list.selected_row().map_or(0, |row| row.index());
        let Some(row) = list.row_at_index((current + step).clamp(0, count - 1)) else { return };
        list.select_row(Some(&row));
        if let Some(bounds) = row.compute_bounds(list) {
            let adjustment = self.widgets.choice_scroll.vadjustment();
            let (top, bottom) = (f64::from(bounds.y()), f64::from(bounds.y() + bounds.height()));
            if top < adjustment.value() {
                adjustment.set_value(top);
            } else if bottom > adjustment.value() + adjustment.page_size() {
                adjustment.set_value(bottom - adjustment.page_size());
            }
        }
    }

    /// Takes the highlighted choice: what was typed for it is replaced by the choice. Returns whether there was one.
    fn accept_choice(&self) -> bool {
        let index = self.widgets.choice_list.selected_row().map_or(0, |row| row.index() as usize);
        self.accept_index(index)
    }

    /// Takes the choice at `index` of the list, as [`Self::accept_choice`] does for the highlighted one.
    fn accept_index(&self, index: usize) -> bool {
        let Some(completions) = self.completion.borrow().clone() else { return false };
        let Some(choice) = completions.choices.get(index) else { return false };
        if let Some(pick) = choice.pick.clone() {
            self.hide_choices();
            self.apply_pick(pick);
            self.update_send();
            return true;
        }
        let buffer = self.widgets.input.buffer();
        let cursor = buffer.cursor_position();
        let mut from = buffer.iter_at_offset((cursor - completions.replaces as i32).max(0));
        let mut to = buffer.iter_at_offset(cursor);
        buffer.delete(&mut from, &mut to);
        buffer.insert_at_cursor(&choice.insert);
        self.hide_choices();
        self.update_send();
        true
    }
}

/// One choice as a row of the list: its name, and what it does when there is something to say.
fn choice_row(choice: &completion::Choice) -> gtk::ListBoxRow {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    line.set_hexpand(true);
    line.set_margin_start(8);
    line.set_margin_end(8);
    line.set_margin_top(3);
    line.set_margin_bottom(3);
    // A picker checks its current choice; the others keep the mark's room, so that the names line up.
    if let Some(checked) = choice.checked {
        let mark = gtk::Image::from_icon_name("object-select-symbolic");
        mark.set_opacity(if checked { 1.0 } else { 0.0 });
        mark.set_accessible_role(gtk::AccessibleRole::Presentation);
        line.append(&mark);
    }
    if choice.summary.is_empty() {
        // A report is listed by its title alone, which takes the whole row.
        line.append(&gtk::Label::builder().label(&choice.label).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["ai-choice-name"]).build());
    } else {
        // Commands line up: the names share one column, and a summary too long for the rest is cut short, with the
        // whole of it on hover.
        line.append(&gtk::Label::builder().label(&choice.label).xalign(0.0).width_chars(12).css_classes(["ai-choice-name"]).build());
        line.append(&gtk::Label::builder().label(&choice.summary).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).tooltip_text(&choice.summary).css_classes(["dim-label"]).build());
    }
    // The rows do not take the keyboard, so that clicking one leaves the composer focused and the list open until it is taken.
    let row = gtk::ListBoxRow::builder().child(&line).hexpand(true).can_focus(false).css_classes(["ai-choice"]).build();
    if choice.checked == Some(true) {
        row.update_property(&[gtk::accessible::Property::Description("Current choice")]);
    }
    row
}

fn typing_dots() -> gtk::Box {
    let bubble = gtk::Box::builder().spacing(4).css_classes(["ai-typing"]).valign(gtk::Align::Center).build();
    for class in ["first", "second", "third"] {
        bubble.append(&gtk::Box::builder().css_classes(["ai-dot", class]).valign(gtk::Align::Center).build());
    }
    bubble
}

/// What the request for approval of a call offers, in the words of the card.
fn offered(session: &ChatSession, call_id: &str) -> Extra {
    match session.offer(call_id) {
        Offer::Nothing => Extra::Nothing,
        Offer::Remember(permission) => {
            let service = session.service().clone();
            Extra::Remember {
                label: permission.gate.ticked_text(),
                minutes: permission.gate.minutes(),
                covers: format!("{}: {}", permission.gate.allows(), permission.names()),
                ticked: service.remember_choice(),
                changed: Rc::new(move |ticked| service.set_remember_choice(ticked)),
            }
        }
        Offer::EditNewReport => {
            let gates = NEW_REPORT_GATES.map(|gate| format!("{} for {} minutes", gate.title().to_lowercase(), gate.minutes()));
            Extra::NewReport { covers: format!("Create and Allow Edits also allows, on the new report only: {}.", gates.join(" and ")) }
        }
    }
}

/// What the user has not seen, from the least to the most urgent. A prompt needs an answer; an error needs attention.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Unseen {
    Reply,
    Error,
    Prompt,
}

fn unseen_of(item: &Item) -> Unseen {
    match item {
        Item::Approval { state: ApprovalState::Pending, .. } | Item::Continue(_) => Unseen::Prompt,
        Item::Error { .. } => Unseen::Error,
        _ => Unseen::Reply,
    }
}

/// The parts of the panel's header that the dock shows or hides. While the panel is in its own window, the panel's
/// header is hidden, and that window's title bar holds its own new conversation button.
#[derive(Clone)]
pub(super) struct Chrome {
    pub(super) header: gtk::Box,
    pub(super) separator: gtk::Separator,
    /// Moves the panel into a window of its own. The dock connects it.
    pub(super) detach: gtk::Button,
    pub(super) new_conversation: gtk::Button,
    /// The same action, in the title bar of the panel's own window.
    pub(super) title_new_conversation: gtk::Button,
}

impl Chrome {
    pub(super) fn new() -> Self {
        let header = gtk::Box::builder().spacing(4).margin_top(6).margin_bottom(6).margin_start(12).margin_end(6).build();
        header.append(&gtk::Image::builder().icon_name(crate::icons::AI_ICON_NAME).margin_end(4).accessible_role(gtk::AccessibleRole::Presentation).build());
        header.append(&gtk::Label::builder().label("Assistant").xalign(0.0).hexpand(true).css_classes(["heading"]).build());
        let detach = gtk::Button::builder()
            .icon_name(DETACH_ICON)
            .tooltip_text("Open in Its Own Window")
            .css_classes(["flat"])
            .build();
        let new_conversation = new_conversation_button();
        let title_new_conversation = new_conversation_button();
        Self { header, separator: gtk::Separator::new(gtk::Orientation::Horizontal), detach, new_conversation, title_new_conversation }
    }
}

/// The control pinned to the bottom of the conversation while messages the user has not seen are below the view. It is
/// not part of the scrolling: it sits over the end of the conversation, on a fade that is strongest at the bottom edge.
/// Returns the revealer that shows it and the button, which the caller connects to scroll to the end.
fn jump_to_latest() -> (gtk::Revealer, gtk::Button) {
    let button = gtk::Button::builder()
        .label("New messages available\u{2026}")
        .css_classes(["ai-jump"])
        .halign(gtk::Align::Center)
        .valign(gtk::Align::End)
        .margin_bottom(12)
        .build();
    let fade = gtk::Box::builder().css_classes(["ai-jump-fade"]).height_request(JUMP_FADE_HEIGHT).halign(gtk::Align::Fill).valign(gtk::Align::End).can_target(false).build();
    let layers = gtk::Overlay::new();
    layers.set_child(Some(&fade));
    layers.add_overlay(&button);
    let revealer = gtk::Revealer::builder()
        .child(&layers)
        .transition_type(gtk::RevealerTransitionType::Crossfade)
        .halign(gtk::Align::Fill)
        .valign(gtk::Align::End)
        .reveal_child(false)
        .can_target(false)
        .build();
    // Only the control itself takes pointer events, and only while it is shown. Everything under the fade, and the
    // conversation beneath it, keeps its clicks and its scrolling.
    layers.set_can_target(false);
    button.set_can_target(false);
    revealer.connect_reveal_child_notify({
        let button = button.clone();
        move |revealer| button.set_can_target(revealer.reveals_child())
    });
    (revealer, button)
}

/// How far from the end the view can be and still count as being at the end, in pixels.
const AT_END_PX: f64 = 4.0;

/// How often text that is arriving is shown.
const GROWN_EVERY: std::time::Duration = std::time::Duration::from_millis(50);

/// How tall the fade behind the control is. It starts clear a little above the control and is strongest at the bottom.
const JUMP_FADE_HEIGHT: i32 = 72;

fn new_conversation_button() -> gtk::Button {
    gtk::Button::builder().icon_name("chat-message-new-symbolic").tooltip_text("New Conversation").css_classes(["flat"]).build()
}

/// The stock icon of the button that moves the panel into a window of its own.
pub(super) const DETACH_ICON: &str = "window-new-symbolic";

/// A file picked for the chat, read and checked: its name, and either the picture with the hash of its file, or why it
/// cannot be added.
struct PickedFile {
    name: String,
    verdict: Result<(gdk::Texture, String), chat_images::Refusal>,
}

impl PickedFile {
    fn read(file: &gio::File) -> Self {
        let name = file.basename().map(|path| path.display().to_string()).unwrap_or_else(|| String::from("image.png"));
        let verdict = Self::check(file, &name);
        Self { name, verdict }
    }

    fn check(file: &gio::File, name: &str) -> Result<(gdk::Texture, String), chat_images::Refusal> {
        let lowered = name.to_ascii_lowercase();
        if lowered.ends_with(".svg") || lowered.ends_with(".svgz") {
            return Err(chat_images::Refusal::NotAnImage);
        }
        let (bytes, _) = file.load_bytes(gio::Cancellable::NONE).map_err(|_| chat_images::Refusal::Unreadable)?;
        if bytes.len() > chat_images::MAX_SOURCE_BYTES {
            return Err(chat_images::Refusal::TooLarge);
        }
        let texture = gdk::Texture::from_bytes(&bytes).map_err(|_| chat_images::Refusal::NotAnImage)?;
        Ok((texture, crate::image_support::image_source_hash(&bytes)))
    }
}

/// Tells the user, in one alert, which picked files could not be added and why.
/// A drop target for one kind of dropped value: a list of files, or a single file. It shows the hint while a drag is over
/// the chat, and adds the files when they are dropped.
fn drop_target(panel: &Rc<Panel>, hint: &super::drop_veil::DropVeil, pages: &DropPages) -> gtk::DropTarget {
    // One target takes both kinds of value. Two targets would let the single-file one take a list and keep only its first file.
    let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
    target.set_types(&[gdk::FileList::static_type(), gio::File::static_type()]);
    // Set while dropped files are being added, so that the veil stays up until the last one is done.
    let busy = Rc::new(Cell::new(false));
    let room_for = {
        let panel = Rc::downgrade(panel);
        move || panel.upgrade().map(|panel| chat_images::MAX_PER_MESSAGE.saturating_sub(panel.staged.borrow().len())).unwrap_or(0)
    };
    target.connect_enter({
        let (room_for, hint, pages, busy) = (room_for.clone(), hint.clone(), pages.clone(), busy.clone());
        move |_, _, _| {
            if busy.get() {
                return gdk::DragAction::empty();
            }
            let room = room_for();
            hint.set_full(room == 0);
            pages.stack.set_visible_child_name(if room == 0 { "full" } else { "idle" });
            hint.reveal();
            if room == 0 { gdk::DragAction::empty() } else { gdk::DragAction::COPY }
        }
    });
    target.connect_motion({
        let (room_for, busy) = (room_for.clone(), busy.clone());
        move |_, _, _| if busy.get() || room_for() == 0 { gdk::DragAction::empty() } else { gdk::DragAction::COPY }
    });
    target.connect_leave({
        let (hint, busy) = (hint.clone(), busy.clone());
        move |_| {
            // Leaving after a drop is not the drag leaving: the veil goes when the files are done.
            if !busy.get() {
                hint.conceal();
            }
        }
    });
    target.connect_drop({
        let (hint, panel, pages, busy) = (hint.clone(), Rc::downgrade(panel), pages.clone(), busy.clone());
        move |_, value, _, _| {
            let Some(panel) = panel.upgrade() else { return false };
            if busy.get() || room_for_panel(&panel) == 0 {
                hint.conceal();
                return false;
            }
            busy.set(true);
            hint.set_full(false);
            pages.stack.set_visible_child_name("adding");
            let window = panel.widgets.input.root().and_downcast::<gtk::Window>();
            let done = {
                let (hint, busy) = (hint.clone(), busy.clone());
                move || {
                    busy.set(false);
                    hint.conceal();
                }
            };
            panel.add_files(files_from_value(value), window, done);
            true
        }
    });
    target
}

fn room_for_panel(panel: &Panel) -> usize {
    chat_images::MAX_PER_MESSAGE.saturating_sub(panel.staged.borrow().len())
}

/// The pages the veil over the chat shows: what it takes, that files are being added, and that the message is full.
#[derive(Clone)]
struct DropPages {
    stack: gtk::Stack,
}

/// Builds the veil's pages. Each is centred in the veil, with a picture icon at the top.
fn drop_pages() -> DropPages {
    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(150).halign(gtk::Align::Center).valign(gtk::Align::Center).hexpand(true).vexpand(true).build();
    let page = |icon: &str, icon_class: &str, rows: &[gtk::Widget]| {
        let picture = gtk::Image::builder().icon_name(icon).pixel_size(64).css_classes([icon_class]).build();
        let page = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).halign(gtk::Align::Center).valign(gtk::Align::Center).margin_start(24).margin_end(24).build();
        page.append(&picture);
        for row in rows {
            page.append(row);
        }
        page
    };
    let title = |text: &str| gtk::Label::builder().label(text).css_classes(["title-4"]).wrap(true).justify(gtk::Justification::Center).build();
    let detail = |text: &str| gtk::Label::builder().label(text).css_classes(["dim-label"]).wrap(true).justify(gtk::Justification::Center).build();

    let idle = page("image-x-generic-symbolic", "dim-label", &[title("Add images to the chat").upcast(), detail("Supported formats: PNG, JPEG, GIF, WEBP, TIFF.").upcast()]);
    stack.add_named(&idle, Some("idle"));

    let spinner = gtk::Spinner::builder().spinning(true).width_request(24).height_request(24).build();
    let working = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(10).halign(gtk::Align::Center).build();
    working.append(&spinner);
    working.append(&gtk::Label::builder().label("Adding images...").css_classes(["title-4"]).build());
    let adding = page("image-x-generic-symbolic", "dim-label", &[working.upcast()]);
    stack.add_named(&adding, Some("adding"));

    let full = page("action-unavailable-symbolic", "error", &[title("Unable to add attachments").upcast(), detail("The message has the maximum number of attachments.").upcast()]);
    stack.add_named(&full, Some("full"));

    stack.set_visible_child_name("idle");
    DropPages { stack }
}

/// The files on the clipboard: a list of files, or text made only of paths and file addresses to files that exist.
/// Returns `None` when the clipboard holds anything else, so the text can be pasted as usual.
async fn clipboard_files(clipboard: &gdk::Clipboard) -> Option<Vec<gio::File>> {
    if clipboard.formats().contains_type(gdk::FileList::static_type())
        && let Ok(value) = clipboard.read_value_future(gdk::FileList::static_type(), glib::Priority::DEFAULT).await
    {
        let files = files_from_value(&value);
        if !files.is_empty() {
            return Some(files);
        }
    }
    let text = clipboard.read_text_future().await.ok().flatten()?;
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    if lines.is_empty() {
        return None;
    }
    lines.iter().map(|line| file_from_text(line)).collect()
}

/// The file that a line of text names: a file address, or an absolute path, possibly in quotes as Windows copies it.
fn file_from_text(line: &str) -> Option<gio::File> {
    let line = line.trim_matches('"');
    if line.starts_with("file://") {
        let file = gio::File::for_uri(line);
        return file.query_exists(gio::Cancellable::NONE).then_some(file);
    }
    let path = std::path::Path::new(line);
    (path.is_absolute() && path.is_file()).then(|| gio::File::for_path(path))
}

/// The width and height of a picture's card in the composer.
const CARD_WIDTH: u32 = 96;
const CARD_HEIGHT: u32 = 72;

/// The picture cropped to fill a card, so that a large picture does not make a large card.
fn card_thumbnail(texture: &gdk::Texture, png: &[u8]) -> gdk::Texture {
    match image::load_from_memory(png) {
        Ok(picture) => {
            let rgba = picture.resize_to_fill(CARD_WIDTH, CARD_HEIGHT, image::imageops::FilterType::Triangle).to_rgba8();
            let (width, height) = rgba.dimensions();
            gdk::MemoryTexture::new(width as i32, height as i32, gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from_owned(rgba.into_raw()), width as usize * 4).upcast()
        }
        Err(_) => texture.clone(),
    }
}


/// The files in a dropped value, which is either a list of files or one file.
fn files_from_value(value: &glib::Value) -> Vec<gio::File> {
    if let Ok(list) = value.get::<gdk::FileList>() {
        return list.files();
    }
    value.get::<gio::File>().map(|file| vec![file]).unwrap_or_default()
}

fn show_refusals(parent: Option<&gtk::Window>, refused: &[(String, chat_images::Refusal)]) {
    let dialog = adw::AlertDialog::new(Some("Some Files Were Not Added"), Some(&chat_images::refusal_notice(refused)));
    dialog.add_response("ok", "OK");
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("ok");
    dialog.present(parent);
}

/// Builds the panel. `close` hides it; `open_settings` shows the assistant's section of Preferences.
pub(super) fn build(session: ChatSession, close: Rc<dyn Fn()>, open_settings: Rc<dyn Fn()>, attach_folder: super::dock::AttachFolder, chrome: &Chrome) -> gtk::Widget {
    super::style::install();
    let header = &chrome.header;
    let fresh = &chrome.new_conversation;
    let shut = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text("Close").css_classes(["flat"]).build();
    header.append(&chrome.detach);
    header.append(fresh);
    header.append(&shut);

    let empty = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).valign(gtk::Align::Center).vexpand(true).build();
    empty.append(&gtk::Label::builder().label("How can I help?").wrap(true).justify(gtk::Justification::Center).css_classes(["title-3"]).build());
    let privacy = gtk::Label::builder().label(super::PRIVACY_SHORT).wrap(true).selectable(true).justify(gtk::Justification::Center).css_classes(["dim-label", "caption"]).build();
    super::approval_card::keep_unselected(&privacy);
    empty.append(&privacy);
    let set_up = gtk::Button::builder().label("Add a Provider").halign(gtk::Align::Center).css_classes(["suggested-action", "pill"]).build();
    empty.append(&set_up);

    let dots = typing_dots();
    let status = gtk::Label::builder().ellipsize(pango::EllipsizeMode::End).css_classes(["ai-pill"]).build();
    let progress = gtk::Box::builder().spacing(8).visible(false).build();
    progress.append(&dots);
    progress.append(&status);
    let elapsed = gtk::Label::builder().visible(false).ellipsize(pango::EllipsizeMode::End).css_classes(["dim-label", "caption", "numeric", "ai-time"]).build();
    progress.append(&elapsed);
    let items = ChatView::new(&empty, &progress);
    let scrolled = gtk::ScrolledWindow::builder().child(&items).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();

    let ChooserRow { row: choosers, attach, connection, model, reasoning, overflow, all, without_reasoning } = chooser_row();

    let input = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).top_margin(8).bottom_margin(8).left_margin(8).right_margin(8).accepts_tab(false).build();
    input.update_property(&[gtk::accessible::Property::Label("Message to the assistant")]);
    // Grows with what is written, up to a point.
    let writing = gtk::ScrolledWindow::builder().child(&input).propagate_natural_height(true).max_content_height(180).hexpand(true).hscrollbar_policy(gtk::PolicyType::Never).css_classes(["ai-input"]).build();
    let send = gtk::Button::builder().icon_name(crate::icons::AI_SEND_ICON_NAME).margin_top(BUTTON_MARGIN).margin_bottom(BUTTON_MARGIN).css_classes(["suggested-action", "circular"]).build();
    let stop = gtk::Button::builder().icon_name("media-playback-stop-symbolic").tooltip_text("Stop").margin_top(BUTTON_MARGIN).margin_bottom(BUTTON_MARGIN).css_classes(["circular"]).build();
    let revealer = |child: &gtk::Button, shown: bool| {
        gtk::Revealer::builder().child(child).reveal_child(shown).transition_type(gtk::RevealerTransitionType::SlideDown).transition_duration(BUTTON_MOVE).build()
    };
    let (stop_shown, send_shown) = (revealer(&stop, false), revealer(&send, true));
    // Stop above Send, and whichever are there are centered beside what is written.
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
    buttons.append(&stop_shown);
    buttons.append(&send_shown);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    // The choices for what is typed are listed above the cursor's line, over the chat area where there is room. They
    // are drawn in the panel rather than in a popup, so they are shown and hidden with the text, and take no focus, so
    // the text keeps the keys.
    let choice_list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).css_classes(["ai-choices"]).build();
    choice_list.set_can_focus(false);
    choice_list.set_hexpand(true);
    let choice_scroll = gtk::ScrolledWindow::builder().child(&choice_list).propagate_natural_height(true).hscrollbar_policy(gtk::PolicyType::Never).build();
    let choice_box = gtk::Box::builder().css_classes(["ai-choices-box"]).halign(gtk::Align::Start).valign(gtk::Align::Start).visible(false).build();
    choice_box.append(&choice_scroll);
    // The layer over the whole panel, where the choices are laid; its child is set once the panel is put together.
    let choice_layer = gtk::Overlay::new();
    choice_layer.add_overlay(&choice_box);
    line.append(&writing);
    line.append(&buttons);
    // Room for both from the start, so that nothing else moves when the second one appears.
    let both = 2 * (send.measure(gtk::Orientation::Vertical, -1).1);
    writing.set_min_content_height(both);

    let hint = gtk::Label::builder().xalign(0.0).wrap(true).margin_top(4).margin_start(8).css_classes(["caption", "dim-label"]).build();
    let hint_shown = gtk::Revealer::builder().child(&hint).transition_type(gtk::RevealerTransitionType::SlideDown).transition_duration(BUTTON_MOVE).build();
    let written = gtk::Box::new(gtk::Orientation::Vertical, 0);
    written.append(&line);
    written.append(&hint_shown);
    let focus = gtk::EventControllerFocus::new();
    input.add_controller(focus.clone());

    let queued_text = gtk::Label::builder().wrap(true).wrap_mode(pango::WrapMode::WordChar).xalign(0.0).selectable(true).build();
    super::approval_card::keep_unselected(&queued_text);
    let take_back = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text("Take Back").css_classes(["flat", "circular"]).valign(gtk::Align::Start).build();
    let heading = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let queued_heading = gtk::Label::builder().label(NOT_SENT).xalign(0.0).hexpand(true).wrap(true).css_classes(["caption-heading", "dim-label"]).build();
    heading.append(&queued_heading);
    heading.append(&take_back);
    // A long message scrolls rather than taking the conversation's place.
    let queued_scroll = gtk::ScrolledWindow::builder().child(&queued_text).propagate_natural_height(true).max_content_height(120).hscrollbar_policy(gtk::PolicyType::Never).build();
    let queued = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["ai-queued"]).margin_top(6).margin_bottom(2).margin_start(32).margin_end(COMPOSER_MARGIN).visible(false).build();
    queued.append(&heading);
    queued.append(&queued_scroll);
    let composer = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_top(8).margin_bottom(8).margin_start(COMPOSER_MARGIN).margin_end(COMPOSER_MARGIN).build();
    let staged = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    staged.set_visible(false);
    staged.set_margin_start(COMPOSER_MARGIN);
    staged.set_margin_end(COMPOSER_MARGIN);
    composer.append(&choosers);
    composer.append(&staged);
    composer.append(&written);

    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["background", "ai-panel"]).build();
    column.append(header);
    column.append(&chrome.separator);
    let gates = GateStrip::new(
        {
            let session = session.clone();
            Rc::new(move |id| session.close_gate(id))
        },
        {
            let session = session.clone();
            Rc::new(move || session.revoke_all())
        },
    );
    column.append(&gates.widget);
    let (jump, jump_button) = jump_to_latest();
    let layers = gtk::Overlay::new();
    layers.set_child(Some(&scrolled));
    layers.add_overlay(&jump);
    let copied = CopiedNote::new();
    layers.add_overlay(&copied.widget);
    column.append(&layers);
    column.append(&queued);
    column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    column.append(&composer);

    let actions_group = gio::SimpleActionGroup::new();
    let model_action = gio::SimpleAction::new_stateful("model", Some(glib::VariantTy::STRING), &"".to_variant());
    let reasoning_action = gio::SimpleAction::new_stateful("reasoning", Some(glib::VariantTy::STRING), &"".to_variant());
    let thinking_action = gio::SimpleAction::new_stateful("thinking", None, &false.to_variant());
    for action in [&model_action, &reasoning_action, &thinking_action] {
        actions_group.add_action(action);
    }
    let changes_action = gio::SimpleAction::new("changes", None);
    changes_action.connect_activate({
        let (session, column) = (session.clone(), column.downgrade());
        move |_, _| {
            let window = column.upgrade().and_then(|column| column.root()).and_downcast::<gtk::Window>();
            super::changes::show(window.as_ref(), &session);
        }
    });
    actions_group.add_action(&changes_action);
    let copied_action = gio::SimpleAction::new("copied", Some(glib::VariantTy::UINT64));
    copied_action.connect_activate({
        let (jump, jump_button) = (jump.clone(), jump_button.clone());
        move |_, characters| {
            // Over the control at the bottom rather than on it.
            let above = if jump.reveals_child() { jump_button.height() + jump_button.margin_bottom() } else { 0 };
            copied.show(characters.and_then(glib::Variant::get).unwrap_or_default(), above);
        }
    });
    actions_group.add_action(&copied_action);
    column.insert_action_group("chat", Some(&actions_group));

    let panel = Rc::new(Panel {
        session: session.clone(),
        widgets: Widgets { gates, attach: attach.clone(), staged: staged.clone(), items, scrolled: scrolled.clone(), jump: jump.clone(), jump_button: jump_button.clone(), empty, set_up: set_up.clone(), progress, dots, status, elapsed, connection, model: model.clone(), reasoning: reasoning.clone(), overflow, input: input.clone(), choice_box: choice_box.clone(), choice_list: choice_list.clone(), choice_scroll: choice_scroll.clone(), choice_layer: choice_layer.clone(), composer: writing.clone(), send: send.clone(), send_shown, stop_shown, hint, hint_shown, focus: focus.clone(), queued, queued_heading, queued_text },
        views: RefCell::default(),
        kept: RefCell::default(),
        grown: RefCell::default(),
        grown_due: RefCell::default(),
        showing: Cell::default(),
        times_due: RefCell::default(),
        counting: RefCell::default(),
        completion: RefCell::new(None),
        completion_dismissed: Cell::new(false),
        reports: RefCell::default(),
        staged: RefCell::default(),
        actions: RefCell::new(None),
        choices: RefCell::default(),
        refreshing: Cell::new(false),
        follow: Cell::new(true),
        unseen: Cell::new(None),
        model_action: model_action.clone(),
        reasoning_action: reasoning_action.clone(),
        thinking_action: thinking_action.clone(),
    });
    *panel.actions.borrow_mut() = Some(Rc::new(Actions {
        decide: {
            let session = session.clone();
            Rc::new(move |id, reply| session.decide(id, reply))
        },
        offer: {
            let session = session.clone();
            Rc::new(move |id| offered(&session, id))
        },
        continue_turn: {
            let session = session.clone();
            Rc::new(move || {
                session.send("Continue.");
            })
        },
        open_link: {
            let session = session.clone();
            Rc::new(move |target| session.toolbox().open_link(target))
        },
        revert: {
            let session = session.clone();
            Rc::new(move |ids| session.revert(ids, |_| {}))
        },
    }));

    panel.widgets.items.set_items(
        {
            let panel = Rc::downgrade(&panel);
            move |index| match panel.upgrade() {
                Some(panel) => panel.build_item(index),
                None => gtk::Box::new(gtk::Orientation::Vertical, 0).upcast(),
            }
        },
        {
            let panel = Rc::downgrade(&panel);
            move |index| {
                if let Some(panel) = panel.upgrade() {
                    panel.views.borrow_mut().remove(&index);
                }
            }
        },
    );
    panel.widgets.items.set_texts({
        let panel = Rc::downgrade(&panel);
        move |index| panel.upgrade().and_then(|panel| Some(super::items::pieces(&panel.session.item(index)?, panel.kept.borrow().get(index)?))).unwrap_or_default()
    });
    panel.widgets.items.set_formatted({
        let panel = Rc::downgrade(&panel);
        move |index, part| panel.upgrade().and_then(|panel| panel.formatted(index, part)).unwrap_or_default()
    });
    // For the app's own shortcuts for copying, which are different ones from those of the chat's widgets.
    for (name, formatted) in [("copy", false), ("copy-formatted", true)] {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate({
            let panel = Rc::downgrade(&panel);
            move |_, _| {
                if let Some(panel) = panel.upgrade() {
                    panel.copy(formatted);
                }
            }
        });
        actions_group.add_action(&action);
    }
    let adjustment = scrolled.vadjustment();
    adjustment.connect_value_changed({
        let panel = Rc::downgrade(&panel);
        move |adjustment| {
            if let Some(panel) = panel.upgrade() {
                panel.set_following(Panel::at_end(adjustment));
            }
        }
    });
    jump_button.connect_clicked({
        let panel = Rc::downgrade(&panel);
        move |_| {
            if let Some(panel) = panel.upgrade() {
                panel.scroll_to_end();
                panel.set_following(true);
            }
        }
    });

    // The header's button and the one in the window's title bar start a new conversation the same way.
    let start_new: Rc<dyn Fn()> = {
        let (session, input) = (session.clone(), input.clone());
        Rc::new(move || {
            session.new_conversation();
            input.grab_focus();
        })
    };
    fresh.connect_clicked({
        let start_new = start_new.clone();
        move |_| start_new()
    });
    chrome.title_new_conversation.connect_clicked(move |_| start_new());
    shut.connect_clicked(move |_| close());
    set_up.connect_clicked(move |_| open_settings());
    send.connect_clicked({
        let panel = Rc::downgrade(&panel);
        move |_| {
            if let Some(panel) = panel.upgrade() {
                panel.send_written();
            }
        }
    });
    stop.connect_clicked({
        let session = session.clone();
        move |_| session.stop()
    });
    take_back.connect_clicked({
        let session = session.clone();
        move |_| session.take_back()
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed({
        let panel = Rc::downgrade(&panel);
        move |_, key, _, modifiers| {
            // While choices are listed, Up and Down move through them, Tab or Enter takes the highlighted one, and Escape
            // hides them. Shift+Enter still starts a new line.
            if let Some(panel) = panel.upgrade()
                && panel.choices_shown()
            {
                let plain_enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) && !modifiers.contains(gdk::ModifierType::SHIFT_MASK);
                match key {
                    gdk::Key::Down => panel.move_choice(1),
                    gdk::Key::Up => panel.move_choice(-1),
                    gdk::Key::Escape => {
                        panel.completion_dismissed.set(true);
                        panel.hide_choices();
                    }
                    _ if (key == gdk::Key::Tab || plain_enter) && panel.accept_choice() => {}
                    _ => return glib::Propagation::Proceed,
                }
                return glib::Propagation::Stop;
            }
            // Escape sends what is waiting at once, and with nothing waiting stops the turn. Only here, in the message
            // being written.
            if key == gdk::Key::Escape
                && let Some(panel) = panel.upgrade()
                && panel.session.is_running()
            {
                if !panel.session.send_now() {
                    panel.session.stop();
                }
                return glib::Propagation::Stop;
            }
            // Ctrl+V takes pictures and files from the clipboard; other text is pasted into the composer as usual.
            if key == gdk::Key::v
                && modifiers.contains(gdk::ModifierType::CONTROL_MASK)
                && let Some(panel) = panel.upgrade()
                && panel.paste_from_clipboard()
            {
                return glib::Propagation::Stop;
            }
            if key.to_lower() == gdk::Key::c
                && modifiers.contains(gdk::ModifierType::CONTROL_MASK)
                && let Some(panel) = panel.upgrade()
            {
                panel.copy(modifiers.contains(gdk::ModifierType::SHIFT_MASK));
                return glib::Propagation::Stop;
            }
            // Enter sends; with Shift it starts a new line.
            if matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) && !modifiers.contains(gdk::ModifierType::SHIFT_MASK) {
                if let Some(panel) = panel.upgrade() {
                    panel.send_written();
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
    });
    input.add_controller(keys);
    // A click on a choice takes it, as Tab or Enter on the highlighted one does, and the composer keeps the keyboard.
    choice_list.connect_row_activated({
        let panel = Rc::downgrade(&panel);
        move |_, row| {
            if let Some(panel) = panel.upgrade() && panel.accept_index(row.index() as usize) {
                panel.widgets.input.grab_focus();
            }
        }
    });
    // The choices go when the composer loses the keyboard, so that they are not left over another window.
    let leaving = gtk::EventControllerFocus::new();
    leaving.connect_leave({
        let panel = Rc::downgrade(&panel);
        move |_| {
            if let Some(panel) = panel.upgrade() {
                panel.hide_choices();
            }
        }
    });
    input.add_controller(leaving);
    // A click outside the list and the composer closes the list too, wherever it lands in the window: on the
    // conversation, the toolbar or anything else that does not take the keyboard from the composer. The click is
    // watched before anything under it gets it, and still goes on to whatever it was on.
    let clicks: Rc<RefCell<Option<(gtk::Widget, gtk::GestureClick)>>> = Rc::default();
    choice_layer.connect_realize({
        let panel = Rc::downgrade(&panel);
        let clicks = clicks.clone();
        move |layer| {
            let Some(root) = layer.root().map(|root| root.upcast::<gtk::Widget>()) else { return };
            let click = gtk::GestureClick::new();
            click.set_button(0);
            click.set_propagation_phase(gtk::PropagationPhase::Capture);
            click.connect_pressed({
                let panel = panel.clone();
                move |click, _, x, y| {
                    let Some(panel) = panel.upgrade() else { return };
                    let picked = click.widget().and_then(|root| root.pick(x, y, gtk::PickFlags::DEFAULT));
                    panel.clicked(picked.as_ref());
                }
            });
            root.add_controller(click.clone());
            *clicks.borrow_mut() = Some((root, click));
        }
    });
    choice_layer.connect_unrealize(move |_| {
        if let Some((root, click)) = clicks.borrow_mut().take() {
            root.remove_controller(&click);
        }
    });
    // The list follows the size of the panel while it is shown: when the panel or the composer changes size, it is
    // placed again, so that it stays as wide as the composer and above the line.
    let sizes = Cell::new((0, 0, 0.0));
    let weak = Rc::downgrade(&panel);
    choice_layer.add_tick_callback(move |layer, _| {
        let Some(panel) = weak.upgrade() else { return glib::ControlFlow::Break };
        if panel.choices_shown() {
            let left = panel.widgets.composer.translate_coordinates(layer, 0.0, 0.0).map_or(0.0, |(left, _)| left);
            let now = (layer.width(), panel.widgets.composer.width(), left);
            if now != sizes.get() {
                sizes.set(now);
                panel.place_choices();
            }
        }
        glib::ControlFlow::Continue
    });
    attach.connect_clicked({
        let panel = Rc::downgrade(&panel);
        let remembered = attach_folder.remembered.clone();
        let remember = attach_folder.remember.clone();
        move |button| {
            let Some(panel) = panel.upgrade() else { return };
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("Images"));
            filter.add_pixbuf_formats();
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            let dialog = gtk::FileDialog::builder().title("Attach an image").modal(true).build();
            dialog.set_filters(Some(&filters));
            // Starts in the folder last attached from, or in the home folder when that has gone.
            let start = crate::app_settings::resolve_assistant_attach_dir(remembered.borrow().as_deref());
            if let Some(start) = start {
                dialog.set_initial_folder(Some(&gio::File::for_path(start)));
            }
            let window = button.root().and_downcast::<gtk::Window>();
            let weak = Rc::downgrade(&panel);
            let remember = remember.clone();
            let alert_parent = window.clone();
            dialog.open_multiple(window.as_ref(), gio::Cancellable::NONE, move |chosen| {
                let Ok(files) = chosen else { return };
                let files: Vec<gio::File> = (0..files.n_items()).filter_map(|index| files.item(index).and_downcast::<gio::File>()).collect();
                if let Some(path) = files.first().and_then(|file| file.path()) {
                    remember(path);
                }
                let Some(panel) = weak.upgrade() else { return };
                panel.add_files(files, alert_parent, || {});
            });
        }
    });
    // Files dropped anywhere on the chat are added to the message, while there is room for them. A translucent
    // layer says what dropping them would do, and turns pink when the message is full.
    let pages = drop_pages();
    let hint = super::drop_veil::DropVeil::new(&column, &pages.stack);
    hint.add_css_class("ai-drop-hint");
    hint.set_hexpand(true);
    hint.set_vexpand(true);
    hint.set_can_target(false);
    choice_layer.add_overlay(&hint);
    choice_layer.add_controller(drop_target(&panel, &hint, &pages));
    focus.connect_contains_focus_notify({
        let panel = Rc::downgrade(&panel);
        move |_| {
            if let Some(panel) = panel.upgrade() {
                panel.update_send();
            }
        }
    });
    input.buffer().connect_cursor_position_notify({
        let panel = Rc::downgrade(&panel);
        move |_| {
            if let Some(panel) = panel.upgrade() {
                panel.refresh_completion();
            }
        }
    });
    input.buffer().connect_changed({
        let panel = Rc::downgrade(&panel);
        move |_| {
            let Some(panel) = panel.upgrade() else { return };
            panel.completion_dismissed.set(false);
            panel.refresh_completion();
            panel.update_send();
            // A reference to a report completes from the reports open now, which are asked for as the `@` is typed.
            if panel.typed_text().contains('@') {
                let reports = panel.session.open_reports();
                let weak = Rc::downgrade(&panel);
                glib::spawn_future_local(async move {
                    let reports = reports.await;
                    if let Some(panel) = weak.upgrade() {
                        *panel.reports.borrow_mut() = commands::mention_labels(&reports);
                        panel.refresh_completion();
                        panel.update_send();
                    }
                });
            }
        }
    });

    // Choices made in the drop downs.
    let chose = |drop: &gtk::DropDown, apply: fn(&Rc<Panel>, usize)| {
        let panel = Rc::downgrade(&panel);
        drop.connect_selected_notify(move |drop| {
            let Some(panel) = panel.upgrade().filter(|panel| !panel.refreshing.get()) else { return };
            let index = drop.selected() as usize;
            // After the drop down has finished, as applying replaces its list.
            glib::idle_add_local_once(move || apply(&panel, index));
        });
    };
    chose(&panel.widgets.connection, |panel, index| {
        let id = panel.choices.borrow().connections.get(index).cloned();
        if let Some(id) = id {
            panel.session.choose_connection(&id);
        }
    });
    chose(&panel.widgets.model, |panel, index| {
        let model = panel.choices.borrow().models.get(index).cloned();
        if model.is_some() {
            panel.session.adjust(|selection| selection.model = model);
        }
    });
    chose(&panel.widgets.reasoning, |panel, index| {
        let level = index.checked_sub(1).and_then(|index| panel.choices.borrow().levels.get(index).copied());
        panel.session.adjust(|selection| selection.reasoning = level);
    });
    model_action.connect_activate({
        let session = session.clone();
        move |_, target| {
            if let Some(model) = target.and_then(glib::Variant::str) {
                let model = model.to_owned();
                session.adjust(|selection| selection.model = Some(model));
            }
        }
    });
    reasoning_action.connect_activate({
        let session = session.clone();
        move |_, target| {
            if let Some(id) = target.and_then(glib::Variant::str) {
                let level = ReasoningLevel::from_id(id);
                session.adjust(|selection| selection.reasoning = level);
            }
        }
    });
    thinking_action.connect_activate({
        let session = session.clone();
        move |_, _| session.adjust(|selection| selection.show_thinking = !selection.show_thinking)
    });
    for drop in [&model, &reasoning] {
        let panel = Rc::downgrade(&panel);
        drop.connect_visible_notify(move |_| {
            if let Some(panel) = panel.upgrade() {
                panel.show_overflow();
            }
        });
    }

    session.set_listener({
        // The session lives as long as the panel does, and keeps it.
        let panel = panel.clone();
        move |update| panel.update(update)
    });
    let listener: Rc<dyn Fn()> = {
        let (session, panel) = (session.clone(), Rc::downgrade(&panel));
        Rc::new(move || {
            let (session, panel) = (session.clone(), panel.clone());
            glib::idle_add_local_once(move || {
                session.connections_changed();
                if let Some(panel) = panel.upgrade() {
                    panel.show_chosen_times();
                }
            });
        })
    };
    session.service().listen(&listener);
    column.connect_destroy(move |_| {
        let _ = &listener;
    });
    panel.show_choices();
    panel.show_activity();
    panel.show_chosen_times();
    // Out of sight nothing is counted, and what was missed is made up for on return.
    for signal in ["map", "unmap"] {
        let panel = Rc::downgrade(&panel);
        scrolled.connect_local(signal, true, move |_| {
            if let Some(panel) = panel.upgrade() {
                panel.show_times();
            }
            None
        });
    }

    choice_layer.set_child(Some(&column));
    let bin = adw::BreakpointBin::builder().child(&choice_layer).width_request(MIN_WIDTH).height_request(240).build();
    let narrow = |fits: i32, hidden: &[&gtk::DropDown]| {
        let width = f64::from(fits - 1);
        let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            width,
            adw::LengthUnit::Px,
        ));
        for drop in hidden {
            breakpoint.add_setter(*drop, "visible", Some(&false.to_value()));
        }
        bin.add_breakpoint(breakpoint);
    };
    // The later one wins where both apply.
    narrow(all, &[&reasoning]);
    narrow(without_reasoning, &[&reasoning, &model]);
    bin.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label_in(widget: &gtk::Widget) -> Option<gtk::Label> {
        if let Some(label) = widget.downcast_ref::<gtk::Label>().filter(|label| label.text().starts_with("a-very-long")) {
            return Some(label.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            // The closed list under the button has labels of its own.
            if !widget.is::<gtk::Popover>()
                && let Some(found) = label_in(&widget)
            {
                return Some(found);
            }
            child = widget.next_sibling();
        }
        None
    }

    /// Lets the window be shown and laid out, which takes some frames.
    fn settle() {
        let until = std::time::Instant::now() + std::time::Duration::from_millis(600);
        while std::time::Instant::now() < until {
            if !glib::MainContext::default().iteration(false) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }

    #[gtk::test]
    fn the_choosers_show_enough_of_their_entries_and_fit_the_sidebar_as_it_opens() {
        adw::init().unwrap();
        super::super::style::install();
        let choosers = chooser_row();
        let drops = [(&choosers.connection, PROVIDER_CHARS), (&choosers.model, MODEL_CHARS), (&choosers.reasoning, REASONING_CHARS)];
        for (drop, _) in drops {
            drop.set_model(Some(&gtk::StringList::new(&["a-very-long-name-of-a-model:with-a-tag-that-goes-on"])));
        }
        assert!(choosers.all <= super::super::dock::OPEN_WIDTH, "all choosers need {}", choosers.all);
        // In a window only as wide as the choosers say they need.
        choosers.row.set_margin_start(COMPOSER_MARGIN);
        choosers.row.set_margin_end(COMPOSER_MARGIN);
        let window = gtk::Window::new();
        window.set_child(Some(&choosers.row));
        window.set_default_size(choosers.all, 60);
        window.present();
        settle();
        for (drop, chars) in drops {
            let label = label_in(drop.upcast_ref()).unwrap();
            let layout = label.create_pango_layout(Some(&"n".repeat(chars as usize)));
            assert!(label.width() >= layout.pixel_size().0, "{chars} characters need {}, the label has {}", layout.pixel_size().0, label.width());
        }
        let narrowest = choosers.row.measure(gtk::Orientation::Horizontal, -1).0 + 2 * COMPOSER_MARGIN;
        assert!(narrowest <= choosers.all + 2 * COMPOSER_MARGIN, "the row needs {narrowest}, not {}", choosers.all);
        window.close();
    }

    fn all<T: IsA<gtk::Widget>>(widget: &gtk::Widget, found: &mut Vec<T>) {
        if !widget.is_visible() || widget.is::<gtk::Popover>() {
            return;
        }
        if let Some(wanted) = widget.downcast_ref::<T>() {
            found.push(wanted.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            all(&widget, found);
            child = widget.next_sibling();
        }
    }

    fn shown<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> Vec<T> {
        let mut found = Vec::new();
        all(root, &mut found);
        found
    }

    fn click(root: &gtk::Widget, text: &str) {
        let button = shown::<gtk::Button>(root).into_iter().rev().find(|button| button.label().is_some_and(|label| label == text));
        button.unwrap_or_else(|| panic!("no button {text}")).emit_clicked();
        settle();
    }

    /// The boxes for remembering that can be seen, leaving out the "show thinking" kind of the rest of the panel.
    fn boxes(root: &gtk::Widget) -> Vec<gtk::CheckButton> {
        shown::<gtk::CheckButton>(root).into_iter().filter(|tick| tick.label().is_some_and(|label| label.starts_with("Allow for the next") || label.starts_with("Allow editing this report"))).collect()
    }

    fn tags(root: &gtk::Widget) -> Vec<String> {
        shown::<gtk::Label>(root).into_iter().map(|label| label.text().to_string()).filter(|text| text.contains(" · ")).collect()
    }

    /// The first widget under `widget`, of the type, that `wanted` accepts, whether or not it is shown.
    fn first_where<T: IsA<gtk::Widget>>(widget: &gtk::Widget, wanted: &dyn Fn(&T) -> bool) -> Option<T> {
        if let Some(found) = widget.downcast_ref::<T>().filter(|found| wanted(found)) {
            return Some(found.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = first_where::<T>(&current, wanted) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    #[gtk::test]
    fn messages_that_arrive_below_the_view_wait_on_a_control_that_takes_the_user_to_the_end() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        use akhsia_ai::scripted::Step;
        adw::init().unwrap();
        let long = "A reply long enough to take up several lines of the conversation, so that there is something to scroll past.";
        // Four long replies fill the view. Then a request for approval, and the reply once it is answered.
        let (tool, input) = retitle(1, "Renamed");
        let mut steps: Vec<Step> = (0..4).map(|_| Step::text(long)).collect();
        steps.push(Step::calls(&[(tool, input)]));
        steps.push(Step::text("Done"));
        steps.push(Step::text(long));
        let fixture = Fixture::scripted(glib::MainContext::default(), steps);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 300);
        window.present();
        let scrolled = first_where::<gtk::ScrolledWindow>(&panel, &|_| true).unwrap();
        let adjustment = scrolled.vadjustment();
        for number in 1..=4 {
            assert!(fixture.session.send(&format!("Message {number}")));
            fixture.rest();
            settle();
            // Each message and its reply is brought into view, while the view was at the end.
            assert!((adjustment.value() - (adjustment.upper() - adjustment.page_size())).abs() < 4.0, "message {number} is at the end");
        }
        assert!(adjustment.upper() > adjustment.page_size() + 100.0, "the conversation has to overflow the view");
        let control = first_where::<gtk::Button>(&panel, &|button| button.has_css_class("ai-jump")).unwrap();
        let reveal = control.ancestor(gtk::Revealer::static_type()).and_downcast::<gtk::Revealer>().unwrap();
        // Hidden, the control takes no pointer events, so the conversation under it keeps its clicks and scrolling.
        assert!(!control.can_target() && !reveal.can_target());
        let at_end = || adjustment.upper() - adjustment.page_size();
        assert!(!reveal.reveals_child());

        // A request for approval arrives while the view is at the end, so the view follows it.
        assert!(fixture.session.send("Rename it"));
        fixture.rest();
        settle();
        assert!((adjustment.value() - at_end()).abs() < 3.0, "a request at the end is followed");
        assert!(!reveal.reveals_child());

        // The user reads further up. Answering the request brings the reply, which they have not seen.
        adjustment.set_value(0.0);
        settle();
        click(&panel, "Allow Report Edit");
        fixture.rest();
        settle();
        assert!(reveal.reveals_child(), "a reply below the view shows the control");
        assert!(control.can_target(), "shown, the control takes its clicks");
        assert!(adjustment.value() < 1.0, "the view is not moved for the reply");

        // Scrolling by hand to the end takes the control away.
        adjustment.set_value(at_end());
        settle();
        assert!(!reveal.reveals_child());

        // Back up with the control shown; clicking it goes to the very end.
        adjustment.set_value(0.0);
        settle();
        assert!(fixture.session.send("Once more"));
        fixture.rest();
        settle();
        assert!(!reveal.reveals_child(), "a message the user sends goes to the end");
        window.close();
    }

    use crate::assistant::session::gate_tests::{Fixture, retitle};
    use akhsia_ai::scripted::Step;

    /// A chat with four long replies and a request for approval, scrolled up. Answering the request is the next step.
    fn scrolled_up_past_an_approval(after: Vec<Step>) -> (Fixture, gtk::Widget, gtk::Window, gtk::Button, gtk::Revealer) {
        adw::init().unwrap();
        let long = "A reply long enough to take up several lines of the conversation, so that there is something to scroll past.";
        let (tool, input) = retitle(1, "Renamed");
        let mut steps: Vec<Step> = (0..4).map(|_| Step::text(long)).collect();
        steps.push(Step::calls(&[(tool, input)]));
        steps.extend(after);
        let fixture = Fixture::scripted(glib::MainContext::default(), steps);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 300);
        window.present();
        for number in 1..=4 {
            assert!(fixture.session.send(&format!("Message {number}")));
            fixture.rest();
            settle();
        }
        assert!(fixture.session.send("Rename it"));
        fixture.rest();
        settle();
        let scrolled = first_where::<gtk::ScrolledWindow>(&panel, &|_| true).unwrap();
        scrolled.vadjustment().set_value(0.0);
        settle();
        // Approved for this request only, so that the next request for the same change is asked about too.
        for tick in boxes(&panel) {
            tick.set_active(false);
        }
        click(&panel, "Allow Report Edit");
        fixture.rest();
        settle();
        let control = first_where::<gtk::Button>(&panel, &|button| button.has_css_class("ai-jump")).unwrap();
        let reveal = control.ancestor(gtk::Revealer::static_type()).and_downcast::<gtk::Revealer>().unwrap();
        (fixture, panel, window, control, reveal)
    }

    #[gtk::test]
    fn copying_from_the_chat_is_told_in_a_note_that_goes_again() {
        adw::init().unwrap();
        let fixture = Fixture::scripted(glib::MainContext::default(), vec![Step::text("One **two**.\n\n- three")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 500);
        window.present();
        assert!(fixture.session.send("Count"));
        fixture.rest();
        settle();
        let note = first_where::<gtk::Label>(&panel, &|label| label.has_css_class("ai-copied")).unwrap();
        let reveal = note.ancestor(gtk::Revealer::static_type()).and_downcast::<gtk::Revealer>().unwrap();
        let copied = || {
            let got = Rc::new(RefCell::new(String::new()));
            let into = got.clone();
            panel.clipboard().read_text_async(gio::Cancellable::NONE, move |text| {
                into.replace(text.ok().flatten().map(|text| text.to_string()).unwrap_or_default());
            });
            settle();
            got.take()
        };
        // From the message box there is nothing to copy yet, and nothing is said.
        let input = first_where::<gtk::TextView>(&panel, &|_| true).unwrap();
        input.grab_focus();
        input.activate_action("chat.copy", None).unwrap();
        assert!(!reveal.reveals_child());

        let chat = first_where::<ChatView>(&panel, &|_| true).unwrap();
        chat.activate_action("text.select-all", None).unwrap();
        chat.activate_action("chat.copy", None).unwrap();
        assert!(reveal.reveals_child() && !reveal.can_target());
        assert_eq!(note.text(), "Copied 24 characters to clipboard");
        assert_eq!(copied(), "Count\n\nOne two.\n\n• three");

        chat.activate_action("chat.copy-formatted", None).unwrap();
        assert_eq!(copied(), "## User\n\nCount\n\n## Assistant\n\nOne **two**.\n\n- three");

        // Text selected in the message comes before the chat's, and the button of a response copies its Markdown.
        input.buffer().set_text("Written");
        input.grab_focus();
        input.buffer().select_range(&input.buffer().start_iter(), &input.buffer().end_iter());
        input.activate_action("chat.copy", None).unwrap();
        assert_eq!(copied(), "Written");
        first_where::<gtk::Button>(&panel, &|button| button.tooltip_text().is_some_and(|text| text == "Copy response")).unwrap().emit_clicked();
        assert_eq!(note.text(), "Copied 21 characters to clipboard");
        for _ in 0..4 {
            settle();
        }
        assert!(!reveal.reveals_child(), "it goes by itself");
        window.close();
    }

    #[gtk::test]
    fn a_call_that_was_opened_is_still_open_after_scrolling_away_and_back() {
        adw::init().unwrap();
        let long = "A reply long enough to take up several lines of the conversation, so that there is something to scroll past. ".repeat(6);
        let mut steps = vec![Step::calls(&[("list_connections", serde_json::json!({}))])];
        steps.extend((0..12).map(|_| Step::text(&long)));
        let fixture = Fixture::scripted(glib::MainContext::default(), steps);
        fixture.session.service().update_preferences(|preferences| preferences.show_durations = true).unwrap();
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 500);
        window.present();
        let card = || first_where::<gtk::Box>(&panel, &|found| found.has_css_class("ai-tool-card"));
        assert!(fixture.session.send("What is open?"));
        fixture.rest();
        settle();
        first_where::<gtk::Button>(&panel, &|button| button.has_css_class("ai-tool-pill")).expect("the call").emit_clicked();
        settle();
        assert!(card().is_some_and(|card| card.is_visible()));
        for number in 2..=12 {
            assert!(fixture.session.send(&format!("Message {number}")));
            fixture.rest();
        }
        settle();
        assert!(card().is_none(), "its widgets are gone while it is far from the view");
        let adjustment = first_where::<gtk::ScrolledWindow>(&panel, &|_| true).unwrap().vadjustment();
        adjustment.set_value(0.0);
        settle();
        assert!(card().is_some_and(|card| card.is_visible()), "it is open as it was left");
        assert!(shown::<gtk::Label>(&panel).iter().any(|label| label.text() == "What is open?"));
        // A new conversation leaves nothing of it.
        fixture.session.new_conversation();
        settle();
        assert!(card().is_none() && shown::<gtk::Label>(&panel).iter().any(|label| label.text() == "How can I help?"));
        window.close();
    }

    #[gtk::test]
    fn the_control_is_coloured_for_what_is_waiting_below_the_view() {
        use akhsia_ai::scripted::Step;
        use akhsia_ai::error::ProviderError;
        // A reply that arrives while the user is reading further up is grey.
        let (_fixture, _panel, window, control, reveal) = scrolled_up_past_an_approval(vec![Step::text("Done")]);
        assert!(reveal.reveals_child());
        assert!(!control.has_css_class("ai-jump-prompt") && !control.has_css_class("ai-jump-error"), "a reply stays grey");
        window.close();

        // A failure that arrives is red.
        let (_fixture, _panel, window, control, reveal) =
            scrolled_up_past_an_approval(vec![Step::Fail(ProviderError::protocol("the answer was broken"))]);
        assert!(reveal.reveals_child());
        assert!(control.has_css_class("ai-jump-error"), "an error is red");
        assert!(!control.has_css_class("ai-jump-prompt"));
        window.close();
    }

    #[gtk::test]
    fn a_prompt_below_the_view_is_orange() {
        use akhsia_ai::scripted::Step;
        // A second request for approval arrives while the user is reading further up: it is orange.
        let (fixture, _panel, window, control, reveal) = scrolled_up_past_an_approval(vec![Step::calls(&[(retitle(1, "Again").0, retitle(1, "Again").1)])]);
        assert!(reveal.reveals_child());
        assert!(control.has_css_class("ai-jump-prompt"), "a prompt is orange");
        assert!(!control.has_css_class("ai-jump-error"));
        drop(fixture);
        window.close();
    }

    #[gtk::test]
    fn the_box_the_tags_and_the_setting_work_together_in_the_chat() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A"), retitle(1, "B"), retitle(2, "C"), retitle(2, "D"), retitle(2, "E")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        let send = || {
            assert!(fixture.session.send("Rename it"));
            fixture.rest();
            settle();
        };

        send();
        let ticks = boxes(&panel);
        assert_eq!(ticks.len(), 1, "one box on the request");
        assert!(ticks[0].is_active() && ticks[0].label().unwrap() == "Allow editing this report for the next 5 minutes");
        assert!(tags(&panel).is_empty());
        click(&panel, "Allow Report Edit");
        fixture.rest();
        assert_eq!(fixture.title(1), "A");
        assert!(boxes(&panel).is_empty());
        assert_eq!(tags(&panel), ["Report edits · A"]);

        send();
        assert_eq!(fixture.title(1), "B");
        assert!(boxes(&panel).is_empty() && !fixture.session.is_running(), "let through");
        assert_eq!(tags(&panel), ["Report edits · B"]);

        // Another report is asked about. Unticked, nothing is remembered, and the next request starts unticked.
        send();
        boxes(&panel)[0].set_active(false);
        click(&panel, "Allow Report Edit");
        fixture.rest();
        assert_eq!(tags(&panel).len(), 1);
        send();
        assert!(!boxes(&panel)[0].is_active());
        boxes(&panel)[0].set_active(true);
        click(&panel, "Deny");
        fixture.rest();
        assert_eq!(fixture.title(2), "C");
        send();
        assert!(boxes(&panel)[0].is_active(), "ticked again, so the next starts ticked");

        // Switching the setting off takes the tag and the box away while the request waits.
        fixture.preferences(|preferences| preferences.remember_approvals = false);
        settle();
        assert!(boxes(&panel).is_empty() && tags(&panel).is_empty());
        click(&panel, "Allow Report Edit");
        fixture.rest();
        assert_eq!(fixture.title(2), "E");
        assert!(tags(&panel).is_empty());
        window.close();
    }

    #[gtk::test]
    fn a_message_written_during_a_turn_is_pinned_until_it_is_sent() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let button = |tip: &str| {
            shown::<gtk::Button>(&panel).into_iter().find(|button| button.tooltip_text().is_some_and(|text| text == tip) && revealed(button.upcast_ref()))
        };
        let pinned = || shown::<gtk::Label>(&panel).iter().any(|label| label.text() == "Not sent yet");

        input.buffer().set_text("Rename it");
        button("Send").unwrap().emit_clicked();
        assert!(button("Stop").is_some() && !pinned(), "stop is beside send while it works");

        // The turn has not had a chance to run yet, so what is written now waits.
        input.buffer().set_text("Carefully");
        button("Send While It Works").unwrap().emit_clicked();
        assert!(pinned());
        assert_eq!(input.buffer().char_count(), 0);
        button("Take Back").unwrap().emit_clicked();
        assert!(!pinned());
        assert_eq!(input.buffer().text(&input.buffer().start_iter(), &input.buffer().end_iter(), false), "Carefully");

        fixture.rest();
        settle();
        assert_eq!(boxes(&panel).len(), 1);
        input.buffer().set_text("No, leave it");
        button("Send While It Works").unwrap().emit_clicked();
        fixture.rest();
        settle();
        assert!(!pinned() && button("Stop").is_none());
        assert!(shown::<gtk::Label>(&panel).iter().any(|label| label.text() == "Cancelled by your message"));
        assert!(shown::<gtk::Label>(&panel).iter().any(|label| label.text() == "No, leave it"));
        assert_eq!(fixture.title(1), "Sales");
        window.close();
    }

    /// Whether nothing around the widget holds it back from view.
    fn revealed(widget: &gtk::Widget) -> bool {
        let mut around = widget.parent();
        while let Some(widget) = around {
            if widget.downcast_ref::<gtk::Revealer>().is_some_and(|revealer| !revealer.reveals_child()) {
                return false;
            }
            around = widget.parent();
        }
        true
    }

    fn press(input: &gtk::TextView, key: gdk::Key) -> bool {
        let controllers = input.observe_controllers();
        (0..controllers.n_items())
            .filter_map(|index| controllers.item(index).and_downcast::<gtk::EventControllerKey>())
            .filter(|keys| keys.propagation_phase() == gtk::PropagationPhase::Capture)
            .any(|keys| keys.emit_by_name::<bool>("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(key), &0u32, &gdk::ModifierType::empty()]))
    }

    #[gtk::test]
    fn a_command_is_completed_with_tab_and_carried_out_when_sent() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let buffer = input.buffer();
        let text = |buffer: &gtk::TextBuffer| buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();

        buffer.set_text("/");
        settle();
        assert_eq!(text(&buffer), "/", "the choices are listed, not written into the composer");
        assert_eq!(listed(&panel).and_then(|names| names.first().cloned()).as_deref(), Some("/new"), "the commands are listed after the slash, the first highlighted");
        assert!(press(&input, gdk::Key::Tab), "Tab takes the completion");
        assert_eq!(text(&buffer), "/new");
        assert!(!press(&input, gdk::Key::Tab), "with nothing shown, Tab goes on as usual");

        buffer.set_text("/help");
        settle();
        let before = fixture.session.item_count();
        assert!(press(&input, gdk::Key::Return), "Enter carries the command out");
        assert_eq!(text(&buffer), "", "a command clears the composer");
        let last = fixture.session.item(fixture.session.item_count() - 1);
        assert!(fixture.session.item_count() > before, "the command leaves a note in the chat");
        match last {
            Some(Item::Notice { text, .. }) => assert!(text.contains("/new") && text.contains("/help"), "the note lists the commands"),
            other => panic!("expected a notice, got {other:?}"),
        }
    }

    /// The name of the highlighted choice, when choices are listed.
    fn highlighted(panel: &gtk::Widget) -> Option<String> {
        let choices = choice_box(panel).filter(gtk::Widget::is_visible)?;
        let list = descendants::<gtk::ListBox>(&choices).pop()?;
        let mut names = Vec::new();
        choice_names(list.selected_row()?.upcast_ref(), &mut names);
        names.into_iter().next()
    }

    fn descendants<T: IsA<gtk::Widget>>(widget: &gtk::Widget) -> Vec<T> {
        let mut found = Vec::new();
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(widget) = current.downcast_ref::<T>() {
                found.push(widget.clone());
            }
            found.extend(descendants::<T>(&current));
            child = current.next_sibling();
        }
        found
    }

    /// A click anywhere outside the list and the composer closes the list; one inside either leaves it open.
    #[gtk::test]
    fn a_click_outside_the_list_closes_it() {
        use crate::assistant::session::gate_tests::Fixture;
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let click = |widget: &gtk::Widget| {
            let (x, y) = widget.translate_coordinates(&window, 2.0, 2.0).unwrap();
            let controllers = window.observe_controllers();
            let gesture = (0..controllers.n_items())
                .filter_map(|index| controllers.item(index).and_downcast::<gtk::GestureClick>())
                .find(|gesture| gesture.propagation_phase() == gtk::PropagationPhase::Capture)
                .expect("the window watches clicks");
            gesture.emit_by_name::<()>("pressed", &[&1i32, &x, &y]);
            settle();
        };
        input.buffer().set_text("/");
        settle();
        settle();
        let shown = || choice_box(panel.upcast_ref()).is_some_and(|choices| choices.is_visible());
        assert!(shown());
        click(input.upcast_ref());
        assert!(shown(), "a click in the composer leaves the list open");
        let list = descendants::<gtk::ListBox>(&choice_box(panel.upcast_ref()).unwrap()).pop().unwrap();
        click(list.upcast_ref());
        assert!(shown(), "a click in the list leaves it open");
        let elsewhere = descendants::<gtk::ScrolledWindow>(panel.upcast_ref()).into_iter().next().expect("the conversation");
        click(elsewhere.upcast_ref());
        assert!(!shown(), "a click on the conversation closes the list");
        assert!(!input.has_css_class(super::super::TAKES_ESCAPE));
        window.close();
    }

    /// The labels of a menu's items, with the labels of each submenu's items after its own.
    fn menu_labels(menu: &gio::MenuModel) -> Vec<String> {
        let mut labels = Vec::new();
        for index in 0..menu.n_items() {
            if let Some(label) = menu.item_attribute_value(index, "label", None).and_then(|value| value.get::<String>()) {
                labels.push(label);
            }
            if let Some(submenu) = menu.item_link(index, "submenu") {
                labels.extend(menu_labels(&submenu).into_iter().map(|label| format!("  {label}")));
            }
        }
        labels
    }

    /// When the panel is too narrow for the reasoning chooser, the choice moves to the overflow menu, even for a model
    /// without levels of its own.
    #[gtk::test]
    fn a_hidden_reasoning_chooser_moves_to_the_overflow_menu() {
        use crate::assistant::session::gate_tests::Fixture;
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![]);
        let session = fixture.session.clone();
        let connection = session.selection().connection.clone().unwrap();
        session.service().set_models(&connection, &[akhsia_ai::provider::ModelInfo::named("plain")]).unwrap();
        session.adjust(|selection| selection.model = Some("plain".into()));
        let panel = build(session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let overflow = descendants::<gtk::MenuButton>(panel.upcast_ref()).into_iter().find(|button| button.has_css_class("ai-chooser")).expect("the overflow menu");
        let labels = || overflow.menu_model().map(|menu| menu_labels(&menu)).unwrap_or_default();
        assert!(!labels().iter().any(|label| label == "Reasoning Level"), "while the chooser shows, the menu leaves it out: {:?}", labels());
        let chooser = descendants::<gtk::DropDown>(panel.upcast_ref()).into_iter().find(|drop| drop.tooltip_text().is_some_and(|tip| tip.to_lowercase().contains("reasoning"))).expect("the reasoning chooser");
        chooser.set_visible(false);
        settle();
        let labels = labels();
        let at = labels.iter().position(|label| label == "Reasoning Level").unwrap_or_else(|| panic!("the menu has the reasoning level: {labels:?}"));
        assert_eq!(labels.get(at + 1).map(String::as_str), Some("  Default"), "{labels:?}");
        window.close();
    }

    /// A picker opens with the current choice in the middle of what shows, when the list is long enough to scroll.
    #[gtk::test]
    fn a_long_picker_opens_with_the_current_choice_in_the_middle() {
        use crate::assistant::session::gate_tests::Fixture;
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![]);
        let session = fixture.session.clone();
        let connection = session.selection().connection.clone().unwrap();
        let models: Vec<_> = (1..=20).map(|number| akhsia_ai::provider::ModelInfo::named(format!("model-{number:02}"))).collect();
        session.service().set_models(&connection, &models).unwrap();
        session.adjust(|selection| selection.model = Some("model-12".into()));
        let panel = build(session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        input.buffer().set_text("/model");
        settle();
        assert!(press(&input, gdk::Key::Return));
        for _ in 0..5 {
            settle();
        }
        assert_eq!(highlighted(panel.upcast_ref()).as_deref(), Some("model-12"));
        let scroll = descendants::<gtk::ScrolledWindow>(&choice_box(panel.upcast_ref()).unwrap()).pop().unwrap();
        let list = descendants::<gtk::ListBox>(scroll.upcast_ref()).pop().unwrap();
        let row = list.selected_row().unwrap().compute_bounds(&list).unwrap();
        let adjustment = scroll.vadjustment();
        let row_middle = f64::from(row.y() + row.height() / 2.0);
        let view_middle = adjustment.value() + adjustment.page_size() / 2.0;
        assert!(adjustment.value() > 0.0, "the list is scrolled to the current model");
        assert!((row_middle - view_middle).abs() <= f64::from(row.height()), "the current model is in the middle: row at {row_middle}, middle at {view_middle}");
        window.close();
    }

    /// The list sits above the box being typed in and never over it, however many choices it has; with few of them it is
    /// only as tall as they are.
    #[gtk::test]
    fn the_choices_stay_above_the_line_being_typed() {
        use crate::assistant::session::gate_tests::Fixture;
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let buffer = input.buffer();
        let choices = choice_box(panel.upcast_ref()).unwrap();
        let bounds = |widget: &gtk::Widget| widget.compute_bounds(&panel).expect("shown");
        let check = |typed: &str, rows: usize| {
            buffer.set_text(typed);
            settle();
            settle();
            assert_eq!(listed(panel.upcast_ref()).map(|names| names.len()), Some(rows), "{typed}");
            let composer = input.ancestor(gtk::ScrolledWindow::static_type()).expect("the composer");
            let (list, boxed) = (bounds(&choices), bounds(&composer));
            assert!(list.y() + list.height() <= boxed.y(), "after {typed:?} the list ends at {} but the composer starts at {}", list.y() + list.height(), boxed.y());
            list.height()
        };
        let all = check("/", crate::assistant::commands::COMMANDS.len());
        let one = check("/connect", 1);
        let row = descendants::<gtk::ListBoxRow>(&choices).first().map(|row| row.height()).expect("a row");
        assert!(one <= (2 * row) as f32, "one choice is about one row tall, with its frame: {one} for a row of {row}");
        assert!(one * 3.0 < all, "one choice takes about one row, not the room of eight ({one} against {all})");
        window.close();
    }

    #[gtk::test]
    fn a_picker_lists_the_choices_with_the_current_one_highlighted_and_applies_the_one_taken() {
        use crate::assistant::session::gate_tests::Fixture;
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![]);
        let session = fixture.session.clone();
        let connection = session.selection().connection.clone().expect("the fixture has a connection");
        let levels = vec![ReasoningLevel::Low, ReasoningLevel::High];
        let models =
            [akhsia_ai::provider::ModelInfo::named("small"), akhsia_ai::provider::ModelInfo { reasoning_levels: levels, ..akhsia_ai::provider::ModelInfo::named("large") }];
        session.service().set_models(&connection, &models).unwrap();
        session.adjust(|selection| selection.model = Some("small".into()));
        let panel = build(session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let buffer = input.buffer();
        // A command typed in full lists nothing, so Enter carries it out.
        let run = |command: &str| {
            buffer.set_text(command);
            settle();
            assert_eq!(listed(&panel), None, "{command} is already whole");
            assert!(press(&input, gdk::Key::Return), "Enter carries {command} out");
            settle();
        };
        let last_notice = || match session.item(session.item_count() - 1) {
            Some(Item::Notice { text, .. }) => text,
            other => panic!("expected a notice, got {other:?}"),
        };

        // /model lists the models, starting on the current one.
        run("/model");
        assert_eq!(buffer.char_count(), 0, "the command is not left in the composer");
        assert_eq!(listed(&panel), Some(vec!["small".to_owned(), "large".to_owned()]));
        assert_eq!(highlighted(&panel).as_deref(), Some("small"));
        assert!(press(&input, gdk::Key::Down));
        assert_eq!(highlighted(&panel).as_deref(), Some("large"));
        assert!(press(&input, gdk::Key::Return), "Enter takes the highlighted model");
        settle();
        assert_eq!(listed(&panel), None, "the picker closes");
        assert_eq!(session.selection().model.as_deref(), Some("large"));
        assert_eq!(buffer.char_count(), 0, "a pick writes nothing");

        // /reasoning lists the default and the model's levels.
        run("/reasoning");
        assert_eq!(listed(&panel), Some(vec![DEFAULT_REASONING.to_owned(), ReasoningLevel::Low.label().to_owned(), ReasoningLevel::High.label().to_owned()]));
        assert_eq!(highlighted(&panel).as_deref(), Some(DEFAULT_REASONING));
        assert!(press(&input, gdk::Key::Down) && press(&input, gdk::Key::Down) && press(&input, gdk::Key::Tab), "Tab takes a pick too");
        settle();
        assert_eq!(session.selection().reasoning, Some(ReasoningLevel::High));

        // /thinking is On and Off; Escape leaves it as it was.
        let shown_before = session.selection().show_thinking;
        run("/thinking");
        assert_eq!(listed(&panel), Some(vec!["On".to_owned(), "Off".to_owned()]));
        assert_eq!(highlighted(&panel).as_deref(), Some(if shown_before { "On" } else { "Off" }));
        assert!(input.has_css_class(super::super::TAKES_ESCAPE), "while a picker is listed, the window leaves Escape to the composer");
        assert!(press(&input, gdk::Key::Escape));
        settle();
        assert_eq!(listed(&panel), None);
        assert!(!input.has_css_class(super::super::TAKES_ESCAPE), "once it is gone, the window has Escape again");
        assert_eq!(session.selection().show_thinking, shown_before, "Escape changes nothing");

        // Typing closes a picker and completes as usual.
        run("/thinking");
        buffer.insert_at_cursor("/re");
        settle();
        assert_eq!(listed(&panel), Some(vec!["/reasoning".to_owned(), "/retry".to_owned(), "/reports".to_owned(), "/revoke".to_owned()]));
        buffer.set_text("");
        settle();

        // /connection lists the connections by title.
        run("/connection");
        assert_eq!(listed(&panel).map(|names| names.len()), Some(1));
        assert!(press(&input, gdk::Key::Escape));

        // A model without levels has nothing to pick, which the chat says.
        session.adjust(|selection| selection.model = Some("small".into()));
        settle();
        run("/reasoning");
        assert_eq!(listed(&panel), None);
        assert!(last_notice().contains("no reasoning levels"));

        // /usage and /revoke answer in the chat.
        run("/usage");
        let usage = last_notice();
        assert!(usage.contains("Today: 0 tokens") && usage.contains("This month: 0 tokens"), "{usage}");
        run("/revoke");
        assert_eq!(last_notice(), "No approvals are remembered.");
        window.close();
    }

    /// The names of the choices listed under the composer, when they are listed.
    fn listed(panel: &gtk::Widget) -> Option<Vec<String>> {
        let choices = choice_box(panel)?;
        if !choices.is_visible() {
            return None;
        }
        let mut names = Vec::new();
        choice_names(choices.upcast_ref(), &mut names);
        Some(names)
    }

    /// The first choice listed under the composer, when they are listed.
    fn first_listed(panel: &gtk::Widget) -> Option<String> {
        listed(panel)?.into_iter().next()
    }

    fn choice_box(widget: &gtk::Widget) -> Option<gtk::Widget> {
        if widget.has_css_class("ai-choices-box") {
            return Some(widget.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = choice_box(&current) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    fn choice_names(widget: &gtk::Widget, names: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>()
            && label.has_css_class("ai-choice-name")
        {
            names.push(label.label().to_string());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            choice_names(&current, names);
            child = current.next_sibling();
        }
    }

    /// Deletes the character before the cursor, as Backspace does.
    fn backspace(buffer: &gtk::TextBuffer) {
        let mut end = buffer.iter_at_offset(buffer.cursor_position());
        let mut start = end;
        start.backward_char();
        buffer.delete(&mut start, &mut end);
    }

    #[gtk::test]
    fn a_mention_is_offered_only_where_it_completes_and_is_never_written_into_the_composer() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "Sales")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        input.grab_focus();
        settle();
        let buffer = input.buffer();
        let text = |buffer: &gtk::TextBuffer| buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();

        buffer.insert_at_cursor("@");
        settle();
        assert_eq!(text(&buffer), "@", "the completion is not in the composer");
        assert_eq!(first_listed(&panel).as_deref(), Some("Sales"), "a @ offers the open report");

        buffer.insert_at_cursor(" ");
        settle();
        assert_eq!(listed(&panel), None, "a space ends the mention");

        backspace(&buffer);
        settle();
        assert_eq!(first_listed(&panel).as_deref(), Some("Sales"), "back at the end of the @, it is offered again");

        backspace(&buffer);
        settle();
        assert_eq!(text(&buffer), "", "the composer is empty");
        assert_eq!(listed(&panel), None);
        buffer.insert_at_cursor("@");
        settle();
        assert_eq!(first_listed(&panel).as_deref(), Some("Sales"), "a new @ in an empty composer is offered");

        buffer.insert_at_cursor(" ");
        settle();
        buffer.place_cursor(&buffer.iter_at_offset(1));
        settle();
        assert_eq!(first_listed(&panel).as_deref(), Some("Sales"), "moving the cursor back to the end of the @ offers it again");

        buffer.set_text("@Sa");
        buffer.place_cursor(&buffer.iter_at_offset(2));
        settle();
        assert_eq!(listed(&panel), None, "a completion is not drawn over a word");

        // Cleared and typed again, as a user does it: set_text would replace the text in one step, which is not what is typed.
        let (mut start, mut end) = (buffer.start_iter(), buffer.end_iter());
        buffer.delete(&mut start, &mut end);
        settle();
        buffer.insert_at_cursor("@");
        settle();
        assert_eq!(first_listed(&panel).as_deref(), Some("Sales"), "a new @ in an empty composer is offered");
        assert!(press(&input, gdk::Key::Tab), "Tab takes the completion");
        assert_eq!(text(&buffer), "@Sales", "taking it writes it as typed text");
    }

    #[gtk::test]
    fn choices_are_moved_through_with_the_arrows_taken_with_tab_and_hidden_with_escape() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let buffer = input.buffer();
        let text = |buffer: &gtk::TextBuffer| buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();

        buffer.set_text("/");
        settle();
        assert!(press(&input, gdk::Key::Down), "Down moves through the choices");
        assert!(press(&input, gdk::Key::Tab), "Tab takes the highlighted choice");
        assert_eq!(text(&buffer), "/model", "the second command was highlighted");

        buffer.set_text("/");
        settle();
        assert!(press(&input, gdk::Key::Escape), "Escape hides the choices");
        assert_eq!(listed(&panel), None);
        buffer.insert_at_cursor("n");
        settle();
        assert_eq!(listed(&panel), Some(vec!["/new".to_owned()]), "typing again lists them again");
    }

    #[gtk::test]
    fn typing_narrows_an_open_list_and_keeps_it_open() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "Sales")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let buffer = input.buffer();

        buffer.insert_at_cursor("/");
        settle();
        assert_eq!(listed(&panel).map(|names| names.len()), Some(crate::assistant::commands::COMMANDS.len()), "every command is listed after the slash");
        buffer.insert_at_cursor("c");
        settle();
        assert_eq!(listed(&panel), Some(vec!["/connection".to_owned(), "/compact".to_owned(), "/continue".to_owned(), "/copy".to_owned()]), "typing narrows the list and it stays open");
        window.destroy();
    }

    #[gtk::test]
    fn an_at_list_is_still_open_after_typing_into_it() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "Sales")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let buffer = input.buffer();

        buffer.insert_at_cursor("@");
        settle();
        assert_eq!(listed(&panel).map(|names| names.len()), Some(2), "both open reports are listed after the @");
        buffer.insert_at_cursor("S");
        settle();
        assert_eq!(listed(&panel).map(|names| names.len()), Some(2), "both reports start with S, so both are still listed");
        buffer.insert_at_cursor("a");
        settle();
        assert_eq!(listed(&panel), Some(vec!["Sales".to_owned()]), "typing narrows the list and it stays open");
        window.destroy();
    }

    /// Saves what a window draws to a PNG in the temporary folder, and returns its path.
    fn screenshot(window: &gtk::Window, name: &str) -> std::path::PathBuf {
        let paintable = gtk::WidgetPaintable::new(Some(window));
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(&snapshot, window.width() as f64, window.height() as f64);
        let node = snapshot.to_node().expect("the window draws something");
        let renderer = window.native().and_then(|native| native.renderer()).expect("the window is realised");
        let path = std::env::temp_dir().join(name);
        renderer.render_texture(node, None).save_to_png(&path).unwrap();
        path
    }

    #[gtk::test]
    fn the_drop_veil_shows_a_blurred_chat_under_a_white_wash() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let target = shown::<gtk::Overlay>(&panel)
            .into_iter()
            .flat_map(|overlay| {
                let controllers = overlay.observe_controllers();
                (0..controllers.n_items()).filter_map(move |index| controllers.item(index).and_downcast::<gtk::DropTarget>())
            })
            .find(|target| target.types().contains(&gdk::FileList::static_type()))
            .expect("the chat takes dropped files");
        target.emit_by_name::<gdk::DragAction>("enter", &[&0.0f64, &0.0f64]);
        settle();
        let veil = shown::<gtk::Box>(&panel).into_iter().find(|boxed| boxed.has_css_class("ai-drop-hint")).expect("the veil is shown");
        assert!(veil.is_visible(), "a drag over the chat shows the veil");
        assert!(!veil.has_css_class("ai-drop-full"), "a message with room is not pink");
        // The veil as it is drawn, for a look at the blur and the wash.
        let path = screenshot(&window, "akhsia-drop-veil.png");
        eprintln!("DROP VEIL SCREENSHOT {}", path.display());
        window.destroy();
    }

    #[gtk::test]
    fn clicking_a_choice_takes_it_and_keeps_the_composer_focused() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        input.grab_focus();
        input.buffer().set_text("/");
        settle();
        let list = shown::<gtk::ListBox>(&panel).into_iter().find(|list| list.css_classes().iter().any(|class| class == "ai-choices")).unwrap();
        let row = list.row_at_index(1).expect("the command list has more than one choice");
        assert!(!row.can_focus(), "a choice does not take the keyboard");
        list.emit_by_name::<()>("row-activated", &[&row]);
        settle();
        assert_ne!(input.buffer().text(&input.buffer().start_iter(), &input.buffer().end_iter(), false).as_str(), "/", "the choice replaces what was typed");
        assert!(input.has_focus(), "the composer keeps the keyboard");
        window.destroy();
    }

    #[gtk::test]
    fn ctrl_v_adds_copied_files_and_paths_to_files_and_pastes_other_text() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let folder = std::env::temp_dir().join(format!("akhsia-paste-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        let texture = gdk::MemoryTexture::new(2, 2, gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from_owned([20u8, 20, 20, 255].repeat(4)), 8);
        let first = folder.join("first.png");
        let second = folder.join("second.png");
        texture.save_to_png(&first).unwrap();
        texture.save_to_png(&second).unwrap();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let press_ctrl_v = || {
            let controllers = input.observe_controllers();
            (0..controllers.n_items())
                .filter_map(|index| controllers.item(index).and_downcast::<gtk::EventControllerKey>())
                .filter(|keys| keys.propagation_phase() == gtk::PropagationPhase::Capture)
                .any(|keys| keys.emit_by_name::<bool>("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(gdk::Key::v), &0u32, &gdk::ModifierType::CONTROL_MASK]))
        };
        let wait_for = |count: usize| {
            for _ in 0..50 {
                settle();
                if shown::<gtk::Picture>(&panel).len() >= count {
                    break;
                }
            }
        };
        // A list of files, as a file manager copies it.
        let list = gdk::FileList::from_array(&[gio::File::for_path(&first), gio::File::for_path(&second)]);
        input.clipboard().set_content(Some(&gdk::ContentProvider::for_value(&list.to_value()))).unwrap();
        settle();
        assert!(press_ctrl_v(), "Ctrl+V takes the copied files");
        wait_for(2);
        assert_eq!(shown::<gtk::Picture>(&panel).len(), 2, "both copied files are attached");
        // A path copied as text.
        let third = folder.join("third.png");
        texture.save_to_png(&third).unwrap();
        input.clipboard().set_text(&format!("\"{}\"", third.display()));
        settle();
        assert!(press_ctrl_v(), "Ctrl+V takes a path to a file");
        wait_for(3);
        assert_eq!(shown::<gtk::Picture>(&panel).len(), 3, "the path names a picture that is attached");
        for picture in shown::<gtk::Picture>(&panel) {
            assert!(picture.width() <= 96 && picture.height() <= 72, "a card's picture is a small thumbnail, not the full image");
        }
        // Ordinary text is not taken over: it is still pasted into the composer.
        input.clipboard().set_text("just some words");
        settle();
        let before = input.buffer().char_count();
        press_ctrl_v();
        for _ in 0..20 {
            settle();
        }
        assert_eq!(shown::<gtk::Picture>(&panel).len(), 3, "text adds no picture");
        eprintln!("CARDS SCREENSHOT {}", screenshot(&window, "akhsia-cards.png").display());
        assert!(input.buffer().char_count() > before, "the text is pasted into the composer");
        std::fs::remove_dir_all(&folder).ok();
        window.destroy();
    }

    #[gtk::test]
    fn a_message_taken_back_brings_its_images_with_it() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.present();
        settle();
        let texture = gdk::MemoryTexture::new(2, 2, gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from_owned(vec![255u8; 16]), 8);
        let image = fixture.session.add_image("logo.png", "source", &texture.save_to_png_bytes(), 2, 2).unwrap();
        assert!(fixture.session.send("Go"));
        assert!(fixture.session.steer_with("look at this", std::slice::from_ref(&image)));
        // Before the turn has had any chance to take it.
        fixture.session.take_back();
        settle();
        let input = shown::<gtk::TextView>(&panel).into_iter().find(|view| view.is_editable()).unwrap();
        let buffer = input.buffer();
        assert_eq!(buffer.text(&buffer.start_iter(), &buffer.end_iter(), false), "look at this", "without the id");
        assert_eq!(shown::<gtk::Picture>(&panel).len(), 1, "the image is on the message again");
        fixture.session.stop();
        window.destroy();
    }

    #[gtk::test]
    fn files_dropped_on_the_chat_are_added_up_to_the_most_images() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let folder = std::env::temp_dir().join(format!("akhsia-drop-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        let texture = gdk::MemoryTexture::new(2, 2, gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from_owned(vec![255u8; 16]), 8);
        let files: Vec<gio::File> = (0..5)
            .map(|index| {
                let path = folder.join(format!("picture-{index}.png"));
                texture.save_to_png(&path).unwrap();
                gio::File::for_path(path)
            })
            .collect();
        let target = shown::<gtk::Overlay>(&panel)
            .into_iter()
            .flat_map(|overlay| {
                let controllers = overlay.observe_controllers();
                (0..controllers.n_items()).filter_map(move |index| controllers.item(index).and_downcast::<gtk::DropTarget>())
            })
            .find(|target| target.types().contains(&gdk::FileList::static_type()))
            .expect("the chat takes dropped files");
        // The drop signal takes its value wrapped in a GValue, as GTK sends it.
        let dropped = gdk::FileList::from_array(&files).to_value();
        let mut wrapped = glib::Value::from_type(unsafe { glib::translate::from_glib(glib::gobject_ffi::g_value_get_type()) });
        unsafe { glib::gobject_ffi::g_value_set_boxed(glib::translate::ToGlibPtrMut::to_glib_none_mut(&mut wrapped).0, glib::translate::ToGlibPtr::<*const glib::gobject_ffi::GValue>::to_glib_none(&dropped).0 as *const _) };
        assert!(target.emit_by_name::<bool>("drop", &[&wrapped, &0.0f64, &0.0f64]), "the drop is taken");
        for _ in 0..50 {
            settle();
            if shown::<gtk::Picture>(&panel).len() >= super::chat_images::MAX_PER_MESSAGE {
                break;
            }
        }
        assert_eq!(shown::<gtk::Picture>(&panel).len(), super::chat_images::MAX_PER_MESSAGE, "four fit and the fifth is refused");
        let attach = shown::<gtk::Button>(&panel).into_iter().find(|button| button.icon_name().is_some_and(|name| name == "list-add-symbolic")).unwrap();
        assert!(!attach.is_sensitive(), "a full message takes no more");
        std::fs::remove_dir_all(&folder).ok();
        window.destroy();
    }

    #[gtk::test]
    fn the_attach_button_is_off_while_a_message_has_the_most_images() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let attach = || shown::<gtk::Button>(&panel).into_iter().find(|button| button.icon_name().is_some_and(|name| name == "list-add-symbolic")).unwrap();
        assert!(attach().is_sensitive(), "a message with no images can take one");
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let texture = gdk::MemoryTexture::new(2, 2, gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from_owned(vec![255u8; 16]), 8);
        for expected in 1..=super::chat_images::MAX_PER_MESSAGE {
            input.clipboard().set_texture(&texture);
            settle();
            let controllers = input.observe_controllers();
            let _ = (0..controllers.n_items())
                .filter_map(|index| controllers.item(index).and_downcast::<gtk::EventControllerKey>())
                .filter(|keys| keys.propagation_phase() == gtk::PropagationPhase::Capture)
                .any(|keys| keys.emit_by_name::<bool>("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(gdk::Key::v), &0u32, &gdk::ModifierType::CONTROL_MASK]));
            for _ in 0..50 {
                settle();
                if shown::<gtk::Picture>(&panel).len() >= expected {
                    break;
                }
            }
            assert_eq!(shown::<gtk::Picture>(&panel).len(), expected);
        }
        assert!(!attach().is_sensitive(), "a full message takes no more images");
        assert_eq!(attach().tooltip_text().as_deref(), Some("A message can carry up to 4 images"));
        window.destroy();
    }

    #[gtk::test]
    fn a_picture_on_the_clipboard_is_attached_with_ctrl_v_and_can_be_taken_off() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let texture = gdk::MemoryTexture::new(2, 2, gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from_owned(vec![255u8; 16]), 8);
        input.clipboard().set_texture(&texture);
        settle();
        let controllers = input.observe_controllers();
        let stopped = (0..controllers.n_items())
            .filter_map(|index| controllers.item(index).and_downcast::<gtk::EventControllerKey>())
            .filter(|keys| keys.propagation_phase() == gtk::PropagationPhase::Capture)
            .any(|keys| keys.emit_by_name::<bool>("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(gdk::Key::v), &0u32, &gdk::ModifierType::CONTROL_MASK]));
        assert!(stopped, "Ctrl+V takes the picture");
        for _ in 0..50 {
            settle();
            if !shown::<gtk::Picture>(&panel).is_empty() {
                break;
            }
        }
        let pictures = shown::<gtk::Picture>(&panel);
        assert_eq!(pictures.len(), 1, "the picture is shown above the text");
        let remove = shown::<gtk::Button>(&panel).into_iter().find(|button| button.tooltip_text().is_some_and(|text| text == "Take this image off the message")).unwrap();
        remove.emit_clicked();
        settle();
        assert!(shown::<gtk::Picture>(&panel).is_empty(), "taking it off removes it");
    }

    #[gtk::test]
    fn stop_stands_in_for_send_and_send_joins_it_when_something_is_written() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let button = |tip: &str| shown::<gtk::Button>(&panel).into_iter().find(|button| button.tooltip_text().is_some_and(|text| text == tip));
        let send = button("Send").unwrap();
        let stop = button("Stop").unwrap();
        assert_eq!(send.icon_name().unwrap(), crate::icons::AI_SEND_ICON_NAME);
        assert!(gtk::IconTheme::for_display(&gtk::prelude::WidgetExt::display(&window)).has_icon(crate::icons::AI_SEND_ICON_NAME));
        let writing = input.ancestor(gtk::ScrolledWindow::static_type()).unwrap();
        // The middle of a button, measured from the middle of what is written in.
        let off = |button: &gtk::Button| {
            let bounds = button.compute_bounds(&writing).unwrap();
            bounds.y() + bounds.height() / 2.0 - writing.height() as f32 / 2.0
        };
        let height = writing.height();
        assert!(revealed(send.upcast_ref()) && !revealed(stop.upcast_ref()));
        assert!(off(&send).abs() <= 2.0, "send is off by {}", off(&send));
        // Escape means nothing special when nothing runs.
        assert!(!press(&input, gdk::Key::Escape));

        input.buffer().set_text("Rename it");
        send.emit_clicked();
        fixture.rest();
        settle();
        assert!(revealed(stop.upcast_ref()) && !revealed(send.upcast_ref()));
        assert!(off(&stop).abs() <= 2.0, "stop is off by {}", off(&stop));
        assert_eq!(writing.height(), height);

        input.buffer().set_text("Wait");
        settle();
        assert!(revealed(stop.upcast_ref()) && revealed(send.upcast_ref()));
        assert!(off(&stop) < 0.0 && off(&send) > 0.0 && (off(&stop) + off(&send)).abs() <= 3.0, "{} and {}", off(&stop), off(&send));
        assert_eq!(writing.height(), height, "nothing else moves when the second button appears");

        input.buffer().set_text("");
        settle();
        assert!(revealed(stop.upcast_ref()) && !revealed(send.upcast_ref()));

        assert!(press(&input, gdk::Key::Escape));
        fixture.rest();
        settle();
        assert!(!fixture.session.is_running());
        assert!(!revealed(stop.upcast_ref()) && revealed(send.upcast_ref()));
        assert_eq!(fixture.title(1), "Sales");
        window.close();
    }

    #[gtk::test]
    fn the_chat_shows_the_times_that_are_switched_on() {
        use crate::assistant::session::gate_tests::{Fixture, retitle};
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let times = || -> Vec<String> {
            let labels = shown::<gtk::Label>(&panel).into_iter().filter(|label| label.has_css_class("ai-time") && label.is_visible() && label.is_mapped());
            labels.map(|label| label.text().to_string()).collect()
        };
        let choose = |timestamps, durations| {
            let service = fixture.session.service();
            service.update_preferences(|preferences| (preferences.show_timestamps, preferences.show_durations) = (timestamps, durations)).unwrap();
            settle();
        };
        shown::<gtk::TextView>(&panel).pop().unwrap().buffer().set_text("Rename it");
        shown::<gtk::Button>(&panel).into_iter().find(|button| button.tooltip_text().is_some_and(|text| text == "Send")).unwrap().emit_clicked();
        fixture.rest();
        settle();
        assert_eq!(times(), Vec::<String>::new(), "off to begin with");
        fixture.pass(65);

        // Both switches cover what is in the chat already, and the running turn counts.
        choose(true, true);
        assert_eq!(times(), ["1 minute ago", "1 minute ago", "1 minute ago", "1m 5s · 1m 5s waiting for you"]);
        fixture.pass(1);
        // The count goes on by itself.
        settle();
        settle();
        assert_eq!(times().last().unwrap(), "1m 6s · 1m 6s waiting for you");

        click(&panel, "Allow Report Edit");
        settle();
        fixture.rest();
        settle();
        let ended = times();
        assert_eq!(ended.last().unwrap(), "Turn took 1m 6s · 1m 6s waiting for you", "{ended:?}");
        assert!(ended.iter().any(|text| text == "just now"), "{ended:?}");
        choose(false, true);
        assert_eq!(times(), ["Turn took 1m 6s · 1m 6s waiting for you"], "a time still, but next to nothing for the rest");
        choose(true, false);
        assert!(times().iter().all(|text| text.ends_with("ago") || text == "just now"), "{:?}", times());
        choose(false, false);
        assert_eq!(times(), Vec::<String>::new());
        window.close();
    }

    #[gtk::test]
    fn below_the_message_it_says_what_esc_does() {
        use crate::assistant::session::gate_tests::Fixture;
        use akhsia_ai::scripted::Step;
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::scripted(glib::MainContext::default(), vec![Step::Hang, Step::Hang]);
        let panel = build(fixture.session.clone(), Rc::new(|| {}), Rc::new(|| {}), crate::ui::assistant::dock::AttachFolder::none(), &super::Chrome::new());
        let window = gtk::Window::new();
        window.set_child(Some(&panel));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 760);
        window.present();
        settle();
        let input = shown::<gtk::TextView>(&panel).pop().unwrap();
        let hint = || {
            shown::<gtk::Label>(&panel).into_iter().find(|label| label.label().starts_with("Esc ") && revealed(label.upcast_ref())).map(|label| label.label().to_string())
        };
        input.grab_focus();
        settle();
        assert_eq!(hint(), None, "no turn");
        assert!(fixture.session.send("Go"));
        settle();
        assert_eq!(hint().as_deref(), Some("Esc to cancel"));
        assert!(input.has_css_class(super::super::TAKES_ESCAPE), "the window leaves it the key");
        // Elsewhere, Esc does nothing, so nothing is said.
        let elsewhere = shown::<gtk::Button>(&panel).into_iter().find(|button| button.tooltip_text().is_some_and(|text| text == "New Conversation")).unwrap();
        elsewhere.grab_focus();
        settle();
        assert_eq!(hint(), None);
        input.grab_focus();
        input.buffer().set_text("faster");
        assert!(press(&input, gdk::Key::Return));
        settle();
        // The hanging turn takes nothing, so the message waits.
        assert_eq!(hint().as_deref(), Some("Esc to send queued messages now"));
        assert!(press(&input, gdk::Key::Escape));
        settle();
        assert!(fixture.session.is_running() && fixture.session.queued().is_none(), "sent, and being answered");
        assert_eq!(hint().as_deref(), Some("Esc to cancel"));
        assert!(press(&input, gdk::Key::Escape));
        fixture.rest();
        settle();
        assert!(!fixture.session.is_running());
        assert_eq!(hint(), None);
        assert!(!input.has_css_class(super::super::TAKES_ESCAPE));
        window.close();
    }
}
