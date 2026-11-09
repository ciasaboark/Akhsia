//! Window for choosing how an image is rendered and the options of that method.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{
    DitherAlgorithmV1, DitherParamsV1, GrayscaleParamsV1, HalftoneParamsV1, HalftoneShapeV1,
    ImageRenderMethodV1, ImageRenderV1, NewsprintParamsV1,
};
use crate::ui::workspace::page_layout::common::color::{hex_from_rgba, new_color_button, rgba_from_hex};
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
    window.set_default_size(500, -1);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(20);
    content.set_margin_end(20);

    content.append(&caption("Rendering Method"));
    let method = gtk::DropDown::from_strings(&METHOD_NAMES);
    method.set_selected(choices.borrow().method);
    content.append(&method);

    let stack = gtk::Stack::new();
    stack.set_vhomogeneous(false);
    stack.add_named(&normal_page(), Some("0"));
    stack.add_named(&grayscale_page(&choices), Some("1"));
    stack.add_named(&dither_page(&choices), Some("2"));
    stack.add_named(&halftone_page(&choices), Some("3"));
    stack.add_named(&newsprint_page(&choices), Some("4"));
    stack.set_visible_child_name(&choices.borrow().method.to_string());
    // The options of a method can be long; they scroll so the preview below stays on screen.
    let options = gtk::ScrolledWindow::new();
    options.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    // A fixed height, so switching methods does not resize the window.
    options.set_min_content_height(215);
    options.set_max_content_height(215);
    options.set_child(Some(&stack));
    content.append(&options);

    let dpi_row = spin_row("Resolution (dpi)", 72.0, 1200.0, 10.0, f64::from(choices.borrow().dpi), {
        let choices = choices.clone();
        move |value| choices.borrow_mut().dpi = value as u32
    });
    dpi_row.set_visible(choices.borrow().method != 0);
    content.append(&dpi_row);

    {
        let choices = choices.clone();
        let stack = stack.clone();
        let dpi_row = dpi_row.clone();
        method.connect_selected_notify(move |dropdown| {
            let selected = dropdown.selected();
            choices.borrow_mut().method = selected;
            stack.set_visible_child_name(&selected.to_string());
            dpi_row.set_visible(selected != 0);
        });
    }

    if let Some(source) = preview {
        content.append(&caption("Preview"));
        let (comparer, refresh) = build_comparer(source, choices.clone());
        content.append(&comparer);
        *choices.on_change.borrow_mut() = Some(refresh.clone());
        refresh();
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

fn caption(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("caption");
    label
}

fn page() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, 10)
}

fn note(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class("dim-label");
    label
}

/// Builds a labelled number field.
fn spin_row(label: &str, min: f64, max: f64, step: f64, value: f64, on_change: impl Fn(f64) + 'static) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    row.append(&caption(label));
    let spin = gtk::SpinButton::with_range(min, max, step);
    spin.set_value(value);
    spin.connect_value_changed(move |spin| on_change(spin.value()));
    row.append(&spin);
    row
}

fn dropdown_row(label: &str, names: &[&str], selected: u32, on_change: impl Fn(u32) + 'static) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    row.append(&caption(label));
    let dropdown = gtk::DropDown::from_strings(names);
    dropdown.set_selected(selected);
    dropdown.connect_selected_notify(move |dropdown| on_change(dropdown.selected()));
    row.append(&dropdown);
    row
}

fn color_row(label: &str, value: &str, on_change: impl Fn(String) + 'static) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    row.append(&caption(label));
    let button = new_color_button(false);
    button.set_halign(gtk::Align::Start);
    button.set_rgba(&rgba_from_hex(value));
    button.connect_rgba_notify(move |button| on_change(hex_from_rgba(&button.rgba())));
    row.append(&button);
    row
}

fn normal_page() -> gtk::Box {
    let page = page();
    page.append(&note(
        "The image is placed as it is. In a PDF or print, an image much larger than its frame is \
         reduced first, to twice the 300 dpi that the frame needs, so the file stays small.",
    ));
    page
}

fn grayscale_page(choices: &Shared) -> gtk::Box {
    let page = page();
    page.append(&note("Removes color. Fewer gray levels give a flatter, more posterized look."));
    let choices = choices.clone();
    let levels = f64::from(choices.borrow().grayscale.levels);
    page.append(&spin_row("Gray levels", 2.0, 256.0, 1.0, levels, move |value| {
        choices.borrow_mut().grayscale.levels = value as u16;
    }));
    page
}

fn dither_page(choices: &Shared) -> gtk::Box {
    let page = page();
    page.append(&note("Shows shades with a pattern of dots in a few colors. Good for printers that only print solid ink."));
    let algorithms = ["Floyd-Steinberg", "Atkinson", "Ordered"];
    let selected = match choices.borrow().dither.algorithm {
        DitherAlgorithmV1::FloydSteinberg => 0,
        DitherAlgorithmV1::Atkinson => 1,
        DitherAlgorithmV1::Ordered => 2,
    };
    page.append(&dropdown_row("Algorithm", &algorithms, selected, {
        let choices = choices.clone();
        move |index| {
            choices.borrow_mut().dither.algorithm = match index {
                1 => DitherAlgorithmV1::Atkinson,
                2 => DitherAlgorithmV1::Ordered,
                _ => DitherAlgorithmV1::FloydSteinberg,
            };
        }
    }));
    let color = gtk::CheckButton::with_label("Use color");
    color.set_active(choices.borrow().dither.color);
    page.append(&color);
    let palette = spin_row("Palette colors", 2.0, 64.0, 1.0, f64::from(choices.borrow().dither.palette_colors), {
        let choices = choices.clone();
        move |value| choices.borrow_mut().dither.palette_colors = value as u16
    });
    palette.set_sensitive(choices.borrow().dither.color);
    page.append(&palette);
    {
        let choices = choices.clone();
        let palette = palette.clone();
        color.connect_toggled(move |button| {
            choices.borrow_mut().dither.color = button.is_active();
            palette.set_sensitive(button.is_active());
        });
    }
    page
}

fn halftone_page(choices: &Shared) -> gtk::Box {
    let page = page();
    page.append(&note("Prints one ink as dots whose size follows the tone, like a newspaper photo in black and white."));
    let params = choices.borrow().halftone.clone();
    page.append(&spin_row("Screen frequency (lines per inch)", 20.0, 200.0, 5.0, params.lpi, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().halftone.lpi = value
    }));
    page.append(&spin_row("Screen angle (degrees)", 0.0, 90.0, 5.0, params.angle_degrees, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().halftone.angle_degrees = value
    }));
    let selected = match params.shape {
        HalftoneShapeV1::Round => 0,
        HalftoneShapeV1::Square => 1,
        HalftoneShapeV1::Line => 2,
    };
    page.append(&dropdown_row("Dot shape", &["Round", "Square", "Line"], selected, {
        let choices = choices.clone();
        move |index| {
            choices.borrow_mut().halftone.shape = match index {
                1 => HalftoneShapeV1::Square,
                2 => HalftoneShapeV1::Line,
                _ => HalftoneShapeV1::Round,
            };
        }
    }));
    page.append(&color_row("Ink color", &params.ink_color, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().halftone.ink_color = value
    }));
    page
}

fn newsprint_page(choices: &Shared) -> gtk::Box {
    let page = page();
    page.append(&note("A coarse, slightly uneven print on newsprint paper, in color or in black and white."));
    let params = choices.borrow().newsprint.clone();
    let color = gtk::CheckButton::with_label("Print in color (cyan, magenta, yellow and black)");
    color.set_active(params.color);
    page.append(&color);
    page.append(&spin_row("Screen frequency (lines per inch)", 30.0, 150.0, 5.0, params.lpi, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().newsprint.lpi = value
    }));
    page.append(&spin_row("Dot gain (%)", 0.0, 60.0, 5.0, params.dot_gain_percent, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().newsprint.dot_gain_percent = value
    }));
    let misregistration = spin_row("Plate misalignment (%)", 0.0, 100.0, 5.0, params.misregistration_percent, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().newsprint.misregistration_percent = value
    });
    misregistration.set_sensitive(params.color);
    page.append(&misregistration);
    page.append(&color_row("Paper color", &params.paper_tone, {
        let choices = choices.clone();
        move |value| choices.borrow_mut().newsprint.paper_tone = value
    }));
    {
        let choices = choices.clone();
        let misregistration = misregistration.clone();
        color.connect_toggled(move |button| {
            choices.borrow_mut().newsprint.color = button.is_active();
            misregistration.set_sensitive(button.is_active());
        });
    }
    page
}

const PREVIEW_WIDTH: i32 = 460;
const PREVIEW_HEIGHT: i32 = 210;

/// What the comparer shows: the original and the rendered bitmap, and where the wiper is.
struct Comparer {
    original: RefCell<Option<gtk::cairo::ImageSurface>>,
    rendered: RefCell<Option<gtk::cairo::ImageSurface>>,
    /// Share of the width, from the left, that shows the original.
    split: std::cell::Cell<f64>,
    /// Show the image at its printed size instead of fitted to the preview.
    actual_size: std::cell::Cell<bool>,
    /// Counts changes, so only the newest request is shown.
    generation: std::cell::Cell<u64>,
    area: gtk::DrawingArea,
}

/// Builds the before and after view with a wiper; the second value redraws it after a change.
fn build_comparer(source: PreviewSource, choices: Shared) -> (gtk::Box, Rc<dyn Fn()>) {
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
        actual_size: Cell::new(false),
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
            comparer.split.set((x / f64::from(PREVIEW_WIDTH)).clamp(0.0, 1.0));
            comparer.area.queue_draw();
        });
    }
    {
        let comparer = comparer.clone();
        drag.connect_drag_update(move |gesture, offset_x, _| {
            if let Some((start_x, _)) = gesture.start_point() {
                comparer.split.set(((start_x + offset_x) / f64::from(PREVIEW_WIDTH)).clamp(0.0, 1.0));
                comparer.area.queue_draw();
            }
        });
    }
    area.add_controller(drag);

    let refresh: Rc<dyn Fn()> = {
        let comparer = comparer.clone();
        Rc::new(move || schedule_preview(&comparer, &source, &choices))
    };

    let fit = gtk::ToggleButton::with_label("Fit");
    let actual = gtk::ToggleButton::with_label("Actual size");
    actual.set_group(Some(&fit));
    fit.set_active(true);
    {
        let comparer = comparer.clone();
        let refresh = refresh.clone();
        actual.connect_toggled(move |button| {
            comparer.actual_size.set(button.is_active());
            refresh();
        });
    }
    let modes = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    modes.add_css_class("linked");
    modes.set_halign(gtk::Align::Center);
    modes.append(&fit);
    modes.append(&actual);
    let hint = gtk::Label::new(Some("Fit shows the whole image. Actual size shows the printed dots."));
    hint.add_css_class("dim-label");

    let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
    column.append(&area);
    column.append(&modes);
    column.append(&hint);
    (column, refresh)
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
        let (scale, dpi) = if comparer.actual_size.get() {
            (f64::from(render.dpi) / 72.0, f64::from(render.dpi))
        } else {
            let fit = (f64::from(PREVIEW_WIDTH) / source.frame_width).min(f64::from(PREVIEW_HEIGHT) / source.frame_height);
            (fit, fit * 72.0)
        };
        let Some(base) = preview_base(&source, PREVIEW_WIDTH, PREVIEW_HEIGHT, scale) else { return };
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
