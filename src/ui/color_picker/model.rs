//! Color maths, the standard palette and the saved/recent color lists for the color picker.
//!
//! Nothing here needs GTK, so it can be tested on its own.

/// A color as hue, saturation, value and opacity. This is what the picker edits: the other color
/// spaces are views of it, so switching between them never loses the hue of a grey.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hsva {
    /// 0 up to 360.
    pub(crate) h: f64,
    /// 0 to 1.
    pub(crate) s: f64,
    /// 0 to 1.
    pub(crate) v: f64,
    /// 0 to 1.
    pub(crate) a: f64,
}

/// The color spaces the number fields can show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ColorSpace {
    Rgba,
    Hsla,
    Hsva,
}

impl ColorSpace {
    pub(crate) const ALL: [ColorSpace; 3] = [Self::Rgba, Self::Hsla, Self::Hsva];

    /// How the space is recorded in the preferences.
    pub(crate) fn setting(self) -> crate::app_settings::ColorSpaceSetting {
        use crate::app_settings::ColorSpaceSetting;
        match self {
            Self::Rgba => ColorSpaceSetting::Rgb,
            Self::Hsla => ColorSpaceSetting::Hsl,
            Self::Hsva => ColorSpaceSetting::Hsv,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Rgba => "RGBA",
            Self::Hsla => "HSLA",
            Self::Hsva => "HSVA",
        }
    }

    /// The letters of the three fields before the opacity.
    pub(crate) fn channel_names(self) -> [&'static str; 3] {
        match self {
            Self::Rgba => ["R", "G", "B"],
            Self::Hsla => ["H", "S", "L"],
            Self::Hsva => ["H", "S", "V"],
        }
    }

    /// The largest value of each of the three fields: 255 for RGB, 360 degrees and 100 percent
    /// otherwise.
    pub(crate) fn channel_maxima(self) -> [f64; 3] {
        match self {
            Self::Rgba => [255.0, 255.0, 255.0],
            Self::Hsla | Self::Hsva => [360.0, 100.0, 100.0],
        }
    }

    /// The unit shown after each of the three fields, if any.
    pub(crate) fn channel_units(self) -> [&'static str; 3] {
        match self {
            Self::Rgba => ["", "", ""],
            Self::Hsla | Self::Hsva => ["°", "%", "%"],
        }
    }

    /// The three field values for a color, rounded to what the fields show.
    pub(crate) fn fields(self, color: Hsva) -> [f64; 3] {
        let values = match self {
            Self::Rgba => {
                let (r, g, b) = hsv_to_rgb(color.h, color.s, color.v);
                [r * 255.0, g * 255.0, b * 255.0]
            }
            Self::Hsla => {
                let (h, s, l) = hsv_to_hsl(color.h, color.s, color.v);
                [h, s * 100.0, l * 100.0]
            }
            Self::Hsva => [color.h, color.s * 100.0, color.v * 100.0],
        };
        values.map(f64::round)
    }

    /// The color for three field values. The hue of `previous` is kept where the fields cannot
    /// say what it is, for a grey or black.
    pub(crate) fn color_from_fields(self, fields: [f64; 3], previous: Hsva) -> Hsva {
        let (h, s, v) = match self {
            Self::Rgba => {
                let (h, s, v) = rgb_to_hsv(fields[0] / 255.0, fields[1] / 255.0, fields[2] / 255.0);
                (if s == 0.0 || v == 0.0 { previous.h } else { h }, s, v)
            }
            Self::Hsla => {
                let (h, s, v) = hsl_to_hsv(fields[0], fields[1] / 100.0, fields[2] / 100.0);
                (h, s, v)
            }
            Self::Hsva => (fields[0], fields[1] / 100.0, fields[2] / 100.0),
        };
        Hsva { h: h.rem_euclid(360.0), s: s.clamp(0.0, 1.0), v: v.clamp(0.0, 1.0), a: previous.a }
    }
}

/// Hue (degrees), saturation and value to red, green and blue, all 0 to 1.
pub(crate) fn hsv_to_rgb(h: f64, s: f64, v: f64) -> (f64, f64, f64) {
    let h = h.rem_euclid(360.0) / 60.0;
    let sector = h.floor();
    let fraction = h - sector;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * fraction), v * (1.0 - s * (1.0 - fraction)));
    match sector as i32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

/// Red, green and blue (0 to 1) to hue (degrees), saturation and value.
pub(crate) fn rgb_to_hsv(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    (hue, if max == 0.0 { 0.0 } else { delta / max }, max)
}

/// Hue, saturation and value to hue, saturation and lightness. The hue is the same in both.
pub(crate) fn hsv_to_hsl(h: f64, s: f64, v: f64) -> (f64, f64, f64) {
    let l = v * (1.0 - s / 2.0);
    let saturation = if l == 0.0 || l == 1.0 { 0.0 } else { (v - l) / l.min(1.0 - l) };
    (h, saturation, l)
}

/// Hue, saturation and lightness to hue, saturation and value.
pub(crate) fn hsl_to_hsv(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let v = l + s * l.min(1.0 - l);
    let saturation = if v == 0.0 { 0.0 } else { 2.0 * (1.0 - l / v) };
    (h, saturation, v)
}

impl Hsva {
    pub(crate) fn from_rgba(r: f64, g: f64, b: f64, a: f64) -> Self {
        let (h, s, v) = rgb_to_hsv(r, g, b);
        Self { h, s, v, a }
    }

    pub(crate) fn rgb(self) -> (f64, f64, f64) {
        hsv_to_rgb(self.h, self.s, self.v)
    }

    /// `#rrggbb`, or `#rrggbbaa` when `with_alpha` is set and the color is not fully opaque.
    pub(crate) fn hex(self, with_alpha: bool) -> String {
        let (r, g, b) = self.rgb();
        let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let base = format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b));
        if with_alpha && byte(self.a) != 255 {
            format!("{base}{:02x}", byte(self.a))
        } else {
            base
        }
    }
}

/// The color as `#rrggbbaa`, always with the alpha, so two colors are equal exactly when their
/// strings are.
pub(crate) fn full_hex(color: Hsva) -> String {
    let (r, g, b) = color.rgb();
    let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b), byte(color.a))
}

/// Reads `#rrggbb` or `#rrggbbaa`.
pub(crate) fn parse_hex(value: &str) -> Option<Hsva> {
    let (r, g, b, a) = crate::ui::workspace::page_layout::common::color::parse_hex_color(value.trim())?;
    Some(Hsva::from_rgba(r, g, b, a))
}

/// The columns and rows of the standard palette.
pub(crate) const STANDARD_COLUMNS: usize = 10;
pub(crate) const STANDARD_ROWS: usize = 5;

/// The standard palette: ten hues, each from a strong shade to a pale one, over a row of greys.
/// The list is by row, left to right, as `#rrggbb`.
pub(crate) fn standard_palette() -> Vec<String> {
    let hues = [2.0, 24.0, 44.0, 130.0, 172.0, 198.0, 214.0, 266.0, 292.0, 328.0];
    let lightness = [0.40, 0.52, 0.66, 0.80];
    let hex = |h: f64, s: f64, l: f64| {
        let (h, s, v) = hsl_to_hsv(h, s, l);
        Hsva { h, s, v, a: 1.0 }.hex(false)
    };
    let mut palette = Vec::with_capacity(STANDARD_COLUMNS * STANDARD_ROWS);
    for l in lightness {
        for hue in hues {
            palette.push(hex(hue, 0.62, l));
        }
    }
    for column in 0..STANDARD_COLUMNS {
        // From nearly white to black.
        let grey = 0.94 - 0.94 * column as f64 / (STANDARD_COLUMNS - 1) as f64;
        palette.push(hex(0.0, 0.0, grey));
    }
    palette
}

/// A color that was saved or used, with when.
pub(crate) use crate::app_settings::SavedColor as ColorEntry;

/// How many colors the saved list holds: three rows, as wide as the standard palette.
pub(crate) const SAVED_CAPACITY: usize = 3 * STANDARD_COLUMNS;
/// How many colors the recent list holds: one row.
pub(crate) const RECENT_CAPACITY: usize = STANDARD_COLUMNS;

/// Puts `color` at the front of a list, with the time it was used. A color already in the list
/// moves to the front instead of appearing twice, and the oldest are dropped past `capacity`.
pub(crate) fn record_color(list: &mut Vec<ColorEntry>, color: &str, now: u64, capacity: usize) {
    list.retain(|entry| !entry.color.eq_ignore_ascii_case(color));
    list.insert(0, ColorEntry { color: color.to_ascii_lowercase(), used_at: now });
    list.truncate(capacity);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry_colors(list: &[ColorEntry]) -> Vec<&str> {
        list.iter().map(|entry| entry.color.as_str()).collect()
    }

    #[test]
    fn rgb_and_hsv_round_trip() {
        for (r, g, b) in [(0.31, 0.51, 0.74), (1.0, 0.0, 0.0), (0.2, 0.9, 0.4), (0.5, 0.5, 0.5)] {
            let (h, s, v) = rgb_to_hsv(r, g, b);
            let (r2, g2, b2) = hsv_to_rgb(h, s, v);
            assert!((r - r2).abs() < 1e-9 && (g - g2).abs() < 1e-9 && (b - b2).abs() < 1e-9);
        }
    }

    #[test]
    fn a_known_color_has_the_expected_values_in_each_space() {
        // #4F81BD, the blue in the mockup, is hsl(213, 44.7%, 52.5%) and hsv(213, 58%, 74%).
        let color = parse_hex("#4f81bd").unwrap();
        assert_eq!(ColorSpace::Rgba.fields(color), [79.0, 129.0, 189.0]);
        assert_eq!(ColorSpace::Hsla.fields(color), [213.0, 45.0, 53.0]);
        assert_eq!(ColorSpace::Hsva.fields(color), [213.0, 58.0, 74.0]);
        assert_eq!(color.hex(false), "#4f81bd");
    }

    #[test]
    fn hsl_and_hsv_convert_into_each_other() {
        let (h, s, v) = (213.0, 0.58, 0.74);
        let (h2, sl, l) = hsv_to_hsl(h, s, v);
        let (h3, s3, v3) = hsl_to_hsv(h2, sl, l);
        assert!((h3 - h).abs() < 1e-9 && (s3 - s).abs() < 1e-9 && (v3 - v).abs() < 1e-9);
    }

    #[test]
    fn a_grey_keeps_its_hue_when_edited_as_rgb() {
        let before = Hsva { h: 213.0, s: 0.5, v: 0.5, a: 1.0 };
        let grey = ColorSpace::Rgba.color_from_fields([128.0, 128.0, 128.0], before);
        assert_eq!(grey.h, 213.0);
        assert_eq!(grey.s, 0.0);
    }

    #[test]
    fn opacity_is_in_the_hex_only_when_asked_for_and_not_full() {
        let color = Hsva { h: 0.0, s: 1.0, v: 1.0, a: 0.5 };
        assert_eq!(color.hex(false), "#ff0000");
        assert_eq!(color.hex(true), "#ff000080");
        assert_eq!(Hsva { a: 1.0, ..color }.hex(true), "#ff0000");
        assert_eq!(full_hex(Hsva { a: 1.0, ..color }), "#ff0000ff");
    }

    #[test]
    fn the_standard_palette_is_a_full_grid_of_distinct_colors() {
        let palette = standard_palette();
        assert_eq!(palette.len(), STANDARD_COLUMNS * STANDARD_ROWS);
        let mut unique = palette.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), palette.len());
        assert_eq!(palette[STANDARD_COLUMNS * 4 + STANDARD_COLUMNS - 1], "#000000");
    }

    #[test]
    fn a_recorded_color_goes_to_the_front_and_the_oldest_is_dropped() {
        let mut list = Vec::new();
        for (index, color) in ["#000001ff", "#000002ff", "#000003ff"].into_iter().enumerate() {
            record_color(&mut list, color, index as u64, 3);
        }
        assert_eq!(entry_colors(&list), ["#000003ff", "#000002ff", "#000001ff"]);
        record_color(&mut list, "#000004ff", 10, 3);
        assert_eq!(entry_colors(&list), ["#000004ff", "#000003ff", "#000002ff"]);
    }

    #[test]
    fn recording_a_color_again_moves_it_to_the_front_with_a_new_time() {
        let mut list = Vec::new();
        record_color(&mut list, "#aa0000ff", 1, 7);
        record_color(&mut list, "#00bb00ff", 2, 7);
        record_color(&mut list, "#AA0000FF", 9, 7);
        assert_eq!(entry_colors(&list), ["#aa0000ff", "#00bb00ff"]);
        assert_eq!(list[0].used_at, 9);
    }
}
