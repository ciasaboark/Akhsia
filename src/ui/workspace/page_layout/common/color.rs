use relm4::gtk;

/// Parses a `#rrggbb` or `#rrggbbaa` hex color into normalized Cairo channel values.
pub(crate) fn parse_hex_color(value: &str) -> Option<(f64, f64, f64, f64)> {
    let hex = value.strip_prefix('#')?;
    if (hex.len() != 6 && hex.len() != 8) || !hex.is_ascii() {
        return None;
    }
    let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
    let alpha = match hex.get(6..8) {
        Some(alpha) => u8::from_str_radix(alpha, 16).ok()?,
        None => 255,
    };
    Some((
        f64::from(red) / 255.0,
        f64::from(green) / 255.0,
        f64::from(blue) / 255.0,
        f64::from(alpha) / 255.0,
    ))
}

/// Creates a colour button that opens a resizable colour dialog.
///
/// The older colour button's dialog had a fixed size and needed a scrollbar to reach all of its
/// controls; the colour dialog button does not.
pub(crate) fn new_color_button(with_alpha: bool) -> gtk::ColorDialogButton {
    let dialog = gtk::ColorDialog::new();
    dialog.set_with_alpha(with_alpha);
    dialog.set_modal(true);
    gtk::ColorDialogButton::new(Some(dialog))
}

/// Parses a CSS hex color into a GDK color for color swatch buttons.
pub(crate) fn rgba_from_hex(value: &str) -> gtk::gdk::RGBA {
    gtk::gdk::RGBA::parse(value).unwrap_or_else(|_| gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 1.0))
}

/// Converts one GDK color into `#rrggbb`, or `#rrggbbaa` when it is not fully opaque.
pub(crate) fn hex_alpha_from_rgba(value: &gtk::gdk::RGBA) -> String {
    let base = hex_from_rgba(value);
    let alpha = (value.alpha().clamp(0.0, 1.0) * 255.0).round() as u8;
    if alpha == 255 { base } else { format!("{base}{alpha:02x}") }
}

/// Converts one GDK color into the six-digit hex format stored in page layout objects.
pub(crate) fn hex_from_rgba(value: &gtk::gdk::RGBA) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (value.red().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.green().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.blue().clamp(0.0, 1.0) * 255.0).round() as u8
    )
}
