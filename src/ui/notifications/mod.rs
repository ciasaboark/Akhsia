//! Notifications: short messages the program shows the user, such as the progress of an update.
//!
//! A notification goes to the operating system's notification service when there is one. When there is none, it is
//! shown as a card in a stack on the right edge of the main window, below the toolbar. Cards are added at the
//! bottom of the stack and slide in from the right; a card that goes away slides out to the right, and the cards
//! below it move up into its place.
//!
//! A card has a title, an optional body and up to three actions. It may be closable, and it may be transient: a
//! transient card shows a thin line under its title that shrinks to the left as its time runs out, and the time
//! stops while the pointer is over the card. A card that stays until it is closed shows a solid grey line instead.
//!
//! Showing a notification with the id of one that is still shown replaces that one in place, so a notification
//! can report progress. Everything here runs on the main thread; [`show_from_any_thread`] carries a notification
//! there from another thread.

mod card;
mod system;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use relm4::gtk::{self, gdk, glib, graphene, prelude::*};

/// The most actions a notification can have.
pub(crate) const MAX_ACTIONS: usize = 3;
/// The most cards shown at once. Later notifications wait until a card goes away.
const MAX_VISIBLE: usize = 4;
/// The space between the stack and the edges of the window.
const EDGE_MARGIN: i32 = 6;
/// How long a card takes to slide in or out.
const SLIDE_MS: u32 = 250;
/// How long the cards below a card that went away take to move up.
const COLLAPSE_MS: u32 = 200;
/// The style class that marks the stack, so the overlay can find it among its children.
const COLUMN_CLASS: &str = "akh-notice-column";
/// The name of the widget the stack is placed below: the area under the menu bar and toolbar.
pub(crate) const ANCHOR_NAME: &str = "workspace-host";

/// What kind of news a notification brings. It sets the card's icon and colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoticeKind {
    Info,
    Success,
    Warning,
    Error,
}

/// A progress bar shown under a notification's text: pulsing while the amount is not known, or filled to a fraction
/// (0.0 to 1.0) once it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum NoticeProgress {
    Pulsing,
    Fraction(f64),
}

/// A button on a notification.
pub(crate) struct NoticeAction {
    label: String,
    suggested: bool,
    closes: bool,
    on_activate: Rc<dyn Fn()>,
}

impl NoticeAction {
    /// An action that runs `on_activate` and then closes the notification.
    pub(crate) fn new(label: impl Into<String>, on_activate: impl Fn() + 'static) -> Self {
        Self { label: label.into(), suggested: false, closes: true, on_activate: Rc::new(on_activate) }
    }

    /// Shows the action as the one the user is most likely to want.
    pub(crate) fn suggested(mut self) -> Self {
        self.suggested = true;
        self
    }

    /// Leaves the notification open after the action runs.
    pub(crate) fn keeps_open(mut self) -> Self {
        self.closes = false;
        self
    }
}

/// A notification to show. Build it with [`Notice::new`] and the methods that follow it, then pass it to [`show`].
pub(crate) struct Notice {
    id: Option<String>,
    kind: NoticeKind,
    title: String,
    body: Option<String>,
    closable: bool,
    duration: Option<Duration>,
    progress: Option<NoticeProgress>,
    actions: Vec<NoticeAction>,
}

impl Notice {
    /// A closable notification that stays until it is closed.
    pub(crate) fn new(kind: NoticeKind, title: impl Into<String>) -> Self {
        Self {
            id: None,
            kind,
            title: title.into(),
            body: None,
            closable: true,
            duration: None,
            progress: None,
            actions: Vec::new(),
        }
    }

    /// Shows a progress bar under the text. A later notification with the same id changes it in place.
    pub(crate) fn progress(mut self, progress: NoticeProgress) -> Self {
        self.progress = Some(progress);
        self
    }

    /// The text under the title.
    pub(crate) fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// Names the notification, so that a later one with the same id replaces it, and [`dismiss`] can close it.
    pub(crate) fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Closes the notification by itself after `duration`.
    pub(crate) fn transient(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Hides the close button. Such a notification goes away only through its time, an action, or [`dismiss`].
    pub(crate) fn not_closable(mut self) -> Self {
        self.closable = false;
        self
    }

    /// Adds an action. Actions past [`MAX_ACTIONS`] are left out.
    pub(crate) fn action(mut self, action: NoticeAction) -> Self {
        if self.actions.len() < MAX_ACTIONS {
            self.actions.push(action);
        } else {
            log::warn!("The notification \"{}\" has more than {MAX_ACTIONS} actions; the rest are left out", self.title);
        }
        self
    }
}

/// A card on the stack.
struct ShownCard {
    id: String,
    /// Holds the card's height, and collapses it when the card goes, so that the cards below move up.
    outer: gtk::Revealer,
    /// Slides the card in from the right and out to the right.
    inner: gtk::Revealer,
    leaving: bool,
}

#[derive(Default)]
struct Center {
    column: Option<gtk::Box>,
    /// The area the stack is placed below, found once the stack is first placed.
    anchor: glib::WeakRef<gtk::Widget>,
    /// Notifications shown before the stack was installed.
    early: Vec<(String, Notice)>,
    /// Notifications waiting for a free place on the stack.
    waiting: VecDeque<(String, Notice)>,
    cards: Vec<ShownCard>,
    next_id: u64,
}

thread_local! {
    static CENTER: RefCell<Center> = RefCell::default();
}

/// Puts the notification stack on the main window's overlay. Notifications shown earlier appear now.
pub(crate) fn install(overlay: &gtk::Overlay) {
    static CSS: std::sync::Once = std::sync::Once::new();
    CSS.call_once(|| card::install_css(&overlay.display()));
    let column = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .css_classes([COLUMN_CLASS])
        .build();
    overlay.add_overlay(&column);
    overlay.connect_get_child_position(place_column);
    let early = CENTER.with_borrow_mut(|center| {
        center.column = Some(column);
        std::mem::take(&mut center.early)
    });
    for (id, notice) in early {
        show_in_window(id, notice);
    }
}

/// Shows a notification, and returns its id.
pub(crate) fn show(mut notice: Notice) -> String {
    let id = take_id(&mut notice);
    if system::available() {
        system::send(&id, &notice);
    } else {
        show_in_window(id.clone(), notice);
    }
    id
}

/// Shows a notification as a card in the main window, whatever service the desktop has, and returns its id.
fn show_card(mut notice: Notice) -> String {
    let id = take_id(&mut notice);
    show_in_window(id.clone(), notice);
    id
}

/// The notification's own id, or a new one.
fn take_id(notice: &mut Notice) -> String {
    notice.id.take().unwrap_or_else(|| {
        CENTER.with_borrow_mut(|center| {
            center.next_id += 1;
            format!("notice-{}", center.next_id)
        })
    })
}

/// Shows a notification from any thread. `build` runs on the main thread, so the notification's actions may hold
/// anything that belongs there.
pub(crate) fn show_from_any_thread(build: impl FnOnce() -> Notice + Send + 'static) {
    glib::MainContext::default().invoke(move || {
        show(build());
    });
}

/// Closes a notification from any thread. Does nothing if it is gone already.
pub(crate) fn dismiss_from_any_thread(id: impl Into<String>) {
    let id = id.into();
    glib::MainContext::default().invoke(move || dismiss(&id));
}

/// Closes a notification. Does nothing if it is gone already.
pub(crate) fn dismiss(id: &str) {
    system::withdraw(id);
    let leaving = CENTER.with_borrow_mut(|center| {
        center.early.retain(|(early, _)| early != id);
        center.waiting.retain(|(waiting, _)| waiting != id);
        let card = center.cards.iter_mut().find(|card| card.id == id && !card.leaving)?;
        card.leaving = true;
        Some((card.outer.clone(), card.inner.clone()))
    });
    let Some((outer, inner)) = leaving else {
        return;
    };
    // First the card slides out to the right, then the space it held closes, and then it is taken off the stack.
    let collapse = {
        let id = id.to_owned();
        move || {
            let removed = id.clone();
            outer.connect_child_revealed_notify(move |outer| {
                if !outer.is_child_revealed() {
                    remove_card(&removed, outer);
                }
            });
            outer.set_reveal_child(false);
        }
    };
    if inner.reveals_child() {
        let collapse = RefCell::new(Some(collapse));
        inner.connect_child_revealed_notify(move |inner| {
            if !inner.is_child_revealed() {
                if let Some(collapse) = collapse.take() {
                    collapse();
                }
            }
        });
        inner.set_reveal_child(false);
    } else {
        // The card never slid in, so there is nothing to slide out.
        collapse();
    }
}

/// Shows a notification as a card on the stack, or replaces the card with the same id.
fn show_in_window(id: String, notice: Notice) {
    enum Placement {
        Early,
        Waiting,
        Replace(gtk::Revealer),
        Add(gtk::Box),
    }
    let placement = CENTER.with_borrow(|center| {
        let Some(column) = center.column.clone() else {
            return Placement::Early;
        };
        if let Some(card) = center.cards.iter().find(|card| card.id == id && !card.leaving) {
            return Placement::Replace(card.inner.clone());
        }
        let shown = center.cards.iter().filter(|card| !card.leaving).count();
        if shown >= MAX_VISIBLE || center.waiting.iter().any(|(waiting, _)| *waiting == id) {
            return Placement::Waiting;
        }
        Placement::Add(column)
    });
    match placement {
        // A notification that is already early or waiting is replaced where it is.
        Placement::Early => CENTER.with_borrow_mut(|center| {
            match center.early.iter_mut().find(|(listed, _)| *listed == id) {
                Some(listed) => listed.1 = notice,
                None => center.early.push((id, notice)),
            }
        }),
        Placement::Waiting => CENTER.with_borrow_mut(|center| {
            match center.waiting.iter_mut().find(|(listed, _)| *listed == id) {
                Some(listed) => listed.1 = notice,
                None => center.waiting.push_back((id, notice)),
            }
        }),
        Placement::Replace(inner) => {
            let card = card::build(&notice, closer(&id));
            inner.set_child(Some(&card.root));
            card.lay_out_actions();
        }
        Placement::Add(column) => add_card(&column, id, &notice),
    }
}

fn closer(id: &str) -> Rc<dyn Fn()> {
    let id = id.to_owned();
    Rc::new(move || dismiss(&id))
}

/// Whether the card in this revealer is on its way out.
fn is_leaving(inner: &gtk::Revealer) -> bool {
    CENTER.with_borrow(|center| center.cards.iter().any(|card| card.inner == *inner && card.leaving))
}

/// Adds a card at the bottom of the stack and slides it in from the right.
fn add_card(column: &gtk::Box, id: String, notice: &Notice) {
    let card = card::build(notice, closer(&id));
    let inner = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideLeft)
        .transition_duration(SLIDE_MS)
        .halign(gtk::Align::End)
        .child(&card.root)
        .build();
    // The space the card holds is there at once: new cards come at the bottom, so nothing has to move for them.
    let outer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideUp)
        .transition_duration(COLLAPSE_MS)
        .reveal_child(true)
        .child(&inner)
        .build();
    column.append(&outer);
    card.lay_out_actions();
    CENTER.with_borrow_mut(|center| {
        center.cards.push(ShownCard { id, outer, inner: inner.clone(), leaving: false });
    });
    let slide_in = |inner: gtk::Revealer| {
        glib::idle_add_local_once(move || {
            if !is_leaving(&inner) {
                inner.set_reveal_child(true);
            }
        });
    };
    if inner.is_mapped() {
        slide_in(inner);
    } else {
        // Not on screen yet, as when the window has not opened: the card slides in when it first shows.
        let handler: RefCell<Option<glib::SignalHandlerId>> = RefCell::default();
        let handler = Rc::new(handler);
        let id = inner.connect_map({
            let handler = handler.clone();
            move |inner| {
                if let Some(id) = handler.take() {
                    inner.disconnect(id);
                }
                slide_in(inner.clone());
            }
        });
        handler.replace(Some(id));
    }
}

/// Takes a card that has gone off the stack, and shows the next waiting notification.
fn remove_card(id: &str, outer: &gtk::Revealer) {
    let next = CENTER.with_borrow_mut(|center| {
        let index = center.cards.iter().position(|card| card.id == id && card.outer == *outer)?;
        center.cards.remove(index);
        if let Some(column) = &center.column {
            if outer.parent().as_ref() == Some(column.upcast_ref()) {
                column.remove(outer);
            }
        }
        center.waiting.pop_front()
    });
    if let Some((id, notice)) = next {
        show_in_window(id, notice);
    }
}

/// Places the stack at the right edge of the window, below the menu bar and toolbar. Other overlay children keep
/// their usual place.
fn place_column(overlay: &gtk::Overlay, widget: &gtk::Widget) -> Option<gdk::Rectangle> {
    if !widget.has_css_class(COLUMN_CLASS) {
        return None;
    }
    let top = anchor_top(overlay).unwrap_or(0) + EDGE_MARGIN;
    let (_, width, _, _) = widget.measure(gtk::Orientation::Horizontal, -1);
    let width = width.min((overlay.width() - 2 * EDGE_MARGIN).max(0));
    let (_, height, _, _) = widget.measure(gtk::Orientation::Vertical, width);
    let height = height.min((overlay.height() - top - EDGE_MARGIN).max(0));
    let left = (overlay.width() - width - EDGE_MARGIN).max(0);
    Some(gdk::Rectangle::new(left, top, width, height))
}

/// How far down the overlay the area below the toolbar starts.
fn anchor_top(overlay: &gtk::Overlay) -> Option<i32> {
    let anchor = CENTER.with_borrow(|center| center.anchor.upgrade()).or_else(|| {
        let found = find_named(overlay.upcast_ref(), ANCHOR_NAME)?;
        CENTER.with_borrow(|center| center.anchor.set(Some(&found)));
        Some(found)
    })?;
    let point = anchor.compute_point(overlay, &graphene::Point::zero())?;
    Some(point.y().round() as i32)
}

fn find_named(widget: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if widget.widget_name() == name {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        if let Some(found) = find_named(&next, name) {
            return Some(found);
        }
        child = next.next_sibling();
    }
    None
}

#[cfg(test)]
mod tests;
