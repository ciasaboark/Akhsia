use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::app_settings::TextStyleConfig;
use crate::state::TextAlignmentV1;

use super::font_selector::build_font_family_selector;

/// Describes which text-style controls a reusable widget should expose.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TextStyleWidgetCapabilities {
    /// Whether the widget should expose the font-family control.
    pub(crate) font_family: bool,
    /// Whether the widget should expose the font-size control.
    pub(crate) size: bool,
    /// Whether the widget should expose bold, italic, and underline toggles.
    pub(crate) style: bool,
    /// Whether the widget should expose the text-color selector.
    pub(crate) text_color: bool,
    /// Whether the widget should expose left/center/right alignment controls.
    pub(crate) alignment: bool,
}

impl TextStyleWidgetCapabilities {
    /// Returns the default capability set used by the current font-style dialog.
    pub(crate) const fn all() -> Self {
        Self {
            font_family: true,
            size: true,
            style: true,
            text_color: true,
            alignment: true,
        }
    }

    /// Returns a capability set that excludes the bold/italic/underline group.
    pub(crate) const fn without_style(self) -> Self {
        Self {
            style: false,
            ..self
        }
    }
}

/// Partial text-style update emitted by the reusable font widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TextStylePatch {
    /// New font-family value. The inner `None` clears the family back to the system default.
    pub(crate) font_family: Option<Option<String>>,
    /// New font size. The inner `None` clears the size back to the system default.
    pub(crate) size_pt: Option<Option<f64>>,
    /// New bold flag, if the widget supports style toggles.
    pub(crate) bold: Option<bool>,
    /// New italic flag, if the widget supports style toggles.
    pub(crate) italic: Option<bool>,
    /// New underline flag, if the widget supports style toggles.
    pub(crate) underline: Option<bool>,
    /// New text color, if the widget supports font color.
    pub(crate) text_color: Option<String>,
    /// New text alignment, if the widget supports alignment.
    pub(crate) alignment: Option<TextAlignmentV1>,
}

/// Applies a partial text-style patch to a concrete style value.
pub(crate) fn apply_text_style_patch(style: &mut TextStyleConfig, patch: &TextStylePatch) {
    if let Some(font_family) = &patch.font_family {
        style.font_family = font_family.clone();
    }
    if let Some(size_pt) = patch.size_pt {
        style.size_pt = size_pt;
    }
    if let Some(bold) = patch.bold {
        style.bold = bold;
    }
    if let Some(italic) = patch.italic {
        style.italic = italic;
    }
    if let Some(underline) = patch.underline {
        style.underline = underline;
    }
    if let Some(text_color) = &patch.text_color {
        style.text_color = text_color.clone();
    }
    if let Some(alignment) = patch.alignment {
        style.alignment = alignment;
    }
}

/// Applies a patch and clears any fields the widget is not allowed to own.
pub(crate) fn apply_text_style_patch_with_capabilities(
    style: &mut TextStyleConfig,
    patch: &TextStylePatch,
    capabilities: TextStyleWidgetCapabilities,
) {
    apply_text_style_patch(style, patch);
    normalize_text_style_for_capabilities(style, capabilities);
}

/// Builds the reusable text-style widget with capability-aware controls.
pub(crate) fn build_text_style_widget(
    context_widget: &impl IsA<gtk::Widget>,
    initial_style: TextStyleConfig,
    capabilities: TextStyleWidgetCapabilities,
    on_change: impl Fn(TextStylePatch) + 'static,
) -> gtk::Box {
    let selected_style = Rc::new(RefCell::new(initial_style));
    {
        if let Ok(mut selected_style) = selected_style.try_borrow_mut() {
            normalize_text_style_for_capabilities(&mut selected_style, capabilities);
        } else {
            log::error!(
                "font style widget initialization was not recorded: font style state was already borrowed"
            );
        }
    }
    let on_change: Rc<dyn Fn(TextStylePatch)> = Rc::new(on_change);
    let emit_patch = {
        let selected_style = selected_style.clone();
        let on_change = on_change.clone();
        Rc::new(move || {
            let style = selected_style.borrow();
            on_change(build_text_style_patch(&style, capabilities));
        }) as Rc<dyn Fn()>
    };

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_hexpand(true);

    if capabilities.font_family {
        root.append(&build_font_family_selector(
            context_widget,
            &selected_style,
            emit_patch.clone(),
        ));
    }

    let detail_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    if capabilities.size {
        detail_row.append(&build_size_selector(&selected_style, emit_patch.clone()));
    }
    if capabilities.style {
        detail_row.append(&build_style_selector(&selected_style, emit_patch.clone()));
    }
    if detail_row.first_child().is_some() {
        root.append(&detail_row);
    }

    if capabilities.text_color {
        root.append(&build_color_selector(
            "Font color",
            &selected_style,
            emit_patch.clone(),
        ));
    }
    if capabilities.alignment {
        root.append(&build_alignment_selector(
            &selected_style,
            emit_patch.clone(),
        ));
    }

    root
}

/// Builds a patch object containing only the fields the widget is allowed to edit.
fn build_text_style_patch(
    style: &TextStyleConfig,
    capabilities: TextStyleWidgetCapabilities,
) -> TextStylePatch {
    TextStylePatch {
        font_family: capabilities.font_family.then(|| style.font_family.clone()),
        size_pt: capabilities.size.then_some(style.size_pt),
        bold: capabilities.style.then_some(style.bold),
        italic: capabilities.style.then_some(style.italic),
        underline: capabilities.style.then_some(style.underline),
        text_color: capabilities.text_color.then(|| style.text_color.clone()),
        alignment: capabilities.alignment.then_some(style.alignment),
    }
}

/// Builds one size selector row with direct increment/decrement controls.
fn build_size_selector(
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    on_change: Rc<dyn Fn()>,
) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.set_hexpand(true);
    root.append(&label_for("Size"));

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    row.add_css_class("linked");

    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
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
        let on_change = on_change.clone();
        move |entry| {
            if let Ok(size) = entry.text().as_str().parse::<f64>() {
                if update_text_style_state(&selected_style, "font size change", move |style| {
                    style.size_pt = Some(size.max(1.0));
                }) {
                    on_change();
                }
            }
        }
    });
    row.append(&entry);

    let decrement = gtk::Button::with_label("-");
    decrement.connect_clicked({
        let entry = entry.clone();
        let selected_style = selected_style.clone();
        let on_change = on_change.clone();
        move |_| {
            let current = entry
                .text()
                .as_str()
                .parse::<f64>()
                .unwrap_or(DEFAULT_PREVIEW_SIZE_PT);
            let next = (current - 1.0).max(1.0);
            entry.set_text(&format_size(next));
            if update_text_style_state(&selected_style, "font size change", move |style| {
                style.size_pt = Some(next);
            }) {
                on_change();
            }
        }
    });
    row.append(&decrement);

    let increment = gtk::Button::with_label("+");
    increment.connect_clicked({
        let entry = entry.clone();
        let selected_style = selected_style.clone();
        let on_change = on_change.clone();
        move |_| {
            let current = entry
                .text()
                .as_str()
                .parse::<f64>()
                .unwrap_or(DEFAULT_PREVIEW_SIZE_PT);
            let next = (current + 1.0).max(1.0);
            entry.set_text(&format_size(next));
            if update_text_style_state(&selected_style, "font size change", move |style| {
                style.size_pt = Some(next);
            }) {
                on_change();
            }
        }
    });
    row.append(&increment);
    root.append(&row);
    root
}

/// Builds the style toggle group as linked buttons.
fn build_style_selector(
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    on_change: Rc<dyn Fn()>,
) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.set_hexpand(true);
    root.append(&label_for("Style"));

    let button_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    button_row.add_css_class("linked");

    let bold = gtk::ToggleButton::with_label("B");
    bold.set_tooltip_text(Some("Bold"));
    let italic = gtk::ToggleButton::with_label("I");
    italic.set_tooltip_text(Some("Italic"));
    let underline = gtk::ToggleButton::with_label("U");
    underline.set_tooltip_text(Some("Underline"));

    bold.set_active(selected_style.borrow().bold);
    italic.set_active(selected_style.borrow().italic);
    underline.set_active(selected_style.borrow().underline);

    connect_style_toggle(
        &bold,
        selected_style,
        on_change.clone(),
        move |style, value| {
            style.bold = value;
        },
    );
    connect_style_toggle(
        &italic,
        selected_style,
        on_change.clone(),
        move |style, value| {
            style.italic = value;
        },
    );
    connect_style_toggle(
        &underline,
        selected_style,
        on_change.clone(),
        move |style, value| {
            style.underline = value;
        },
    );

    button_row.append(&bold);
    button_row.append(&italic);
    button_row.append(&underline);
    root.append(&button_row);
    root
}

/// Builds the color selector row.
fn build_color_selector(
    label: &str,
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    on_change: Rc<dyn Fn()>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_hexpand(true);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);

    let button = crate::ui::workspace::page_layout::common::color::new_color_button(false);
    button.set_rgba(&rgba_from_hex(&selected_style.borrow().text_color));
    button.connect_rgba_notify({
        let selected_style = selected_style.clone();
        let on_change = on_change.clone();
        move |button| {
            if update_text_style_state(&selected_style, "font color change", move |style| {
                style.text_color = hex_from_rgba(&button.rgba());
            }) {
                on_change();
            }
        }
    });
    row.append(&button);
    row
}

/// Builds the alignment selector row as a linked button group.
fn build_alignment_selector(
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    on_change: Rc<dyn Fn()>,
) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.set_hexpand(true);
    root.append(&label_for("Alignment"));

    let button_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    button_row.add_css_class("linked");

    let left = alignment_button(
        "format-justify-left-symbolic",
        "Align left",
        selected_style.borrow().alignment == TextAlignmentV1::Left,
    );
    let center = alignment_button(
        "format-justify-center-symbolic",
        "Align center",
        selected_style.borrow().alignment == TextAlignmentV1::Center,
    );
    let right = alignment_button(
        "format-justify-right-symbolic",
        "Align right",
        selected_style.borrow().alignment == TextAlignmentV1::Right,
    );

    connect_alignment_button(
        &left,
        &center,
        &right,
        selected_style,
        TextAlignmentV1::Left,
        on_change.clone(),
    );
    connect_alignment_button(
        &center,
        &left,
        &right,
        selected_style,
        TextAlignmentV1::Center,
        on_change.clone(),
    );
    connect_alignment_button(
        &right,
        &left,
        &center,
        selected_style,
        TextAlignmentV1::Right,
        on_change.clone(),
    );

    button_row.append(&left);
    button_row.append(&center);
    button_row.append(&right);
    root.append(&button_row);
    root
}

/// Connects a style toggle so it updates one boolean style flag without affecting peers.
fn connect_style_toggle(
    button: &gtk::ToggleButton,
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    on_change: Rc<dyn Fn()>,
    apply: impl Fn(&mut TextStyleConfig, bool) + 'static,
) {
    let button = button.clone();
    let selected_style = selected_style.clone();
    button.connect_toggled(move |button| {
        let active = button.is_active();
        let update_result = selected_style.try_borrow_mut();
        let Ok(mut style) = update_result else {
            log::error!(
                "font style change was not recorded: font style state was already borrowed"
            );
            return;
        };
        apply(&mut style, active);
        drop(style);
        on_change();
    });
}

/// Connects an alignment button so it behaves like an exclusive selector.
fn connect_alignment_button(
    button: &gtk::ToggleButton,
    first_peer: &gtk::ToggleButton,
    second_peer: &gtk::ToggleButton,
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    alignment: TextAlignmentV1,
    on_change: Rc<dyn Fn()>,
) {
    let button = button.clone();
    let first_peer = first_peer.clone();
    let second_peer = second_peer.clone();
    let selected_style = selected_style.clone();
    button.connect_toggled(move |button| {
        if !button.is_active() {
            return;
        }
        if first_peer.is_active() {
            first_peer.set_active(false);
        }
        if second_peer.is_active() {
            second_peer.set_active(false);
        }
        if update_text_style_state(&selected_style, "text alignment change", move |style| {
            style.alignment = alignment;
        }) {
            on_change();
        }
    });
}

/// Builds one icon-only text alignment button.
fn alignment_button(icon_name: &str, tooltip: &str, active: bool) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_child(Some(&gtk::Image::from_icon_name(icon_name)));
    button.set_tooltip_text(Some(tooltip));
    button.set_active(active);
    button
}

/// Updates the shared text-style state and logs a recoverable error if another borrow is active.
fn update_text_style_state(
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    change_label: &str,
    update: impl FnOnce(&mut TextStyleConfig),
) -> bool {
    let Ok(mut style) = selected_style.try_borrow_mut() else {
        log::error!("{change_label} was not recorded: font style state was already borrowed");
        return false;
    };
    update(&mut style);
    true
}

/// Formats a point size without noisy decimal places for whole-number sizes.
fn format_size(size: f64) -> String {
    if size.fract() == 0.0 {
        format!("{size:.0}")
    } else {
        size.to_string()
    }
}

/// Builds a bold field label.
fn label_for(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("heading");
    label
}

/// Clears any style fields that the widget is not allowed to own.
fn normalize_text_style_for_capabilities(
    style: &mut TextStyleConfig,
    capabilities: TextStyleWidgetCapabilities,
) {
    if !capabilities.font_family {
        style.font_family = None;
    }
    if !capabilities.size {
        style.size_pt = None;
    }
    if !capabilities.style {
        style.bold = false;
        style.italic = false;
        style.underline = false;
    }
    if !capabilities.text_color {
        style.text_color = TextStyleConfig::default().text_color;
    }
    if !capabilities.alignment {
        style.alignment = TextAlignmentV1::default();
    }
}

/// Parses a CSS hex color into a GDK color.
fn rgba_from_hex(value: &str) -> gtk::gdk::RGBA {
    gtk::gdk::RGBA::parse(value).unwrap_or_else(|_| gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 1.0))
}

/// Converts one GDK color into a CSS hex color.
fn hex_from_rgba(value: &gtk::gdk::RGBA) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (value.red().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.green().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.blue().clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

const DEFAULT_PREVIEW_SIZE_PT: f64 = 12.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_builder_omits_disabled_fields() {
        /*
         * A widget that does not expose every control must not leak stale data
         * back through its patch update.
         */
        let patch = build_text_style_patch(
            &TextStyleConfig {
                font_family: Some("Sans".into()),
                size_pt: Some(14.0),
                bold: true,
                italic: true,
                underline: true,
                text_color: "#ff0000".into(),
                background_color: "#ffffff".into(),
                alignment: TextAlignmentV1::Center,
            },
            TextStyleWidgetCapabilities {
                font_family: true,
                size: true,
                style: false,
                text_color: true,
                alignment: true,
            },
        );

        assert_eq!(patch.font_family, Some(Some("Sans".to_string())));
        assert_eq!(patch.size_pt, Some(Some(14.0)));
        assert_eq!(patch.bold, None);
        assert_eq!(patch.italic, None);
        assert_eq!(patch.underline, None);
        assert_eq!(patch.text_color.as_deref(), Some("#ff0000"));
        assert_eq!(patch.alignment, Some(TextAlignmentV1::Center));
    }

    #[test]
    fn apply_patch_updates_only_the_supplied_fields() {
        /*
         * The canonical style value must retain unrelated state unless the
         * widget explicitly overwrites it.
         */
        let mut style = TextStyleConfig {
            font_family: Some("Serif".into()),
            size_pt: Some(10.0),
            bold: false,
            italic: false,
            underline: false,
            text_color: "#111111".into(),
            background_color: "#ffffff".into(),
            alignment: TextAlignmentV1::Left,
        };

        apply_text_style_patch(
            &mut style,
            &TextStylePatch {
                size_pt: Some(Some(18.0)),
                text_color: Some("#abcdef".into()),
                alignment: Some(TextAlignmentV1::Right),
                ..TextStylePatch::default()
            },
        );

        assert_eq!(style.font_family.as_deref(), Some("Serif"));
        assert_eq!(style.size_pt, Some(18.0));
        assert!(style.bold == false && style.italic == false && style.underline == false);
        assert_eq!(style.text_color, "#abcdef");
        assert_eq!(style.background_color, "#ffffff");
        assert_eq!(style.alignment, TextAlignmentV1::Right);
    }

    #[test]
    fn apply_patch_with_capabilities_clears_unsupported_fields() {
        /*
         * A widget that no longer exposes a control must actively clear the
         * stored value for that control instead of leaving stale data behind.
         */
        let mut style = TextStyleConfig {
            font_family: Some("Serif".into()),
            size_pt: Some(10.0),
            bold: true,
            italic: true,
            underline: true,
            text_color: "#112233".into(),
            background_color: "#ffffff".into(),
            alignment: TextAlignmentV1::Right,
        };

        apply_text_style_patch_with_capabilities(
            &mut style,
            &TextStylePatch {
                size_pt: Some(Some(16.0)),
                ..TextStylePatch::default()
            },
            TextStyleWidgetCapabilities {
                font_family: true,
                size: true,
                style: false,
                text_color: false,
                alignment: false,
            },
        );

        assert_eq!(style.font_family.as_deref(), Some("Serif"));
        assert_eq!(style.size_pt, Some(16.0));
        assert!(!style.bold && !style.italic && !style.underline);
        assert_eq!(style.text_color, TextStyleConfig::default().text_color);
        assert_eq!(style.alignment, TextAlignmentV1::Left);
    }
}
