//! Window for choosing how an image is rendered and the options of that method.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::{
    DitherAlgorithmV1, DitherParamsV1, GrayscaleParamsV1, HalftoneParamsV1, HalftoneShapeV1,
    ImageRenderMethodV1, ImageRenderV1, NewsprintParamsV1,
};
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;
use crate::ui::workspace::page_layout::editor::panel_rows::{
    append_footer, card_column, card_row, centered_card_row, choice_row, spin_row,
};
use crate::ui::workspace::page_layout::renderer::image_processing::PreviewSource;

const METHOD_NAMES: [&str; 5] = ["Normal", "Grayscale", "Dithering", "Halftone", "Newsprint"];

/// The options of every method, so switching methods and back keeps what was entered.
struct Choices {
    method: u32,
    dpi: u32,
    grayscale: GrayscaleParamsV1,
    dither: DitherParamsV1,
    halftone: HalftoneParamsV1,
    newsprint: NewsprintParamsV1,
}

impl Choices {
    fn from_render(render: &ImageRenderV1) -> Self {
        let mut choices = Self {
            method: 0,
            dpi: render.dpi,
            grayscale: GrayscaleParamsV1::default(),
            dither: DitherParamsV1::default(),
            halftone: HalftoneParamsV1::default(),
            newsprint: NewsprintParamsV1::default(),
        };
        match &render.method {
            ImageRenderMethodV1::Normal => {}
            ImageRenderMethodV1::Grayscale(params) => {
                choices.method = 1;
                choices.grayscale = params.clone();
            }
            ImageRenderMethodV1::Dither(params) => {
                choices.method = 2;
                choices.dither = params.clone();
            }
            ImageRenderMethodV1::Halftone(params) => {
                choices.method = 3;
                choices.halftone = params.clone();
            }
            ImageRenderMethodV1::Newsprint(params) => {
                choices.method = 4;
                choices.newsprint = params.clone();
            }
        }
        choices
    }

    fn to_render(&self) -> ImageRenderV1 {
        let method = match self.method {
            1 => ImageRenderMethodV1::Grayscale(self.grayscale.clone()),
            2 => ImageRenderMethodV1::Dither(self.dither.clone()),
            3 => ImageRenderMethodV1::Halftone(self.halftone.clone()),
            4 => ImageRenderMethodV1::Newsprint(self.newsprint.clone()),
            _ => ImageRenderMethodV1::Normal,
        };
        ImageRenderV1 { method, dpi: self.dpi }
    }
}

/// The choices plus a callback that runs after each change, so the preview can follow them.
struct Store {
    inner: RefCell<Choices>,
    on_change: RefCell<Option<Rc<dyn Fn()>>>,
}

type Shared = Rc<Store>;

impl Store {
    fn new(choices: Choices) -> Self {
        Self { inner: RefCell::new(choices), on_change: RefCell::new(None) }
    }

    fn borrow(&self) -> std::cell::Ref<'_, Choices> {
        self.inner.borrow()
    }

    /// Edits the choices; the change callback runs when the returned guard is dropped.
    fn borrow_mut(&self) -> ChoicesMut<'_> {
        ChoicesMut { guard: Some(self.inner.borrow_mut()), store: self }
    }
}

struct ChoicesMut<'a> {
    guard: Option<std::cell::RefMut<'a, Choices>>,
    store: &'a Store,
}

impl std::ops::Deref for ChoicesMut<'_> {
    type Target = Choices;
    fn deref(&self) -> &Choices {
        self.guard.as_ref().expect("guard is held until drop")
    }
}

impl std::ops::DerefMut for ChoicesMut<'_> {
    fn deref_mut(&mut self) -> &mut Choices {
        self.guard.as_mut().expect("guard is held until drop")
    }
}

impl Drop for ChoicesMut<'_> {
    fn drop(&mut self) {
        // Let go of the borrow first, so the callback may read the choices.
        self.guard.take();
        let callback = self.store.on_change.borrow().clone();
        if let Some(callback) = callback {
            callback();
        }
    }
}

/// Opens the rendering method window; `on_apply` receives the chosen method when Apply is pressed.
///
/// The method and its options are cards of libadwaita rows in a list that scrolls and grows with
/// the window; the preview stays below it.
pub(crate) fn show_image_render_dialog(
    parent: Option<&gtk::Window>,
    current: &ImageRenderV1,
    preview: Option<PreviewSource>,
    on_apply: Rc<dyn Fn(ImageRenderV1)>,
) {
    let choices: Shared = Rc::new(Store::new(Choices::from_render(current)));
    let window = gtk::Window::new();
    window.set_title(Some("Rendering Method"));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_default_size(520, -1);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let list = card_column();

    let method_group = adw::PreferencesGroup::new();
    let method = choice_row("Method", &METHOD_NAMES, choices.borrow().method);
    method_group.add(&method);
    list.append(&method_group);

    let stack = gtk::Stack::new();
    stack.set_vhomogeneous(false);
    stack.add_named(&normal_page(), Some("0"));
    stack.add_named(&grayscale_page(&choices), Some("1"));
    stack.add_named(&dither_page(&choices), Some("2"));
    stack.add_named(&halftone_page(&choices), Some("3"));
    stack.add_named(&newsprint_page(&choices), Some("4"));
    stack.set_visible_child_name(&choices.borrow().method.to_string());
    list.append(&stack);

    let dpi_group = adw::PreferencesGroup::new();
    let dpi_row = number_row("Resolution (dpi)", 72.0, 1200.0, 10.0, f64::from(choices.borrow().dpi), {
        let choices = choices.clone();
        move |value| choices.borrow_mut().dpi = value as u32
    });
    dpi_group.add(&dpi_row);
    dpi_group.set_visible(choices.borrow().method != 0);
    list.append(&dpi_group);

    // The options of a method can be long, so they scroll. They start at a fixed height, so
    // switching methods does not resize the window, and take any height the window is given, so a
    // taller window shows more of them.
    let options = gtk::ScrolledWindow::new();
    options.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    options.set_min_content_height(215);
    options.set_vexpand(true);
    options.set_child(Some(&list));
    content.append(&options);

    {
        let choices = choices.clone();
        let stack = stack.clone();
        let dpi_group = dpi_group.clone();
        method.connect_selected_notify(move |row| {
            let selected = row.selected();
            choices.borrow_mut().method = selected;
            stack.set_visible_child_name(&selected.to_string());
            dpi_group.set_visible(selected != 0);
        });
    }

    if let Some(source) = preview {
        let (comparer, refresh, set_size) = build_comparer(source, choices.clone());
        let group = adw::PreferencesGroup::builder().title("Preview").build();
        group.add(&centered_card_row(&comparer));
        let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        holder.set_margin_start(12);
        holder.set_margin_end(12);
        holder.set_margin_bottom(14);
        holder.append(&group);
        append_footer(&content, &holder);
        *choices.on_change.borrow_mut() = Some(refresh.clone());
        refresh();

        // The preview follows the size of the window: it starts at its usual size, and a taller
        // window is shared evenly between it and the list until it reaches its smallest or largest.
        let opened_at: Rc<std::cell::Cell<Option<(i32, i32)>>> = Rc::new(std::cell::Cell::new(None));
        window.add_tick_callback(move |window, _| {
            let (width, height) = (window.width(), window.height());
            if width > 0 && height > 0 {
                let (opened_width, opened_height) = opened_at.get().unwrap_or_else(|| {
                    opened_at.set(Some((width, height)));
                    (width, height)
                });
                let (width, height) = preview_size(width - opened_width, height - opened_height);
                set_size(width, height);
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    let apply = gtk::Button::with_label("Apply");
    apply.add_css_class("suggested-action");
    {
        let window = window.clone();
        let choices = choices.clone();
        apply.connect_clicked(move |_| {
            on_apply(choices.borrow().to_render());
            window.close();
        });
    }
    let header = gtk::HeaderBar::new();
    crate::ui::dialog_header::add_cancel_closing(&header, &window);
    header.pack_end(&apply);
    window.set_titlebar(Some(&header));
    window.set_child(Some(&content));

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let window = window.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                window.close();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    window.present();
}

/// A card for one method's options; the explanation of the method is its description.
fn options_group(explanation: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder()
        .description(gtk::glib::markup_escape_text(explanation))
        .build()
}

/// A number row that reports each change.
fn number_row(title: &str, min: f64, max: f64, step: f64, value: f64, on_change: impl Fn(f64) + 'static) -> adw::SpinRow {
    let row = spin_row(title, value, min, max, step, 0);
    row.connect_value_notify(move |row| on_change(row.value()));
    row
}

/// A choice row that reports each change.
fn dropdown_row(title: &str, names: &[&str], selected: u32, on_change: impl Fn(u32) + 'static) -> adw::ComboRow {
    let row = choice_row(title, names, selected);
    row.connect_selected_notify(move |row| on_change(row.selected()));
    row
}

/// A color row, inside a card row, that reports each change.
fn color_row(title: &str, value: &str, on_change: impl Fn(String) + 'static) -> adw::PreferencesRow {
    let color = AkhColorSettingRow::configured(title, false, false, Some(value));
    color.connect_hex_changed(move |hex| {
        if let Some(hex) = hex {
            on_change(hex);
        }
    });
    card_row(&color)
}

/// An on/off row that reports each change.
fn switch_row(title: &str, active: bool, on_change: impl Fn(bool) + 'static) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(title).active(active).build();
    row.connect_active_notify(move |row| on_change(row.is_active()));
    row
}

fn normal_page() -> adw::PreferencesGroup {
    options_group(
        "The image is placed as it is. In a PDF or print, an image much larger than its frame is \
         reduced first, to twice the 300 dpi that the frame needs, so the file stays small.",
    )
}

fn grayscale_page(choices: &Shared) -> adw::PreferencesGroup {
    let group = options_group("Removes color. Fewer gray levels give a flatter, more posterized look.");
    let choices = choices.clone();
    let levels = f64::from(choices.borrow().grayscale.levels);
    group.add(&number_row("Gray levels", 2.0, 256.0, 1.0, levels, move |value| {
        choices.borrow_mut().grayscale.levels = value as u16;
    }));
    group
}

fn dither_page(choices: &Shared) -> adw::PreferencesGroup {
    let group = options_group("Shows shades with a pattern of dots in a few colors. Good for printers that only print solid ink.");
    let algorithms = ["Floyd-Steinberg", "Atkinson", "Ordered"];
    let selected = match choices.borrow().dither.algorithm {
        DitherAlgorithmV1::FloydSteinberg => 0,
        DitherAlgorithmV1::Atkinson => 1,
        DitherAlgorithmV1::Ordered => 2,
    };
    group.add(&dropdown_row("Algorithm", &algorithms, selected, {
        let choices = choices.clone();
        move |index| {
            choices.borrow_mut().dither.algorithm = match index {
                1 => DitherAlgorithmV1::Atkinson,
                2 => DitherAlgorithmV1::Ordered,
                _ => DitherAlgorithmV1::FloydSteinberg,
            };
        }
    }));
    let palette = number_row("Palette colors", 2.0, 64.0, 1.0, f64::from(choices.borrow().dither.palette_colors), {
        let choices = choices.clone();
        move |value| choices.borrow_mut().dither.palette_colors = value as u16
    });
    palette.set_sensitive(choices.borrow().dither.color);
    let color = switch_row("Use color", choices.borrow().dither.color, {
        let choices = choices.clone();
        let palette = palette.clone();
        move |active| {
            choices.borrow_mut().dither.color = active;
            palette.set_sensitive(active);
        }
    });
    group.add(&color);
    group.add(&palette);
    group
}

fn halftone_page(choices: &Shared) -> adw::PreferencesGroup {
    let group = options_group("Prints one ink as dots whose size follows the tone, like a newspaper photo in black and white.");
    let params = choices.borrow().halftone.clone();
    group.add(&number_row("Screen frequency (lines per inch)", 20.0, 200.0, 5.0, params.lpi, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().halftone.lpi = value
    }));
    group.add(&number_row("Screen angle (degrees)", 0.0, 90.0, 5.0, params.angle_degrees, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().halftone.angle_degrees = value
    }));
    let selected = match params.shape {
        HalftoneShapeV1::Round => 0,
        HalftoneShapeV1::Square => 1,
        HalftoneShapeV1::Line => 2,
    };
    group.add(&dropdown_row("Dot shape", &["Round", "Square", "Line"], selected, {
        let choices = choices.clone();
        move |index| {
            choices.borrow_mut().halftone.shape = match index {
                1 => HalftoneShapeV1::Square,
                2 => HalftoneShapeV1::Line,
                _ => HalftoneShapeV1::Round,
            };
        }
    }));
    group.add(&color_row("Ink color", &params.ink_color, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().halftone.ink_color = value
    }));
    group
}

fn newsprint_page(choices: &Shared) -> adw::PreferencesGroup {
    let group = options_group("A coarse, slightly uneven print on newsprint paper, in color or in black and white.");
    let params = choices.borrow().newsprint.clone();
    let misregistration = number_row("Plate misalignment (%)", 0.0, 100.0, 5.0, params.misregistration_percent, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().newsprint.misregistration_percent = value
    });
    misregistration.set_sensitive(params.color);
    let color = switch_row("Print in color", params.color, {
        let choices = choices.clone();
        let misregistration = misregistration.clone();
        move |active| {
            choices.borrow_mut().newsprint.color = active;
            misregistration.set_sensitive(active);
        }
    });
    color.set_subtitle("Cyan, magenta, yellow and black");
    group.add(&color);
    group.add(&number_row("Screen frequency (lines per inch)", 30.0, 150.0, 5.0, params.lpi, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().newsprint.lpi = value
    }));
    group.add(&number_row("Dot gain (%)", 0.0, 60.0, 5.0, params.dot_gain_percent, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().newsprint.dot_gain_percent = value
    }));
    group.add(&misregistration);
    group.add(&color_row("Paper color", &params.paper_tone, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().newsprint.paper_tone = value
    }));
    group
}

/// The size the preview starts at.
const PREVIEW_WIDTH: i32 = 460;
const PREVIEW_HEIGHT: i32 = 210;
/// The smallest and largest the preview gets as the window is resized.
const PREVIEW_MIN: (i32, i32) = (300, 140);
const PREVIEW_MAX: (i32, i32) = (940, 440);

/// The size of the preview for a window that has grown or shrunk by the given amounts since it
/// opened.
///
/// A change in height is shared evenly between the preview and the list of options, so the
/// preview takes half of it; a change in width goes to the preview. The preview stops at its
/// smallest and largest size, after which the list takes the rest of any change in height.
fn preview_size(width_change: i32, height_change: i32) -> (i32, i32) {
    (
        (PREVIEW_WIDTH + width_change).clamp(PREVIEW_MIN.0, PREVIEW_MAX.0),
        (PREVIEW_HEIGHT + height_change / 2).clamp(PREVIEW_MIN.1, PREVIEW_MAX.1),
    )
}

/// What the comparer shows: the original and the rendered bitmap, and where the wiper is.
struct Comparer {
    original: RefCell<Option<gtk::cairo::ImageSurface>>,
    rendered: RefCell<Option<gtk::cairo::ImageSurface>>,
    /// Share of the width, from the left, that shows the original.
    split: std::cell::Cell<f64>,
    /// The size the preview is drawn at, and the bitmaps are made for.
    size: std::cell::Cell<(i32, i32)>,
    /// Counts changes, so only the newest request is shown.
    generation: std::cell::Cell<u64>,
    area: gtk::DrawingArea,
}

/// Builds the before and after view with a wiper; the second value redraws it after a change.
fn build_comparer(source: PreviewSource, choices: Shared) -> (gtk::Box, Rc<dyn Fn()>, Rc<dyn Fn(i32, i32)>) {
    use std::cell::Cell;
    let area = gtk::DrawingArea::new();
    area.set_content_width(PREVIEW_WIDTH);
    area.set_content_height(PREVIEW_HEIGHT);
    area.set_halign(gtk::Align::Center);
    area.set_cursor_from_name(Some("col-resize"));
    let comparer = Rc::new(Comparer {
        original: RefCell::new(None),
        rendered: RefCell::new(None),
        split: Cell::new(0.5),
        size: Cell::new((PREVIEW_WIDTH, PREVIEW_HEIGHT)),
        generation: Cell::new(0),
        area: area.clone(),
    });

    {
        let comparer = comparer.clone();
        area.set_draw_func(move |_, cr, width, height| draw_comparer(&comparer, cr, f64::from(width), f64::from(height)));
    }
    let drag = gtk::GestureDrag::new();
    {
        let comparer = comparer.clone();
        drag.connect_drag_begin(move |_, x, _| {
            comparer.split.set((x / f64::from(comparer.size.get().0)).clamp(0.0, 1.0));
            comparer.area.queue_draw();
        });
    }
    {
        let comparer = comparer.clone();
        drag.connect_drag_update(move |gesture, offset_x, _| {
            if let Some((start_x, _)) = gesture.start_point() {
                comparer.split.set(((start_x + offset_x) / f64::from(comparer.size.get().0)).clamp(0.0, 1.0));
                comparer.area.queue_draw();
            }
        });
    }
    area.add_controller(drag);

    let refresh: Rc<dyn Fn()> = {
        let comparer = comparer.clone();
        Rc::new(move || schedule_preview(&comparer, &source, &choices))
    };

    // Sets the size of the preview; the bitmaps are made again when it differs from the last.
    let set_size: Rc<dyn Fn(i32, i32)> = {
        let (comparer, refresh) = (comparer.clone(), refresh.clone());
        Rc::new(move |width, height| {
            if comparer.size.get() == (width, height) {
                return;
            }
            comparer.size.set((width, height));
            comparer.area.set_content_width(width);
            comparer.area.set_content_height(height);
            refresh();
        })
    };

    let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
    column.append(&area);
    (column, refresh, set_size)
}

/// Prepares the before and after bitmaps shortly after the last change.
fn schedule_preview(comparer: &Rc<Comparer>, source: &PreviewSource, choices: &Shared) {
    use crate::ui::workspace::page_layout::renderer::image_processing::{preview_base, raster_to_surface};
    let generation = comparer.generation.get() + 1;
    comparer.generation.set(generation);
    let comparer = comparer.clone();
    let source = source.clone();
    let choices = choices.clone();
    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
        if comparer.generation.get() != generation {
            return;
        }
        let render = choices.borrow().to_render();
        // The whole image is fitted to the preview, so the screen is sized to match.
        let (width, height) = comparer.size.get();
        let fit = (f64::from(width) / source.frame_width).min(f64::from(height) / source.frame_height);
        let (scale, dpi) = (fit, fit * 72.0);
        let Some(base) = preview_base(&source, width, height, scale) else { return };
        *comparer.original.borrow_mut() = raster_to_surface(&base);
        if render.method == ImageRenderMethodV1::Normal {
            *comparer.rendered.borrow_mut() = comparer.original.borrow().clone();
            comparer.area.queue_draw();
            return;
        }
        // The right side waits for the new rendering and shows the original until then.
        *comparer.rendered.borrow_mut() = None;
        comparer.area.queue_draw();
        let method = render.method.clone();
        let handle = gtk::gio::spawn_blocking(move || crate::image_render::render(base, &method, dpi));
        gtk::glib::spawn_future_local(async move {
            let Ok(done) = handle.await else { return };
            if comparer.generation.get() != generation {
                return;
            }
            *comparer.rendered.borrow_mut() = raster_to_surface(&done);
            comparer.area.queue_draw();
        });
    });
}

fn draw_comparer(comparer: &Comparer, cr: &gtk::cairo::Context, width: f64, height: f64) {
    cr.set_source_rgb(0.16, 0.16, 0.16);
    let _ = cr.paint();
    let original = comparer.original.borrow();
    let rendered = comparer.rendered.borrow();
    if let Some(original) = original.as_ref() {
        let _ = cr.set_source_surface(original, 0.0, 0.0);
        let _ = cr.paint();
    }
    let divider = (comparer.split.get() * width).round();
    let _ = cr.save();
    cr.rectangle(divider, 0.0, width - divider, height);
    cr.clip();
    if let Some(surface) = rendered.as_ref().or(original.as_ref()) {
        let _ = cr.set_source_surface(surface, 0.0, 0.0);
        let _ = cr.paint();
    }
    let _ = cr.restore();

    // The wiper: a line with a round grip showing both directions, outlined to stand out on
    // light and dark images alike.
    for (width_px, shade) in [(4.0, 0.1), (2.0, 1.0)] {
        cr.set_source_rgb(shade, shade, shade);
        cr.set_line_width(width_px);
        cr.move_to(divider, 0.0);
        cr.line_to(divider, height);
        let _ = cr.stroke();
    }
    cr.arc(divider, height / 2.0, 14.0, 0.0, std::f64::consts::TAU);
    cr.set_source_rgb(1.0, 1.0, 1.0);
    let _ = cr.fill_preserve();
    cr.set_source_rgb(0.1, 0.1, 0.1);
    cr.set_line_width(2.0);
    let _ = cr.stroke();
    for direction in [-1.0, 1.0] {
        cr.move_to(divider + direction * 3.0, height / 2.0 - 5.0);
        cr.line_to(divider + direction * 8.0, height / 2.0);
        cr.line_to(divider + direction * 3.0, height / 2.0 + 5.0);
        cr.close_path();
        let _ = cr.fill();
    }
    draw_tag(cr, "Original", 8.0, 8.0, false, width);
    draw_tag(cr, if rendered.is_some() { "Rendered" } else { "Rendering..." }, width - 8.0, 8.0, true, width);
}

/// Draws a small label on a dark backing, left- or right-aligned at `x`.
fn draw_tag(cr: &gtk::cairo::Context, text: &str, x: f64, y: f64, align_right: bool, _width: f64) {
    cr.select_font_face("Sans", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold);
    cr.set_font_size(11.0);
    let Ok(extents) = cr.text_extents(text) else { return };
    let box_width = extents.width() + 12.0;
    let left = if align_right { x - box_width } else { x };
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.6);
    cr.rectangle(left, y, box_width, 20.0);
    let _ = cr.fill();
    cr.set_source_rgb(1.0, 1.0, 1.0);
    cr.move_to(left + 6.0, y + 14.0);
    let _ = cr.show_text(text);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the options list: the scrolled window with the dialog's starting height.
    fn find_scroller(widget: &gtk::Widget) -> Option<gtk::ScrolledWindow> {
        if let Some(scroller) = widget.downcast_ref::<gtk::ScrolledWindow>()
            && scroller.min_content_height() == 215
        {
            return Some(scroller.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = find_scroller(&current) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    #[test]
    fn the_preview_takes_half_of_a_change_in_height_until_it_reaches_its_limits() {
        // Opened as it is.
        assert_eq!(preview_size(0, 0), (PREVIEW_WIDTH, PREVIEW_HEIGHT));
        // Height is shared evenly; width goes to the preview.
        assert_eq!(preview_size(100, 100), (PREVIEW_WIDTH + 100, PREVIEW_HEIGHT + 50));
        // Stops at its largest, so the list takes the rest of the height.
        assert_eq!(preview_size(10_000, 10_000), PREVIEW_MAX);
        // Stops at its smallest when the window shrinks.
        assert_eq!(preview_size(-10_000, -10_000), PREVIEW_MIN);
        // The two directions are limited on their own.
        assert_eq!(preview_size(0, 10_000), (PREVIEW_WIDTH, PREVIEW_MAX.1));
    }

    fn settle() {
        let context = gtk::glib::MainContext::default();
        for _ in 0..40 {
            while context.iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// A taller window gives the list of options more height instead of leaving empty space.
    #[gtk::test]
    fn the_options_list_grows_with_the_window() {
        adw::init().unwrap();
        show_image_render_dialog(None, &ImageRenderV1::default(), None, Rc::new(|_| {}));
        settle();
        let window = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|window| window.downcast::<gtk::Window>().ok())
            .find(|window| window.title().as_deref() == Some("Rendering Method"))
            .expect("the dialog is open");
        let scroller = find_scroller(window.child().unwrap().upcast_ref()).expect("the options scroll");
        let before = scroller.height();
        assert!(before >= 215, "the list starts at its minimum height, not {before}");

        window.set_default_size(500, 900);
        window.set_size_request(500, 900);
        settle();
        let after = scroller.height();
        assert!(after > before + 200, "the list grew from {before} to {after}");
        window.destroy();
    }
}
