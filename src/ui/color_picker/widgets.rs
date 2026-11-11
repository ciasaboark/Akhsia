//! The drawn parts of the color picker: swatch buttons, the saturation/brightness square, and the
//! hue and opacity strips. Each can be dragged with the pointer and moved with the arrow keys.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use relm4::gtk::{self, gdk, prelude::*};

use super::model::hsv_to_rgb;
use crate::ui::blueprint::color_setting_row::{draw_checkerboard, draw_swatch};

/// The size of a color chip in every grid of the picker: the least width, which the chip grows
/// from to fill its column, and the height.
pub(crate) const CHIP_WIDTH: i32 = 20;
pub(crate) const CHIP_HEIGHT: i32 = 34;

/// An empty place in the saved or recent colors: a faint chip the size of a swatch, so the colors
/// that fill the list later do not move anything.
pub(crate) fn placeholder_swatch() -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(CHIP_WIDTH)
        .content_height(CHIP_HEIGHT)
        .hexpand(true)
        .build();
    area.set_draw_func(|area, cr, width, height| {
        let ink = area.color();
        let (width, height) = (f64::from(width), f64::from(height));
        let (r, g, b) = (f64::from(ink.red()), f64::from(ink.green()), f64::from(ink.blue()));
        cr.set_source_rgba(r, g, b, 0.07);
        cr.rectangle(0.0, 0.0, width, height);
        let _ = cr.fill();
        cr.set_source_rgba(r, g, b, 0.22);
        cr.set_line_width(1.0);
        cr.rectangle(0.5, 0.5, width - 1.0, height - 1.0);
        let _ = cr.stroke();
    });
    area
}

/// A clickable swatch, drawn whole so its size is exactly what was asked for: with a ring around
/// it while it is the current color, an outline under the pointer, and a ring for keyboard focus.
/// It takes the keyboard like a button: Enter or Space click it.
#[derive(Clone)]
pub(crate) struct SwatchButton {
    area: gtk::DrawingArea,
    selected: Rc<Cell<bool>>,
    hovered: Rc<Cell<bool>>,
    listener: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
}

impl SwatchButton {
    /// A swatch of `width` by `height`, which does not grow unless `stretch` is called.
    pub(crate) fn new(color: &gdk::RGBA, name: &str, width: i32, height: i32) -> Self {
        let area = gtk::DrawingArea::builder()
            .accessible_role(gtk::AccessibleRole::Button)
            .focusable(true)
            .content_width(width)
            .content_height(height)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Start)
            .build();
        // The rings take the accent color from this style class.
        area.add_css_class("akh-accent-swatch");
        area.set_cursor_from_name(Some("pointer"));
        area.set_tooltip_text(Some(name));
        area.update_property(&[gtk::accessible::Property::Label(name)]);
        let swatch = Self {
            area: area.clone(),
            selected: Rc::new(Cell::new(false)),
            hovered: Rc::new(Cell::new(false)),
            listener: Rc::new(RefCell::new(None)),
        };

        {
            let (color, swatch) = (color.clone(), swatch.clone());
            area.set_draw_func(move |area, cr, width, height| {
                let (width, height) = (f64::from(width), f64::from(height));
                draw_swatch(cr, width, height, Some(&color));
                let accent = area.color();
                cr.set_source_rgb(f64::from(accent.red()), f64::from(accent.green()), f64::from(accent.blue()));
                let ring = if swatch.selected.get() {
                    Some(3.0)
                } else if area.has_focus() {
                    Some(2.0)
                } else if swatch.hovered.get() {
                    Some(1.5)
                } else {
                    None
                };
                if let Some(line) = ring {
                    cr.set_line_width(line);
                    cr.rectangle(line / 2.0, line / 2.0, width - line, height - line);
                    let _ = cr.stroke();
                }
            });
        }
        {
            let swatch = swatch.clone();
            let click = gtk::GestureClick::new();
            click.connect_released(move |_, _, _, _| swatch.click());
            area.add_controller(click);
        }
        {
            let motion = gtk::EventControllerMotion::new();
            let (enter, leave) = (swatch.clone(), swatch.clone());
            motion.connect_enter(move |_, _, _| {
                enter.hovered.set(true);
                enter.area.queue_draw();
            });
            motion.connect_leave(move |_| {
                leave.hovered.set(false);
                leave.area.queue_draw();
            });
            area.add_controller(motion);
        }
        {
            let swatch = swatch.clone();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                if matches!(key, gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space) {
                    swatch.click();
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
            area.add_controller(keys);
        }
        area.connect_has_focus_notify(|area| area.queue_draw());
        swatch
    }

    pub(crate) fn widget(&self) -> &gtk::DrawingArea {
        &self.area
    }

    /// Lets the swatch grow to fill the room its grid cell has.
    pub(crate) fn stretch(self) -> Self {
        self.area.set_halign(gtk::Align::Fill);
        self.area.set_valign(gtk::Align::Fill);
        self.area.set_hexpand(true);
        self
    }

    /// Runs `listener` when the swatch is clicked.
    pub(crate) fn connect_clicked(&self, listener: impl Fn() + 'static) {
        *self.listener.borrow_mut() = Some(Rc::new(listener));
    }

    /// Clicks the swatch, as the pointer and the keyboard do.
    pub(crate) fn click(&self) {
        let listener = self.listener.borrow().clone();
        if let Some(listener) = listener {
            listener();
        }
    }

    pub(crate) fn set_selected(&self, selected: bool) {
        if self.selected.replace(selected) != selected {
            self.area.queue_draw();
        }
    }
}

/// A position inside `area`, as fractions of its width and height.
fn fractions(area: &gtk::DrawingArea, x: f64, y: f64) -> (f64, f64) {
    let (width, height) = (f64::from(area.width().max(1)), f64::from(area.height().max(1)));
    ((x / width).clamp(0.0, 1.0), (y / height).clamp(0.0, 1.0))
}

/// Calls `on_position` with the pointer's place, as fractions, while it presses or drags.
fn attach_drag(area: &gtk::DrawingArea, on_position: impl Fn(f64, f64) + 'static) {
    let drag = gtk::GestureDrag::new();
    let origin = Rc::new(Cell::new((0.0, 0.0)));
    let on_position = Rc::new(on_position);
    {
        let (area, origin, on_position) = (area.clone(), origin.clone(), on_position.clone());
        drag.connect_drag_begin(move |_, x, y| {
            origin.set((x, y));
            area.grab_focus();
            let (across, down) = fractions(&area, x, y);
            on_position(across, down);
        });
    }
    {
        let area = area.clone();
        drag.connect_drag_update(move |_, dx, dy| {
            let (x, y) = origin.get();
            let (across, down) = fractions(&area, x + dx, y + dy);
            on_position(across, down);
        });
    }
    area.add_controller(drag);
}

/// The arrow key's direction as a step in columns and rows, and whether Shift made it a big one.
fn arrow_step(key: gdk::Key, state: gdk::ModifierType) -> Option<(f64, f64)> {
    let size = if state.contains(gdk::ModifierType::SHIFT_MASK) { 10.0 } else { 1.0 };
    match key {
        gdk::Key::Left => Some((-size, 0.0)),
        gdk::Key::Right => Some((size, 0.0)),
        gdk::Key::Up => Some((0.0, -size)),
        gdk::Key::Down => Some((0.0, size)),
        _ => None,
    }
}

/// The marker: a ring with a dark edge, so it shows on any color. Larger while focused.
fn draw_marker(cr: &gtk::cairo::Context, x: f64, y: f64, size: (f64, f64), focused: bool) {
    let radius = if focused { 8.0 } else { 6.5 };
    // At the very edge of its area the ring would be cut off, so it stays just inside.
    let edge: f64 = 9.0;
    let x = x.clamp(edge.min(size.0 / 2.0), (size.0 - edge).max(size.0 / 2.0));
    let y = y.clamp(edge.min(size.1 / 2.0), (size.1 - edge).max(size.1 / 2.0));
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.55);
    cr.set_line_width(3.0);
    cr.arc(x, y, radius, 0.0, 2.0 * PI);
    let _ = cr.stroke();
    cr.set_source_rgb(1.0, 1.0, 1.0);
    cr.set_line_width(1.5);
    cr.arc(x, y, radius, 0.0, 2.0 * PI);
    let _ = cr.stroke();
}

fn clip_rounded(cr: &gtk::cairo::Context, width: f64, height: f64, radius: f64) {
    cr.new_sub_path();
    cr.arc(width - radius, radius, radius, -PI / 2.0, 0.0);
    cr.arc(width - radius, height - radius, radius, 0.0, PI / 2.0);
    cr.arc(radius, height - radius, radius, PI / 2.0, PI);
    cr.arc(radius, radius, radius, PI, 1.5 * PI);
    cr.close_path();
    cr.clip();
}

/// The size of the square, which the strips beside and under it follow.
pub(crate) const PLANE_WIDTH: i32 = 250;
pub(crate) const PLANE_HEIGHT: i32 = 200;

/// What the two axes of the square stand for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlaneMode {
    /// Saturation across and value up: the pure hue is at the top right.
    Hsv,
    /// Saturation across and lightness up: white at the top, black at the bottom, and the pure
    /// hue in the middle of the right edge.
    Hsl,
}

/// The square for two of a color's values at the current hue.
#[derive(Clone)]
pub(crate) struct ColorPlane {
    pub(crate) area: gtk::DrawingArea,
    hue: Rc<Cell<f64>>,
    mode: Rc<Cell<PlaneMode>>,
    /// The saturation, across.
    saturation: Rc<Cell<f64>>,
    /// The value or lightness (by the mode), up.
    value: Rc<Cell<f64>>,
    listener: Listener<(f64, f64)>,
}

/// What to call when the user moves a control.
type Listener<T> = Rc<RefCell<Option<Rc<dyn Fn(T)>>>>;

fn notify<T>(listener: &Listener<T>, value: T) {
    let current = listener.borrow().clone();
    if let Some(listener) = current {
        listener(value);
    }
}

impl ColorPlane {
    pub(crate) fn new() -> Self {
        let area = gtk::DrawingArea::builder()
            .accessible_role(gtk::AccessibleRole::Slider)
            .focusable(true)
            .content_width(PLANE_WIDTH)
            .content_height(PLANE_HEIGHT)
            .build();
        area.update_property(&[
            gtk::accessible::Property::Label("Saturation and brightness"),
            gtk::accessible::Property::Description("Arrow keys change the saturation and the brightness"),
        ]);
        let plane = Self {
            area: area.clone(),
            hue: Rc::new(Cell::new(0.0)),
            mode: Rc::new(Cell::new(PlaneMode::Hsv)),
            saturation: Rc::new(Cell::new(0.0)),
            value: Rc::new(Cell::new(1.0)),
            listener: Rc::new(RefCell::new(None)),
        };

        {
            let plane = plane.clone();
            area.set_draw_func(move |area, cr, width, height| {
                let (width, height) = (f64::from(width), f64::from(height));
                let _ = cr.save();
                clip_rounded(cr, width, height, 4.0);
                let (r, g, b) = hsv_to_rgb(plane.hue.get(), 1.0, 1.0);
                match plane.mode.get() {
                    PlaneMode::Hsv => {
                        cr.set_source_rgb(r, g, b);
                        cr.rectangle(0.0, 0.0, width, height);
                        let _ = cr.fill();
                        // White fading out to the right, then black fading in downwards.
                        let across = gtk::cairo::LinearGradient::new(0.0, 0.0, width, 0.0);
                        across.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 1.0);
                        across.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);
                        let _ = cr.set_source(&across);
                        cr.rectangle(0.0, 0.0, width, height);
                        let _ = cr.fill();
                        let down = gtk::cairo::LinearGradient::new(0.0, 0.0, 0.0, height);
                        down.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.0);
                        down.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 1.0);
                        let _ = cr.set_source(&down);
                        cr.rectangle(0.0, 0.0, width, height);
                        let _ = cr.fill();
                    }
                    PlaneMode::Hsl => {
                        // Grey on the left to the pure hue on the right, at half lightness.
                        let across = gtk::cairo::LinearGradient::new(0.0, 0.0, width, 0.0);
                        across.add_color_stop_rgb(0.0, 0.5, 0.5, 0.5);
                        across.add_color_stop_rgb(1.0, r, g, b);
                        let _ = cr.set_source(&across);
                        cr.rectangle(0.0, 0.0, width, height);
                        let _ = cr.fill();
                        // Then white fading out to the middle, and black fading in from there.
                        let down = gtk::cairo::LinearGradient::new(0.0, 0.0, 0.0, height);
                        down.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 1.0);
                        down.add_color_stop_rgba(0.5, 1.0, 1.0, 1.0, 0.0);
                        down.add_color_stop_rgba(0.5, 0.0, 0.0, 0.0, 0.0);
                        down.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 1.0);
                        let _ = cr.set_source(&down);
                        cr.rectangle(0.0, 0.0, width, height);
                        let _ = cr.fill();
                    }
                }
                let _ = cr.restore();
                draw_marker(
                    cr,
                    plane.saturation.get() * width,
                    (1.0 - plane.value.get()) * height,
                    (width, height),
                    area.has_focus(),
                );
            });
        }
        {
            let plane = plane.clone();
            attach_drag(&area, move |across, down| {
                plane.saturation.set(across);
                plane.value.set(1.0 - down);
                plane.area.queue_draw();
                notify(&plane.listener, (across, 1.0 - down));
            });
        }
        {
            let plane = plane.clone();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, state| {
                let Some((across, down)) = arrow_step(key, state) else {
                    return gtk::glib::Propagation::Proceed;
                };
                let s = (plane.saturation.get() + across / 100.0).clamp(0.0, 1.0);
                let v = (plane.value.get() - down / 100.0).clamp(0.0, 1.0);
                plane.saturation.set(s);
                plane.value.set(v);
                plane.area.queue_draw();
                notify(&plane.listener, (s, v));
                gtk::glib::Propagation::Stop
            });
            area.add_controller(keys);
        }
        area.connect_has_focus_notify(|area| area.queue_draw());
        plane
    }

    /// Runs `listener` with the saturation and value when the user moves the marker.
    pub(crate) fn connect_changed(&self, listener: impl Fn(f64, f64) + 'static) {
        *self.listener.borrow_mut() = Some(Rc::new(move |(s, v)| listener(s, v)));
    }

    /// Chooses what the axes stand for. The values are shown again with the next `set`.
    pub(crate) fn set_mode(&self, mode: PlaneMode) {
        self.mode.set(mode);
        self.area.queue_draw();
    }

    /// Shows a position, without reporting it: the saturation across, and up the value or the
    /// lightness, by the mode.
    pub(crate) fn set(&self, hue: f64, saturation: f64, value: f64) {
        self.hue.set(hue);
        self.saturation.set(saturation);
        self.value.set(value);
        self.area.queue_draw();
    }
}

/// What a strip stands for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StripKind {
    /// Hue, 0 to 360 degrees, from the top down.
    Hue,
    /// Opacity, 0 to 1, from the left to the right.
    Alpha,
}

/// A strip for the hue (vertical) or the opacity (horizontal), as a fraction from 0 to 1.
#[derive(Clone)]
pub(crate) struct ColorStrip {
    pub(crate) area: gtk::DrawingArea,
    kind: StripKind,
    fraction: Rc<Cell<f64>>,
    /// The color the opacity strip fades in, as red, green and blue.
    base: Rc<Cell<(f64, f64, f64)>>,
    listener: Listener<f64>,
}

impl ColorStrip {
    pub(crate) fn new(kind: StripKind) -> Self {
        let (width, height, label) = match kind {
            StripKind::Hue => (22, PLANE_HEIGHT, "Hue"),
            StripKind::Alpha => (PLANE_WIDTH, 22, "Opacity"),
        };
        let area = gtk::DrawingArea::builder()
            .accessible_role(gtk::AccessibleRole::Slider)
            .focusable(true)
            .content_width(width)
            .content_height(height)
            .build();
        area.update_property(&[
            gtk::accessible::Property::Label(label),
            gtk::accessible::Property::ValueMin(0.0),
            gtk::accessible::Property::ValueMax(1.0),
        ]);
        let strip = Self {
            area: area.clone(),
            kind,
            fraction: Rc::new(Cell::new(0.0)),
            base: Rc::new(Cell::new((0.0, 0.0, 0.0))),
            listener: Rc::new(RefCell::new(None)),
        };

        {
            let strip = strip.clone();
            area.set_draw_func(move |area, cr, width, height| {
                let (width, height) = (f64::from(width), f64::from(height));
                let _ = cr.save();
                clip_rounded(cr, width, height, 4.0);
                match strip.kind {
                    StripKind::Hue => {
                        let gradient = gtk::cairo::LinearGradient::new(0.0, 0.0, 0.0, height);
                        for step in 0..=6 {
                            let (r, g, b) = hsv_to_rgb(f64::from(step) * 60.0, 1.0, 1.0);
                            gradient.add_color_stop_rgb(f64::from(step) / 6.0, r, g, b);
                        }
                        let _ = cr.set_source(&gradient);
                    }
                    StripKind::Alpha => {
                        draw_checkerboard(cr, width, height, (0.80, 0.80, 0.80), (0.55, 0.55, 0.55));
                        let (r, g, b) = strip.base.get();
                        let gradient = gtk::cairo::LinearGradient::new(0.0, 0.0, width, 0.0);
                        gradient.add_color_stop_rgba(0.0, r, g, b, 0.0);
                        gradient.add_color_stop_rgba(1.0, r, g, b, 1.0);
                        let _ = cr.set_source(&gradient);
                    }
                }
                cr.rectangle(0.0, 0.0, width, height);
                let _ = cr.fill();
                let _ = cr.restore();
                let (x, y) = match strip.kind {
                    StripKind::Hue => (width / 2.0, strip.fraction.get() * height),
                    StripKind::Alpha => (strip.fraction.get() * width, height / 2.0),
                };
                draw_marker(cr, x, y, (width, height), area.has_focus());
            });
        }
        {
            let strip = strip.clone();
            attach_drag(&area, move |across, down| {
                let fraction = match strip.kind {
                    StripKind::Hue => down,
                    StripKind::Alpha => across,
                };
                strip.fraction.set(fraction);
                strip.area.queue_draw();
                notify(&strip.listener, fraction);
            });
        }
        {
            let strip = strip.clone();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, state| {
                let Some((across, down)) = arrow_step(key, state) else {
                    return gtk::glib::Propagation::Proceed;
                };
                // Right and down move along the strip, left and up move back, on either strip.
                let fraction = (strip.fraction.get() + (across + down) / 100.0).clamp(0.0, 1.0);
                strip.fraction.set(fraction);
                strip.area.queue_draw();
                notify(&strip.listener, fraction);
                gtk::glib::Propagation::Stop
            });
            area.add_controller(keys);
        }
        area.connect_has_focus_notify(|area| area.queue_draw());
        strip
    }

    /// Runs `listener` with the new position, a fraction from 0 to 1, when the user moves it.
    pub(crate) fn connect_changed(&self, listener: impl Fn(f64) + 'static) {
        *self.listener.borrow_mut() = Some(Rc::new(listener));
    }

    /// Shows a position as a fraction from 0 to 1, without reporting it.
    pub(crate) fn set(&self, fraction: f64) {
        self.fraction.set(fraction);
        self.area
            .update_property(&[gtk::accessible::Property::ValueNow(fraction)]);
        self.area.queue_draw();
    }

    /// Sets the color the opacity strip fades in.
    pub(crate) fn set_base(&self, rgb: (f64, f64, f64)) {
        self.base.set(rgb);
        self.area.queue_draw();
    }
}
