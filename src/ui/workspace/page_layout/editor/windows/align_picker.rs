//! The picture in the Align window: a small sheet drawn at the page's proportions, with a box for
//! the widget and nine circular points to choose where the widget goes.
//!
//! The points are drawn here, but each one is backed by a real radio button laid over it and made
//! invisible. That keeps the keyboard focus, the arrow keys, the radio-group behaviour and the
//! names that assistive technologies read, while the picture is free to look as it likes.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

use crate::ui::workspace::page_layout::editor::align::{ALIGN_POSITIONS, AlignArea, AlignH, AlignV, aligned_top_left};

/// The size of the drawing, in pixels. The sheet is centered in it.
const CONTROL_WIDTH: f64 = 280.0;
const CONTROL_HEIGHT: f64 = 176.0;
/// The most room the sheet takes inside the drawing; the rest is for the shadow and the points.
const MAX_SHEET_WIDTH: f64 = 224.0;
const MAX_SHEET_HEIGHT: f64 = 136.0;
/// The proportions the sheet is held to, width over height, so that an extreme page size still
/// gives a sheet with room for all nine points.
const MIN_SHEET_RATIO: f64 = 0.45;
const MAX_SHEET_RATIO: f64 = 2.2;
/// The smallest the widget's box is drawn, so a thin widget can still be seen.
const MIN_BOX_SIDE: f64 = 6.0;
/// Radius of each point's circle, and the size of the radio button laid over it.
pub(crate) const POINT_RADIUS: f64 = 7.5;
pub(crate) const POINT_HIT_SIZE: i32 = 30;
/// How long the crosshair and the box take to move, in milliseconds.
pub(crate) const ANIMATION_MS: u32 = 180;

/// What the picture needs to know about the page and the widget.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PickerGeometry {
    pub(crate) page_width: f64,
    pub(crate) page_height: f64,
    /// The area inside the page margins, in points.
    pub(crate) margins: AlignArea,
    /// The widget's size in points, or `None` when several widgets are selected (a generic box is
    /// drawn then).
    pub(crate) widget: Option<(f64, f64)>,
}

/// The sheet's size on screen and whether its proportions had to differ from the page's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SheetSize {
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) clamped: bool,
}

/// Works out how large to draw a sheet for a page of the given size.
///
/// The ratio is held between `MIN_SHEET_RATIO` and `MAX_SHEET_RATIO`, so that a page 9999 in wide
/// and 0.1 in tall is still a sheet with room for the points, and the sheet then fits in the
/// available space.
pub(crate) fn sheet_size(page_width: f64, page_height: f64) -> SheetSize {
    let ratio = if page_height > 0.0 && page_width > 0.0 { page_width / page_height } else { 1.0 };
    let held = ratio.clamp(MIN_SHEET_RATIO, MAX_SHEET_RATIO);
    let (width, height) = if held >= MAX_SHEET_WIDTH / MAX_SHEET_HEIGHT {
        (MAX_SHEET_WIDTH, MAX_SHEET_WIDTH / held)
    } else {
        (MAX_SHEET_HEIGHT * held, MAX_SHEET_HEIGHT)
    };
    SheetSize { width, height, clamped: (held - ratio).abs() > 1e-9 }
}

/// Works out the widget's box on the sheet, and whether it is not to scale.
///
/// With a known widget the box is its size scaled like the page, though never thinner than a few
/// pixels. With none (several widgets selected) it is a generic box, which is not to scale.
pub(crate) fn widget_box(geometry: &PickerGeometry, sheet: SheetSize) -> (f64, f64, bool) {
    match geometry.widget {
        Some((width, height)) if geometry.page_width > 0.0 && geometry.page_height > 0.0 => {
            let scaled = (width * sheet.width / geometry.page_width, height * sheet.height / geometry.page_height);
            let held = (scaled.0.max(MIN_BOX_SIDE), scaled.1.max(MIN_BOX_SIDE));
            (held.0, held.1, held != scaled)
        }
        _ => (sheet.width * 0.4, sheet.height * 0.28, true),
    }
}

/// Whether the picture is not to scale: the page or the widget's box had to change proportions.
pub(crate) fn is_not_to_scale(geometry: &PickerGeometry) -> bool {
    let sheet = sheet_size(geometry.page_width, geometry.page_height);
    sheet.clamped || widget_box(geometry, sheet).2
}

/// The pointing position of each of the nine places along a span: the start, the middle, the end.
pub(crate) fn fraction(index: usize) -> (f64, f64) {
    let (vertical, horizontal) = ALIGN_POSITIONS[index];
    (
        match horizontal {
            AlignH::Left => 0.0,
            AlignH::Center => 0.5,
            AlignH::Right => 1.0,
        },
        match vertical {
            AlignV::Top => 0.0,
            AlignV::Middle => 0.5,
            AlignV::Bottom => 1.0,
        },
    )
}

/// The name of one of the nine places, for the tooltip and for screen readers.
pub(crate) fn position_name(vertical: AlignV, horizontal: AlignH) -> &'static str {
    match (vertical, horizontal) {
        (AlignV::Top, AlignH::Left) => "Top left corner",
        (AlignV::Top, AlignH::Center) => "Top edge",
        (AlignV::Top, AlignH::Right) => "Top right corner",
        (AlignV::Middle, AlignH::Left) => "Left edge",
        (AlignV::Middle, AlignH::Center) => "Center",
        (AlignV::Middle, AlignH::Right) => "Right edge",
        (AlignV::Bottom, AlignH::Left) => "Bottom left corner",
        (AlignV::Bottom, AlignH::Center) => "Bottom edge",
        (AlignV::Bottom, AlignH::Right) => "Bottom right corner",
    }
}

pub(crate) fn lerp(from: f64, to: f64, amount: f64) -> f64 {
    from + (to - from) * amount
}

struct Inner {
    geometry: PickerGeometry,
    sheet: SheetSize,
    drawing: gtk::DrawingArea,
    layer: gtk::Fixed,
    radios: Vec<gtk::CheckButton>,
    selected: Cell<usize>,
    previous: Cell<usize>,
    /// How far the move from `previous` to `selected` has got, 0 to 1 (eased by the animation).
    progress: Cell<f64>,
    /// 0 puts the points and the box against the margins, 1 against the page edge.
    margin_mix: Cell<f64>,
    hovered: Cell<Option<usize>>,
    selection_animation: RefCell<Option<adw::TimedAnimation>>,
    margin_animation: RefCell<Option<adw::TimedAnimation>>,
    listeners: RefCell<Vec<Rc<dyn Fn()>>>,
}

/// The picture and its nine points as one widget.
#[derive(Clone)]
pub(crate) struct AlignPicker {
    root: gtk::Box,
    inner: Rc<Inner>,
}

impl AlignPicker {
    pub(crate) fn new(geometry: PickerGeometry) -> Self {
        let sheet = sheet_size(geometry.page_width, geometry.page_height);
        let drawing = gtk::DrawingArea::new();
        drawing.set_content_width(CONTROL_WIDTH as i32);
        drawing.set_content_height(CONTROL_HEIGHT as i32);
        // The drawing reads the system accent color from this style class.
        drawing.add_css_class("akh-accent-swatch");
        // The picture is a decoration with no label of its own; the radio buttons over it carry
        // the meaning for assistive technologies.
        let layer = gtk::Fixed::new();
        layer.set_size_request(CONTROL_WIDTH as i32, CONTROL_HEIGHT as i32);
        let center = ALIGN_POSITIONS.iter().position(|place| *place == (AlignV::Middle, AlignH::Center)).unwrap_or(4);

        let mut radios: Vec<gtk::CheckButton> = Vec::new();
        for (index, (vertical, horizontal)) in ALIGN_POSITIONS.into_iter().enumerate() {
            let radio = gtk::CheckButton::new();
            radio.set_size_request(POINT_HIT_SIZE, POINT_HIT_SIZE);
            // Invisible, but still the control the keyboard and assistive technologies work with.
            radio.set_opacity(0.0);
            radio.set_cursor_from_name(Some("pointer"));
            let name = position_name(vertical, horizontal);
            radio.set_tooltip_text(Some(name));
            radio.update_property(&[gtk::accessible::Property::Label(name)]);
            if let Some(leader) = radios.first() {
                radio.set_group(Some(leader));
            }
            if index == center {
                radio.set_active(true);
            }
            layer.put(&radio, 0.0, 0.0);
            radios.push(radio);
        }

        let inner = Rc::new(Inner {
            geometry,
            sheet,
            drawing: drawing.clone(),
            layer: layer.clone(),
            radios,
            selected: Cell::new(center),
            previous: Cell::new(center),
            progress: Cell::new(1.0),
            margin_mix: Cell::new(0.0),
            hovered: Cell::new(None),
            selection_animation: RefCell::new(None),
            margin_animation: RefCell::new(None),
            listeners: RefCell::new(Vec::new()),
        });

        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&drawing));
        overlay.add_overlay(&layer);
        overlay.set_halign(gtk::Align::Center);

        let note = gtk::Label::new(None);
        note.add_css_class("caption");
        note.add_css_class("dim-label");
        note.set_opacity(0.75);
        note.set_halign(gtk::Align::Center);
        // The line is always there, so the window does not change height when it fills in.
        note.set_text(if is_not_to_scale(&geometry) { "not to scale" } else { "\u{a0}" });

        let root = gtk::Box::new(gtk::Orientation::Vertical, 2);
        root.set_halign(gtk::Align::Center);
        root.append(&overlay);
        root.append(&note);

        let picker = Self { root, inner };
        picker.install_drawing();
        picker.install_radios();
        picker.reposition_radios();
        // A change of theme or accent color redraws the picture.
        {
            let drawing = picker.inner.drawing.downgrade();
            adw::StyleManager::default().connect_dark_notify(move |_| {
                if let Some(drawing) = drawing.upgrade() {
                    drawing.queue_draw();
                }
            });
        }
        picker
    }

    /// The widget to put in the window.
    pub(crate) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// The place chosen now.
    pub(crate) fn selected(&self) -> (AlignV, AlignH) {
        ALIGN_POSITIONS[self.inner.selected.get()]
    }

    /// Runs `listener` when the chosen place changes.
    pub(crate) fn connect_changed(&self, listener: impl Fn() + 'static) {
        self.inner.listeners.borrow_mut().push(Rc::new(listener));
    }

    /// Moves the points and the box between the margins and the page edge, with an animation.
    pub(crate) fn set_ignore_margins(&self, ignore: bool) {
        let inner = self.inner.clone();
        let picker = self.clone();
        let from = inner.margin_mix.get();
        let to = if ignore { 1.0 } else { 0.0 };
        let animation = self.animation(from, to, move |value| {
            inner.margin_mix.set(value);
            picker.reposition_radios();
            inner.drawing.queue_draw();
        });
        animation.play();
        *self.inner.margin_animation.borrow_mut() = Some(animation);
    }

    fn animation(&self, from: f64, to: f64, apply: impl Fn(f64) + 'static) -> adw::TimedAnimation {
        let target = adw::CallbackAnimationTarget::new(apply);
        let animation = adw::TimedAnimation::new(&self.inner.drawing, from, to, ANIMATION_MS, target);
        animation.set_easing(adw::Easing::EaseOutCubic);
        animation
    }

    /// Chooses a place, animating the crosshair from the old one to the new one.
    fn select(&self, index: usize) {
        let inner = &self.inner;
        if inner.selected.get() == index {
            return;
        }
        inner.previous.set(inner.selected.get());
        inner.selected.set(index);
        inner.progress.set(0.0);
        let drawing = inner.drawing.clone();
        let progress_inner = inner.clone();
        let animation = self.animation(0.0, 1.0, move |value| {
            progress_inner.progress.set(value);
            drawing.queue_draw();
        });
        animation.play();
        *inner.selection_animation.borrow_mut() = Some(animation);
        let listeners: Vec<_> = inner.listeners.borrow().clone();
        for listener in listeners {
            listener();
        }
    }

    fn install_radios(&self) {
        let inner = &self.inner;
        for (index, radio) in inner.radios.iter().enumerate() {
            {
                let picker = self.clone();
                radio.connect_toggled(move |radio| {
                    if radio.is_active() {
                        picker.select(index);
                    }
                });
            }
            {
                // The keyboard focus ring and the hover ring are drawn by the picture.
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

    /// The sheet's top-left corner in the drawing.
    fn sheet_origin(&self) -> (f64, f64) {
        ((CONTROL_WIDTH - self.inner.sheet.width) / 2.0, (CONTROL_HEIGHT - self.inner.sheet.height) / 2.0)
    }

    /// The area the points sit on, in drawing coordinates: between the margins and the page edge
    /// according to `margin_mix`.
    fn area_on_screen(&self) -> AlignArea {
        let inner = &self.inner;
        let (origin_x, origin_y) = self.sheet_origin();
        let (scale_x, scale_y) = (inner.sheet.width / inner.geometry.page_width, inner.sheet.height / inner.geometry.page_height);
        let margins = inner.geometry.margins;
        let mix = inner.margin_mix.get();
        AlignArea {
            left: origin_x + lerp(margins.left * scale_x, 0.0, mix),
            top: origin_y + lerp(margins.top * scale_y, 0.0, mix),
            right: origin_x + lerp(margins.right * scale_x, inner.sheet.width, mix),
            bottom: origin_y + lerp(margins.bottom * scale_y, inner.sheet.height, mix),
        }
    }

    /// Where point `index` is in the drawing.
    fn point_position(&self, index: usize, area: AlignArea) -> (f64, f64) {
        let (across, down) = fraction(index);
        (lerp(area.left, area.right, across), lerp(area.top, area.bottom, down))
    }

    /// Puts each radio button over its point, so the clickable area follows the picture.
    fn reposition_radios(&self) {
        let area = self.area_on_screen();
        let half = f64::from(POINT_HIT_SIZE) / 2.0;
        for (index, radio) in self.inner.radios.iter().enumerate() {
            let (x, y) = self.point_position(index, area);
            self.inner.layer.move_(radio, x - half, y - half);
        }
    }

    fn install_drawing(&self) {
        let picker = self.clone();
        self.inner.drawing.set_draw_func(move |area, cr, _, _| {
            let accent = area.color();
            picker.draw(cr, (f64::from(accent.red()), f64::from(accent.green()), f64::from(accent.blue())));
        });
    }

    fn draw(&self, cr: &gtk::cairo::Context, accent: (f64, f64, f64)) {
        let inner = &self.inner;
        let (sheet_x, sheet_y) = self.sheet_origin();
        let (sheet_w, sheet_h) = (inner.sheet.width, inner.sheet.height);

        // A soft shadow: a few rectangles that grow and fade.
        for step in 0..6 {
            let grow = f64::from(step);
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.035);
            rounded_rect(cr, sheet_x - grow + 1.0, sheet_y - grow + 3.0, sheet_w + grow * 2.0, sheet_h + grow * 2.0, 2.0 + grow);
            let _ = cr.fill();
        }
        // The sheet: white with a black outline, drawn on half pixels so the line is sharp.
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.rectangle(sheet_x, sheet_y, sheet_w, sheet_h);
        let _ = cr.fill();
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.9);
        cr.set_line_width(1.0);
        cr.rectangle(sheet_x + 0.5, sheet_y + 0.5, sheet_w - 1.0, sheet_h - 1.0);
        let _ = cr.stroke();

        let mix = inner.margin_mix.get();
        let area = self.area_on_screen();
        // The margins, dashed, fading out as they are set aside.
        if mix < 0.99 {
            let margins = inner.geometry.margins;
            let (scale_x, scale_y) = (sheet_w / inner.geometry.page_width, sheet_h / inner.geometry.page_height);
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.35 * (1.0 - mix));
            cr.set_line_width(1.0);
            cr.set_dash(&[3.0, 3.0], 0.0);
            cr.rectangle(
                (sheet_x + margins.left * scale_x).round() + 0.5,
                (sheet_y + margins.top * scale_y).round() + 0.5,
                ((margins.right - margins.left) * scale_x).round(),
                ((margins.bottom - margins.top) * scale_y).round(),
            );
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
        }

        // The widget's box, slid between the old place and the new one, and cut off at the sheet.
        let (box_w, box_h, _) = widget_box(&inner.geometry, inner.sheet);
        let (from_v, from_h) = ALIGN_POSITIONS[inner.previous.get()];
        let (to_v, to_h) = ALIGN_POSITIONS[inner.selected.get()];
        let (from_x, from_y) = aligned_top_left(box_w, box_h, from_v, from_h, area);
        let (to_x, to_y) = aligned_top_left(box_w, box_h, to_v, to_h, area);
        let progress = inner.progress.get();
        let (box_x, box_y) = (lerp(from_x, to_x, progress), lerp(from_y, to_y, progress));
        let _ = cr.save();
        cr.rectangle(sheet_x, sheet_y, sheet_w, sheet_h);
        cr.clip();
        cr.set_source_rgba(accent.0, accent.1, accent.2, 0.18);
        cr.rectangle(box_x, box_y, box_w, box_h);
        let _ = cr.fill();
        cr.set_source_rgba(accent.0, accent.1, accent.2, 0.85);
        cr.set_line_width(1.0);
        cr.rectangle(box_x + 0.5, box_y + 0.5, box_w - 1.0, box_h - 1.0);
        let _ = cr.stroke();
        let _ = cr.restore();

        // The nine points: a ring each, and an accent crosshair that grows on the chosen one and
        // shrinks on the one just left.
        for index in 0..inner.radios.len() {
            let (x, y) = self.point_position(index, area);
            let crosshair = if index == inner.selected.get() {
                progress
            } else if index == inner.previous.get() {
                1.0 - progress
            } else {
                0.0
            };
            draw_point(
                cr,
                (x, y),
                crosshair,
                accent,
                (0.0, 0.0, 0.0),
                Some((1.0, 1.0, 1.0, 0.92)),
                inner.hovered.get() == Some(index),
                inner.radios[index].has_focus(),
            );
        }
    }
}

/// Draws one of the points: a ring with an accent crosshair as big as `crosshair` (0 to 1), a faint
/// ring when the pointer is over it and a stronger one when it has the keyboard focus.
///
/// `ring` is the neutral color of the ring, and `disc` an optional fill behind it, for points that
/// sit on a busy background.
pub(crate) fn draw_point(
    cr: &gtk::cairo::Context,
    (x, y): (f64, f64),
    crosshair: f64,
    accent: (f64, f64, f64),
    ring: (f64, f64, f64),
    disc: Option<(f64, f64, f64, f64)>,
    hovered: bool,
    focused: bool,
) {
    if let Some(disc) = disc {
        cr.set_source_rgba(disc.0, disc.1, disc.2, disc.3);
        cr.arc(x, y, POINT_RADIUS, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
    }
    cr.set_line_width(1.0);
    cr.set_source_rgba(
        lerp(ring.0, accent.0, crosshair),
        lerp(ring.1, accent.1, crosshair),
        lerp(ring.2, accent.2, crosshair),
        lerp(0.45, 1.0, crosshair),
    );
    cr.arc(x, y, POINT_RADIUS - 0.5, 0.0, std::f64::consts::TAU);
    let _ = cr.stroke();
    if crosshair > 0.001 {
        let reach = (POINT_RADIUS - 1.5) * crosshair;
        cr.set_source_rgb(accent.0, accent.1, accent.2);
        cr.set_line_width(1.4);
        cr.move_to(x - reach, y);
        cr.line_to(x + reach, y);
        cr.move_to(x, y - reach);
        cr.line_to(x, y + reach);
        let _ = cr.stroke();
        cr.arc(x, y, 1.6 * crosshair, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
    }
    if hovered {
        cr.set_source_rgba(accent.0, accent.1, accent.2, 0.35);
        cr.set_line_width(1.5);
        cr.arc(x, y, POINT_RADIUS + 3.0, 0.0, std::f64::consts::TAU);
        let _ = cr.stroke();
    }
    if focused {
        cr.set_source_rgba(accent.0, accent.1, accent.2, 0.9);
        cr.set_line_width(2.0);
        cr.arc(x, y, POINT_RADIUS + 4.0, 0.0, std::f64::consts::TAU);
        let _ = cr.stroke();
    }
}

/// Adds a rectangle with rounded corners to the path.
fn rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, width: f64, height: f64, radius: f64) {
    let radius = radius.min(width / 2.0).min(height / 2.0);
    cr.new_sub_path();
    cr.arc(x + width - radius, y + radius, radius, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + width - radius, y + height - radius, radius, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(x + radius, y + height - radius, radius, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + radius, y + radius, radius, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
    cr.close_path();
}

#[cfg(test)]
mod tests {
    use super::{PickerGeometry, is_not_to_scale, sheet_size, widget_box, MAX_SHEET_HEIGHT, MAX_SHEET_WIDTH};
    use crate::ui::workspace::page_layout::editor::align::AlignArea;

    fn geometry(page_width: f64, page_height: f64, widget: Option<(f64, f64)>) -> PickerGeometry {
        PickerGeometry {
            page_width,
            page_height,
            margins: AlignArea { left: 72.0, top: 72.0, right: page_width - 72.0, bottom: page_height - 72.0 },
            widget,
        }
    }

    #[test]
    fn an_ordinary_page_is_drawn_at_its_own_proportions() {
        let letter = sheet_size(612.0, 792.0);
        assert!(!letter.clamped);
        assert!((letter.width / letter.height - 612.0 / 792.0).abs() < 1e-9);
        assert!(letter.width <= MAX_SHEET_WIDTH && letter.height <= MAX_SHEET_HEIGHT);
        let tabloid_landscape = sheet_size(1224.0, 792.0);
        assert!(!tabloid_landscape.clamped);
    }

    #[test]
    fn an_extreme_page_size_still_gives_a_sheet_with_room_for_the_points() {
        // 9999 in wide and 0.1 in tall, and the other way round, in points.
        for (width, height) in [(9999.0 * 72.0, 0.1 * 72.0), (0.1 * 72.0, 9999.0 * 72.0)] {
            let sheet = sheet_size(width, height);
            assert!(sheet.clamped, "{width} x {height}");
            assert!(sheet.width <= MAX_SHEET_WIDTH && sheet.height <= MAX_SHEET_HEIGHT);
            assert!(sheet.width >= 50.0 && sheet.height >= 50.0, "room for three points across and down: {sheet:?}");
        }
        // Nonsense sizes do not break it either.
        assert!(sheet_size(0.0, 0.0).width > 0.0);
    }

    #[test]
    fn the_picture_says_when_it_is_not_to_scale() {
        // A normal page and a normal widget are to scale.
        assert!(!is_not_to_scale(&geometry(612.0, 792.0, Some((300.0, 200.0)))));
        // An extreme page is not.
        assert!(is_not_to_scale(&geometry(9999.0 * 72.0, 7.2, Some((300.0, 200.0)))));
        // A widget too thin to draw to scale is held to a minimum size, so it is not either.
        assert!(is_not_to_scale(&geometry(612.0, 792.0, Some((500.0, 0.5)))));
        // With several widgets selected a generic box stands in, which is not to scale.
        assert!(is_not_to_scale(&geometry(612.0, 792.0, None)));
        let sheet = sheet_size(612.0, 792.0);
        let (width, height, _) = widget_box(&geometry(612.0, 792.0, Some((500.0, 0.5))), sheet);
        assert!(width > 1.0 && height >= 6.0);
    }

    #[test]
    fn a_widget_larger_than_the_page_is_drawn_larger_than_the_sheet() {
        let sheet = sheet_size(612.0, 792.0);
        let (width, _, clamped) = widget_box(&geometry(612.0, 792.0, Some((1200.0, 100.0))), sheet);
        assert!(width > sheet.width, "it is cut off at the edge when drawn");
        assert!(!clamped);
    }
}
