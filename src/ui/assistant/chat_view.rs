//! The scrolling part of the chat. It knows how tall every item is, but only holds the widgets of the items on screen
//! and some around them. The others are built when they come near, and are only empty space until then.

use std::cell::{Cell, RefCell};

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;
use relm4::gtk::subclass::prelude::*;

use super::heights::{Height, Measured};
use super::selecting::Selecting;

/// The space around the conversation, and between its items.
const GAP: i32 = 12;
/// How many times the height of the view is loaded above and below it, once there is time.
const AHEAD: f64 = 2.0;
/// The same while the user scrolls, when only what is about to be seen is urgent.
const AHEAD_URGENT: f64 = 0.5;
/// How far away an item has to be to be let go. Further than `AHEAD`, so that small moves load nothing twice.
const BEHIND: f64 = 3.0;
/// The size taken for the view before it has one.
const UNSIZED: (i32, i32) = (360, 800);

/// Builds the widget of an item.
type Build = Box<dyn Fn(usize) -> gtk::Widget>;
/// Told that the widget of an item is gone.
type Dropped = Box<dyn Fn(usize)>;

#[derive(Default)]
struct Slot {
    widget: Option<gtk::Widget>,
    height: Height,
}

/// The place in the conversation that stays where it is on screen while heights around it change.
#[derive(Clone, Copy, Default)]
struct Anchor {
    index: usize,
    /// How far the top of the view is below the top of the item.
    below: f64,
}

/// What everything in the conversation is on. It moves as one when the user scrolls, so that the whole view is drawn
/// again. Moved one by one, items leave traces of letters that reach out of them.
mod sheet {
    use super::*;

    #[derive(Default)]
    pub struct Sheet;

    #[glib::object_subclass]
    impl ObjectSubclass for Sheet {
        const NAME: &'static str = "AkhChatSheet";
        type Type = super::Sheet;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Sheet {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    /// The view gives the items their places.
    impl WidgetImpl for Sheet {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            if let Some(view) = self.obj().parent().and_downcast::<ChatView>() {
                view.draw_selection(snapshot);
            }
            self.parent_snapshot(snapshot);
        }
    }
}

glib::wrapper! {
    pub struct Sheet(ObjectSubclass<sheet::Sheet>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

mod imp {
    use super::*;

    #[derive(glib::Properties)]
    #[properties(wrapper_type = super::ChatView)]
    pub struct ChatView {
        #[property(override_interface = gtk::Scrollable, get, set = Self::set_hadjustment, nullable)]
        hadjustment: RefCell<Option<gtk::Adjustment>>,
        #[property(override_interface = gtk::Scrollable, get, set = Self::set_vadjustment, nullable)]
        vadjustment: RefCell<Option<gtk::Adjustment>>,
        #[property(override_interface = gtk::Scrollable, get, set, builder(gtk::ScrollablePolicy::Minimum))]
        hscroll_policy: Cell<gtk::ScrollablePolicy>,
        #[property(override_interface = gtk::Scrollable, get, set, builder(gtk::ScrollablePolicy::Minimum))]
        vscroll_policy: Cell<gtk::ScrollablePolicy>,
        scrolled: RefCell<Option<glib::SignalHandlerId>>,
        slots: RefCell<Vec<Slot>>,
        pub(in super::super) sheet: super::Sheet,
        /// Shown instead of a conversation while there is none.
        pub(super) empty: RefCell<Option<gtk::Widget>>,
        /// Shown after the last item.
        pub(super) tail: RefCell<Option<gtk::Widget>>,
        pub(super) build: RefCell<Option<Build>>,
        pub(super) dropped: RefCell<Option<Dropped>>,
        anchor: Cell<Anchor>,
        pub(super) at_end: Cell<bool>,
        /// Set while the view itself moves the scrollbar.
        placing: Cell<bool>,
        loading: Cell<bool>,
        load_due: RefCell<Option<glib::SourceId>>,
        /// The width items were last given, and the height of the view.
        pub(super) size: Cell<Option<(i32, i32)>>,
        /// The height of a line of text, which tells when the font or its size changes.
        line: Cell<i32>,
        pub(in super::super) selecting: Selecting,
    }

    impl Default for ChatView {
        fn default() -> Self {
            Self {
                hadjustment: RefCell::default(),
                vadjustment: RefCell::default(),
                hscroll_policy: Cell::new(gtk::ScrollablePolicy::Minimum),
                vscroll_policy: Cell::new(gtk::ScrollablePolicy::Minimum),
                scrolled: RefCell::default(),
                slots: RefCell::default(),
                sheet: glib::Object::new(),
                empty: RefCell::default(),
                tail: RefCell::default(),
                build: RefCell::default(),
                dropped: RefCell::default(),
                anchor: Cell::default(),
                at_end: Cell::new(true),
                placing: Cell::default(),
                loading: Cell::default(),
                load_due: RefCell::default(),
                size: Cell::default(),
                line: Cell::default(),
                selecting: Selecting::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ChatView {
        const NAME: &'static str = "AkhChatView";
        type Type = super::ChatView;
        type ParentType = gtk::Widget;
        type Interfaces = (gtk::Scrollable,);
    }

    #[glib::derived_properties]
    impl ObjectImpl for ChatView {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_overflow(gtk::Overflow::Hidden);
            self.sheet.set_parent(&*self.obj());
            self.obj().listen();
        }

        fn dispose(&self) {
            if let Some(due) = self.load_due.borrow_mut().take() {
                due.remove();
            }
            self.set_vadjustment(None);
            self.selecting.dispose();
            self.sheet.unparent();
        }
    }

    impl ScrollableImpl for ChatView {}

    impl WidgetImpl for ChatView {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::ConstantSize
        }

        /// As wide as the widest thing in it needs. It takes any height, as it scrolls.
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            if orientation == gtk::Orientation::Vertical {
                return (0, 0, -1, -1);
            }
            let (mut least, mut natural) = (0, 0);
            let mut child = self.sheet.first_child();
            while let Some(widget) = child {
                if widget.should_layout() {
                    let (min, nat, _, _) = widget.measure(gtk::Orientation::Horizontal, -1);
                    (least, natural) = (least.max(min), natural.max(nat));
                }
                child = widget.next_sibling();
            }
            (least + 2 * GAP, natural + 2 * GAP, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let inner = (width - 2 * GAP).max(1);
            let anchor = self.anchor.get();
            let anchored = |at: i32| self.slots.borrow().get(anchor.index).map(|slot| f64::from(slot.height.at(at)));
            // Taken before the items are measured again, at the width and in the font they had.
            let before = self.size.replace(Some((inner, height))).and_then(|(width, _)| Some((width, anchored(width)?)));
            let refitted = self.follow_font() || before.is_some_and(|(width, _)| width != inner);
            self.measure_loaded(inner);
            if let (Some((_, before)), Some(now)) = (before.filter(|_| refitted), anchored(inner))
                && anchor.below > 0.0
            {
                // The same text stays at the top, though it now is on another line of the item.
                self.anchor.set(Anchor { below: anchor.below * now / before, ..anchor });
            }

            let (tops, end) = self.tops(inner);
            let mut total = f64::from(end.max(height));
            let value = self.wanted(&tops, total, f64::from(height));
            // Past the end only while the user selects.
            total = total.max(value + f64::from(height));
            if let Some(adjustment) = self.vadjustment.borrow().clone() {
                self.placing.set(true);
                adjustment.configure(value, 0.0, total, f64::from(height) * 0.1, f64::from(height) * 0.9, f64::from(height));
                self.placing.set(false);
            }
            if let Some(adjustment) = self.hadjustment.borrow().clone() {
                adjustment.configure(0.0, 0.0, f64::from(width), f64::from(width) * 0.1, f64::from(width) * 0.9, f64::from(width));
            }

            #[allow(clippy::cast_possible_truncation)]
            let shift = value.round() as i32;
            // Measured, as every widget has to be before it is given a place.
            let _ = (self.sheet.measure(gtk::Orientation::Horizontal, -1), self.sheet.measure(gtk::Orientation::Vertical, width));
            self.sheet.size_allocate(&gtk::Allocation::new(0, -shift, width, end.max(height)), -1);
            let place = |widget: &gtk::Widget, top: i32, tall: i32| {
                widget.size_allocate(&gtk::Allocation::new(GAP, top, inner, tall), -1);
            };
            for (slot, top) in self.slots.borrow().iter().zip(&tops) {
                if let Some(widget) = slot.widget.as_ref().filter(|widget| widget.should_layout()) {
                    place(widget, *top, slot.height.at(inner));
                }
            }
            let tail = self.tail_height(inner);
            if let Some(widget) = self.empty.borrow().as_ref().filter(|widget| widget.should_layout()) {
                let room = height - 2 * GAP - if tail > 0 { tail + GAP } else { 0 };
                place(widget, GAP, room.max(widget.measure(gtk::Orientation::Vertical, inner).0));
            }
            if let Some(widget) = self.tail.borrow().as_ref().filter(|widget| widget.should_layout()) {
                place(widget, end - GAP - tail, tail);
            }
            self.selecting.present_menu();
            if !self.is_settled() {
                self.load_soon();
            }
        }
    }

    impl ChatView {
        fn set_hadjustment(&self, adjustment: Option<gtk::Adjustment>) {
            self.hadjustment.replace(adjustment);
        }

        fn set_vadjustment(&self, adjustment: Option<gtk::Adjustment>) {
            if let (Some(before), Some(handler)) = (self.vadjustment.borrow().as_ref(), self.scrolled.borrow_mut().take()) {
                before.disconnect(handler);
            }
            if let Some(adjustment) = &adjustment {
                let view = self.obj().downgrade();
                let handler = adjustment.connect_value_changed(move |adjustment| {
                    if let Some(view) = view.upgrade() {
                        view.imp().moved(adjustment.value());
                    }
                });
                self.scrolled.replace(Some(handler));
            }
            self.vadjustment.replace(adjustment);
        }

        /// The user scrolled. What is now at the top of the view stays there.
        fn moved(&self, value: f64) {
            if self.placing.get() {
                return;
            }
            self.anchor_at(value);
            // Whoever decides whether the view stays at the end hears of the move after this.
            self.at_end.set(false);
            // Loaded at once, so that the next frame has it.
            self.load(AHEAD_URGENT);
            self.obj().queue_allocate();
        }

        fn anchor_at(&self, value: f64) {
            let (inner, _) = self.size.get().unwrap_or(UNSIZED);
            let (tops, _) = self.tops(inner);
            let index = tops.partition_point(|top| f64::from(*top) <= value).saturating_sub(1);
            self.anchor.set(Anchor { index, below: value - tops.get(index).map_or(0.0, |top| f64::from(*top)) });
        }

        /// Keeps the text where it is while the user selects, also at the end.
        pub(in super::super) fn hold_here(&self) {
            if let Some(adjustment) = self.vadjustment.borrow().clone() {
                self.anchor_at(adjustment.value());
            }
        }

        /// The user is done selecting. With something selected the view stays where it is, and whoever keeps it at the
        /// end is told when it no longer is there.
        pub(in super::super) fn let_go_of_hold(&self, selected: bool) {
            self.obj().queue_allocate();
            let adjustment = self.vadjustment.borrow().clone();
            if let Some(adjustment) = adjustment.filter(|_| selected && self.at_end.get()) {
                self.placing.set(true);
                adjustment.emit_by_name::<()>("value-changed", &[]);
                self.placing.set(false);
            }
        }

        /// The widgets of the items that have one, by index.
        pub(in super::super) fn widgets(&self) -> Vec<(usize, gtk::Widget)> {
            self.slots.borrow().iter().enumerate().filter_map(|(index, slot)| Some((index, slot.widget.clone()?))).collect()
        }

        pub(in super::super) fn count(&self) -> usize {
            self.slots.borrow().len()
        }

        /// Where the top of each item is, and where the conversation ends.
        fn tops(&self, inner: i32) -> (Vec<i32>, i32) {
            let mut end = GAP;
            let slots = self.slots.borrow();
            let tops = slots
                .iter()
                .map(|slot| {
                    let top = end;
                    end += slot.height.at(inner) + GAP;
                    top
                })
                .collect();
            if let Some(empty) = self.empty.borrow().as_ref().filter(|empty| empty.should_layout()) {
                end += empty.measure(gtk::Orientation::Vertical, inner).0 + GAP;
            }
            let tail = self.tail_height(inner);
            (tops, if tail > 0 { end + tail + GAP } else { end })
        }

        fn tail_height(&self, inner: i32) -> i32 {
            self.tail.borrow().as_ref().filter(|tail| tail.should_layout()).map_or(0, |tail| tail.measure(gtk::Orientation::Vertical, inner).0)
        }

        /// How far down the view belongs.
        fn wanted(&self, tops: &[i32], total: f64, height: f64) -> f64 {
            let last = (total - height).max(0.0);
            if self.at_end.get() && !self.selecting.is_held() {
                return last;
            }
            let anchor = self.anchor.get();
            // The space above the first item belongs to it.
            let value = tops.get(anchor.index).map_or(0.0, |top| f64::from(*top) + anchor.below).max(0.0);
            // The view can become taller, or what is below the last item go, while the user selects near the end. The
            // text must not move under the pointer for it.
            if self.selecting.is_held() { value } else { value.min(last) }
        }

        /// Notes when the font or its size changes, which makes the heights of all items out of date. Returns whether
        /// it did.
        fn follow_font(&self) -> bool {
            let line = self.obj().create_pango_layout(Some("X")).size().1;
            let before = self.line.replace(line);
            let changed = before > 0 && before != line;
            if changed {
                for slot in self.slots.borrow_mut().iter_mut() {
                    slot.height.scale(f64::from(line) / f64::from(before));
                }
            }
            changed
        }

        fn measure_loaded(&self, inner: i32) {
            for slot in self.slots.borrow_mut().iter_mut() {
                if let Some(widget) = &slot.widget {
                    slot.height.measured(inner, widget.measure(gtk::Orientation::Vertical, inner).0);
                }
            }
        }

        /// The items from `ahead` views above the view to as many below it. The last item is not among them unless
        /// it is that near.
        fn near(&self, ahead: f64) -> std::ops::Range<usize> {
            let (inner, height) = self.size.get().unwrap_or(UNSIZED);
            let height = f64::from(if height > 0 { height } else { UNSIZED.1 });
            let (tops, end) = self.tops(inner);
            let value = self.wanted(&tops, f64::from(end).max(height), height);
            let first = tops.partition_point(|top| f64::from(*top) <= value - ahead * height).saturating_sub(1);
            first..tops.partition_point(|top| f64::from(*top) < value + (1.0 + ahead) * height)
        }

        fn is_settled(&self) -> bool {
            let (near, kept) = (self.near(AHEAD), self.near(BEHIND));
            let slots = self.slots.borrow();
            let last = slots.len().saturating_sub(1);
            slots.iter().enumerate().all(|(index, slot)| match &slot.widget {
                Some(widget) => index == last || kept.contains(&index) || self.is_in_use(index, widget),
                None => index != last && !near.contains(&index),
            })
        }

        /// Whether the user has something in it that would be lost with the widget.
        fn is_in_use(&self, index: usize, widget: &gtk::Widget) -> bool {
            let focused = self.obj().root().and_then(|root| root.focus());
            focused.is_some_and(|focused| focused == *widget || focused.is_ancestor(widget)) || self.selecting.holds(index) || has_selection(widget)
        }

        fn load_soon(&self) {
            if self.load_due.borrow().is_some() {
                return;
            }
            let view = self.obj().downgrade();
            // Before the next frame is drawn, but after what the user does.
            let due = glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
                if let Some(view) = view.upgrade() {
                    view.imp().load_due.borrow_mut().take();
                    view.imp().load(AHEAD);
                    view.queue_allocate();
                }
                glib::ControlFlow::Break
            });
            self.load_due.replace(Some(due));
        }

        /// Loads the items up to `ahead` views away, and lets go of those far away.
        pub(super) fn load(&self, ahead: f64) {
            if self.loading.replace(true) {
                return;
            }
            let near = self.near(ahead);
            let last = self.slots.borrow().len().checked_sub(1);
            for index in near.chain(last) {
                self.load_one(index);
            }
            let kept = self.near(BEHIND);
            let far: Vec<usize> = {
                let slots = self.slots.borrow();
                let far = slots.iter().enumerate().filter(|(index, slot)| {
                    // How its text wraps is known only once an item has been laid out, which it is not out of sight.
                    let ready = |widget: &gtk::Widget| widget.width() > 0 || !self.obj().is_mapped();
                    Some(*index) != last && !kept.contains(index) && slot.widget.as_ref().is_some_and(|widget| ready(widget) && !self.is_in_use(*index, widget))
                });
                far.map(|(index, _)| index).collect()
            };
            for index in far {
                self.let_go(index);
            }
            self.loading.set(false);
        }

        fn load_one(&self, index: usize) {
            if self.slots.borrow().get(index).is_none_or(|slot| slot.widget.is_some()) {
                return;
            }
            // Nothing is borrowed here, as building asks the conversation for the item.
            let Some(widget) = self.build.borrow().as_ref().map(|build| build(index)) else { return };
            let next = self.slots.borrow()[index + 1..].iter().find_map(|slot| slot.widget.clone()).or_else(|| self.tail.borrow().clone());
            // In the order of the conversation, for the keyboard and for screen readers.
            widget.insert_before(&self.sheet, next.as_ref());
            if let Some((inner, _)) = self.size.get() {
                let tall = widget.measure(gtk::Orientation::Vertical, inner).0;
                self.slots.borrow_mut()[index].height.measured(inner, tall);
            }
            self.slots.borrow_mut()[index].widget = Some(widget);
        }

        fn let_go(&self, index: usize) {
            let Some(widget) = self.slots.borrow_mut()[index].widget.take() else { return };
            if let Some((inner, _)) = self.size.get() {
                let tall = widget.measure(gtk::Orientation::Vertical, inner).0;
                // What an item was laid out in is known only once it has been.
                let text = if widget.width() > 0 { Measured::texts_of(&widget) } else { Vec::new() };
                let height = &mut self.slots.borrow_mut()[index].height;
                height.measured(inner, tall);
                height.set_texts(text);
            }
            widget.unparent();
            if let Some(dropped) = self.dropped.borrow().as_ref() {
                dropped(index);
            }
        }

        pub(super) fn add(&self) {
            self.slots.borrow_mut().push(Slot::default());
            self.load(AHEAD);
            self.obj().queue_resize();
        }

        pub(super) fn clear(&self) {
            let slots = std::mem::take(&mut *self.slots.borrow_mut());
            for widget in slots.into_iter().filter_map(|slot| slot.widget) {
                widget.unparent();
            }
            self.anchor.set(Anchor::default());
            self.obj().forget_selection();
            self.obj().queue_resize();
        }

        /// Notes how many lines an item has below its content, which can change without its widget.
        pub(super) fn set_lines(&self, index: usize, lines: i32) {
            let line = self.line.get() / gtk::pango::SCALE;
            let changed = self.slots.borrow_mut().get_mut(index).is_some_and(|slot| slot.height.set_lines(lines, line) && slot.widget.is_none());
            if changed {
                self.obj().queue_allocate();
            }
        }

        #[cfg(test)]
        pub(super) fn loaded(&self) -> usize {
            self.slots.borrow().iter().filter(|slot| slot.widget.is_some()).count()
        }
    }

    fn has_selection(widget: &gtk::Widget) -> bool {
        if widget.downcast_ref::<gtk::Label>().is_some_and(|label| label.selection_bounds().is_some()) {
            return true;
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if has_selection(&widget) {
                return true;
            }
            child = widget.next_sibling();
        }
        false
    }
}

glib::wrapper! {
    pub struct ChatView(ObjectSubclass<imp::ChatView>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Scrollable;
}

impl ChatView {
    /// A view that shows `empty` while there is no conversation, and `tail` after its last item.
    pub(super) fn new(empty: &impl IsA<gtk::Widget>, tail: &impl IsA<gtk::Widget>) -> Self {
        let view: Self = glib::Object::new();
        empty.set_parent(&view.imp().sheet);
        tail.set_parent(&view.imp().sheet);
        view.imp().empty.replace(Some(empty.clone().upcast()));
        view.imp().tail.replace(Some(tail.clone().upcast()));
        view
    }

    /// Sets how the widget of an item is built, and what is told when one is gone. Neither may add or remove items.
    pub(super) fn set_items(&self, build: impl Fn(usize) -> gtk::Widget + 'static, dropped: impl Fn(usize) + 'static) {
        self.imp().build.replace(Some(Box::new(build)));
        self.imp().dropped.replace(Some(Box::new(dropped)));
    }

    /// Adds an item after the others.
    pub(super) fn add(&self) {
        self.imp().add();
    }

    pub(super) fn clear(&self) {
        self.imp().clear();
    }

    /// Sets whether the view stays at the end as the conversation grows, or where the user is reading.
    pub(super) fn stay_at_end(&self, stay: bool) {
        if self.imp().at_end.replace(stay) != stay && stay {
            self.queue_allocate();
        }
    }

    /// Tells how many lines an item shows below its content, for one whose widget is not loaded.
    pub(super) fn set_lines(&self, index: usize, lines: i32) {
        self.imp().set_lines(index, lines);
    }

    /// How many items have a widget.
    #[cfg(test)]
    pub(super) fn loaded(&self) -> usize {
        self.imp().loaded()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;

    /// A text of a length that differs from item to item, from a few words to many lines.
    fn text(index: usize) -> String {
        format!("Item {index}. {}", "Some words that wrap where the panel ends. ".repeat(index * 7 % 23))
    }

    fn label(index: usize) -> gtk::Widget {
        let label = gtk::Label::builder().label(text(index)).wrap(true).xalign(0.0).selectable(true).build();
        let item = gtk::Box::new(gtk::Orientation::Vertical, 4);
        item.append(&label);
        item.append(&gtk::Button::with_label("Copy"));
        item.upcast()
    }

    struct Shown {
        view: ChatView,
        window: gtk::Window,
        adjustment: gtk::Adjustment,
        built: Rc<Cell<usize>>,
    }

    impl Shown {
        fn with(items: usize) -> Self {
            gtk::init().unwrap();
            let tail = gtk::Label::builder().visible(false).build();
            let view = ChatView::new(&gtk::Label::builder().visible(false).build(), &tail);
            let built = Rc::new(Cell::new(0));
            let count = built.clone();
            view.set_items(
                move |index| {
                    count.set(count.get() + 1);
                    label(index)
                },
                |_| {},
            );
            let scrolled = gtk::ScrolledWindow::builder().child(&view).hscrollbar_policy(gtk::PolicyType::Never).build();
            let adjustment = scrolled.vadjustment();
            // As the panel does it.
            let weak = view.downgrade();
            adjustment.connect_value_changed(move |adjustment| {
                if let Some(view) = weak.upgrade() {
                    view.stay_at_end(adjustment.value() + adjustment.page_size() >= adjustment.upper() - 4.0);
                }
            });
            let window = gtk::Window::builder().child(&scrolled).default_width(400).default_height(500).build();
            window.present();
            let shown = Self { view, window, adjustment, built };
            shown.frames(3);
            for index in 0..items {
                shown.view.add();
                if index % 50 == 0 {
                    shown.frames(1);
                }
            }
            shown.frames(3);
            shown
        }

        /// Lets some frames be drawn.
        fn frames(&self, count: usize) {
            let left = Rc::new(Cell::new(count));
            let ticks = left.clone();
            self.view.add_tick_callback(move |view, _| {
                view.queue_draw();
                ticks.set(ticks.get().saturating_sub(1));
                if ticks.get() == 0 { glib::ControlFlow::Break } else { glib::ControlFlow::Continue }
            });
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while left.get() > 0 && std::time::Instant::now() < until {
                glib::MainContext::default().iteration(true);
            }
            assert_eq!(left.get(), 0, "no frames are drawn");
        }

        /// The loaded items by index, with their place on screen.
        fn on_screen(&self) -> Vec<(usize, f64, f64)> {
            let mut found = Vec::new();
            let mut child = self.view.imp().sheet.first_child();
            while let Some(widget) = child {
                if let Some(label) = widget.first_child().and_downcast::<gtk::Label>() {
                    let index = label.text().split(['.', ' ']).nth(1).unwrap().parse().unwrap();
                    let bounds = widget.compute_bounds(&self.view).unwrap();
                    found.push((index, f64::from(bounds.y()), f64::from(bounds.height())));
                }
                child = widget.next_sibling();
            }
            found
        }

        fn top_of(&self, index: usize) -> f64 {
            self.on_screen().iter().find(|(at, ..)| *at == index).unwrap_or_else(|| panic!("item {index} is not loaded")).1
        }

        /// The first item of which something is on screen.
        fn first(&self) -> usize {
            self.on_screen().iter().find(|(_, top, tall)| top + tall > 0.0).unwrap().0
        }

        /// Whether the view is filled, with no more between items than the space there always is.
        fn is_filled(&self) -> bool {
            let page = self.adjustment.page_size();
            let mut end = 0.0;
            for (_, top, tall) in self.on_screen().into_iter().filter(|(_, top, tall)| top + tall > 0.0 && *top < page) {
                if top > end + f64::from(GAP) + 0.5 {
                    return false;
                }
                end = top + tall;
            }
            end + f64::from(GAP) + 0.5 >= page
        }
    }

    #[gtk::test]
    fn the_number_of_widgets_does_not_grow_with_the_chat() {
        let start = std::time::Instant::now();
        let long = Shown::with(4000);
        println!("MEASURED adding 4000 items took {:?}", start.elapsed());
        assert!((long.adjustment.value() + long.adjustment.page_size() - long.adjustment.upper()).abs() < 1.0, "the view is at the end");
        assert!(long.is_filled());
        let short = Shown::with(200);
        println!("MEASURED loaded {} of 4000 and {} of 200", long.view.loaded(), short.view.loaded());
        assert!(long.view.loaded() < 60 && long.view.loaded().abs_diff(short.view.loaded()) < 20);
        // Dragged through the whole chat, no stop on the way is left empty, and what was passed is let go.
        for step in (0..=40).rev() {
            let at = std::time::Instant::now();
            long.adjustment.set_value((long.adjustment.upper() - 500.0) * f64::from(step) / 40.0);
            let jump = at.elapsed();
            long.frames(1);
            assert!(long.is_filled(), "step {step}: {:?}", long.on_screen());
            assert!(long.view.loaded() < 80, "{} are loaded", long.view.loaded());
            if step % 10 == 0 {
                println!("MEASURED a jump through the chat took {jump:?}");
            }
        }
        assert_eq!(long.first(), 0);
        long.window.close();
        short.window.close();
    }

    #[gtk::test]
    fn the_text_moves_only_as_far_as_the_user_scrolls() {
        let shown = Shown::with(600);
        // At another width every height is a calculated one, which is corrected as the items are loaded.
        shown.window.set_default_size(620, 500);
        shown.frames(4);
        let (calculated, before) = (shown.adjustment.upper(), shown.built.get());
        let mut worst: f64 = 0.0;
        while shown.adjustment.value() > 1.0 {
            let (first, value) = (shown.first(), shown.adjustment.value());
            let top = shown.top_of(first);
            shown.adjustment.set_value(value - 120.0);
            shown.frames(1);
            if shown.adjustment.value() > 1.0 {
                worst = worst.max((shown.top_of(first) - top - 120.0).abs());
            }
        }
        println!("MEASURED worst jump {worst}, calculated {calculated}, real {}, built {}", shown.adjustment.upper(), shown.built.get() - before);
        assert!(worst <= 1.5, "the text jumped by {worst}");
        assert!((calculated / shown.adjustment.upper() - 1.0).abs() < 0.05, "calculated {calculated}, but it is {}", shown.adjustment.upper());
        shown.window.close();
    }

    #[gtk::test]
    fn what_is_read_stays_in_view_when_the_panel_is_resized_or_the_chat_grows() {
        let shown = Shown::with(300);
        shown.adjustment.set_value(shown.adjustment.upper() / 2.0);
        shown.frames(3);
        let first = shown.first();
        for width in [650, 330, 500, 400] {
            shown.window.set_default_size(width, 500);
            shown.frames(4);
            assert_eq!(shown.first(), first, "at {width}");
            assert!(shown.is_filled(), "at {width}");
        }
        let top = shown.top_of(first);
        for _ in 0..20 {
            shown.view.add();
        }
        shown.frames(3);
        assert!((shown.top_of(first) - top).abs() < 1.0, "new items below move nothing");
        shown.window.close();
    }

    #[gtk::test]
    fn what_is_read_stays_in_view_when_the_font_changes() {
        // One item much taller than the view, among others, as a long answer is.
        let shown = Shown::with(60);
        let settings = gtk::Settings::default().unwrap();
        let font = settings.gtk_font_name().unwrap();
        let name = gtk::pango::FontDescription::from_string(&font);
        let sized = |points: i32| {
            let mut sized = name.clone();
            sized.set_size(points * gtk::pango::SCALE);
            sized.to_str().to_string()
        };
        settings.set_gtk_font_name(Some(&sized(10)));
        shown.window.set_default_size(150, 500);
        shown.frames(4);
        shown.adjustment.set_value(shown.adjustment.upper() / 2.0);
        shown.frames(3);
        // How much of the item at the top is above the view.
        let share = || {
            let (index, top, tall) = shown.on_screen().into_iter().find(|(_, top, tall)| top + tall > 0.0).unwrap();
            (index, -top / tall)
        };
        let (index, before) = share();
        for points in [16, 7, 10] {
            settings.set_gtk_font_name(Some(&sized(points)));
            shown.frames(4);
            let (now, after) = share();
            assert!(now == index && (after - before).abs() < 0.05, "at {points} points {after} of item {now} is above the view, not {before} of {index}");
            assert!(shown.is_filled(), "at {points} points");
        }
        settings.set_gtk_font_name(Some(&font));
        shown.window.close();
    }

    #[gtk::test]
    fn an_item_with_the_focus_or_a_selection_is_not_let_go() {
        let shown = Shown::with(300);
        let item = |index: usize| {
            let mut child = shown.view.imp().sheet.first_child();
            while let Some(widget) = child {
                if widget.first_child().and_downcast::<gtk::Label>().is_some_and(|label| label.text() == text(index)) {
                    return Some(widget);
                }
                child = widget.next_sibling();
            }
            None
        };
        let (selected, focused) = (item(297).unwrap(), item(298).unwrap());
        let label = selected.first_child().and_downcast::<gtk::Label>().unwrap();
        label.select_region(2, 6);
        assert!(focused.last_child().unwrap().grab_focus());
        shown.adjustment.set_value(0.0);
        shown.frames(3);
        assert!(item(296).is_none(), "others are let go");
        assert!(item(297).is_some() && item(298).is_some());
        assert_eq!(label.selection_bounds(), Some((2, 6)));
        label.select_region(0, 0);
        shown.adjustment.set_value(200.0);
        shown.frames(3);
        assert!(item(297).is_none(), "it goes once nothing is selected");
        shown.window.close();
    }
}
