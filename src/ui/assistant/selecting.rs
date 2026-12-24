//! Selecting and copying text across the messages of the chat.
//!
//! Within one paragraph GTK does the selecting. It cannot select in more than one label at a time, so when a drag leaves
//! the paragraph it began in, the chat takes over: it remembers where the selection begins and ends, draws it, and
//! copies it. None of that needs the messages in between to have widgets, as only those near the view do.

use std::cell::{Cell, RefCell};
use std::ops::Range;

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::gtk::subclass::prelude::*;
use relm4::gtk::{gdk, gio, glib, graphene, pango};

use super::chat_view::ChatView;
use super::formatted::Part;

/// Marks the labels that hold the text of the conversation, in the order of the pieces of their item.
pub(super) const TEXT: &str = "ai-text";
/// Marks what comes before a list item. It belongs to the text after it.
pub(super) const MARKER: &str = "ai-marker";
/// Styles what is selected. Its colour is the one that is drawn.
const SELECTION: &str = "ai-selection";
/// Tells the chat how many characters were copied.
pub(super) const COPIED: &str = "chat.copied";

/// How far the pointer moves from where it was pressed before that is a drag, in pixels.
const STILL: f64 = 4.0;
/// How fast the chat scrolls for each pixel the pointer is outside it, in pixels per second, and the slowest and
/// fastest it does.
const SCROLL_FOR_EACH_PX: f64 = 14.0;
const SCROLL_SPEEDS: (f64, f64) = (120.0, 4000.0);

/// One paragraph, list item, table or the like, as it is copied.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Piece {
    /// What a list item starts with, with its indentation.
    pub(super) marker: String,
    pub(super) text: String,
}

impl Piece {
    pub(super) fn plain(text: impl Into<String>) -> Self {
        Self { marker: String::new(), text: text.into() }
    }
}

/// A place in the conversation: an item, one of its pieces, and how many characters are before it there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    item: usize,
    piece: usize,
    at: usize,
}

/// What a press selects, and what a drag then adds at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Grain {
    #[default]
    Character,
    Word,
    Piece,
}

/// Where the user pressed.
#[derive(Clone)]
struct Press {
    /// What was selected by the press alone, which stays selected whichever way it is dragged.
    from: (Place, Place),
    grain: Grain,
    point: (f64, f64),
    /// The paragraph, in which GTK selects until the chat takes over. None when the press was beside the text.
    label: Option<glib::WeakRef<gtk::Label>>,
}

/// Asks for the text of an item.
type Texts = Box<dyn Fn(usize) -> Vec<Piece>>;

/// Asks for an item, or a part of it, with its formatting.
type Formatted = Box<dyn Fn(usize, Part) -> String>;

/// What the user has selected.
#[derive(Clone)]
struct Selected {
    /// Where, unless it is in something that is not part of the conversation, such as the text of a tool call.
    places: Option<(Place, Place)>,
    /// The text, when GTK selected it.
    text: Option<String>,
}

#[derive(Default)]
pub(super) struct Selecting {
    texts: RefCell<Option<Texts>>,
    formatted: RefCell<Option<Formatted>>,
    /// Kept after the button is released, as a click with Shift selects from there.
    press: RefCell<Option<Press>>,
    /// Whether the button is still down.
    held: Cell<bool>,
    /// What the chat itself has selected, from the first place to the last.
    selected: Cell<Option<(Place, Place)>>,
    pointer: Cell<(f64, f64)>,
    /// When and where the button was last pressed, and how often in a row.
    last: Cell<Option<(u32, f64, f64, u32)>>,
    /// Scrolls while the pointer is held outside the view.
    scrolling: RefCell<Option<gtk::TickCallbackId>>,
    /// Never seen. It has the colour of a selection in the theme.
    colour: RefCell<Option<gtk::Widget>>,
    menu: RefCell<Option<gtk::PopoverMenu>>,
    /// What the menu copies.
    to_copy: RefCell<Option<Selected>>,
}

/// A label with the text of a piece, and the one with its marker.
struct Shown {
    text: gtk::Label,
    marker: Option<gtk::Label>,
}

fn collect(widget: &gtk::Widget, marker: &mut Option<gtk::Label>, found: &mut Vec<Shown>) {
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        if label.has_css_class(MARKER) {
            *marker = Some(label.clone());
        } else if label.has_css_class(TEXT) {
            found.push(Shown { text: label.clone(), marker: marker.take() });
        }
        return;
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        collect(&widget, marker, found);
        child = widget.next_sibling();
    }
}

fn shown_in(item: &gtk::Widget) -> Vec<Shown> {
    let mut found = Vec::new();
    collect(item, &mut None, &mut found);
    found
}

/// Whether a click on the widget, or on something in it, is meant for it.
fn takes_clicks(widget: &gtk::Widget) -> bool {
    widget.is::<gtk::Button>() || widget.is::<gtk::CheckButton>() || widget.is::<gtk::Switch>() || widget.is::<gtk::Scrollbar>() || widget.is::<gtk::DropDown>() || widget.is::<gtk::Expander>() || widget.is::<gtk::TextView>() || widget.is::<gtk::Text>() || widget.is::<gtk::MenuButton>()
}

fn length(text: &str) -> usize {
    text.chars().count()
}

/// The byte at which a character begins. Past the end it is the end.
fn byte_at(text: &str, character: usize) -> usize {
    text.char_indices().nth(character).map_or(text.len(), |(byte, _)| byte)
}

pub(super) fn part(text: &str, characters: Range<usize>) -> &str {
    let (from, to) = (byte_at(text, characters.start), byte_at(text, characters.end));
    text.get(from..to).unwrap_or_default()
}

/// The word at a character. Between words it is what separates them.
fn word_at(text: &str, at: usize) -> Range<usize> {
    let characters: Vec<char> = text.chars().collect();
    let Some(last) = characters.len().checked_sub(1) else { return 0..0 };
    let at = at.min(last);
    let is_word = |index: usize| {
        let letter = |index: usize| characters.get(index).is_some_and(|character| character.is_alphanumeric() || *character == '_');
        // An apostrophe inside a word belongs to it.
        letter(index) || (matches!(characters[index], '\'' | '\u{2019}') && index > 0 && letter(index - 1) && letter(index + 1))
    };
    if !is_word(at) {
        return at..at + 1;
    }
    let from = (0..at).rev().take_while(|index| is_word(*index)).last().unwrap_or(at);
    let to = (at..characters.len()).take_while(|index| is_word(*index)).last().unwrap_or(at) + 1;
    from..to
}

/// What a label has selected, in characters.
fn bounds_of(label: &gtk::Label) -> Option<Range<usize>> {
    let (from, to) = label.selection_bounds()?;
    let (from, to) = (usize::try_from(from.min(to)).ok()?, usize::try_from(from.max(to)).ok()?);
    (from < to).then_some(from..to)
}

/// The character of a label nearest to a point in it.
fn character_at(label: &gtk::Label, x: f64, y: f64) -> usize {
    let (left, top) = label.layout_offsets();
    #[allow(clippy::cast_possible_truncation)]
    let (x, y) = (((x - f64::from(left)) * f64::from(pango::SCALE)) as i32, ((y - f64::from(top)) * f64::from(pango::SCALE)) as i32);
    let layout = label.layout();
    let (_, byte, trailing) = layout.xy_to_index(x, y);
    let before = usize::try_from(byte).ok().and_then(|byte| layout.text().get(..byte).map(length)).unwrap_or(0);
    before + usize::try_from(trailing).unwrap_or(0)
}

/// Where characters of a label are drawn, in the label.
fn areas(label: &gtk::Label, characters: &Range<usize>) -> Vec<graphene::Rect> {
    let layout = label.layout();
    let (left, top) = label.layout_offsets();
    let text = layout.text();
    let (from, to) = (byte_at(&text, characters.start), byte_at(&text, characters.end));
    let mut found = Vec::new();
    if from >= to {
        return found;
    }
    #[allow(clippy::cast_precision_loss)]
    let pixels = |units: i32| units as f32 / pango::SCALE as f32;
    #[allow(clippy::cast_precision_loss)]
    let (left, top) = (left as f32, top as f32);
    let mut lines = layout.iter();
    loop {
        if let Some(line) = lines.line_readonly() {
            let start = usize::try_from(line.start_index()).unwrap_or(0);
            let end = start + usize::try_from(line.length()).unwrap_or(0);
            // An empty line has nothing to draw, and one before or after the selection neither.
            if start < to && end >= from {
                let (above, below) = lines.line_yrange();
                let ranges = line.x_ranges(i32::try_from(from).unwrap_or(0), i32::try_from(to).unwrap_or(i32::MAX));
                for range in ranges.chunks_exact(2) {
                    found.push(graphene::Rect::new(left + pixels(range[0]), top + pixels(above), pixels(range[1] - range[0]), pixels(below - above)));
                }
            }
        }
        if !lines.next_line() {
            break;
        }
    }
    found
}

/// Lets go of a press that GTK is still following in a label, and of what it selected.
fn release(label: &gtk::Label) {
    let controllers = label.observe_controllers();
    for index in 0..controllers.n_items() {
        if let Some(controller) = controllers.item(index).and_downcast::<gtk::EventController>() {
            controller.reset();
        }
    }
    label.select_region(0, 0);
}

/// The pieces of an item between two characters of its first and its last, and what separates them.
fn join(pieces: &[Piece], from: (usize, usize), to: (usize, usize)) -> String {
    let mut joined = String::new();
    let mut listed = false;
    for (index, piece) in pieces.iter().enumerate().take(to.0.saturating_add(1)).skip(from.0) {
        let first = if index == from.0 { from.1 } else { 0 };
        let last = if index == to.0 { to.1 } else { usize::MAX };
        let text = part(&piece.text, first..last.max(first));
        let marker = if first == 0 && last > 0 { piece.marker.as_str() } else { "" };
        if text.is_empty() && marker.is_empty() {
            continue;
        }
        let in_list = !piece.marker.is_empty();
        if !joined.is_empty() {
            joined.push_str(if listed && in_list { "\n" } else { "\n\n" });
        }
        joined.push_str(marker);
        joined.push_str(text);
        listed = in_list;
    }
    joined
}

impl Selecting {
    /// Whether the item has the paragraph that a drag began in, which has to stay for the drag to go on.
    pub(super) fn holds(&self, item: usize) -> bool {
        self.held.get() && self.press.borrow().as_ref().is_some_and(|press| press.from.0.item == item)
    }

    /// Whether the user is selecting, during which the text must not move away under the pointer.
    pub(super) fn is_held(&self) -> bool {
        self.held.get()
    }

    pub(super) fn dispose(&self) {
        for widget in [self.colour.take(), self.menu.take().and_upcast()].into_iter().flatten() {
            widget.unparent();
        }
    }

    pub(super) fn present_menu(&self) {
        if let Some(menu) = self.menu.borrow().as_ref() {
            menu.present();
        }
    }
}

impl ChatView {
    fn selecting(&self) -> &Selecting {
        &self.imp().selecting
    }

    /// Sets what is asked for the text of an item, which must be in the order of its labels. Lets the user select and
    /// copy it.
    pub(super) fn set_texts(&self, texts: impl Fn(usize) -> Vec<Piece> + 'static) {
        self.selecting().texts.replace(Some(Box::new(texts)));
    }

    /// Sets what is asked for an item with its formatting.
    pub(super) fn set_formatted(&self, formatted: impl Fn(usize, Part) -> String + 'static) {
        self.selecting().formatted.replace(Some(Box::new(formatted)));
    }

    /// Listens for what the user does with the pointer and the keyboard. Called once.
    pub(super) fn listen(&self) {
        // Not shown, and not measured by the view either.
        let colour = gtk::Label::builder().css_classes([SELECTION]).visible(false).build();
        colour.set_parent(self);
        self.selecting().colour.replace(Some(colour.upcast()));
        self.set_focusable(true);

        // The events themselves, before the labels have them. A label claims a press for itself, and no gesture outside
        // it hears of what follows.
        let pointer = gtk::EventControllerLegacy::new();
        pointer.set_propagation_phase(gtk::PropagationPhase::Capture);
        pointer.connect_event({
            let view = self.downgrade();
            move |_, event| view.upgrade().map_or(glib::Propagation::Proceed, |view| view.pointed(event))
        });
        self.add_controller(pointer);

        let keys = gtk::ShortcutController::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let add = |trigger: &str, act: fn(&ChatView) -> bool| {
            let view = self.downgrade();
            let action = gtk::CallbackAction::new(move |_, _| match view.upgrade() {
                Some(view) if act(&view) => glib::Propagation::Stop,
                _ => glib::Propagation::Proceed,
            });
            keys.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string(trigger), Some(action)));
        };
        add("<Control>c|<Control>Insert|<Meta>c", |view| view.copy(false));
        add("<Control><Shift>c|<Meta><Shift>c", |view| view.copy(true));
        add("<Control>a|<Meta>a", Self::select_all_from_keyboard);
        add("Escape", Self::unselect);
        add("Menu|<Shift>F10", Self::show_menu_from_keyboard);
        self.add_controller(keys);

        let actions = gio::SimpleActionGroup::new();
        let add = |name: &str, act: fn(&ChatView)| {
            let action = gio::SimpleAction::new(name, None);
            let view = self.downgrade();
            action.connect_activate(move |_, _| {
                if let Some(view) = view.upgrade() {
                    act(&view);
                }
            });
            actions.add_action(&action);
        };
        add("copy", |view| view.copy_for_menu(false));
        add("copy-formatted", |view| view.copy_for_menu(true));
        add("select-all", Self::select_all);
        self.insert_action_group("text", Some(&actions));
    }

    /// The items that have widgets, in order.
    fn shown(&self) -> Vec<(usize, Vec<Shown>)> {
        self.imp().widgets().into_iter().map(|(index, widget)| (index, shown_in(&widget))).collect()
    }

    /// The place nearest to a point in the view. Beside a paragraph that is in the line at that height, and between two
    /// it is the end of the first.
    fn place_at(&self, x: f64, y: f64) -> Option<Place> {
        let mut nearest: Option<(Place, gtk::Label, graphene::Rect)> = None;
        for (item, pieces) in self.shown() {
            for (piece, shown) in pieces.into_iter().enumerate() {
                // One that was only just added has no place yet.
                let Some(bounds) = shown.text.compute_bounds(self).filter(|_| shown.text.is_mapped() && shown.text.width() > 0) else { continue };
                if nearest.is_none() || f64::from(bounds.y()) <= y {
                    nearest = Some((Place { item, piece, at: 0 }, shown.text, bounds));
                } else {
                    break;
                }
            }
        }
        let (mut place, label, bounds) = nearest?;
        if y >= f64::from(bounds.y() + bounds.height()) {
            place.at = length(&label.text());
        } else if y >= f64::from(bounds.y()) {
            #[allow(clippy::cast_possible_truncation)]
            let point = self.compute_point(&label, &graphene::Point::new(x as f32, y as f32))?;
            place.at = character_at(&label, f64::from(point.x()), f64::from(point.y()));
        }
        Some(place)
    }

    fn label_at(&self, place: Place) -> Option<gtk::Label> {
        self.shown().into_iter().find(|(item, _)| *item == place.item)?.1.into_iter().nth(place.piece).map(|shown| shown.text)
    }

    /// What is selected at a place when words or whole paragraphs are.
    fn grown(&self, place: Place, grain: Grain) -> (Place, Place) {
        let text = || self.label_at(place).map(|label| label.text().to_string()).unwrap_or_default();
        let range = match grain {
            Grain::Character => place.at..place.at,
            Grain::Word => word_at(&text(), place.at),
            Grain::Piece => 0..length(&text()),
        };
        (Place { at: range.start, ..place }, Place { at: range.end, ..place })
    }

    /// Follows the pointer. What the chat selects itself does not reach the labels.
    fn pointed(&self, event: &gdk::Event) -> glib::Propagation {
        let Some((x, y)) = self.point_of(event) else { return glib::Propagation::Proceed };
        let state = self.selecting();
        match event.event_type() {
            gdk::EventType::ButtonPress => {
                let button = event.downcast_ref::<gdk::ButtonEvent>().map_or(0, gdk::ButtonEvent::button);
                if event.triggers_context_menu() {
                    if self.show_menu(x, y) {
                        return glib::Propagation::Stop;
                    }
                } else if button == gdk::BUTTON_PRIMARY && self.pressed(x, y, self.presses(event.time(), x, y), event.modifier_state().contains(gdk::ModifierType::SHIFT_MASK)) {
                    return glib::Propagation::Stop;
                }
            }
            gdk::EventType::MotionNotify if state.held.get() => {
                if event.modifier_state().contains(gdk::ModifierType::BUTTON1_MASK) {
                    self.dragged(x, y);
                } else {
                    // Released where the chat did not hear of it.
                    self.released();
                }
                if state.selected.get().is_some() {
                    return glib::Propagation::Stop;
                }
            }
            gdk::EventType::ButtonRelease if state.held.get() => self.released(),
            _ => {}
        }
        glib::Propagation::Proceed
    }

    /// Where an event happened in the view, unless it was in something over the view, such as the menu.
    fn point_of(&self, event: &gdk::Event) -> Option<(f64, f64)> {
        let (x, y) = event.position()?;
        let native = self.native()?;
        if event.surface() != native.surface() {
            return None;
        }
        let (left, top) = native.surface_transform();
        #[allow(clippy::cast_possible_truncation)]
        let point = native.compute_point(self, &graphene::Point::new((x - left) as f32, (y - top) as f32))?;
        Some((f64::from(point.x()), f64::from(point.y())))
    }

    /// How many times in a row the button was pressed at a point, counting now.
    fn presses(&self, time: u32, x: f64, y: f64) -> u32 {
        let settings = self.settings();
        let (within, near) = (settings.gtk_double_click_time(), f64::from(settings.gtk_double_click_distance()));
        let count = match self.selecting().last.get() {
            Some((before, left, top, count)) if i64::from(time.wrapping_sub(before)) <= i64::from(within) && (x - left).abs() <= near && (y - top).abs() <= near => count % 3 + 1,
            _ => 1,
        };
        self.selecting().last.set(Some((time, x, y, count)));
        count
    }

    /// The button was pressed. Returns whether that was for the chat alone.
    fn pressed(&self, x: f64, y: f64, count: u32, extend: bool) -> bool {
        let state = self.selecting();
        let mut target = self.pick(x, y, gtk::PickFlags::DEFAULT);
        let mut label = None;
        while let Some(widget) = target.filter(|widget| widget != self) {
            if takes_clicks(&widget) {
                return false;
            }
            if let Some(found) = widget.downcast_ref::<gtk::Label>().filter(|label| label.is_selectable()) {
                label = Some(found.clone());
            }
            target = widget.parent();
        }
        let in_text = label.as_ref().is_none_or(|label| label.has_css_class(TEXT));
        let place = self.place_at(x, y).filter(|_| in_text);
        let Some(place) = place else {
            // GTK selects in what is not part of the conversation, such as the text of a tool call.
            self.unselect();
            state.press.replace(None);
            return false;
        };
        state.pointer.set((x, y));
        if extend && let Some(before) = state.press.borrow().clone() {
            let same = |place: Place| (place.item, place.piece) == (before.from.0.item, before.from.0.piece);
            if state.selected.get().is_some() || !same(place) || label.is_none() {
                state.held.set(true);
                self.take_over(place);
                return true;
            }
            state.held.set(true);
            return false;
        }
        self.unselect();
        if count == 1 {
            // Pressed on, a selection would be dragged itself instead of a new one.
            for (_, pieces) in self.shown() {
                for shown in pieces.iter().filter(|shown| shown.text.selection_bounds().is_some()) {
                    shown.text.select_region(0, 0);
                }
            }
        }
        let grain = match count {
            2 if label.is_some() => Grain::Word,
            3 if label.is_some() => Grain::Piece,
            _ => Grain::Character,
        };
        let on_empty = label.is_none();
        state.press.replace(Some(Press { from: self.grown(place, grain), grain, point: (x, y), label: label.map(|label| label.downgrade()) }));
        self.imp().hold_here();
        state.held.set(true);
        if on_empty {
            // A label takes the keyboard by itself. Beside one the keys for selecting and copying are to work too.
            self.grab_focus();
        }
        false
    }

    /// The pointer moved with the button down.
    fn dragged(&self, x: f64, y: f64) {
        let state = self.selecting();
        state.pointer.set((x, y));
        let Some(place) = self.place_under_pointer() else { return };
        if state.selected.get().is_none() {
            let Some(press) = state.press.borrow().clone() else { return };
            let is_out = y < 0.0 || y > f64::from(self.height());
            let left = (place.item, place.piece) != (press.from.0.item, press.from.0.piece);
            let moved = (x - press.point.0).abs() > STILL || (y - press.point.1).abs() > STILL;
            if !moved || !(is_out || left || press.label.is_none()) {
                return;
            }
        }
        self.take_over(place);
    }

    /// Outside the view it is the nearest place in it.
    fn place_under_pointer(&self) -> Option<Place> {
        let (x, y) = self.selecting().pointer.get();
        self.place_at(x, y.clamp(0.0, f64::from(self.height().max(1)) - 1.0))
    }

    /// Selects from where the user pressed to a place.
    fn take_over(&self, place: Place) {
        let state = self.selecting();
        let Some(press) = state.press.borrow().clone() else { return };
        let to = self.grown(place, press.grain);
        let began = state.selected.replace(Some((press.from.0.min(to.0), press.from.1.max(to.1)))).is_none();
        if began {
            let label = press.label.as_ref().and_then(glib::WeakRef::upgrade);
            // So that the keys for copying come here. Text that only grows must not take the keyboard from elsewhere.
            if state.held.get() || label.as_ref().is_some_and(WidgetExt::has_focus) {
                self.grab_focus();
            }
            if let Some(label) = label {
                release(&label);
            }
        }
        if state.held.get() && state.scrolling.borrow().is_none() {
            let before = Cell::new(None);
            let tick = self.add_tick_callback(move |view, clock| {
                let now = clock.frame_time();
                #[allow(clippy::cast_precision_loss)]
                let passed = before.replace(Some(now)).map_or(0.0, |before| (now - before) as f64 / 1_000_000.0);
                view.scroll_for_pointer(passed.min(0.1));
                glib::ControlFlow::Continue
            });
            state.scrolling.replace(Some(tick));
        }
        self.redraw();
    }

    /// Scrolls while the pointer is held above or below the view, and selects what comes under it.
    fn scroll_for_pointer(&self, seconds: f64) {
        let (_, y) = self.selecting().pointer.get();
        let height = f64::from(self.height());
        let outside = if y < 0.0 { y } else { (y - height).max(0.0) };
        if outside != 0.0
            && let Some(adjustment) = self.vadjustment()
        {
            let speed = (outside.abs() * SCROLL_FOR_EACH_PX).clamp(SCROLL_SPEEDS.0, SCROLL_SPEEDS.1);
            adjustment.set_value(adjustment.value() + outside.signum() * speed * seconds);
        }
        // Also when it is the text that moved, as it does with the wheel.
        let before = self.selecting().selected.get();
        if let (Some(place), Some(press)) = (self.place_under_pointer(), self.selecting().press.borrow().clone()) {
            let to = self.grown(place, press.grain);
            let now = Some((press.from.0.min(to.0), press.from.1.max(to.1)));
            if now != before {
                self.selecting().selected.set(now);
                self.redraw();
            }
        }
    }

    fn released(&self) {
        let state = self.selecting();
        state.held.set(false);
        if let Some(tick) = state.scrolling.take() {
            tick.remove();
        }
        if let Some((from, to)) = state.selected.get() {
            if from == to {
                self.unselect();
            } else {
                self.offer_selection();
            }
        }
        // The conversation may have grown below the view meanwhile. What was just selected stays in sight.
        self.imp().let_go_of_hold(state.selected.get().is_some());
    }

    /// Makes what is selected what the middle button pastes, as any other selection is where there is such a thing.
    fn offer_selection(&self) {
        if let Some((from, to)) = self.selecting().selected.get() {
            self.primary_clipboard().set_text(&self.text_between(from, to));
        }
    }

    fn redraw(&self) {
        self.imp().sheet.queue_draw();
    }

    /// Takes a selection that GTK made in an item over, before the item changes. A label loses it with its text.
    pub(super) fn adopt(&self, item: usize) {
        let state = self.selecting();
        if state.selected.get().is_some() {
            return;
        }
        let Some((_, pieces)) = self.shown().into_iter().find(|(index, _)| *index == item) else { return };
        for (piece, shown) in pieces.iter().enumerate() {
            let Some(range) = bounds_of(&shown.text) else { continue };
            let place = |at| Place { item, piece, at };
            if state.holds(item) {
                if let Some(place) = self.place_under_pointer() {
                    self.take_over(place);
                }
                return;
            }
            state.press.replace(Some(Press { from: (place(range.start), place(range.start)), grain: Grain::Character, point: (0.0, 0.0), label: Some(shown.text.downgrade()) }));
            self.take_over(place(range.end));
            self.offer_selection();
            return;
        }
    }

    /// Whether the chat itself has something selected, and not GTK in one of its labels.
    pub(super) fn has_selected(&self) -> bool {
        self.selecting().selected.get().is_some()
    }

    /// Selects nothing. Returns whether the chat had something selected.
    fn unselect(&self) -> bool {
        let had = self.selecting().selected.take().is_some();
        if had {
            self.redraw();
        }
        had
    }

    /// Forgets everything about a conversation that is gone.
    pub(super) fn forget_selection(&self) {
        let state = self.selecting();
        state.held.set(false);
        state.press.replace(None);
        if let Some(tick) = state.scrolling.take() {
            tick.remove();
        }
        self.unselect();
    }

    fn pieces(&self, item: usize) -> Vec<Piece> {
        self.selecting().texts.borrow().as_ref().map(|texts| texts(item)).unwrap_or_default()
    }

    /// Selects the whole conversation.
    fn select_all(&self) {
        let count = self.imp().count();
        if !(0..count).any(|item| self.pieces(item).iter().any(|piece| !piece.text.is_empty())) {
            return;
        }
        // Cards at either end have no text to select, but are copied with the formatting.
        let end = self.pieces(count - 1);
        let from = Place { item: 0, piece: 0, at: 0 };
        let to = Place { item: count - 1, piece: end.len().saturating_sub(1), at: end.last().map_or(0, |piece| length(&piece.text)) };
        for (_, pieces) in self.shown() {
            for shown in pieces.iter().filter(|shown| shown.text.selection_bounds().is_some()) {
                shown.text.select_region(0, 0);
            }
        }
        self.selecting().press.replace(Some(Press { from: (from, from), grain: Grain::Character, point: (0.0, 0.0), label: None }));
        self.selecting().selected.set(Some((from, to)));
        self.grab_focus();
        self.redraw();
    }

    /// The label with the keyboard, when it is one in the chat.
    fn focused_label(&self) -> Option<gtk::Label> {
        self.root().and_then(|root| root.focus()).and_downcast::<gtk::Label>().filter(|label| label.is_ancestor(self))
    }

    fn select_all_from_keyboard(&self) -> bool {
        // In what is not part of the conversation it selects that alone, as GTK does it.
        let own = self.has_focus() || self.focused_label().is_some_and(|label| label.has_css_class(TEXT));
        if own {
            self.select_all();
        }
        own
    }

    fn text_between(&self, from: Place, to: Place) -> String {
        let mut joined = String::new();
        for item in from.item..=to.item {
            let first = if item == from.item { (from.piece, from.at) } else { (0, 0) };
            let last = if item == to.item { (to.piece, to.at) } else { (usize::MAX, usize::MAX) };
            let text = join(&self.pieces(item), first, last);
            if !text.is_empty() {
                if !joined.is_empty() {
                    joined.push_str("\n\n");
                }
                joined.push_str(&text);
            }
        }
        joined
    }

    /// The items between two places with their formatting. What stands between them and has no text to select, such as a
    /// tool call, is part of it.
    fn formatted_between(&self, from: Place, to: Place) -> String {
        let state = self.selecting();
        let formatted = state.formatted.borrow();
        let Some(formatted) = formatted.as_ref() else { return self.text_between(from, to) };
        let mut found = Vec::new();
        for item in from.item..=to.item {
            let pieces = self.pieces(item);
            let end = (pieces.len().saturating_sub(1), pieces.last().map_or(0, |piece| length(&piece.text)));
            let first = if item == from.item { (from.piece, from.at) } else { (0, 0) };
            let last = if item == to.item { (to.piece, to.at).min(end) } else { end };
            let is_whole = first == (0, 0) && last == end;
            if !is_whole && join(&pieces, first, last).is_empty() {
                continue;
            }
            found.push(formatted(item, (!is_whole).then_some((first, last))));
        }
        found.retain(|text| !text.is_empty());
        found.join("\n\n")
    }

    /// What is selected in the chat, by the chat itself or by GTK in the label with the keyboard.
    fn selected(&self) -> Option<Selected> {
        if let Some((from, to)) = self.selecting().selected.get() {
            return (!self.text_between(from, to).is_empty()).then_some(Selected { places: Some((from, to)), text: None });
        }
        let label = self.focused_label()?;
        let range = bounds_of(&label)?;
        let text = part(&label.text(), range.clone()).to_owned();
        let places = self.shown().into_iter().find_map(|(item, pieces)| {
            let piece = pieces.iter().position(|shown| shown.text == label)?;
            Some((Place { item, piece, at: range.start }, Place { item, piece, at: range.end }))
        });
        Some(Selected { places, text: Some(text) })
    }

    fn text_of(&self, selected: Selected, formatted: bool) -> String {
        match selected {
            Selected { places: Some((from, to)), .. } if formatted => self.formatted_between(from, to),
            Selected { text: Some(text), .. } => text,
            Selected { places: Some((from, to)), .. } => self.text_between(from, to),
            Selected { places: None, text: None } => String::new(),
        }
    }

    /// Copies what is selected, as Markdown that says who wrote what if it is to be formatted. Returns whether anything
    /// is selected.
    pub(super) fn copy(&self, formatted: bool) -> bool {
        let selected = self.selected();
        let is_any = selected.is_some();
        if let Some(selected) = selected {
            self.put_on_clipboard(&self.text_of(selected, formatted));
        }
        is_any
    }

    /// Copies what was selected when the menu was opened, which takes the keyboard from the label.
    fn copy_for_menu(&self, formatted: bool) {
        let selected = self.selecting().to_copy.borrow().clone();
        if let Some(selected) = selected {
            self.put_on_clipboard(&self.text_of(selected, formatted));
        }
    }

    fn put_on_clipboard(&self, text: &str) {
        self.clipboard().set_text(text);
        tell_copied(self, text);
    }

    fn show_menu_from_keyboard(&self) -> bool {
        if !self.has_focus() && self.focused_label().is_none() {
            return false;
        }
        self.show_menu(f64::from(self.width()) / 2.0, f64::from(self.height()) / 2.0)
    }

    /// Shows what can be done with the text at a point. Returns whether there is any.
    fn show_menu(&self, x: f64, y: f64) -> bool {
        let mut target = self.pick(x, y, gtk::PickFlags::DEFAULT);
        while let Some(widget) = target.filter(|widget| widget != self) {
            if takes_clicks(&widget) {
                return false;
            }
            target = widget.parent();
        }
        let state = self.selecting();
        let selected = self.selected();
        if selected.is_none() && self.place_at(x, y).is_none() {
            return false;
        }
        let menu = gio::Menu::new();
        // Without a selection there is nothing to copy. An action that does not exist shows the entry as unavailable.
        let action = |name: &'static str| if selected.is_some() { name } else { "text.none" };
        for (label, action, keys) in [
            ("Copy", action("text.copy"), "<Control>c"),
            ("Copy with Formatting", action("text.copy-formatted"), "<Control><Shift>c"),
            ("Select All", "text.select-all", "<Control>a"),
        ] {
            let entry = gio::MenuItem::new(Some(label), Some(action));
            entry.set_attribute_value("accel", Some(&keys.to_variant()));
            menu.append_item(&entry);
        }
        state.to_copy.replace(selected);
        if let Some(old) = state.menu.take() {
            old.unparent();
        }
        let popover = gtk::PopoverMenu::from_model(Some(&menu));
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::Start);
        #[allow(clippy::cast_possible_truncation)]
        popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        popover.set_parent(self);
        state.menu.replace(Some(popover.clone()));
        popover.popup();
        true
    }

    /// Draws what is selected, under the text.
    pub(super) fn draw_selection(&self, snapshot: &gtk::Snapshot) {
        let state = self.selecting();
        let (Some((from, to)), Some(colour)) = (state.selected.get(), state.colour.borrow().as_ref().map(WidgetExt::color)) else { return };
        let sheet = &self.imp().sheet;
        for (item, pieces) in self.shown() {
            if item < from.item || item > to.item {
                continue;
            }
            for (piece, shown) in pieces.into_iter().enumerate() {
                let (start, end) = (Place { item, piece, at: 0 }, Place { item, piece, at: usize::MAX });
                if end < from || start > to || !shown.text.is_mapped() {
                    continue;
                }
                let characters = from.max(start).at..to.min(end).at;
                // A table scrolls in a view of its own, outside of which nothing of it is seen.
                let seen = shown.text.ancestor(gtk::Viewport::static_type()).filter(|found| found.is_ancestor(sheet)).and_then(|viewport| viewport.compute_bounds(sheet));
                let marker = shown.marker.filter(|_| characters.start == 0 && characters.end > 0).map(|marker| (marker, 0..usize::MAX));
                for (label, characters) in marker.into_iter().chain([(shown.text, characters)]) {
                    let Some(transform) = label.compute_transform(sheet) else { continue };
                    for area in areas(&label, &characters) {
                        let area = transform.transform_bounds(&area);
                        let area = match &seen {
                            Some(seen) => area.intersection(seen),
                            None => Some(area),
                        };
                        if let Some(area) = area {
                            snapshot.append_color(&colour, &area);
                        }
                    }
                }
            }
        }
    }
}

/// Tells the chat that a text was copied from it, which it shows.
pub(super) fn tell_copied(from: &impl IsA<gtk::Widget>, text: &str) {
    // Fails only where nothing shows it, such as in a window of its own.
    let _ = from.activate_action(COPIED, Some(&(length(text) as u64).to_variant()));
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;

    fn item(marker: &str, text: &str) -> Piece {
        Piece { marker: marker.into(), text: text.into() }
    }

    #[test]
    fn list_items_are_copied_one_to_a_line_with_their_markers_and_paragraphs_apart() {
        let pieces = [Piece::plain("Intro"), item("• ", "one"), item("    • ", "nested"), item("2. ", "two"), Piece::plain("End")];
        assert_eq!(join(&pieces, (0, 0), (usize::MAX, usize::MAX)), "Intro\n\n• one\n    • nested\n2. two\n\nEnd");
        // From the middle of an item its marker is left out, and nothing is added for a piece of which nothing is selected.
        assert_eq!(join(&pieces, (1, 1), (3, 0)), "ne\n    • nested");
        assert_eq!(join(&pieces, (0, 5), (1, 2)), "• on");
        assert_eq!(join(&pieces, (0, 1), (0, 3)), "nt");
    }

    #[test]
    fn places_are_counted_in_characters() {
        let text = "héé 🙂 don't stop";
        assert_eq!(part(text, 1..5), "éé 🙂");
        assert_eq!(part(text, 14..99), "op");
        assert_eq!(word_at(text, 1), 0..3);
        assert_eq!(word_at(text, 9), 6..11, "an apostrophe is part of its word");
        assert_eq!(word_at(text, 11), 11..12);
        assert_eq!(word_at(text, 99), 12..16);
        assert_eq!(word_at("", 3), 0..0);
    }

    /// A chat of items with two paragraphs each, in a window.
    struct Chat {
        view: ChatView,
        window: gtk::Window,
        adjustment: gtk::Adjustment,
        tail: Rc<RefCell<String>>,
    }

    fn texts_of(index: usize) -> Vec<Piece> {
        vec![Piece::plain(format!("Item {index} has a first paragraph.")), item("• ", &format!("Point {index}, which is long enough to take more than one line of the chat, as many do."))]
    }

    impl Chat {
        fn with(items: usize) -> Self {
            gtk::init().unwrap();
            super::super::style::install();
            let hidden = || gtk::Label::builder().visible(false).build();
            let view = ChatView::new(&hidden(), &hidden());
            // What was added to the last item since.
            let tail = Rc::new(RefCell::new(String::new()));
            let texts = {
                let tail = tail.clone();
                move |index: usize| {
                    let mut texts = texts_of(index);
                    if index + 1 == items {
                        texts[1].text.push_str(&tail.borrow());
                    }
                    texts
                }
            };
            view.set_items(
                {
                    let texts = texts.clone();
                    move |index| {
                        let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
                        for piece in texts(index) {
                            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                            if !piece.marker.is_empty() {
                                row.append(&gtk::Label::builder().label(piece.marker.trim()).css_classes([MARKER]).valign(gtk::Align::Start).build());
                            }
                            row.append(&gtk::Label::builder().label(piece.text).css_classes([TEXT]).selectable(true).wrap(true).xalign(0.0).hexpand(true).build());
                            column.append(&row);
                        }
                        column.append(&gtk::Button::with_label("Button"));
                        column.upcast()
                    }
                },
                |_| {},
            );
            view.set_texts(texts);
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
            for _ in 0..items {
                view.add();
            }
            let chat = Self { view, window, adjustment, tail };
            chat.wait(400);
            // Items added all at once are loaded, and let go again once they have been laid out.
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while chat.view.loaded() >= 60 && std::time::Instant::now() < until {
                chat.wait(50);
            }
            chat
        }

        fn wait(&self, milliseconds: u64) {
            let until = std::time::Instant::now() + std::time::Duration::from_millis(milliseconds);
            while std::time::Instant::now() < until {
                if !glib::MainContext::default().iteration(false) {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            }
        }

        fn label(&self, item: usize, piece: usize) -> gtk::Label {
            self.view.label_at(Place { item, piece, at: 0 }).unwrap_or_else(|| panic!("item {item} is not loaded"))
        }

        /// Just before a character, in the view.
        fn point(&self, item: usize, piece: usize, at: usize) -> (f64, f64) {
            let label = self.label(item, piece);
            let layout = label.layout();
            let place = layout.index_to_pos(i32::try_from(byte_at(&layout.text(), at)).unwrap());
            let (left, top) = label.layout_offsets();
            #[allow(clippy::cast_precision_loss)]
            let point = graphene::Point::new((left + place.x() / pango::SCALE) as f32 + 1.0, (top + (place.y() + place.height() / 2) / pango::SCALE) as f32);
            let point = label.compute_point(&self.view, &point).unwrap();
            (f64::from(point.x()), f64::from(point.y()))
        }

        fn drag(&self, from: (f64, f64), to: (f64, f64)) {
            self.view.pressed(from.0, from.1, 1, false);
            self.view.dragged(to.0, to.1);
            self.view.released();
        }

        fn selected(&self) -> Option<(Place, Place)> {
            self.view.selecting().selected.get()
        }

        fn text(&self) -> String {
            self.view.selected().map(|selected| self.view.text_of(selected, false)).unwrap_or_default()
        }

        /// The first item that is on screen in full.
        fn first(&self) -> usize {
            (0..).find(|item| self.view.label_at(Place { item: *item, piece: 0, at: 0 }).and_then(|label| label.compute_bounds(&self.view)).is_some_and(|bounds| bounds.y() >= 0.0)).unwrap()
        }
    }

    #[gtk::test]
    fn a_drag_selects_across_messages_in_both_directions() {
        let chat = Chat::with(3);
        let (from, to) = (chat.point(0, 0, 5), chat.point(1, 1, 7));
        let wanted = format!("0 has a first paragraph.\n\n• {}\n\nItem 1 has a first paragraph.\n\n• Point 1", texts_of(0)[1].text);
        chat.drag(from, to);
        assert_eq!(chat.text(), wanted);
        chat.drag(to, from);
        assert_eq!(chat.text(), wanted);
        assert!(chat.view.has_focus(), "the keys for copying reach the chat");
        // Within one paragraph GTK selects, and a new press gives up what was selected.
        chat.view.pressed(from.0, from.1, 1, false);
        assert_eq!(chat.selected(), None);
        let near = chat.point(0, 0, 9);
        chat.view.dragged(near.0, near.1);
        assert_eq!(chat.selected(), None);
        chat.view.released();
        chat.window.close();
    }

    #[gtk::test]
    fn a_drag_can_begin_beside_the_text_and_not_on_a_button() {
        let chat = Chat::with(3);
        // Right of the marker's paragraph's first line is the end of that line; the gap below it is its end.
        let (_, y) = chat.point(0, 1, 0);
        chat.drag((1.0, y), chat.point(1, 0, 4));
        assert_eq!(chat.text(), format!("• {}\n\nItem", texts_of(0)[1].text));
        // A click there brings the keyboard, so that everything can be selected with it.
        gtk::prelude::GtkWindowExt::set_focus(&chat.window, gtk::Widget::NONE);
        chat.drag((1.0, y), (1.0, y));
        assert!(chat.view.has_focus() && chat.selected().is_none());
        let button = chat.label(0, 1).parent().unwrap().next_sibling().unwrap();
        let bounds = button.compute_bounds(&chat.view).unwrap();
        assert!(button.is::<gtk::Button>());
        chat.drag((f64::from(bounds.x()) + 20.0, f64::from(bounds.y()) + 10.0), chat.point(1, 0, 4));
        assert!(!chat.view.selecting().held.get());
        chat.window.close();
    }

    #[gtk::test]
    fn words_and_paragraphs_are_selected_as_such_when_a_double_or_triple_click_is_dragged() {
        let chat = Chat::with(3);
        let (from, to) = (chat.point(0, 1, 8), chat.point(1, 0, 8));
        // "Point 0, which" from the "w" on, and "Item 1 has" up to the end of "has".
        let from_word = chat.point(0, 1, 10);
        chat.view.pressed(from_word.0, from_word.1, 2, false);
        chat.view.dragged(to.0, to.1);
        chat.view.released();
        assert!(chat.text().starts_with("which is long"), "{}", chat.text());
        assert!(chat.text().ends_with("\n\nItem 1 has"), "{}", chat.text());
        // Backwards the word itself stays selected.
        chat.view.pressed(to.0, to.1, 2, false);
        chat.view.dragged(from_word.0, from_word.1);
        chat.view.released();
        assert!(chat.text().starts_with("which is") && chat.text().ends_with("Item 1 has"), "{}", chat.text());
        chat.view.pressed(from.0, from.1, 3, false);
        chat.view.dragged(to.0, to.1);
        chat.view.released();
        assert_eq!(chat.text(), format!("• {}\n\n{}", texts_of(0)[1].text, texts_of(1)[0].text));
        chat.window.close();
    }

    #[gtk::test]
    fn shift_extends_what_is_selected_into_another_message() {
        let chat = Chat::with(3);
        let (from, to, back) = (chat.point(0, 0, 5), chat.point(1, 0, 6), chat.point(0, 0, 8));
        chat.view.pressed(from.0, from.1, 1, false);
        chat.view.released();
        assert!(!chat.view.pressed(back.0, back.1, 1, true), "GTK extends within the paragraph");
        chat.view.released();
        assert!(chat.view.pressed(to.0, to.1, 1, true));
        chat.view.released();
        assert!(chat.text().starts_with("0 has a first") && chat.text().ends_with("\n\nItem 1"), "{}", chat.text());
        assert!(chat.view.pressed(back.0, back.1, 1, true), "the chat shrinks what it selected itself");
        chat.view.released();
        assert_eq!(chat.text(), "0 h");
        chat.window.close();
    }

    #[gtk::test]
    fn a_drag_past_the_edge_scrolls_and_selects_messages_that_are_let_go_again() {
        let chat = Chat::with(300);
        chat.adjustment.set_value(0.0);
        chat.wait(200);
        let from = chat.point(0, 0, 5);
        chat.view.pressed(from.0, from.1, 1, false);
        chat.view.dragged(from.0, f64::from(chat.view.height()) + 300.0);
        chat.wait(2500);
        let reached = chat.adjustment.value();
        assert!(reached > 4000.0, "it scrolled {reached}");
        assert!(chat.view.loaded() < 60, "{} are loaded", chat.view.loaded());
        assert!(chat.view.label_at(Place { item: 0, piece: 0, at: 0 }).is_some(), "the paragraph being dragged from stays");
        chat.view.released();
        let (from, to) = chat.selected().unwrap();
        assert_eq!(from, Place { item: 0, piece: 0, at: 5 });
        assert!(to.item > 20, "{to:?}");
        chat.wait(300);
        assert_eq!(chat.adjustment.value(), reached, "releasing stops it");
        let text = chat.text();
        for index in 1..to.item {
            assert!(text.contains(&texts_of(index)[0].text), "item {index} is copied");
        }
        assert!(chat.view.label_at(Place { item: 0, piece: 0, at: 0 }).is_none(), "and is let go afterwards");
        chat.window.close();
    }

    #[gtk::test]
    fn everything_can_be_selected_and_is_drawn_only_where_it_is_seen() {
        let chat = Chat::with(300);
        chat.view.select_all();
        let all: Vec<String> = (0..300).map(|index| format!("{}\n\n• {}", texts_of(index)[0].text, texts_of(index)[1].text)).collect();
        assert_eq!(chat.text(), all.join("\n\n"));
        assert!(chat.view.loaded() < 60);
        assert!(chat.view.copy(false));
        let read = Rc::new(RefCell::new(None));
        let got = read.clone();
        chat.view.clipboard().read_text_async(gio::Cancellable::NONE, move |text| {
            got.replace(text.ok().flatten().map(|text| text.to_string()));
        });
        chat.wait(200);
        assert_eq!(read.borrow().as_deref(), Some(all.join("\n\n").as_str()));
        assert!(chat.view.unselect() && !chat.view.copy(false));
        chat.view.clear();
        chat.view.select_all();
        assert_eq!(chat.selected(), None);
        chat.window.close();
    }

    #[gtk::test]
    fn what_is_copied_with_formatting_tells_whole_messages_from_parts() {
        let chat = Chat::with(4);
        chat.view.set_formatted(|item, part| format!("{item} {part:?}"));
        let formatted = || chat.view.text_of(chat.view.selected().unwrap(), true);
        let end = |item: usize| texts_of(item)[1].text.chars().count();
        // From within the first to within the last, with whole ones between them.
        chat.drag(chat.point(0, 0, 5), chat.point(2, 1, 7));
        assert_eq!(formatted(), format!("0 Some(((0, 5), (1, {})))\n\n1 None\n\n2 Some(((0, 0), (1, 7)))", end(0)));
        // Nothing of the last one is selected yet.
        chat.drag(chat.point(1, 1, 3), chat.point(2, 0, 0));
        assert_eq!(formatted(), format!("1 Some(((1, 3), (1, {})))", end(1)));
        chat.view.select_all();
        assert_eq!(formatted(), "0 None\n\n1 None\n\n2 None\n\n3 None");
        // What GTK selected within a paragraph.
        chat.view.unselect();
        let label = chat.label(1, 0);
        label.grab_focus();
        label.select_region(2, 6);
        assert_eq!(formatted(), "1 Some(((0, 2), (0, 6)))");
        assert_eq!(chat.text(), "em 1");
        chat.window.close();
    }

    #[gtk::test]
    fn cards_without_text_are_copied_with_formatting_only() {
        adw::init().unwrap();
        let chat = Chat::with(3);
        // As if the first and the last were tool calls.
        chat.view.set_texts(|index| if index == 1 { texts_of(1) } else { Vec::new() });
        chat.view.set_formatted(|item, part| format!("{item} {part:?}"));
        chat.view.select_all();
        assert_eq!(chat.view.text_of(chat.view.selected().unwrap(), true), "0 None\n\n1 None\n\n2 None");
        assert_eq!(chat.text(), format!("{}\n\n• {}", texts_of(1)[0].text, texts_of(1)[1].text));
        chat.window.close();
    }

    #[gtk::test]
    fn a_window_can_tell_which_keys_are_meant_for_the_chat() {
        use super::super::{chat_takes_escape, has_keyboard_in_chat};
        let chat = Chat::with(3);
        let window = chat.window.upcast_ref::<gtk::Widget>();
        gtk::prelude::GtkWindowExt::set_focus(&chat.window, gtk::Widget::NONE);
        assert!(!has_keyboard_in_chat(window) && !chat_takes_escape(window));
        chat.label(0, 0).grab_focus();
        assert!(has_keyboard_in_chat(window) && !chat_takes_escape(window));
        chat.view.select_all();
        assert!(has_keyboard_in_chat(window) && chat_takes_escape(window));
        chat.view.unselect();
        assert!(!chat_takes_escape(window));
        chat.window.close();
    }

    /// Lets the last item grow, as a response does while it arrives.
    fn grow(chat: &Chat, item: usize, times: usize) {
        for _ in 0..times {
            chat.tail.borrow_mut().push_str(" More of the answer arrives, a sentence at a time.");
            chat.view.adopt(item);
            let label = chat.label(item, 1);
            label.set_text(&format!("{}{}", texts_of(item)[1].text, chat.tail.borrow()));
            chat.wait(30);
        }
    }

    #[gtk::test]
    fn a_selection_outlasts_the_growth_of_its_message() {
        let chat = Chat::with(8);
        let last = 7;
        // Made by GTK, as with a double click.
        let label = chat.label(last, 1);
        label.select_region(9, 14);
        grow(&chat, last, 3);
        assert_eq!(chat.text(), "which");
        // While dragging inside the message the text under the pointer stays, though the view was at its end.
        chat.view.stay_at_end(true);
        chat.wait(100);
        let (from, to) = (chat.point(last, 1, 9), chat.point(last, 1, 14));
        chat.view.pressed(from.0, from.1, 1, false);
        chat.label(last, 1).select_region(9, 12);
        chat.view.dragged(to.0, to.1);
        let before = chat.adjustment.value();
        grow(&chat, last, 12);
        assert_eq!(chat.adjustment.value(), before, "the text does not move under the pointer");
        assert_eq!(chat.text(), "which");
        chat.view.released();
        grow(&chat, last, 3);
        assert_eq!(chat.adjustment.value(), before, "nor after it");
        assert_eq!(chat.text(), "which");
        chat.window.close();
    }

    #[gtk::test]
    fn the_text_stays_under_the_pointer_when_the_view_becomes_taller_at_the_end() {
        let chat = Chat::with(8);
        let (from, to) = (chat.point(7, 0, 5), chat.point(7, 1, 9));
        chat.view.pressed(from.0, from.1, 1, false);
        chat.view.dragged(to.0, to.1);
        chat.window.set_default_size(400, 540);
        chat.wait(300);
        assert!(chat.view.height() >= 540);
        assert!((chat.point(7, 1, 9).1 - to.1).abs() < 1.0, "it moved from {to:?} to {:?}", chat.point(7, 1, 9));
        chat.view.released();
        chat.wait(200);
        assert!((chat.adjustment.value() + chat.adjustment.page_size() - chat.adjustment.upper()).abs() < 1.0, "no space is left below the end");
        assert!(chat.adjustment.upper() < chat.adjustment.value() + 541.0);
        chat.window.close();
    }

    #[gtk::test]
    fn the_view_still_follows_the_end_after_a_click() {
        let chat = Chat::with(8);
        let at = chat.point(7, 1, 9);
        chat.view.pressed(at.0, at.1, 1, false);
        grow(&chat, 7, 6);
        chat.view.released();
        chat.wait(200);
        assert!((chat.adjustment.value() + chat.adjustment.page_size() - chat.adjustment.upper()).abs() < 1.0);
        let first = chat.first();
        assert!(first > 0);
        chat.window.close();
    }
}
