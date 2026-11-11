//! The drawn parts of the color picker: swatch buttons, the saturation/brightness square, and the
//! hue and opacity strips. Each can be dragged with the pointer and moved with the arrow keys.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use relm4::gtk::{self, gdk, prelude::*};

use super::model::hsv_to_rgb;
use crate::ui::blueprint::color_setting_row::{draw_checkerboard, draw_swatch};

/// The side of a saved, recent or standard swatch.
pub(crate) const SWATCH_SIZE: i32 = 32;

/// A mostly square swatch in a flat button, with a ring around it while it is the current color.
#[derive(Clone)]
pub(crate) struct SwatchButton {
    pub(crate) button: gtk::Button,
    area: gtk::DrawingArea,
    selected: Rc<Cell<bool>>,
}

impl SwatchButton {
    pub(crate) fn new(color: &gdk::RGBA, name: &str) -> Self {
        let area = gtk::DrawingArea::new();
        area.set_content_width(SWATCH_SIZE);
        area.set_content_height(SWATCH_SIZE);
        // The ring takes the accent color from this style class.
        area.add_css_class("akh-accent-swatch");
        let selected = Rc::new(Cell::new(false));
        {
            let (color, selected) = (color.clone(), selected.clone());
            area.set_draw_func(move |area, cr, width, height| {
                let (width, height) = (f64::from(width), f64::from(height));
                draw_swatch(cr, width, height, Some(&color));
                if selected.get() {
                    let accent = area.color();
                    cr.set_source_rgb(f64::from(accent.red()), f64::from(accent.green()), f64::from(accent.blue()));
                    cr.set_line_width(3.0);
                    cr.rectangle(1.5, 1.5, width - 3.0, height - 3.0);
                    let _ = cr.stroke();
                }
            });
        }
        let button = gtk::Button::new();
        button.set_child(Some(&area));
        button.add_css_class("flat");
        button.set_tooltip_text(Some(name));
        button.update_property(&[gtk::accessible::Property::Label(name)]);
        Self { button, area, selected }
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

/// The square for saturation (across) and value (up) at the current hue.
#[derive(Clone)]
pub(crate) struct ColorPlane {
    pub(crate) area: gtk::DrawingArea,
    hue: Rc<Cell<f64>>,
    saturation: Rc<Cell<f64>>,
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
            .content_width(200)
            .content_height(170)
            .build();
        area.update_property(&[
            gtk::accessible::Property::Label("Saturation and brightness"),
            gtk::accessible::Property::Description("Arrow keys change the saturation and the brightness"),
        ]);
        let plane = Self {
            area: area.clone(),
            hue: Rc::new(Cell::new(0.0)),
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

    /// Shows a color, without reporting it.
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
            StripKind::Hue => (22, 170, "Hue"),
            StripKind::Alpha => (200, 22, "Opacity"),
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
