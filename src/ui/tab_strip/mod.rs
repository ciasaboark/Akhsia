//! A scrolling strip of tabs that looks like libadwaita's tab bar and can be told what it may do.
//!
//! `AdwTabBar` always lets its tabs be dragged to reorder them and torn off into new windows, which
//! makes no sense for tabs that are only a way to choose one of several views. This strip is built from
//! widgets that use the same CSS node names (`tabbar`, `tabbox`, `tab`, ...), so libadwaita's own
//! stylesheet styles it, and it does only what it is configured to do:
//!
//! - choosing a tab, by clicking it or with the keyboard,
//! - scrolling, with the wheel or a trackpad and by touch,
//! - closing, off unless asked for,
//! - and one thing for the mouse to do when dragging, chosen with [`TabDrag`]: nothing, scroll the strip
//!   (the default), or move tabs, by reordering them and by reporting one dragged away.
//!
//! The strip does not own what the tabs show. It reports what the user does through callbacks and the
//! host changes the strip, so a refused close or reorder needs no undoing.

mod nodes;

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use adw::prelude::*;
use relm4::gtk::{self, gdk, glib};

use nodes::{AkhTabBarNode, AkhTabBoxChildNode, AkhTabBoxNode, AkhTabNode};

/// How long scrolling a tab into view takes.
const SCROLL_ANIMATION_MS: u32 = 250;
/// How far a mouse has to move with the button down before it is dragging the strip and not clicking a tab.
const DRAG_SCROLL_THRESHOLD_PX: f64 = 6.0;
/// How many pixels one step of a mouse wheel scrolls.
const WHEEL_STEP_PX: f64 = 60.0;
/// How long a trackpad swipe is looked at to tell how fast it is, in microseconds.
const SWIPE_WINDOW_US: i64 = 100_000;
/// Swipes slower than this move the strip exactly as far as the fingers moved, in pixels per second.
const SWIPE_SLOW_PX_S: f64 = 300.0;
/// Swipes at or above this speed are sped up by the most, in pixels per second.
const SWIPE_FAST_PX_S: f64 = 2000.0;
/// The most a fast swipe is sped up by.
const SWIPE_MAX_GAIN: f64 = 3.0;
/// How quickly a glide slows, as the fraction of speed kept after one second: the speed halves about
/// every 0.17 s.
const GLIDE_KEPT_PER_S: f64 = 0.015;
/// A glide ends when it slows to this speed, in pixels per second.
const GLIDE_STOP_PX_S: f64 = 20.0;
/// How close to an edge of the strip a dragged tab has to be to scroll it, in pixels.
const AUTOSCROLL_EDGE_PX: f64 = 40.0;

/// What dragging a tab with the mouse does. A drag can only do one thing, so these exclude each other:
/// a strip whose tabs can be moved cannot also be scrolled by dragging. Scrolling with the wheel, a
/// trackpad or a finger works whichever is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // The query tabs only pan; the other modes are for strips that need them.
pub(crate) enum TabDrag {
    /// Dragging does nothing.
    None,
    /// Dragging scrolls the strip.
    Pan,
    /// Dragging moves a tab.
    Tabs {
        /// The tab can be dropped at a new place in the strip.
        reorder: bool,
        /// A tab dragged away and let go of where nothing takes it is reported, so the host can move it
        /// somewhere else.
        detach: bool,
    },
}

impl TabDrag {
    /// Whether a tab can be dropped at a new place in the strip.
    fn reorders(self) -> bool {
        matches!(self, Self::Tabs { reorder: true, .. })
    }

    /// Whether a tab dragged away is reported.
    fn detaches(self) -> bool {
        matches!(self, Self::Tabs { detach: true, .. })
    }

    /// Whether a tab can be picked up at all.
    fn moves_tabs(self) -> bool {
        self.reorders() || self.detaches()
    }
}

/// What a tab strip may do.
#[derive(Clone, Debug)]
pub(crate) struct TabStripConfig {
    /// What dragging with the mouse does.
    pub(crate) drag: TabDrag,
    /// Whether tabs have a close button.
    pub(crate) closable: bool,
    /// The fewest characters a tab's title is given room for.
    pub(crate) min_title_chars: i32,
    /// The most characters of a title that are shown; a longer one is cut short.
    pub(crate) max_title_chars: i32,
}

impl Default for TabStripConfig {
    fn default() -> Self {
        Self { drag: TabDrag::Pan, closable: false, min_title_chars: 20, max_title_chars: 40 }
    }
}

/// What one tab shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TabItem {
    /// The text on the tab.
    pub(crate) title: String,
    /// What a pointer resting on the tab shows; empty shows nothing.
    pub(crate) tooltip: String,
}

impl TabItem {
    pub(crate) fn new(title: &str, tooltip: &str) -> Self {
        Self { title: title.to_string(), tooltip: tooltip.to_string() }
    }
}

type IndexCallback = Rc<dyn Fn(usize)>;
type MoveCallback = Rc<dyn Fn(usize, usize)>;

#[derive(Default)]
struct Callbacks {
    select: Option<IndexCallback>,
    reorder: Option<MoveCallback>,
    detach: Option<IndexCallback>,
    close: Option<IndexCallback>,
}

struct Entry {
    item: TabItem,
    child: AkhTabBoxChildNode,
    tab: AkhTabNode,
    label: gtk::Label,
    close: gtk::Button,
}

/// The strip. Use [`TabStrip::widget`] to put it in a window.
pub(crate) struct TabStrip {
    root: AkhTabBarNode,
    scroller: gtk::ScrolledWindow,
    fade_left: gtk::Box,
    fade_right: gtk::Box,
    tabbox: AkhTabBoxNode,
    config: TabStripConfig,
    entries: RefCell<Vec<Entry>>,
    separators: RefCell<Vec<gtk::Separator>>,
    selected: Cell<usize>,
    /// The tab the keyboard focus ring is on, and so the one that can be reached with the Tab key.
    focus: Cell<usize>,
    animation: RefCell<Option<adw::TimedAnimation>>,
    callbacks: RefCell<Callbacks>,
    /// Whether the press that is going on has turned into a drag of the strip.
    dragged: Cell<bool>,
    /// A tab to bring into view once the strip has a size.
    pending_reveal: Cell<Option<usize>>,
    /// The tab being dragged, by where it is in the strip now, and where it was when the drag began. While it
    /// is dragged its place in the strip follows the pointer, and what is shown of it is the drag icon.
    dragging: Cell<Option<usize>>,
    drag_origin: Cell<usize>,
    /// Where in the tab the pointer took hold of it, so the drag icon stays under the pointer as it was.
    grab: Cell<(f64, f64)>,
    /// The recent pieces of a trackpad swipe, as the time in microseconds and the pixels moved.
    swipe: RefCell<std::collections::VecDeque<(i64, f64)>>,
    glide: RefCell<Option<gtk::TickCallbackId>>,
    autoscroll_speed: Cell<f64>,
    autoscroll: RefCell<Option<glib::SourceId>>,
    /// The gesture that scrolls the strip when the mouse is dragged across it.
    drag_scroll: RefCell<Option<gtk::GestureDrag>>,
    weak: Weak<TabStrip>,
}

/// How much a swipe moving at `speed` pixels per second is sped up: none while it is slow, the most while
/// it is fast, and smoothly between.
fn swipe_gain(speed: f64) -> f64 {
    let t = ((speed.abs() - SWIPE_SLOW_PX_S) / (SWIPE_FAST_PX_S - SWIPE_SLOW_PX_S)).clamp(0.0, 1.0);
    1.0 + (SWIPE_MAX_GAIN - 1.0) * t
}

/// One frame of a glide: how far it moves in `seconds`, and the speed it has afterwards.
fn glide_step(velocity: f64, seconds: f64) -> (f64, f64) {
    let kept = velocity * GLIDE_KEPT_PER_S.powf(seconds);
    // The distance is the area under the slowing speed, so it does not depend on the frame rate.
    let distance = if (GLIDE_KEPT_PER_S.ln()).abs() > 0.0 {
        (velocity - kept) / -GLIDE_KEPT_PER_S.ln()
    } else {
        0.0
    };
    (distance, kept)
}

/// Where the strip has to scroll to bring a tab fully into view with as little movement as possible: the
/// tab's left edge if it is cut off on the left, its right edge if it is cut off on the right, and when the
/// tab is wider than the strip its right edge, so that what is at the end of the tab, such as a close
/// button, can be seen. `None` when it is already in view.
fn scroll_target(left: f64, width: f64, value: f64, page: f64, upper: f64) -> Option<f64> {
    let right = left + width;
    let target = if width >= page {
        right - page
    } else if left < value {
        left
    } else if right > value + page {
        right - page
    } else {
        return None;
    };
    let target = target.clamp(0.0, (upper - page).max(0.0));
    ((target - value).abs() > 0.5).then_some(target)
}

/// Where a tab is inside its drag picture: the picture is a tab bar with the tab in it, which has room around it.
const DRAG_ICON_OFFSET_PX: (i32, i32) = (1, 6);

/// The width reserved on each side of a title, which is that of a close button.
const TAB_SLOT_WIDTH_PX: i32 = 24;

/// The room after a title when there is no close button.
const TAB_TRAILING_MARGIN_PX: i32 = 10;

/// The width of the shading at an end of the strip, in pixels.
const EDGE_FADE_WIDTH_PX: i32 = 28;

/// Shading that is drawn over one end of the strip. Its look is the stylesheet's, by the classes
/// `akh-tab-fade`, `left` or `right`, and `shown`.
fn edge_fade(side: &str) -> gtk::Box {
    let fade = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    fade.add_css_class("akh-tab-fade");
    fade.add_css_class(side);
    fade.set_width_request(EDGE_FADE_WIDTH_PX);
    fade.set_halign(if side == "left" { gtk::Align::Start } else { gtk::Align::End });
    fade.set_vexpand(true);
    // It is only a picture: clicks and drags go through to the tabs.
    fade.set_can_target(false);
    fade.set_can_focus(false);
    fade
}

/// Empty room beside a title.
fn tab_slot() -> gtk::Box {
    let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    slot.set_width_request(TAB_SLOT_WIDTH_PX);
    slot.set_can_target(false);
    slot
}

impl TabStrip {
    /// Makes an empty strip.
    pub(crate) fn new(config: TabStripConfig) -> Rc<Self> {
        let root = AkhTabBarNode::new();
        root.add_css_class("inline");
        root.set_hexpand(true);
        // libadwaita's styles for the strip are on a descendant with this class.
        let inner = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        inner.add_css_class("box");
        inner.set_hexpand(true);
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
        scroller.set_hexpand(true);
        scroller.set_propagate_natural_height(true);
        let tabbox = AkhTabBoxNode::new();
        scroller.set_child(Some(&tabbox));
        // Shading over the ends of the strip says that there are tabs beyond them.
        let fade_left = edge_fade("left");
        let fade_right = edge_fade("right");
        let overlay = gtk::Overlay::new();
        overlay.set_hexpand(true);
        overlay.set_child(Some(&scroller));
        overlay.add_overlay(&fade_left);
        overlay.add_overlay(&fade_right);
        inner.append(&overlay);
        root.append(&inner);

        let strip = Rc::new_cyclic(|weak| Self {
            root,
            scroller,
            fade_left,
            fade_right,
            tabbox,
            config,
            entries: RefCell::new(Vec::new()),
            separators: RefCell::new(Vec::new()),
            selected: Cell::new(0),
            focus: Cell::new(0),
            animation: RefCell::new(None),
            callbacks: RefCell::new(Callbacks::default()),
            dragged: Cell::new(false),
            pending_reveal: Cell::new(None),
            dragging: Cell::new(None),
            drag_origin: Cell::new(0),
            grab: Cell::new((0.0, 0.0)),
            swipe: RefCell::new(std::collections::VecDeque::new()),
            glide: RefCell::new(None),
            autoscroll_speed: Cell::new(0.0),
            autoscroll: RefCell::new(None),
            drag_scroll: RefCell::new(None),
            weak: weak.clone(),
        });
        strip.wire();
        strip
    }

    /// The widget to put in a window.
    pub(crate) fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    /// Called with the index of a tab the user chose.
    pub(crate) fn connect_select(&self, callback: impl Fn(usize) + 'static) {
        self.callbacks.borrow_mut().select = Some(Rc::new(callback));
    }

    /// Called when the user moved a tab: from where, and to where. The strip has already moved it.
    #[allow(dead_code)] // Options of the strip that the query tabs do not use.
    pub(crate) fn connect_reorder(&self, callback: impl Fn(usize, usize) + 'static) {
        self.callbacks.borrow_mut().reorder = Some(Rc::new(callback));
    }

    /// Called with the index of a tab that was dragged away from the strip and let go of where nothing took it.
    #[allow(dead_code)] // Options of the strip that the query tabs do not use.
    pub(crate) fn connect_detach(&self, callback: impl Fn(usize) + 'static) {
        self.callbacks.borrow_mut().detach = Some(Rc::new(callback));
    }

    /// Called with the index of a tab the user asked to close. The tab stays until the host removes it.
    #[allow(dead_code)] // Options of the strip that the query tabs do not use.
    pub(crate) fn connect_close_request(&self, callback: impl Fn(usize) + 'static) {
        self.callbacks.borrow_mut().close = Some(Rc::new(callback));
    }

    /// The number of tabs.
    pub(crate) fn len(&self) -> usize {
        self.entries.borrow().len()
    }

    /// The index of the selected tab.
    #[allow(dead_code)] // Options of the strip that the query tabs do not use.
    pub(crate) fn selected(&self) -> usize {
        self.selected.get()
    }

    /// What the tabs show, in order.
    #[allow(dead_code)] // Options of the strip that the query tabs do not use.
    pub(crate) fn items(&self) -> Vec<TabItem> {
        self.entries.borrow().iter().map(|entry| entry.item.clone()).collect()
    }

    /// Replaces all the tabs and selects one. Nothing is reported to the callbacks.
    pub(crate) fn set_tabs(self: &Rc<Self>, items: &[TabItem], selected: usize) {
        let entries: Vec<Entry> = items.iter().map(|item| self.build_entry(item)).collect();
        *self.entries.borrow_mut() = entries;
        let selected = selected.min(items.len().saturating_sub(1));
        self.selected.set(selected);
        self.focus.set(selected);
        self.rebuild_children();
        self.update_state();
        self.reveal(selected, false);
    }

    /// Adds a tab at the end.
    #[allow(dead_code)] // Options of the strip that the query tabs do not use.
    pub(crate) fn append(self: &Rc<Self>, item: &TabItem) {
        let entry = self.build_entry(item);
        self.entries.borrow_mut().push(entry);
        self.rebuild_children();
        self.update_state();
    }

    /// Takes a tab away. The selection stays on the same tab, or moves to the one that took its place.
    #[allow(dead_code)] // Options of the strip that the query tabs do not use.
    pub(crate) fn remove(self: &Rc<Self>, index: usize) {
        if index >= self.len() {
            return;
        }
        self.entries.borrow_mut().remove(index);
        let last = self.len().saturating_sub(1);
        let selected = self.selected.get();
        self.selected.set(if index < selected { selected - 1 } else { selected }.min(last));
        self.focus.set(self.focus.get().min(last));
        self.rebuild_children();
        self.update_state();
        self.reveal(self.selected.get(), true);
    }

    /// Changes what a tab says.
    #[allow(dead_code)] // Options of the strip that the query tabs do not use.
    pub(crate) fn set_title(&self, index: usize, title: &str) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(index) {
            entry.item.title = title.to_string();
            entry.label.set_label(title);
        }
        self.update_state();
    }

    /// Shows a tab as the selected one without reporting it, and brings it into view.
    pub(crate) fn select(self: &Rc<Self>, index: usize) {
        if index >= self.len() {
            return;
        }
        self.selected.set(index);
        if self.root.focus_child().is_none() {
            self.focus.set(index);
        }
        self.update_state();
        self.reveal(index, true);
    }

    /// Moves a tab to a new place and reports it.
    pub(crate) fn move_tab(self: &Rc<Self>, from: usize, to: usize) {
        let count = self.len();
        if from >= count || to >= count || from == to {
            return;
        }
        let selected_entry = self.selected.get();
        let focus_entry = self.focus.get();
        {
            let mut entries = self.entries.borrow_mut();
            let entry = entries.remove(from);
            entries.insert(to, entry);
        }
        // The selection and the focus follow their tabs.
        let follow = |index: usize| {
            if index == from {
                to
            } else if from < to && index > from && index <= to {
                index - 1
            } else if to < from && index >= to && index < from {
                index + 1
            } else {
                index
            }
        };
        self.selected.set(follow(selected_entry));
        self.focus.set(follow(focus_entry));
        // The widgets are moved and not taken out, since the tab being dragged must stay where it is.
        self.reorder_children();
        self.update_state();
        if let Some(callback) = self.callbacks.borrow().reorder.clone() {
            callback(from, to);
        }
    }

    // ---- building ----

    fn build_entry(self: &Rc<Self>, item: &TabItem) -> Entry {
        let child = AkhTabBoxChildNode::new();
        let tab = AkhTabNode::new();
        tab.set_focusable(false);
        tab.set_hexpand(false);
        if !item.tooltip.is_empty() {
            tab.set_tooltip_text(Some(&item.tooltip));
        }
        let label = gtk::Label::new(Some(&item.title));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_width_chars(self.config.min_title_chars);
        label.set_max_width_chars(self.config.max_title_chars.max(self.config.min_title_chars));
        label.set_hexpand(true);
        label.set_xalign(0.5);
        // As in libadwaita's tab, there is room before the title for what can be shown there (a close button,
        // an indicator), whether or not it is, so titles are not crowded against the separators. With a close
        // button the title is centred between it and the room before it.
        tab.append(&tab_slot());
        tab.append(&label);
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("flat");
        close.add_css_class("image-button");
        close.set_focusable(false);
        close.set_valign(gtk::Align::Center);
        close.set_tooltip_text(Some("Close"));
        close.set_visible(self.config.closable);
        close.set_opacity(0.0);
        tab.append(&close);
        if !self.config.closable {
            label.set_margin_end(TAB_TRAILING_MARGIN_PX);
        }
        child.append(&tab);

        let weak = self.weak.clone();

        // A click chooses the tab, and a middle click closes it.
        let click = gtk::GestureClick::new();
        click.set_button(gdk::BUTTON_PRIMARY);
        {
            let weak = weak.clone();
            click.connect_pressed(move |_, _, _, _| {
                if let Some(strip) = weak.upgrade() {
                    strip.dragged.set(false);
                }
            });
        }
        {
            let (weak, tab) = (weak.clone(), tab.clone());
            click.connect_released(move |_, _, _, _| {
                if let Some(strip) = weak.upgrade()
                    && !strip.dragged.get()
                    && let Some(index) = strip.index_of(&tab)
                {
                    tab.grab_focus();
                    strip.choose(index);
                }
            });
        }
        child.add_controller(click);
        if self.config.closable {
            let request_close = {
                let (weak, tab) = (weak.clone(), tab.clone());
                Rc::new(move || {
                    if let Some(strip) = weak.upgrade()
                        && let Some(index) = strip.index_of(&tab)
                    {
                        strip.request_close(index);
                    }
                })
            };
            let middle = gtk::GestureClick::new();
            middle.set_button(gdk::BUTTON_MIDDLE);
            {
                let request_close = request_close.clone();
                middle.connect_released(move |_, _, _, _| request_close());
            }
            child.add_controller(middle);
            close.connect_clicked(move |_| request_close());
        }

        // The close button shows on the tab under the pointer and on the selected tab.
        let motion = gtk::EventControllerMotion::new();
        {
            let close = close.clone();
            motion.connect_enter(move |_, _, _| close.set_opacity(1.0));
        }
        {
            let (close, tab) = (close.clone(), tab.clone());
            motion.connect_leave(move |_| {
                if !tab.state_flags().contains(gtk::StateFlags::SELECTED) {
                    close.set_opacity(0.0);
                }
            });
        }
        child.add_controller(motion);

        // The ring follows the keyboard focus, so it is where the keyboard is however it got there.
        let focus = gtk::EventControllerFocus::new();
        {
            let (weak, tab) = (weak.clone(), tab.clone());
            focus.connect_enter(move |_| {
                if let Some(strip) = weak.upgrade()
                    && let Some(index) = strip.index_of(&tab)
                {
                    strip.focus.set(index);
                    strip.update_focusable();
                    strip.reveal(index, true);
                }
            });
        }
        tab.add_controller(focus);

        if self.config.drag.moves_tabs() {
            let source = gtk::DragSource::new();
            source.set_actions(gdk::DragAction::MOVE);
            {
                let (weak, tab) = (weak.clone(), tab.clone());
                source.connect_prepare(move |source, x, y| {
                    // A finger drags the strip, and only a mouse or a pen drags a tab.
                    if source.current_event_device().is_some_and(|device| device.source() == gdk::InputSource::Touchscreen) {
                        return None;
                    }
                    let strip = weak.upgrade()?;
                    let index = strip.index_of(&tab)?;
                    // Where in the tab it was taken hold of, for the drag icon.
                    let (tab_x, tab_y) = source.widget().and_then(|child| child.compute_point(&tab, &gtk::graphene::Point::new(x as f32, y as f32)))
                        .map_or((x, y), |point| (f64::from(point.x()), f64::from(point.y())));
                    strip.grab.set((tab_x, tab_y));
                    Some(gdk::ContentProvider::for_value(&(index as u32).to_value()))
                });
            }
            {
                let (weak, tab) = (weak.clone(), tab.clone());
                source.connect_drag_begin(move |_, drag| {
                    let Some(strip) = weak.upgrade() else { return };
                    let Some(index) = strip.index_of(&tab) else { return };
                    // The picked up tab is the selected one. What is seen of it while it is dragged is a picture of a
                    // tab of its own under the pointer, and its place in the strip is left open for it. The picture is
                    // a widget that is drawn when it is shown: taking one of the tab itself, just after it has been
                    // selected, gives an empty one.
                    strip.choose(index);
                    let (grab_x, grab_y) = strip.grab.get();
                    let icon = gtk::DragIcon::for_drag(drag);
                    icon.set_child(Some(&strip.drag_icon_widget(index)));
                    drag.set_hotspot(grab_x.round() as i32 + DRAG_ICON_OFFSET_PX.0, grab_y.round() as i32 + DRAG_ICON_OFFSET_PX.1);
                    strip.begin_drag(index);
                });
            }
            {
                let weak = weak.clone();
                source.connect_drag_end(move |_, _, _| {
                    if let Some(strip) = weak.upgrade() {
                        strip.end_drag();
                    }
                });
            }
            {
                let weak = weak.clone();
                source.connect_drag_cancel(move |_, _, reason| {
                    let Some(strip) = weak.upgrade() else { return false };
                    // A tab that was not put anywhere goes back where it came from.
                    let origin = strip.drag_origin.get();
                    strip.cancel_drag();
                    if strip.config.drag.detaches()
                        && reason == gdk::DragCancelReason::NoTarget
                        && let Some(callback) = strip.callbacks.borrow().detach.clone()
                    {
                        callback(origin);
                        return true;
                    }
                    false
                });
            }
            child.add_controller(source);
        }

        Entry { item: item.clone(), child, tab, label, close }
    }

    /// Puts the tabs and the separators between them in the order of the entries, without taking any out.
    fn reorder_children(&self) {
        let entries = self.entries.borrow();
        let separators = self.separators.borrow();
        let mut previous: Option<gtk::Widget> = None;
        for (index, entry) in entries.iter().enumerate() {
            if index > 0
                && let Some(separator) = separators.get(index - 1)
            {
                self.tabbox.reorder_child_after(separator, previous.as_ref());
                previous = Some(separator.clone().upcast());
            }
            self.tabbox.reorder_child_after(&entry.child, previous.as_ref());
            previous = Some(entry.child.clone().upcast());
        }
    }

    /// Puts the tabs, and a separator between each two, in the row.
    fn rebuild_children(&self) {
        while let Some(child) = self.tabbox.first_child() {
            self.tabbox.remove(&child);
        }
        let entries = self.entries.borrow();
        let mut separators = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            if index > 0 {
                let separator = gtk::Separator::new(gtk::Orientation::Vertical);
                self.tabbox.append(&separator);
                separators.push(separator);
            }
            self.tabbox.append(&entry.child);
        }
        *self.separators.borrow_mut() = separators;
    }

    /// Shows which tab is selected, and which is reached with the Tab key.
    fn update_state(&self) {
        let selected = self.selected.get();
        let entries = self.entries.borrow();
        for (index, entry) in entries.iter().enumerate() {
            let is_selected = index == selected;
            if is_selected {
                entry.tab.set_state_flags(gtk::StateFlags::SELECTED, false);
                entry.close.set_opacity(1.0);
            } else {
                entry.tab.unset_state_flags(gtk::StateFlags::SELECTED);
                entry.close.set_opacity(0.0);
            }
            entry.tab.update_state(&[gtk::accessible::State::Selected(Some(is_selected))]);
            entry.tab.update_property(&[gtk::accessible::Property::Label(&entry.item.title)]);
        }
        // The line between two tabs is not drawn beside the selected one, as in libadwaita's bar.
        for (index, separator) in self.separators.borrow().iter().enumerate() {
            if index == selected || index + 1 == selected {
                separator.add_css_class("hidden");
            } else {
                separator.remove_css_class("hidden");
            }
        }
        drop(entries);
        self.update_focusable();
    }

    /// Only one tab can be reached with the Tab key, so that the whole strip is one stop and the arrow keys
    /// move inside it.
    fn update_focusable(&self) {
        let focus = self.focus.get();
        for (index, entry) in self.entries.borrow().iter().enumerate() {
            entry.tab.set_focusable(index == focus);
        }
    }

    fn index_of(&self, tab: &AkhTabNode) -> Option<usize> {
        self.entries.borrow().iter().position(|entry| entry.tab == *tab)
    }

    // ---- choosing ----

    /// The user chose a tab.
    pub(crate) fn choose(self: &Rc<Self>, index: usize) {
        if index >= self.len() {
            return;
        }
        let changed = self.selected.get() != index;
        self.selected.set(index);
        self.focus.set(index);
        self.update_state();
        self.reveal(index, true);
        if changed && let Some(callback) = self.callbacks.borrow().select.clone() {
            callback(index);
        }
    }

    fn request_close(&self, index: usize) {
        if self.config.closable && let Some(callback) = self.callbacks.borrow().close.clone() {
            callback(index);
        }
    }

    // ---- keyboard ----

    /// Moves the focus ring by `delta` tabs, as far as the ends, and scrolls just enough to show it.
    fn move_focus(self: &Rc<Self>, delta: isize) {
        let count = self.len();
        if count == 0 {
            return;
        }
        let target = (self.focus.get() as isize + delta).clamp(0, count as isize - 1) as usize;
        self.focus_tab(target);
    }

    fn focus_tab(self: &Rc<Self>, index: usize) {
        if index >= self.len() {
            return;
        }
        self.focus.set(index);
        self.update_focusable();
        let tab = self.entries.borrow()[index].tab.clone();
        tab.grab_focus();
        self.reveal(index, true);
    }

    /// Chooses the tab the focus ring is on.
    fn activate_focus(self: &Rc<Self>) {
        self.choose(self.focus.get());
    }

    /// The key a user presses to go to the tab on the left: the arrows follow the direction of the text.
    fn step_for(&self, key: gdk::Key) -> Option<isize> {
        let flip = if self.root.direction() == gtk::TextDirection::Rtl { -1 } else { 1 };
        match key {
            gdk::Key::Left | gdk::Key::KP_Left => Some(-flip),
            gdk::Key::Right | gdk::Key::KP_Right => Some(flip),
            _ => None,
        }
    }

    fn handle_key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        let modifiers = state & gtk::accelerator_get_default_mod_mask();
        if modifiers == gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK && self.config.drag.reorders() {
            let focus = self.focus.get();
            match key {
                gdk::Key::Page_Up if focus > 0 => self.move_tab(focus, focus - 1),
                gdk::Key::Page_Down if focus + 1 < self.len() => self.move_tab(focus, focus + 1),
                _ => return glib::Propagation::Proceed,
            }
            self.focus_tab(self.focus.get());
            return glib::Propagation::Stop;
        }
        if !modifiers.is_empty() {
            return glib::Propagation::Proceed;
        }
        if let Some(step) = self.step_for(key) {
            self.move_focus(step);
            return glib::Propagation::Stop;
        }
        match key {
            gdk::Key::Home | gdk::Key::KP_Home => self.focus_tab(0),
            gdk::Key::End | gdk::Key::KP_End => self.focus_tab(self.len().saturating_sub(1)),
            gdk::Key::space | gdk::Key::Return | gdk::Key::KP_Enter => self.activate_focus(),
            gdk::Key::Delete if self.config.closable => self.request_close(self.focus.get()),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    }

    // ---- scrolling ----

    /// Brings a tab fully into view, moving no further than that. With `animate` the strip slides there.
    fn reveal(self: &Rc<Self>, index: usize, animate: bool) {
        let tab_child = match self.entries.borrow().get(index) {
            Some(entry) => entry.child.clone(),
            None => return,
        };
        let adjustment = self.scroller.hadjustment();
        // Until the strip has been given a size there is no telling where a tab is.
        let Some(bounds) = tab_child.compute_bounds(&self.tabbox).filter(|bounds| bounds.width() > 1.0 && adjustment.page_size() > 1.0) else {
            self.pending_reveal.set(Some(index));
            return;
        };
        self.pending_reveal.set(None);
        let Some(target) = scroll_target(
            f64::from(bounds.x()),
            f64::from(bounds.width()),
            adjustment.value(),
            adjustment.page_size(),
            adjustment.upper(),
        ) else {
            return;
        };
        if animate {
            self.animate_to(target);
        } else {
            self.stop_animation();
            adjustment.set_value(target);
        }
    }

    fn stop_animation(&self) {
        if let Some(glide) = self.glide.borrow_mut().take() {
            glide.remove();
        }
        if let Some(animation) = self.animation.borrow_mut().take() {
            animation.pause();
        }
    }

    /// Notes a piece of a swipe and returns how much it is sped up, by how fast the swipe has been going.
    fn swipe_gain_for(&self, pixels: f64) -> f64 {
        let now = glib::monotonic_time();
        let mut swipe = self.swipe.borrow_mut();
        swipe.push_back((now, pixels));
        while swipe.front().is_some_and(|(time, _)| now - time > SWIPE_WINDOW_US) {
            swipe.pop_front();
        }
        let moved: f64 = swipe.iter().map(|(_, pixels)| pixels).sum();
        swipe_gain(moved / (SWIPE_WINDOW_US as f64 / 1_000_000.0))
    }

    /// Keeps the strip moving after the fingers have left the trackpad, slowing it to a stop.
    fn start_glide(&self, velocity: f64) {
        self.swipe.borrow_mut().clear();
        let velocity = Cell::new(velocity * swipe_gain(velocity));
        if velocity.get().abs() < GLIDE_STOP_PX_S {
            return;
        }
        self.stop_animation();
        let weak = self.weak.clone();
        let last = Cell::new(None);
        let id = self.scroller.add_tick_callback(move |_, clock| {
            let Some(strip) = weak.upgrade() else { return glib::ControlFlow::Break };
            let now = clock.frame_time();
            let seconds = last.get().map_or(0.0, |last| (now - last) as f64 / 1_000_000.0);
            last.set(Some(now));
            let (distance, next) = glide_step(velocity.get(), seconds);
            velocity.set(next);
            let adjustment = strip.scroller.hadjustment();
            let max = (adjustment.upper() - adjustment.page_size()).max(0.0);
            let value = adjustment.value() + distance;
            adjustment.set_value(value.clamp(0.0, max));
            if next.abs() < GLIDE_STOP_PX_S || value <= 0.0 || value >= max {
                // The callback is ending itself, so its id is only forgotten.
                strip.glide.borrow_mut().take();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        *self.glide.borrow_mut() = Some(id);
    }

    fn animate_to(&self, target: f64) {
        self.stop_animation();
        let adjustment = self.scroller.hadjustment();
        let from = adjustment.value();
        let callback = adw::CallbackAnimationTarget::new({
            let adjustment = adjustment.clone();
            move |value| adjustment.set_value(value)
        });
        let animation = adw::TimedAnimation::builder()
            .widget(&self.scroller)
            .value_from(from)
            .value_to(target)
            .duration(SCROLL_ANIMATION_MS)
            .easing(adw::Easing::EaseOutCubic)
            .target(&callback)
            .build();
        animation.play();
        *self.animation.borrow_mut() = Some(animation);
    }

    // ---- wiring ----

    fn wire(self: &Rc<Self>) {
        let weak = self.weak.clone();

        // The shading follows what is out of view.
        let adjustment = self.scroller.hadjustment();
        for connect in [Self::connect_value_changed_fades as fn(&Rc<Self>, &gtk::Adjustment), Self::connect_changed_fades] {
            connect(self, &adjustment);
        }
        self.update_fades();

        // The keys.
        let keys = gtk::EventControllerKey::new();
        {
            let weak = weak.clone();
            keys.connect_key_pressed(move |_, key, _, state| match weak.upgrade() {
                Some(strip) => strip.handle_key(key, state),
                None => glib::Propagation::Proceed,
            });
        }
        self.tabbox.add_controller(keys);

        // Leaving the strip without choosing a tab goes back to the selected one, and shows it.
        let focus = gtk::EventControllerFocus::new();
        {
            let weak = weak.clone();
            focus.connect_contains_focus_notify(move |controller| {
                if controller.contains_focus() {
                    return;
                }
                if let Some(strip) = weak.upgrade() {
                    strip.focus.set(strip.selected.get());
                    strip.update_focusable();
                    strip.reveal(strip.selected.get(), true);
                }
            });
        }
        self.root.add_controller(focus);

        // The wheel and a trackpad scroll sideways, whichever way they turn.
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES | gtk::EventControllerScrollFlags::KINETIC);
        wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
        {
            let weak = weak.clone();
            wheel.connect_scroll(move |controller, dx, dy| {
                let Some(strip) = weak.upgrade() else { return glib::Propagation::Proceed };
                let delta = if dx.abs() > dy.abs() { dx } else { dy };
                strip.stop_animation();
                let adjustment = strip.scroller.hadjustment();
                let max = (adjustment.upper() - adjustment.page_size()).max(0.0);
                // A wheel reports clicks; a trackpad reports the pixels its fingers moved.
                let distance = if controller.unit() == gdk::ScrollUnit::Wheel {
                    delta * WHEEL_STEP_PX
                } else {
                    delta * strip.swipe_gain_for(delta)
                };
                adjustment.set_value((adjustment.value() + distance).clamp(0.0, max));
                glib::Propagation::Stop
            });
        }
        {
            let weak = weak.clone();
            wheel.connect_decelerate(move |_, vx, vy| {
                if let Some(strip) = weak.upgrade() {
                    strip.start_glide(if vx.abs() > vy.abs() { vx } else { vy });
                }
            });
        }
        self.scroller.add_controller(wheel);

        // A mouse dragged across the strip scrolls it; a finger already does through the scrolled window.
        if self.config.drag == TabDrag::Pan {
            let drag = gtk::GestureDrag::new();
            drag.set_button(gdk::BUTTON_PRIMARY);
            drag.set_propagation_phase(gtk::PropagationPhase::Capture);
            let start = Rc::new(Cell::new(0.0));
            {
                let (weak, start) = (weak.clone(), start.clone());
                drag.connect_drag_begin(move |_, _, _| {
                    if let Some(strip) = weak.upgrade() {
                        strip.dragged.set(false);
                        start.set(strip.scroller.hadjustment().value());
                    }
                });
            }
            {
                let (weak, start) = (weak.clone(), start.clone());
                drag.connect_drag_update(move |gesture, dx, _| {
                    let Some(strip) = weak.upgrade() else { return };
                    let by_mouse = gesture.current_event_device().is_none_or(|device| device.source() != gdk::InputSource::Touchscreen);
                    if !by_mouse {
                        return;
                    }
                    if !strip.dragged.get() && dx.abs() > DRAG_SCROLL_THRESHOLD_PX {
                        strip.dragged.set(true);
                        strip.stop_animation();
                        gesture.set_state(gtk::EventSequenceState::Claimed);
                    }
                    if strip.dragged.get() {
                        let adjustment = strip.scroller.hadjustment();
                        let max = (adjustment.upper() - adjustment.page_size()).max(0.0);
                        let flip = if strip.root.direction() == gtk::TextDirection::Rtl { -1.0 } else { 1.0 };
                        adjustment.set_value((start.get() - dx * flip).clamp(0.0, max));
                    }
                });
            }
            // It is on the scrolled window and not on the row of tabs: the row moves as it scrolls, and a
            // drag measured from a thing that moves under the pointer feeds back into itself.
            self.scroller.add_controller(drag.clone());
            *self.drag_scroll.borrow_mut() = Some(drag);
        }

        // A tab dragged over the strip takes the place under the pointer as it goes, the others making room, as in
        // libadwaita's bar. The strip takes the drop even where tabs cannot be moved, so that a tab let go of over it
        // is not taken for one that was dragged away.
        if self.config.drag.moves_tabs() {
            let target = gtk::DropTarget::new(glib::Type::U32, gdk::DragAction::MOVE);
            {
                let weak = weak.clone();
                target.connect_motion(move |_, x, _| {
                    let Some(strip) = weak.upgrade() else { return gdk::DragAction::empty() };
                    strip.drag_over(x);
                    strip.autoscroll_for(x);
                    gdk::DragAction::MOVE
                });
            }
            {
                let weak = weak.clone();
                target.connect_leave(move |_| {
                    if let Some(strip) = weak.upgrade() {
                        strip.set_autoscroll(0.0);
                    }
                });
            }
            {
                let weak = weak.clone();
                target.connect_drop(move |_, _, _, _| {
                    if let Some(strip) = weak.upgrade() {
                        strip.set_autoscroll(0.0);
                    }
                    true
                });
            }
            self.tabbox.add_controller(target);
        }

        // The selected tab is brought into view once the strip is on screen.
        {
            let weak = weak.clone();
            self.root.connect_map(move |_| {
                let weak = weak.clone();
                glib::idle_add_local_once(move || {
                    if let Some(strip) = weak.upgrade() {
                        let index = strip.pending_reveal.get().unwrap_or(strip.selected.get());
                        strip.reveal(index, false);
                    }
                });
            });
        }
    }

    fn connect_value_changed_fades(self: &Rc<Self>, adjustment: &gtk::Adjustment) {
        let weak = self.weak.clone();
        adjustment.connect_value_changed(move |_| {
            if let Some(strip) = weak.upgrade() {
                strip.update_fades();
            }
        });
    }

    fn connect_changed_fades(self: &Rc<Self>, adjustment: &gtk::Adjustment) {
        let weak = self.weak.clone();
        adjustment.connect_changed(move |_| {
            if let Some(strip) = weak.upgrade() {
                strip.update_fades();
            }
        });
    }

    /// Shows the shading at an end of the strip while there are tabs beyond it.
    fn update_fades(&self) {
        let adjustment = self.scroller.hadjustment();
        let (value, page, upper) = (adjustment.value(), adjustment.page_size(), adjustment.upper());
        let before = value > 0.5;
        let after = value + page < upper - 0.5;
        // In a right-to-left language the start of the strip is on the right.
        let (left, right) = if self.root.direction() == gtk::TextDirection::Rtl { (after, before) } else { (before, after) };
        for (fade, shown) in [(&self.fade_left, left), (&self.fade_right, right)] {
            if shown {
                fade.add_css_class("shown");
            } else {
                fade.remove_css_class("shown");
            }
        }
    }

    // ---- dragging a tab ----

    /// A picture of a tab for dragging: the tab as it is when selected, in a tab bar of its own so that it is styled
    /// like one.
    fn drag_icon_widget(&self, index: usize) -> gtk::Widget {
        let entries = self.entries.borrow();
        let entry = &entries[index];
        let tab = AkhTabNode::new();
        tab.set_state_flags(gtk::StateFlags::SELECTED, false);
        tab.append(&tab_slot());
        // The title is as wide as it is in the strip, however wide that was made.
        let label = gtk::Label::new(Some(&entry.item.title));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_width_chars(1);
        label.set_max_width_chars(1);
        label.set_hexpand(true);
        label.set_xalign(0.5);
        tab.append(&label);
        tab.set_size_request(entry.tab.width().max(1), -1);
        if self.config.closable {
            tab.append(&tab_slot());
        } else {
            label.set_margin_end(TAB_TRAILING_MARGIN_PX);
        }
        let child = AkhTabBoxChildNode::new();
        child.append(&tab);
        let row = AkhTabBoxNode::new();
        row.append(&child);
        let inner = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        inner.add_css_class("box");
        inner.append(&row);
        let root = AkhTabBarNode::new();
        root.add_css_class("inline");
        root.append(&inner);
        root.upcast()
    }

    /// A tab has been picked up. It becomes the selected tab, as in libadwaita's bar, and its own place is left
    /// empty while it is held.
    fn begin_drag(self: &Rc<Self>, index: usize) {
        self.drag_origin.set(index);
        self.dragging.set(Some(index));
        self.choose(index);
        if let Some(entry) = self.entries.borrow().get(index) {
            entry.tab.set_opacity(0.0);
        }
    }

    /// Where the dragged tab belongs with the pointer at `x`: after the tabs whose middle it has passed.
    fn slot_for(&self, x: f64, dragged: usize) -> usize {
        self.entries
            .borrow()
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != dragged)
            .filter(|(_, entry)| entry.child.compute_bounds(&self.tabbox).is_some_and(|bounds| f64::from(bounds.x() + bounds.width() / 2.0) < x))
            .count()
    }

    /// The pointer is over the strip with a tab: where it is decides where the tab is.
    fn drag_over(self: &Rc<Self>, x: f64) {
        let Some(current) = self.dragging.get() else { return };
        if !self.config.drag.reorders() {
            return;
        }
        let slot = self.slot_for(x, current);
        if slot != current {
            self.dragging.set(Some(slot));
            self.move_tab(current, slot);
            // The tab keeps its place open and hidden, wherever it has gone.
            if let Some(entry) = self.entries.borrow().get(slot) {
                entry.tab.set_opacity(0.0);
            }
            self.reveal(slot, true);
        }
    }

    /// The drag is over: the tab is shown where it is.
    fn end_drag(&self) {
        self.dragging.set(None);
        self.set_autoscroll(0.0);
        for entry in self.entries.borrow().iter() {
            entry.tab.set_opacity(1.0);
        }
    }

    /// The tab was not put anywhere: it goes back to where it was picked up.
    fn cancel_drag(self: &Rc<Self>) {
        if let Some(current) = self.dragging.get() {
            let origin = self.drag_origin.get();
            if origin != current {
                self.move_tab(current, origin);
            }
        }
        self.end_drag();
    }

    /// Scrolls the strip while a tab is dragged near its edge.
    fn autoscroll_for(&self, x: f64) {
        let adjustment = self.scroller.hadjustment();
        let in_view = x - adjustment.value();
        let page = adjustment.page_size();
        let speed = if in_view < AUTOSCROLL_EDGE_PX {
            -(AUTOSCROLL_EDGE_PX - in_view.max(0.0)) / 4.0
        } else if in_view > page - AUTOSCROLL_EDGE_PX {
            (AUTOSCROLL_EDGE_PX - (page - in_view).max(0.0)) / 4.0
        } else {
            0.0
        };
        self.set_autoscroll(speed);
    }

    fn set_autoscroll(&self, speed: f64) {
        self.autoscroll_speed.set(speed);
        if speed == 0.0 {
            if let Some(source) = self.autoscroll.borrow_mut().take() {
                source.remove();
            }
            return;
        }
        if self.autoscroll.borrow().is_some() {
            return;
        }
        self.stop_animation();
        let weak = self.weak.clone();
        let source = glib::timeout_add_local(Duration::from_millis(16), move || {
            let Some(strip) = weak.upgrade() else { return glib::ControlFlow::Break };
            let adjustment = strip.scroller.hadjustment();
            let max = (adjustment.upper() - adjustment.page_size()).max(0.0);
            adjustment.set_value((adjustment.value() + strip.autoscroll_speed.get()).clamp(0.0, max));
            glib::ControlFlow::Continue
        });
        *self.autoscroll.borrow_mut() = Some(source);
    }
}

#[cfg(test)]
mod tests;
