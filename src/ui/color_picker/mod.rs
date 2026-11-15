//! The color picker dialog that replaces GTK's color chooser.
//!
//! Its header is Cancel, the title and Select. Under it are three tabs: Saved (the colors the user
//! saved and the ones used recently), Standard (a fixed palette) and Custom (an editor with a
//! saturation/brightness square, hue and opacity strips, and number fields in RGBA, HSLA or
//! HSVA). On the right a large swatch shows the current color and its hex code, and on the Custom
//! tab a button saves it. Nothing in it scrolls.

mod eyedropper;
#[cfg(test)]
mod harness;
mod model;
#[cfg(test)]
mod screenshot;
mod store;
mod widgets;

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use relm4::adw;
use relm4::adw::prelude::AnimationExt;
use relm4::gtk::{self, gdk, prelude::*};

use crate::ui::blueprint::color_setting_row::draw_swatch;
use model::{
    ColorSpace, Hsva, RECENT_CAPACITY, SAVED_CAPACITY, STANDARD_COLUMNS, full_hex, hsl_to_hsv, hsv_to_hsl,
    parse_hex, standard_palette,
};
use crate::app_settings::{ColorPickerTab, ColorSettings};
pub(crate) use store::install;
use widgets::{CHIP_HEIGHT, CHIP_WIDTH, ColorPlane, ColorStrip, PlaneMode, StripKind, SwatchButton, placeholder_swatch};

/// The size of the star in the Save color button.
const ICON_SIZE: i32 = 16;
/// The size of the large swatch that shows the current color.
const PREVIEW_WIDTH: i32 = 170;
const PREVIEW_HEIGHT: i32 = 120;

/// Opens the color picker over `parent`.
///
/// With a `initial` color the dialog opens on the Custom tab showing it, in RGBA. Without one it
/// opens on the tab used last, and Select stays disabled until a color is picked. `on_selected`
/// runs with the color when Select is pressed; nothing runs when the dialog is cancelled. Without
/// `allow_alpha` the color is always opaque.
pub(crate) fn choose_color(
    parent: Option<&gtk::Window>,
    title: &str,
    initial: Option<&gdk::RGBA>,
    allow_alpha: bool,
    on_selected: impl FnOnce(gdk::RGBA) + 'static,
) {
    let start = initial.map(|color| {
        Hsva::from_rgba(
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
            if allow_alpha { f64::from(color.alpha()) } else { 1.0 },
        )
    });
    let picker = Picker::build(parent, title, start, allow_alpha, Box::new(on_selected));
    picker.window.present();
}

struct Picker {
    window: gtk::Window,
    color: Cell<Hsva>,
    space: Cell<ColorSpace>,
    allow_alpha: bool,
    /// Set while the controls are being brought in line with the color, so that does not count as
    /// the user editing them.
    updating: Cell<bool>,
    /// Set while a drag in the square is being applied, so the square keeps the marker where the
    /// pointer put it instead of moving it to where the color maps (they differ at the edges).
    keep_plane: Cell<bool>,
    memory: RefCell<ColorSettings>,
    on_selected: RefCell<Option<Box<dyn FnOnce(gdk::RGBA)>>>,
    /// Whether there is a color to select: the one the dialog started with, or one picked since.
    picked: Cell<bool>,
    select_button: gtk::Button,
    /// Keeps the picker alive while its window is open. The controls only hold weak references
    /// to it, so without this it would be gone as soon as the dialog opened.
    keep_alive: RefCell<Option<Rc<Picker>>>,

    plane: ColorPlane,
    hue: ColorStrip,
    alpha: ColorStrip,
    channel_labels: [gtk::Label; 3],
    channel_units: [gtk::Label; 3],
    channel_spins: [gtk::SpinButton; 3],
    alpha_spin: gtk::SpinButton,
    space_dropdown: gtk::DropDown,
    preview: gtk::DrawingArea,
    hex_label: gtk::Label,
    save_button: gtk::Button,
    /// The star in the Save color button, which animates when a color is saved.
    save_icon: gtk::Image,
    save_animation: RefCell<Option<adw::TimedAnimation>>,

    stack: gtk::Stack,
    tabs: [gtk::ToggleButton; 3],
    saved_grid: gtk::Box,
    recent_grid: gtk::Box,
    standard_swatches: RefCell<Vec<(String, SwatchButton)>>,
    saved_swatches: RefCell<Vec<(String, SwatchButton)>>,
    recent_swatches: RefCell<Vec<(String, SwatchButton)>>,
}

const TAB_ORDER: [ColorPickerTab; 3] = [ColorPickerTab::Saved, ColorPickerTab::Standard, ColorPickerTab::Custom];

fn tab_name(tab: ColorPickerTab) -> &'static str {
    match tab {
        ColorPickerTab::Saved => "saved",
        ColorPickerTab::Standard => "standard",
        ColorPickerTab::Custom => "custom",
    }
}

fn tab_button(label: &str, icon: &str) -> gtk::ToggleButton {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.append(&gtk::Image::from_icon_name(icon));
    content.append(&gtk::Label::new(Some(label)));
    let button = gtk::ToggleButton::new();
    button.set_child(Some(&content));
    button
}

/// What the square shows for a color space: lightness for HSLA, value for the others.
fn plane_mode(space: ColorSpace) -> PlaneMode {
    match space {
        ColorSpace::Hsla => PlaneMode::Hsl,
        ColorSpace::Rgba | ColorSpace::Hsva => PlaneMode::Hsv,
    }
}

fn rgba_of(color: Hsva) -> gdk::RGBA {
    let (r, g, b) = color.rgb();
    gdk::RGBA::new(r as f32, g as f32, b as f32, color.a as f32)
}

fn heading(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("heading");
    label.set_xalign(0.0);
    label
}

fn spin(max: f64, digits: u32, step: f64) -> gtk::SpinButton {
    let spin = gtk::SpinButton::with_range(0.0, max, step);
    spin.set_digits(digits);
    spin.set_numeric(true);
    spin.set_width_chars(5);
    spin
}

impl Picker {
    fn build(
        parent: Option<&gtk::Window>,
        title: &str,
        start: Option<Hsva>,
        allow_alpha: bool,
        on_selected: Box<dyn FnOnce(gdk::RGBA)>,
    ) -> Rc<Self> {
        let memory = store::load();
        // A color to show opens on the Custom tab. Without one, the tab used last.
        let start_tab = if start.is_some() { ColorPickerTab::Custom } else { memory.start_tab() };
        let window = gtk::Window::new();
        window.set_title(Some(title));
        window.set_modal(true);
        window.set_transient_for(parent);
        window.set_resizable(false);

        // The header is the usual Cancel, title, Select.
        let header = gtk::HeaderBar::new();
        header.set_show_title_buttons(false);
        let cancel = gtk::Button::with_label("Cancel");
        let select = gtk::Button::with_label("Select");
        select.add_css_class("suggested-action");
        // There is nothing to select until a color is picked, unless the dialog started with one.
        select.set_sensitive(start.is_some());
        header.pack_start(&cancel);
        header.pack_end(&select);
        let title_label = gtk::Label::new(Some(title));
        title_label.add_css_class("title");
        header.set_title_widget(Some(&title_label));
        window.set_titlebar(Some(&header));
        window.set_default_widget(Some(&select));

        // The tabs, and the eyedropper pushed to the right end of the same row.
        let tabs = [
            tab_button("Saved", "starred-symbolic"),
            tab_button("Standard", "view-grid-symbolic"),
            tab_button("Custom", "document-edit-symbolic"),
        ];
        tabs[1].set_group(Some(&tabs[0]));
        tabs[2].set_group(Some(&tabs[0]));
        let tab_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let linked = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        linked.add_css_class("linked");
        for tab in &tabs {
            linked.append(tab);
        }
        tab_row.append(&linked);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        tab_row.append(&spacer);
        let eyedropper = gtk::Button::from_icon_name("color-select-symbolic");
        eyedropper.add_css_class("flat");
        eyedropper.set_tooltip_text(Some("Pick a color from the screen"));
        eyedropper.update_property(&[gtk::accessible::Property::Label("Pick a color from the screen")]);
        eyedropper.set_visible(eyedropper::AVAILABLE);
        tab_row.append(&eyedropper);

        // Custom tab widgets. Their change handlers are connected once the picker exists.
        let plane = ColorPlane::new();
        let hue = ColorStrip::new(StripKind::Hue);
        let alpha = ColorStrip::new(StripKind::Alpha);
        let channel_labels = [gtk::Label::new(None), gtk::Label::new(None), gtk::Label::new(None)];
        let channel_units = [gtk::Label::new(None), gtk::Label::new(None), gtk::Label::new(None)];
        let channel_spins = [spin(255.0, 0, 1.0), spin(255.0, 0, 1.0), spin(255.0, 0, 1.0)];
        let alpha_spin = spin(1.0, 2, 0.01);
        let space_dropdown = gtk::DropDown::from_strings(&ColorSpace::ALL.map(ColorSpace::name));

        let preview = gtk::DrawingArea::new();
        preview.set_content_width(PREVIEW_WIDTH);
        preview.set_content_height(PREVIEW_HEIGHT);
        let hex_label = gtk::Label::new(None);
        hex_label.add_css_class("title-4");
        hex_label.set_selectable(true);
        hex_label.set_xalign(0.0);
        let save_button = gtk::Button::new();
        let save_content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        save_content.set_halign(gtk::Align::Center);
        let save_icon = gtk::Image::from_icon_name("non-starred-symbolic");
        save_icon.set_pixel_size(ICON_SIZE);
        save_content.append(&save_icon);
        save_content.append(&gtk::Label::new(Some("Save color")));
        save_button.set_child(Some(&save_content));
        save_button.set_tooltip_text(Some("Add this color to the saved colors"));

        let stack = gtk::Stack::new();
        let saved_grid = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let recent_grid = gtk::Box::new(gtk::Orientation::Vertical, 0);

        let picker = Rc::new(Self {
            window: window.clone(),
            color: Cell::new(start.unwrap_or(Hsva { h: 0.0, s: 0.0, v: 1.0, a: 1.0 })),
            space: Cell::new(ColorSpace::Rgba),
            allow_alpha,
            updating: Cell::new(false),
            keep_plane: Cell::new(false),
            memory: RefCell::new(memory),
            on_selected: RefCell::new(Some(on_selected)),
            picked: Cell::new(start.is_some()),
            select_button: select.clone(),
            keep_alive: RefCell::new(None),
            plane,
            hue,
            alpha,
            channel_labels,
            channel_units,
            channel_spins,
            alpha_spin,
            space_dropdown,
            preview,
            hex_label,
            save_button,
            save_icon,
            save_animation: RefCell::new(None),
            stack,
            tabs,
            saved_grid,
            recent_grid,
            standard_swatches: RefCell::new(Vec::new()),
            saved_swatches: RefCell::new(Vec::new()),
            recent_swatches: RefCell::new(Vec::new()),
        });

        // The pages.
        picker.stack.add_named(&picker.build_saved_page(), Some("saved"));
        picker.stack.add_named(&picker.build_standard_page(), Some("standard"));
        picker.stack.add_named(&picker.build_custom_page(), Some("custom"));

        let body = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        picker.stack.set_hexpand(true);
        body.append(&picker.stack);
        body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        body.append(&picker.build_preview_panel());

        let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
        content.set_margin_top(14);
        content.set_margin_bottom(16);
        content.set_margin_start(16);
        content.set_margin_end(16);
        content.append(&tab_row);
        content.append(&body);
        window.set_child(Some(&content));

        // The tab is chosen before the handlers exist, so opening is not recorded as a choice.
        picker.tabs[TAB_ORDER.iter().position(|tab| *tab == start_tab).unwrap_or(1)].set_active(true);
        picker.show_tab(start_tab, false);
        picker.wire(&cancel, &select, &eyedropper);
        picker.rebuild_saved();
        picker.rebuild_recent();
        picker.configure_space();
        picker.refresh();

        // The controls hold only weak references to the picker, so it is kept here until the
        // window closes.
        *picker.keep_alive.borrow_mut() = Some(picker.clone());
        {
            let picker = picker.weak();
            window.connect_close_request(move |_| {
                if let Some(picker) = picker.upgrade() {
                    picker.keep_alive.borrow_mut().take();
                }
                gtk::glib::Propagation::Proceed
            });
        }
        picker
    }

    fn weak(self: &Rc<Self>) -> Weak<Self> {
        Rc::downgrade(self)
    }

    // --- Pages ---

    fn build_saved_page(&self) -> gtk::Box {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
        page.set_valign(gtk::Align::Start);
        page.append(&heading("Saved colors"));
        page.append(&self.saved_grid);
        page.append(&heading("Recent colors"));
        page.append(&self.recent_grid);
        page
    }

    fn build_standard_page(self: &Rc<Self>) -> gtk::Box {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
        page.set_valign(gtk::Align::Start);
        page.append(&heading("Standard colors"));
        let grid = gtk::Grid::new();
        grid.set_column_spacing(4);
        grid.set_row_spacing(4);
        // The columns share the page's width, so no room is left over beside the swatches.
        grid.set_column_homogeneous(true);
        grid.set_hexpand(true);
        for (index, hex) in standard_palette().into_iter().enumerate() {
            let Some(color) = parse_hex(&hex) else {
                continue;
            };
            let swatch = SwatchButton::new(&rgba_of(color), &hex, CHIP_WIDTH, CHIP_HEIGHT).stretch();
            grid.attach(swatch.widget(), (index % STANDARD_COLUMNS) as i32, (index / STANDARD_COLUMNS) as i32, 1, 1);
            let picker = self.weak();
            swatch.connect_clicked(move || {
                if let Some(picker) = picker.upgrade() {
                    picker.pick(color);
                }
            });
            self.standard_swatches.borrow_mut().push((full_hex(color), swatch));
        }
        page.append(&grid);
        page
    }

    fn build_custom_page(&self) -> gtk::Grid {
        let grid = gtk::Grid::new();
        grid.set_column_spacing(12);
        grid.set_row_spacing(10);
        grid.set_valign(gtk::Align::Start);
        grid.attach(&self.plane.area, 0, 0, 1, 1);
        grid.attach(&self.hue.area, 1, 0, 1, 1);
        if self.allow_alpha {
            grid.attach(&self.alpha.area, 0, 1, 1, 1);
        }

        let fields = gtk::Grid::new();
        fields.set_column_spacing(6);
        fields.set_row_spacing(6);
        fields.attach(&self.space_dropdown, 0, 0, 3, 1);
        for index in 0..3 {
            let label = &self.channel_labels[index];
            label.set_xalign(0.0);
            fields.attach(label, 0, index as i32 + 1, 1, 1);
            fields.attach(&self.channel_spins[index], 1, index as i32 + 1, 1, 1);
            self.channel_units[index].add_css_class("dim-label");
            fields.attach(&self.channel_units[index], 2, index as i32 + 1, 1, 1);
        }
        if self.allow_alpha {
            let label = gtk::Label::new(Some("A"));
            label.set_xalign(0.0);
            fields.attach(&label, 0, 4, 1, 1);
            fields.attach(&self.alpha_spin, 1, 4, 1, 1);
        }
        grid.attach(&fields, 2, 0, 1, 2);
        grid
    }

    /// The large swatch with its hex code, and under them the button that saves the color.
    fn build_preview_panel(&self) -> gtk::Box {
        let panel = gtk::Box::new(gtk::Orientation::Vertical, 8);
        panel.set_vexpand(true);
        panel.set_width_request(PREVIEW_WIDTH);
        panel.append(&self.preview);
        // The hex code is centered under the swatch.
        self.hex_label.set_halign(gtk::Align::Center);
        self.hex_label.set_xalign(0.5);
        panel.append(&self.hex_label);
        let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        spacer.set_vexpand(true);
        panel.append(&spacer);
        // The button sits at the bottom of the panel.
        self.save_button.set_valign(gtk::Align::End);
        panel.append(&self.save_button);
        panel
    }

    // --- Wiring ---

    fn wire(self: &Rc<Self>, cancel: &gtk::Button, select: &gtk::Button, eyedropper: &gtk::Button) {
        // The preview draws the current color over the checkerboard.
        {
            let picker = self.weak();
            self.preview.set_draw_func(move |_, cr, width, height| {
                if let Some(picker) = picker.upgrade() {
                    // Until a color is picked there is none to show, which looks like a cleared one.
                    let color = picker.picked.get().then(|| rgba_of(picker.color.get()));
                    draw_swatch(cr, f64::from(width), f64::from(height), color.as_ref());
                }
            });
        }

        // The square, the strips and the number fields each change the one color.
        {
            let picker = self.weak();
            self.plane.connect_changed(move |across, up| {
                if let Some(picker) = picker.upgrade() {
                    picker.edit_from_plane(across, up);
                }
            });
        }
        {
            let picker = self.weak();
            self.hue.connect_changed(move |fraction| {
                if let Some(picker) = picker.upgrade() {
                    picker.edit(|color| Hsva { h: (fraction * 360.0).min(359.999), ..color });
                }
            });
        }
        {
            let picker = self.weak();
            self.alpha.connect_changed(move |fraction| {
                if let Some(picker) = picker.upgrade() {
                    picker.edit(|color| Hsva { a: fraction, ..color });
                }
            });
        }
        for spin in self.channel_spins.iter().chain(std::iter::once(&self.alpha_spin)) {
            let picker = self.weak();
            spin.connect_value_changed(move |_| {
                if let Some(picker) = picker.upgrade() {
                    picker.fields_edited();
                }
            });
        }
        {
            let picker = self.weak();
            self.space_dropdown.connect_selected_notify(move |dropdown| {
                if let Some(picker) = picker.upgrade() {
                    let space = ColorSpace::ALL[(dropdown.selected() as usize).min(2)];
                    picker.space.set(space);
                    picker.plane.set_mode(plane_mode(space));
                    picker.configure_space();
                    picker.refresh();
                    // Recorded for later; the dialog does not open in this space yet.
                    let mut memory = picker.memory.borrow_mut();
                    memory.last_colorspace = Some(space.setting());
                    store::save(&memory);
                }
            });
        }

        // Tabs.
        for (index, tab) in self.tabs.iter().enumerate() {
            let picker = self.weak();
            tab.connect_toggled(move |tab| {
                if let (true, Some(picker)) = (tab.is_active(), picker.upgrade()) {
                    picker.show_tab(TAB_ORDER[index], true);
                }
            });
        }

        // Eyedropper: the picked color is shown on the Custom tab.
        {
            let picker = self.weak();
            eyedropper.connect_clicked(move |_| {
                let picker = picker.clone();
                eyedropper::pick_screen_color(move |(r, g, b)| {
                    if let Some(picker) = picker.upgrade() {
                        let alpha = picker.color.get().a;
                        picker.tabs[2].set_active(true);
                        picker.pick(Hsva::from_rgba(r, g, b, alpha));
                    }
                });
            });
        }

        // Save color: adds the color to the front of the saved colors.
        {
            let picker = self.weak();
            self.save_button.connect_clicked(move |_| {
                if let Some(picker) = picker.upgrade() {
                    let hex = full_hex(picker.color.get());
                    let already_saved;
                    {
                        let mut memory = picker.memory.borrow_mut();
                        already_saved = memory.saved.iter().any(|entry| entry.color == hex);
                        memory.save_color(&hex);
                        store::save(&memory);
                    }
                    picker.rebuild_saved();
                    picker.update_rings();
                    picker.play_saved_feedback(already_saved);
                }
            });
        }

        // Cancel, Select and Escape.
        {
            let window = self.window.clone();
            cancel.connect_clicked(move |_| window.close());
        }
        {
            let picker = self.weak();
            select.connect_clicked(move |_| {
                if let Some(picker) = picker.upgrade() {
                    picker.select();
                }
            });
        }
        {
            let window = self.window.clone();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    window.close();
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
            self.window.add_controller(keys);
        }
    }

    /// Applies an edit from the square, a strip or a field.
    fn edit(&self, change: impl FnOnce(Hsva) -> Hsva) {
        if self.updating.get() {
            return;
        }
        self.pick(change(self.color.get()));
    }

    /// Shows that Save color did something: the star in the button fills in, turns the accent
    /// color and swells once, then goes back to how it was. A color that was already saved only
    /// gets a smaller, shorter swell, with no fill.
    fn play_saved_feedback(&self, already_saved: bool) {
        let icon = self.save_icon.clone();
        if let Some(previous) = self.save_animation.borrow_mut().take() {
            // Finishing it puts the icon back, so the new run starts from rest.
            previous.skip();
        }
        let (swell, duration) = if already_saved { (1.5, 350) } else { (3.0, 600) };
        let target = adw::CallbackAnimationTarget::new({
            let icon = icon.clone();
            move |progress| {
                let swelling = (progress * std::f64::consts::PI).sin();
                icon.set_pixel_size(ICON_SIZE + (swell * swelling).round() as i32);
                let active = progress > 0.05 && progress < 0.8;
                let filled = active && !already_saved;
                icon.set_icon_name(Some(if filled { "starred-symbolic" } else { "non-starred-symbolic" }));
                if active {
                    icon.add_css_class("accent");
                } else {
                    icon.remove_css_class("accent");
                }
            }
        });
        let animation = adw::TimedAnimation::new(&icon, 0.0, 1.0, duration, target);
        animation.set_easing(adw::Easing::Linear);
        animation.connect_done(move |_| {
            icon.set_pixel_size(ICON_SIZE);
            icon.set_icon_name(Some("non-starred-symbolic"));
            icon.remove_css_class("accent");
        });
        animation.play();
        *self.save_animation.borrow_mut() = Some(animation);
    }

    /// Applies a position in the square. Its axes are saturation and value, or in HSLA saturation
    /// and lightness.
    fn edit_from_plane(&self, across: f64, up: f64) {
        if self.updating.get() {
            return;
        }
        let color = self.color.get();
        let changed = match self.space.get() {
            ColorSpace::Hsla => {
                let (h, s, v) = hsl_to_hsv(color.h, across, up);
                Hsva { h, s, v, a: color.a }
            }
            ColorSpace::Rgba | ColorSpace::Hsva => Hsva { s: across, v: up, ..color },
        };
        self.keep_plane.set(true);
        self.pick(changed);
        self.keep_plane.set(false);
    }

    /// Takes a color the user chose, which is what makes Select available.
    fn pick(&self, color: Hsva) {
        self.color.set(color);
        self.picked.set(true);
        self.select_button.set_sensitive(true);
        self.refresh();
    }

    fn fields_edited(&self) {
        if self.updating.get() {
            return;
        }
        let fields = [
            self.channel_spins[0].value(),
            self.channel_spins[1].value(),
            self.channel_spins[2].value(),
        ];
        let mut color = self.space.get().color_from_fields(fields, self.color.get());
        if self.allow_alpha {
            color.a = self.alpha_spin.value().clamp(0.0, 1.0);
        }
        self.pick(color);
    }

    fn show_tab(&self, tab: ColorPickerTab, remember: bool) {
        self.stack.set_visible_child_name(tab_name(tab));
        self.save_button.set_visible(tab == ColorPickerTab::Custom);
        if remember {
            let mut memory = self.memory.borrow_mut();
            memory.last_tab = Some(tab);
            store::save(&memory);
        }
    }

    /// Records the color as a recent one, hands it to the caller and closes.
    fn select(&self) {
        if !self.picked.get() {
            return;
        }
        let color = self.color.get();
        {
            let mut memory = self.memory.borrow_mut();
            memory.use_color(&full_hex(color));
            store::save(&memory);
        }
        if let Some(on_selected) = self.on_selected.borrow_mut().take() {
            on_selected(rgba_of(color));
        }
        self.window.close();
    }

    // --- Showing the color ---

    /// Names and ranges the number fields for the color space in use.
    fn configure_space(&self) {
        let space = self.space.get();
        self.updating.set(true);
        for index in 0..3 {
            self.channel_labels[index].set_text(space.channel_names()[index]);
            self.channel_units[index].set_text(space.channel_units()[index]);
            self.channel_spins[index].set_range(0.0, space.channel_maxima()[index]);
        }
        self.updating.set(false);
    }

    /// Brings every control in line with the color.
    fn refresh(&self) {
        let color = self.color.get();
        self.updating.set(true);
        if !self.keep_plane.get() {
            let (across, up) = match self.space.get() {
                ColorSpace::Hsla => {
                    let (_, saturation, lightness) = hsv_to_hsl(color.h, color.s, color.v);
                    (saturation, lightness)
                }
                ColorSpace::Rgba | ColorSpace::Hsva => (color.s, color.v),
            };
            self.plane.set(color.h, across, up);
        }
        self.hue.set(color.h / 360.0);
        self.alpha.set(color.a);
        self.alpha.set_base(color.rgb());
        for (spin, value) in self.channel_spins.iter().zip(self.space.get().fields(color)) {
            spin.set_value(value);
        }
        self.alpha_spin.set_value((color.a * 100.0).round() / 100.0);
        self.preview.queue_draw();
        if self.picked.get() {
            self.hex_label.set_text(&color.hex(self.allow_alpha).to_uppercase());
        } else {
            self.hex_label.set_text("No color");
        }
        self.save_button.set_sensitive(self.picked.get());
        self.updating.set(false);
        self.update_rings();
    }

    /// Rings the swatch that matches the current color, if one has been picked.
    fn update_rings(&self) {
        let current = self.picked.get().then(|| full_hex(self.color.get()));
        for swatches in [&self.standard_swatches, &self.saved_swatches, &self.recent_swatches] {
            for (hex, swatch) in swatches.borrow().iter() {
                swatch.set_selected(current.as_deref() == Some(hex.as_str()));
            }
        }
    }

    // --- The saved and recent lists ---

    fn rebuild_saved(self: &Rc<Self>) {
        let colors: Vec<String> = self.memory.borrow().saved.iter().map(|entry| entry.color.clone()).collect();
        self.fill_list(&self.saved_grid, &self.saved_swatches, &colors, SAVED_CAPACITY);
    }

    fn rebuild_recent(self: &Rc<Self>) {
        let colors: Vec<String> = self.memory.borrow().recent.iter().map(|entry| entry.color.clone()).collect();
        self.fill_list(&self.recent_grid, &self.recent_swatches, &colors, RECENT_CAPACITY);
    }

    /// Replaces a list's swatches with one per color, as many to a row as the standard palette
    /// has, in chips of the same size. Every place the list can hold is drawn, the empty ones as
    /// faint chips, so a color is always in the same spot.
    fn fill_list(
        self: &Rc<Self>,
        container: &gtk::Box,
        swatches: &RefCell<Vec<(String, SwatchButton)>>,
        colors: &[String],
        places: usize,
    ) {
        while let Some(child) = container.first_child() {
            container.remove(&child);
        }
        swatches.borrow_mut().clear();
        let grid = gtk::Grid::new();
        grid.set_column_spacing(4);
        grid.set_row_spacing(4);
        grid.set_column_homogeneous(true);
        grid.set_hexpand(true);
        let mut colors = colors.iter().filter_map(|hex| parse_hex(hex));
        for index in 0..places {
            let (column, row) = ((index % STANDARD_COLUMNS) as i32, (index / STANDARD_COLUMNS) as i32);
            let Some(mut color) = colors.next() else {
                grid.attach(&placeholder_swatch(), column, row, 1, 1);
                continue;
            };
            if !self.allow_alpha {
                color.a = 1.0;
            }
            let swatch =
                SwatchButton::new(&rgba_of(color), &color.hex(self.allow_alpha), CHIP_WIDTH, CHIP_HEIGHT).stretch();
            grid.attach(swatch.widget(), column, row, 1, 1);
            let picker = self.weak();
            swatch.connect_clicked(move || {
                if let Some(picker) = picker.upgrade() {
                    picker.pick(color);
                }
            });
            swatches.borrow_mut().push((full_hex(color), swatch));
        }
        container.append(&grid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relm4::gtk::glib;

    /// Lets the main loop run, as it does while a dialog is open.
    fn pump() {
        let context = glib::MainContext::default();
        for _ in 0..50 {
            while context.iteration(false) {}
        }
    }

    /// Opens the dialog the way a color row does, and lets go of the picker as `choose_color`
    /// does when it returns. Only the widgets are kept, to drive them like a user.
    fn open(start: Option<Hsva>, allow_alpha: bool) -> Opened {
        store::install(ColorSettings::default(), |_| {});
        let picker = Picker::build(None, "Test", start, allow_alpha, Box::new(|_| {}));
        let opened = Opened {
            window: picker.window.clone(),
            tabs: picker.tabs.clone(),
            stack: picker.stack.clone(),
            select: picker.select_button.clone(),
            save: picker.save_button.clone(),
            hex: picker.hex_label.clone(),
            standard: picker.standard_swatches.borrow().iter().map(|(_, swatch)| swatch.clone()).collect(),
            spins: picker.channel_spins.clone(),
            dropdown: picker.space_dropdown.clone(),
        };
        drop(picker);
        pump();
        opened
    }

    struct Opened {
        window: gtk::Window,
        tabs: [gtk::ToggleButton; 3],
        stack: gtk::Stack,
        select: gtk::Button,
        save: gtk::Button,
        hex: gtk::Label,
        standard: Vec<SwatchButton>,
        spins: [gtk::SpinButton; 3],
        dropdown: gtk::DropDown,
    }

    #[gtk::test]
    fn the_tabs_switch_after_the_dialog_has_opened() {
        let dialog = open(None, false);
        assert_eq!(dialog.stack.visible_child_name().as_deref(), Some("standard"), "no tab was recorded");
        dialog.tabs[0].set_active(true);
        assert_eq!(dialog.stack.visible_child_name().as_deref(), Some("saved"));
        dialog.tabs[2].set_active(true);
        assert_eq!(dialog.stack.visible_child_name().as_deref(), Some("custom"));
        assert!(dialog.save.property::<bool>("visible"), "Save color is on the Custom tab");
        dialog.tabs[1].set_active(true);
        assert!(!dialog.save.property::<bool>("visible"));
        assert_eq!(store::load().last_tab, Some(ColorPickerTab::Standard), "the tab is remembered");
    }

    #[gtk::test]
    fn clicking_a_standard_color_picks_it_and_enables_select() {
        let dialog = open(None, false);
        assert!(!dialog.select.is_sensitive(), "nothing is picked yet");
        assert_eq!(dialog.hex.text(), "No color");
        dialog.standard[3].click();
        let expected = parse_hex(&standard_palette()[3]).unwrap().hex(false).to_uppercase();
        assert_eq!(dialog.hex.text(), expected);
        assert!(dialog.select.is_sensitive());
    }

    #[gtk::test]
    fn a_starting_color_opens_the_custom_tab_in_rgba_with_select_enabled() {
        let start = Hsva::from_rgba(79.0 / 255.0, 129.0 / 255.0, 189.0 / 255.0, 1.0);
        let dialog = open(Some(start), false);
        assert_eq!(dialog.stack.visible_child_name().as_deref(), Some("custom"));
        assert!(dialog.select.is_sensitive());
        assert_eq!(dialog.hex.text(), "#4F81BD");
        assert_eq!(dialog.dropdown.selected(), 0, "RGBA");
        let values: Vec<f64> = dialog.spins.iter().map(|spin| spin.value()).collect();
        assert_eq!(values, [79.0, 129.0, 189.0]);
        assert_eq!(store::load().last_tab, None, "opening on the color is not a choice of tab");
    }

    #[gtk::test]
    fn closing_the_window_lets_the_picker_go() {
        store::install(ColorSettings::default(), |_| {});
        let picker = Picker::build(None, "Test", None, false, Box::new(|_| {}));
        let weak = Rc::downgrade(&picker);
        let window = picker.window.clone();
        window.present();
        drop(picker);
        pump();
        assert!(weak.upgrade().is_some(), "alive while the window is open");
        window.close();
        pump();
        assert!(weak.upgrade().is_none(), "released when the window closes");
    }

    /// Lets the main loop run for `milliseconds`, which animations need.
    fn pump_for(milliseconds: u64) {
        let context = glib::MainContext::default();
        let end = std::time::Instant::now() + std::time::Duration::from_millis(milliseconds);
        while std::time::Instant::now() < end {
            while context.iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[gtk::test]
    fn saving_a_color_animates_the_star_and_puts_it_back() {
        store::install(ColorSettings::default(), |_| {});
        let start = Hsva::from_rgba(0.2, 0.4, 0.6, 1.0);
        let picker = Picker::build(None, "Test", Some(start), false, Box::new(|_| {}));
        picker.window.present();
        // Animations only run on widgets that are on screen, which takes a moment after present.
        pump_for(300);
        let icon = picker.save_icon.clone();
        assert_eq!(icon.icon_name().as_deref(), Some("non-starred-symbolic"), "an outline at rest");

        picker.save_button.emit_clicked();
        pump_for(250);
        assert_eq!(icon.icon_name().as_deref(), Some("starred-symbolic"), "filled while it plays");
        assert!(icon.has_css_class("accent"), "in the accent color while it plays");
        assert_eq!(store::load().saved.len(), 1, "the color was saved");

        pump_for(800);
        assert_eq!(icon.icon_name().as_deref(), Some("non-starred-symbolic"), "back to the outline");
        assert!(!icon.has_css_class("accent"));
        assert_eq!(icon.pixel_size(), ICON_SIZE, "back to its size");

        // Saving the same color again only swells the star, without filling it.
        picker.save_button.emit_clicked();
        pump_for(120);
        assert_eq!(icon.icon_name().as_deref(), Some("non-starred-symbolic"));
        assert_eq!(store::load().saved.len(), 1, "a color is saved once");
        pump_for(500);
        assert_eq!(icon.pixel_size(), ICON_SIZE);
        picker.window.close();
    }
}
