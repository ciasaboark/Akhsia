use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::gtk::pango;
use relm4::gtk::prelude::*;

use crate::app_settings::TextStyleConfig;

const COMMON_FONT_SIZES: &[f64] = &[8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 24.0];
const DEFAULT_PREVIEW_SIZE_PT: f64 = 12.0;
const MAX_PREVIEW_HEIGHT_PX: i32 = 80;

/// Opens the reusable font style selector dialog.
pub(crate) fn show_font_style_dialog<F>(
    parent: &gtk::Window,
    title: &str,
    initial_style: TextStyleConfig,
    preview_text: &str,
    on_accept: F,
) where
    F: Fn(TextStyleConfig) + 'static,
{
    let window = gtk::Window::builder()
        .application(&relm4::main_application())
        .title(title)
        .default_width(760)
        .default_height(620)
        .modal(true)
        .transient_for(parent)
        .build();

    let selected_style = std::rc::Rc::new(std::cell::RefCell::new(initial_style));
    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(14);
    root.set_margin_end(14);

    let selectors = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    selectors.set_vexpand(true);
    selectors.append(&build_font_selector(&root, &selected_style));
    selectors.append(&build_style_selector(&selected_style));
    selectors.append(&build_size_selector(&selected_style));
    root.append(&selectors);

    let color_row = gtk::Box::new(gtk::Orientation::Horizontal, 18);
    color_row.append(&build_color_selector(
        "Font color",
        &selected_style,
        ColorTarget::Text,
    ));
    color_row.append(&build_color_selector(
        "Background color",
        &selected_style,
        ColorTarget::Background,
    ));
    root.append(&color_row);

    let preview_label = gtk::Label::new(Some(preview_text));
    preview_label.set_xalign(0.0);
    preview_label.set_valign(gtk::Align::Center);
    preview_label.set_margin_start(8);
    preview_label.set_margin_end(8);
    let preview_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    preview_box.add_css_class("font-style-preview");
    preview_box.set_hexpand(true);
    preview_box.set_valign(gtk::Align::Center);
    preview_box.append(&preview_label);
    root.append(&preview_box);

    let preview_entry = gtk::Entry::new();
    preview_entry.set_text(preview_text);
    preview_entry.connect_changed({
        let preview_label = preview_label.clone();
        move |entry| {
            preview_label.set_text(entry.text().as_str());
        }
    });
    root.append(&preview_entry);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let cancel_button = gtk::Button::with_label("Cancel");
    cancel_button.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });
    footer.append(&cancel_button);
    let ok_button = gtk::Button::with_label("OK");
    ok_button.add_css_class("suggested-action");
    ok_button.connect_clicked({
        let window = window.clone();
        let selected_style = selected_style.clone();
        move |_| {
            on_accept(selected_style.borrow().clone());
            window.close();
        }
    });
    footer.append(&ok_button);
    root.append(&footer);

    window.set_child(Some(&root));
    refresh_preview(&preview_box, &preview_label, &selected_style.borrow());
    install_preview_refresher(
        &window,
        &preview_box,
        &preview_label,
        selected_style.clone(),
    );
    install_dialog_key_handler(&window);
    window.present();
}

/// Identifies which color field one color selector edits.
#[derive(Clone, Copy)]
enum ColorTarget {
    /// Edits the foreground text color.
    Text,
    /// Edits the preview/cell background color.
    Background,
}

/// Builds the font family selector with two-line rendered font rows.
fn build_font_selector(
    context_widget: &impl IsA<gtk::Widget>,
    selected_style: &std::rc::Rc<std::cell::RefCell<TextStyleConfig>>,
) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.set_hexpand(true);
    root.set_vexpand(true);

    let selected_name = gtk::Entry::new();
    selected_name.set_editable(false);
    selected_name.set_text(
        selected_style
            .borrow()
            .font_family
            .as_deref()
            .unwrap_or("System default"),
    );
    root.append(&label_for("Font"));
    root.append(&selected_name);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    for font_name in available_font_names(context_widget) {
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&build_font_row(&font_name)));
        row.set_tooltip_text(Some(&font_name));
        list.append(&row);
    }
    list.connect_row_selected({
        let selected_style = selected_style.clone();
        let selected_name = selected_name.clone();
        move |_, row| {
            let Some(row) = row else {
                return;
            };
            let Some(font_name) = row.tooltip_text() else {
                return;
            };
            selected_name.set_text(font_name.as_str());
            selected_style.borrow_mut().font_family = Some(font_name.to_string());
        }
    });

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_min_content_height(250);
    scroller.set_child(Some(&list));
    root.append(&scroller);
    root
}

/// Builds one two-line font family row.
fn build_font_row(font_name: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
    row.set_margin_top(4);
    row.set_margin_bottom(4);
    row.set_margin_start(6);
    row.set_margin_end(6);

    let system_label = gtk::Label::new(Some(font_name));
    system_label.set_xalign(0.0);
    row.append(&system_label);

    let rendered_label = gtk::Label::new(None);
    rendered_label.set_xalign(0.0);
    rendered_label.set_markup(&format!(
        "<span font_family=\"{}\" alpha=\"80%\">{}</span>",
        glib::markup_escape_text(font_name),
        glib::markup_escape_text(font_name)
    ));
    row.append(&rendered_label);
    row
}

/// Builds the style selector as independent toggle rows.
fn build_style_selector(
    selected_style: &std::rc::Rc<std::cell::RefCell<TextStyleConfig>>,
) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.append(&label_for("Style"));

    for (label, field) in [
        ("Bold", StyleField::Bold),
        ("Italic", StyleField::Italic),
        ("Underline", StyleField::Underline),
    ] {
        let check = gtk::CheckButton::with_label(label);
        let active = match field {
            StyleField::Bold => selected_style.borrow().bold,
            StyleField::Italic => selected_style.borrow().italic,
            StyleField::Underline => selected_style.borrow().underline,
        };
        check.set_active(active);
        check.connect_toggled({
            let selected_style = selected_style.clone();
            move |check| {
                let mut style = selected_style.borrow_mut();
                match field {
                    StyleField::Bold => style.bold = check.is_active(),
                    StyleField::Italic => style.italic = check.is_active(),
                    StyleField::Underline => style.underline = check.is_active(),
                }
            }
        });
        root.append(&check);
    }
    root
}

/// Identifies which text style boolean a checkbox controls.
#[derive(Clone, Copy)]
enum StyleField {
    /// Bold style toggle.
    Bold,
    /// Italic style toggle.
    Italic,
    /// Underline decoration toggle.
    Underline,
}

/// Builds the size selector with an entry and common-size list.
fn build_size_selector(
    selected_style: &std::rc::Rc<std::cell::RefCell<TextStyleConfig>>,
) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.append(&label_for("Size"));

    let entry = gtk::Entry::new();
    entry.set_width_chars(8);
    entry.set_text(
        &selected_style
            .borrow()
            .size_pt
            .unwrap_or(DEFAULT_PREVIEW_SIZE_PT)
            .to_string(),
    );
    entry.connect_changed({
        let selected_style = selected_style.clone();
        move |entry| {
            if let Ok(size) = entry.text().as_str().parse::<f64>() {
                selected_style.borrow_mut().size_pt = Some(size.max(1.0));
            }
        }
    });
    root.append(&entry);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    for size in COMMON_FONT_SIZES {
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&gtk::Label::new(Some(&format_size(*size)))));
        row.set_tooltip_text(Some(&size.to_string()));
        list.append(&row);
    }
    list.connect_row_selected({
        let selected_style = selected_style.clone();
        let entry = entry.clone();
        move |_, row| {
            let Some(row) = row else {
                return;
            };
            let Some(size_text) = row.tooltip_text() else {
                return;
            };
            entry.set_text(size_text.as_str());
            if let Ok(size) = size_text.as_str().parse::<f64>() {
                selected_style.borrow_mut().size_pt = Some(size);
            }
        }
    });
    root.append(&list);
    root
}

/// Formats a point size without noisy decimal places for whole-number sizes.
fn format_size(size: f64) -> String {
    if size.fract() == 0.0 {
        format!("{size:.0}")
    } else {
        size.to_string()
    }
}

/// Builds one color selector row.
fn build_color_selector(
    label: &str,
    selected_style: &std::rc::Rc<std::cell::RefCell<TextStyleConfig>>,
    target: ColorTarget,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);

    let button = gtk::ColorButton::new();
    let color_text = match target {
        ColorTarget::Text => selected_style.borrow().text_color.clone(),
        ColorTarget::Background => selected_style.borrow().background_color.clone(),
    };
    button.set_rgba(&rgba_from_hex(&color_text));
    button.connect_rgba_notify({
        let selected_style = selected_style.clone();
        move |button| {
            let mut style = selected_style.borrow_mut();
            let color = hex_from_rgba(&button.rgba());
            match target {
                ColorTarget::Text => style.text_color = color,
                ColorTarget::Background => style.background_color = color,
            }
        }
    });
    row.append(&button);
    row
}

/// Builds a bold field label.
fn label_for(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("heading");
    label
}

/// Returns available font family names, falling back to common names.
fn available_font_names(context_widget: &impl IsA<gtk::Widget>) -> Vec<String> {
    let context = context_widget.pango_context();
    let mut names = context
        .list_families()
        .iter()
        .map(|family| family.name().to_string())
        .collect::<Vec<_>>();
    names.sort_by_key(|name| name.to_ascii_lowercase());
    names.dedup();
    if names.is_empty() {
        names.extend(["Sans", "Serif", "Monospace"].into_iter().map(String::from));
    }
    names
}

/// Refreshes the preview widgets from the selected style.
fn refresh_preview(preview_box: &gtk::Box, preview_label: &gtk::Label, style: &TextStyleConfig) {
    let size = style.size_pt.unwrap_or(DEFAULT_PREVIEW_SIZE_PT);
    let mut font_description = pango::FontDescription::new();
    if let Some(font_family) = style.font_family.as_deref() {
        font_description.set_family(font_family);
    }
    font_description.set_size((size * pango::SCALE as f64) as i32);
    font_description.set_weight(if style.bold {
        pango::Weight::Bold
    } else {
        pango::Weight::Normal
    });
    font_description.set_style(if style.italic {
        pango::Style::Italic
    } else {
        pango::Style::Normal
    });
    preview_label.set_attributes(Some(&attributes_for_style(style)));
    preview_label.set_css_classes(&[]);

    let provider = gtk::CssProvider::new();
    provider.load_from_data(&format!(
        ".font-style-preview {{ background: {}; min-height: {}px; }}",
        style.background_color,
        (size * 2.0).max(34.0).min(MAX_PREVIEW_HEIGHT_PX as f64)
    ));
    preview_box
        .style_context()
        .add_provider(&provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
}

/// Keeps the preview synced while users adjust selector controls.
fn install_preview_refresher(
    window: &gtk::Window,
    preview_box: &gtk::Box,
    preview_label: &gtk::Label,
    selected_style: std::rc::Rc<std::cell::RefCell<TextStyleConfig>>,
) {
    let window = window.clone();
    let preview_box = preview_box.clone();
    let preview_label = preview_label.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        if !window.is_visible() {
            return glib::ControlFlow::Break;
        }

        /*
         * Most selector controls update only the shared style state. A short
         * UI-local refresher keeps the preview responsive without coupling every
         * selector builder to the preview widgets.
         */
        refresh_preview(&preview_box, &preview_label, &selected_style.borrow());
        glib::ControlFlow::Continue
    });
}

/// Builds Pango attributes for foreground, underline, and font description.
fn attributes_for_style(style: &TextStyleConfig) -> pango::AttrList {
    let attrs = pango::AttrList::new();
    let mut font_description = pango::FontDescription::new();
    if let Some(font_family) = style.font_family.as_deref() {
        font_description.set_family(font_family);
    }
    font_description
        .set_size((style.size_pt.unwrap_or(DEFAULT_PREVIEW_SIZE_PT) * pango::SCALE as f64) as i32);
    font_description.set_weight(if style.bold {
        pango::Weight::Bold
    } else {
        pango::Weight::Normal
    });
    font_description.set_style(if style.italic {
        pango::Style::Italic
    } else {
        pango::Style::Normal
    });
    attrs.insert(pango::AttrFontDesc::new(&font_description));
    if style.underline {
        attrs.insert(pango::AttrInt::new_underline(pango::Underline::Single));
    }
    let rgba = rgba_from_hex(&style.text_color);
    attrs.insert(pango::AttrColor::new_foreground(
        (rgba.red() * u16::MAX as f32) as u16,
        (rgba.green() * u16::MAX as f32) as u16,
        (rgba.blue() * u16::MAX as f32) as u16,
    ));
    attrs
}

/// Parses a CSS hex color into a GDK color.
fn rgba_from_hex(value: &str) -> gdk::RGBA {
    gdk::RGBA::parse(value).unwrap_or_else(|_| gdk::RGBA::new(0.0, 0.0, 0.0, 1.0))
}

/// Converts one GDK color into a CSS hex color.
fn hex_from_rgba(value: &gdk::RGBA) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (value.red().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.green().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.blue().clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

/// Installs Escape handling for closing the font style dialog.
fn install_dialog_key_handler(window: &gtk::Window) {
    let key_controller = gtk::EventControllerKey::new();
    let window_for_key = window.clone();
    key_controller.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            window_for_key.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(key_controller);
}
