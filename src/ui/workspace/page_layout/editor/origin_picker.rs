//! A picture for choosing a widget's origin point: a rectangle with a point on each corner and on
//! the middle of each edge, and one in the center. It sits in the detail panel of every widget
//! that has an origin.
//!
//! The rectangle has a fixed shape (about 16:10) that stands for the widget and is not meant to
//! match its actual proportions. It is drawn like the Align window's picture, and works the same
//! way: each point is backed by an invisible radio button laid over it, so the keyboard, the arrow
//! keys and assistive technologies get a real, named radio group.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

use super::align::{ALIGN_POSITIONS, AlignH, AlignV};
use super::windows::align_picker::{ANIMATION_MS, POINT_HIT_SIZE, draw_point, fraction, lerp, position_name};
use crate::state::FrameOriginV1;

/// The drawing's size. It fits the narrowest detail panel, which has 252 pixels of room.
const CONTROL_WIDTH: f64 = 240.0;
const CONTROL_HEIGHT: f64 = 132.0;
/// The rectangle's size: 160 by 100 is 8:5, between 3:2 and 16:9.
const BOX_WIDTH: f64 = 160.0;
const BOX_HEIGHT: f64 = 100.0;

/// The nine origins in the order of the drawing: row by row from the top left.
const ORIGINS: [FrameOriginV1; 9] = [
    FrameOriginV1::TopLeft,
    FrameOriginV1::TopCenter,
    FrameOriginV1::TopRight,
    FrameOriginV1::CenterLeft,
    FrameOriginV1::Center,
    FrameOriginV1::CenterRight,
    FrameOriginV1::BottomLeft,
    FrameOriginV1::BottomCenter,
    FrameOriginV1::BottomRight,
];

/// The position of an origin among the nine points.
pub(crate) fn origin_index(origin: FrameOriginV1) -> usize {
    ORIGINS.iter().position(|candidate| *candidate == origin).unwrap_or(0)
}

/// The words for an origin, for the tooltip and screen readers.
fn origin_name(index: usize) -> String {
    let (vertical, horizontal): (AlignV, AlignH) = ALIGN_POSITIONS[index];
    format!("Origin at {}", position_name(vertical, horizontal).to_lowercase())
}

struct Inner {
    drawing: gtk::DrawingArea,
    radios: Vec<gtk::CheckButton>,
    selected: Cell<usize>,
    previous: Cell<usize>,
    /// How far the crosshair has moved from the old point to the new one, 0 to 1.
    progress: Cell<f64>,
    hovered: Cell<Option<usize>>,
    /// Set while the choice is changed from code, which must not be reported as the user's.
    silent: Cell<bool>,
    animation: RefCell<Option<adw::TimedAnimation>>,
    listeners: RefCell<Vec<Rc<dyn Fn(FrameOriginV1)>>>,
}

/// The origin picture as one widget.
#[derive(Clone)]
pub(crate) struct OriginPicker {
    root: gtk::Box,
    inner: Rc<Inner>,
}

impl OriginPicker {
    pub(crate) fn new(origin: FrameOriginV1) -> Self {
        let drawing = gtk::DrawingArea::new();
        drawing.set_content_width(CONTROL_WIDTH as i32);
        drawing.set_content_height(CONTROL_HEIGHT as i32);
        // The drawing reads the system accent color from this style class.
        drawing.add_css_class("akh-accent-swatch");

        let layer = gtk::Fixed::new();
        layer.set_size_request(CONTROL_WIDTH as i32, CONTROL_HEIGHT as i32);
        let start = origin_index(origin);
        let mut radios: Vec<gtk::CheckButton> = Vec::new();
        for index in 0..ORIGINS.len() {
            let radio = gtk::CheckButton::new();
            radio.set_size_request(POINT_HIT_SIZE, POINT_HIT_SIZE);
            // Invisible, but still the control the keyboard and assistive technologies work with.
            radio.set_opacity(0.0);
            radio.set_cursor_from_name(Some("pointer"));
            let name = origin_name(index);
            radio.set_tooltip_text(Some(&name));
            radio.update_property(&[gtk::accessible::Property::Label(&name)]);
            if let Some(leader) = radios.first() {
                radio.set_group(Some(leader));
            }
            radio.set_active(index == start);
            let (across, down) = fraction(index);
            let half = f64::from(POINT_HIT_SIZE) / 2.0;
            layer.put(
                &radio,
                (CONTROL_WIDTH - BOX_WIDTH) / 2.0 + BOX_WIDTH * across - half,
                (CONTROL_HEIGHT - BOX_HEIGHT) / 2.0 + BOX_HEIGHT * down - half,
            );
            radios.push(radio);
        }

        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&drawing));
        overlay.add_overlay(&layer);
        overlay.set_halign(gtk::Align::Center);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_halign(gtk::Align::Center);
        root.append(&overlay);

        let inner = Rc::new(Inner {
            drawing: drawing.clone(),
            radios,
            selected: Cell::new(start),
            previous: Cell::new(start),
            progress: Cell::new(1.0),
            hovered: Cell::new(None),
            silent: Cell::new(false),
            animation: RefCell::new(None),
            listeners: RefCell::new(Vec::new()),
        });
        let picker = Self { root, inner };
        picker.install_drawing();
        picker.install_radios();
        picker
    }

    /// The widget to put in a panel.
    pub(crate) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Runs `listener` with the new origin when the user chooses one.
    pub(crate) fn connect_changed(&self, listener: impl Fn(FrameOriginV1) + 'static) {
        self.inner.listeners.borrow_mut().push(Rc::new(listener));
    }

    /// Shows another origin without reporting it as a choice, for when the widget changes.
    #[allow(dead_code)]
    pub(crate) fn set_origin(&self, origin: FrameOriginV1) {
        self.inner.silent.set(true);
        self.inner.radios[origin_index(origin)].set_active(true);
        self.inner.silent.set(false);
    }

    /// Chooses a point, animating the crosshair from the old one to the new one.
    fn select(&self, index: usize, report: bool) {
        let inner = &self.inner;
        if inner.selected.get() == index {
            return;
        }
        inner.previous.set(inner.selected.get());
        inner.selected.set(index);
        inner.progress.set(0.0);
        let (drawing, progress_inner) = (inner.drawing.clone(), inner.clone());
        let target = adw::CallbackAnimationTarget::new(move |value| {
            progress_inner.progress.set(value);
            drawing.queue_draw();
        });
        let animation = adw::TimedAnimation::new(&inner.drawing, 0.0, 1.0, ANIMATION_MS, target);
        animation.set_easing(adw::Easing::EaseOutCubic);
        animation.play();
        *inner.animation.borrow_mut() = Some(animation);
        if report {
            let listeners: Vec<_> = inner.listeners.borrow().clone();
            for listener in listeners {
                listener(ORIGINS[index]);
            }
        }
    }

    fn install_radios(&self) {
        let inner = &self.inner;
        for (index, radio) in inner.radios.iter().enumerate() {
            {
                let picker = self.clone();
                radio.connect_toggled(move |radio| {
                    if radio.is_active() {
                        let report = !picker.inner.silent.get();
                        picker.select(index, report);
                    }
                });
            }
            {
                let drawing = inner.drawing.clone();
                radio.connect_has_focus_notify(move |_| drawing.queue_draw());
            }
            {
                let motion = gtk::EventControllerMotion::new();
                let (enter, leave) = (self.inner.clone(), self.inner.clone());
                motion.connect_enter(move |_, _, _| {
                    enter.hovered.set(Some(index));
                    enter.drawing.queue_draw();
                });
                motion.connect_leave(move |_| {
                    if leave.hovered.get() == Some(index) {
                        leave.hovered.set(None);
                    }
                    leave.drawing.queue_draw();
                });
                radio.add_controller(motion);
            }
            {
                // The arrow keys move to the neighbouring point, in the grid they are drawn in.
                let keys = gtk::EventControllerKey::new();
                let radios = inner.radios.clone();
                keys.connect_key_pressed(move |_, key, _, _| {
                    let (mut column, mut row) = ((index % 3) as i32, (index / 3) as i32);
                    match key {
                        gtk::gdk::Key::Left => column -= 1,
                        gtk::gdk::Key::Right => column += 1,
                        gtk::gdk::Key::Up => row -= 1,
                        gtk::gdk::Key::Down => row += 1,
                        _ => return gtk::glib::Propagation::Proceed,
                    }
                    if (0..3).contains(&column) && (0..3).contains(&row) {
                        let next = &radios[(row * 3 + column) as usize];
                        next.set_active(true);
                        next.grab_focus();
                    }
                    gtk::glib::Propagation::Stop
                });
                radio.add_controller(keys);
            }
        }
    }

    fn install_drawing(&self) {
        let picker = self.clone();
        self.inner.drawing.set_draw_func(move |area, cr, _, _| {
            let accent = area.color();
            let ink = picker.root.color();
            picker.draw(
                cr,
                (f64::from(accent.red()), f64::from(accent.green()), f64::from(accent.blue())),
                (f64::from(ink.red()), f64::from(ink.green()), f64::from(ink.blue())),
            );
        });
    }

    fn draw(&self, cr: &gtk::cairo::Context, accent: (f64, f64, f64), ink: (f64, f64, f64)) {
        let inner = &self.inner;
        let (left, top) = ((CONTROL_WIDTH - BOX_WIDTH) / 2.0, (CONTROL_HEIGHT - BOX_HEIGHT) / 2.0);

        // The rectangle that stands for the widget, with a light accent fill.
        cr.set_source_rgba(accent.0, accent.1, accent.2, 0.12);
        cr.rectangle(left, top, BOX_WIDTH, BOX_HEIGHT);
        let _ = cr.fill();
        cr.set_source_rgba(accent.0, accent.1, accent.2, 0.8);
        cr.set_line_width(1.0);
        cr.rectangle(left + 0.5, top + 0.5, BOX_WIDTH - 1.0, BOX_HEIGHT - 1.0);
        let _ = cr.stroke();

        // The nine points, with a crosshair that grows on the chosen one and shrinks on the old one.
        let progress = inner.progress.get();
        for index in 0..inner.radios.len() {
            let (across, down) = fraction(index);
            let point = (lerp(left, left + BOX_WIDTH, across), lerp(top, top + BOX_HEIGHT, down));
            let crosshair = if index == inner.selected.get() {
                progress
            } else if index == inner.previous.get() {
                1.0 - progress
            } else {
                0.0
            };
            draw_point(
                cr,
                point,
                crosshair,
                accent,
                ink,
                None,
                inner.hovered.get() == Some(index),
                inner.radios[index].has_focus(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BOX_HEIGHT, BOX_WIDTH, CONTROL_WIDTH, ORIGINS, origin_index, origin_name};
    use crate::state::FrameOriginV1;

    #[test]
    fn every_origin_has_its_own_point_and_name() {
        for (index, origin) in ORIGINS.iter().enumerate() {
            assert_eq!(origin_index(*origin), index);
        }
        let mut names: Vec<String> = (0..9).map(origin_name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 9, "each radio button has a different name for a screen reader");
        assert_eq!(origin_name(origin_index(FrameOriginV1::BottomRight)), "Origin at bottom right corner");
        assert_eq!(origin_name(origin_index(FrameOriginV1::Center)), "Origin at center");
    }

    #[test]
    fn the_rectangle_is_between_three_by_two_and_sixteen_by_nine_and_fits_the_narrowest_panel() {
        let ratio = BOX_WIDTH / BOX_HEIGHT;
        assert!((1.5..=16.0 / 9.0).contains(&ratio), "{ratio}");
        // The detail panel is 280 wide with 14 pixels of margin on each side.
        assert!(CONTROL_WIDTH <= 280.0 - 2.0 * 14.0);
    }
}
