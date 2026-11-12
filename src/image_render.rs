//! Turns an image into pixels a printer can take: grayscale, dithering, halftone and newsprint.
//!
//! Everything here works on plain pixel buffers, so it can run on a worker thread.

use crate::state::{
    DitherAlgorithmV1, DitherParamsV1, GrayscaleParamsV1, HalftoneParamsV1, HalftoneShapeV1,
    ImageRenderMethodV1, NewsprintParamsV1,
};
use crate::ui::workspace::page_layout::common::color::parse_hex_color;

/// A bitmap of straight (not premultiplied) RGBA pixels.
#[derive(Clone)]
pub(crate) struct Raster {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

/// Samples per pixel along each axis when a screen dot is drawn, which smooths its edge.
const SUPERSAMPLES: u32 = 2;

/// Applies a rendering method to an image already sized for its output.
pub(crate) fn render(raster: Raster, method: &ImageRenderMethodV1, dpi: f64) -> Raster {
    match method {
        ImageRenderMethodV1::Normal => raster,
        ImageRenderMethodV1::Grayscale(params) => grayscale(raster, params),
        ImageRenderMethodV1::Dither(params) => dither(raster, params),
        ImageRenderMethodV1::Halftone(params) => halftone(raster, params, dpi),
        ImageRenderMethodV1::Newsprint(params) => newsprint(raster, params, dpi),
    }
}

/// Returns the brightness of a pixel from 0 (black) to 1 (white), seen over white paper.
fn brightness(pixel: &[u8]) -> f32 {
    let alpha = f32::from(pixel[3]) / 255.0;
    let luma = (0.299 * f32::from(pixel[0]) + 0.587 * f32::from(pixel[1]) + 0.114 * f32::from(pixel[2]))
        / 255.0;
    luma * alpha + (1.0 - alpha)
}

/// Returns one color channel of a pixel as seen over white paper, from 0 to 1.
fn channel_over_white(pixel: &[u8], channel: usize) -> f32 {
    let alpha = f32::from(pixel[3]) / 255.0;
    f32::from(pixel[channel]) / 255.0 * alpha + (1.0 - alpha)
}

fn to_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Reduces the image to a number of evenly spaced gray levels.
fn grayscale(mut raster: Raster, params: &GrayscaleParamsV1) -> Raster {
    let steps = f32::from(params.levels.clamp(2, 256)) - 1.0;
    for pixel in raster.rgba.chunks_exact_mut(4) {
        let luma = (0.299 * f32::from(pixel[0]) + 0.587 * f32::from(pixel[1]) + 0.114 * f32::from(pixel[2]))
            / 255.0;
        let level = to_byte((luma * steps).round() / steps);
        pixel[0] = level;
        pixel[1] = level;
        pixel[2] = level;
    }
    raster
}

/// Error diffusion weights as (dx, dy, weight).
const FLOYD_STEINBERG: [(i32, i32, f32); 4] =
    [(1, 0, 7.0 / 16.0), (-1, 1, 3.0 / 16.0), (0, 1, 5.0 / 16.0), (1, 1, 1.0 / 16.0)];
const ATKINSON: [(i32, i32, f32); 6] = [
    (1, 0, 0.125),
    (2, 0, 0.125),
    (-1, 1, 0.125),
    (0, 1, 0.125),
    (1, 1, 0.125),
    (0, 2, 0.125),
];

/// The 8 by 8 ordered dither matrix, with values from 0 to 63.
fn bayer_8(x: u32, y: u32) -> f32 {
    let (x, y) = (x % 8, y % 8);
    let mut value = 0u32;
    // Interleaving the bits of x ^ y and y, low bits first, builds the matrix.
    for bit in 0..3 {
        value = (value << 2) | ((((x ^ y) >> bit) & 1) << 1) | ((y >> bit) & 1);
    }
    value as f32
}

/// Dithers to black and white, or to a palette taken from the image.
fn dither(mut raster: Raster, params: &DitherParamsV1) -> Raster {
    let (width, height) = (raster.width as usize, raster.height as usize);
    let palette = if params.color {
        median_cut_palette(&raster, usize::from(params.palette_colors.clamp(2, 64)))
    } else {
        vec![[0.0, 0.0, 0.0], [1.0, 1.0, 1.0]]
    };
    let channels = if params.color { 3 } else { 1 };
    // Working copy of the image as floats in 0..1 so errors can add up past the byte range.
    let mut work = vec![0.0f32; width * height * channels];
    for (index, pixel) in raster.rgba.chunks_exact(4).enumerate() {
        if channels == 1 {
            work[index] = brightness(pixel);
        } else {
            for channel in 0..3 {
                work[index * 3 + channel] = channel_over_white(pixel, channel);
            }
        }
    }
    let kernel: &[(i32, i32, f32)] = match params.algorithm {
        DitherAlgorithmV1::FloydSteinberg => &FLOYD_STEINBERG,
        DitherAlgorithmV1::Atkinson => &ATKINSON,
        DitherAlgorithmV1::Ordered => &[],
    };
    // Ordered dithering nudges each pixel by the matrix before choosing the nearest color.
    let spread = if params.color { 0.5 / (palette.len() as f32).cbrt() } else { 1.0 };
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            if raster.rgba[index * 4 + 3] == 0 {
                continue;
            }
            let mut wanted = [0.0f32; 3];
            for channel in 0..channels {
                wanted[channel] = work[index * channels + channel];
            }
            if params.algorithm == DitherAlgorithmV1::Ordered {
                let bias = ((bayer_8(x as u32, y as u32) + 0.5) / 64.0 - 0.5) * spread;
                for value in wanted.iter_mut().take(channels) {
                    *value += bias;
                }
            }
            let chosen = if channels == 1 {
                let level = if wanted[0] > 0.5 { 1.0 } else { 0.0 };
                [level, level, level]
            } else {
                nearest_color(&palette, wanted)
            };
            for channel in 0..channels {
                let error = work[index * channels + channel] - chosen[channel];
                if params.algorithm != DitherAlgorithmV1::Ordered {
                    for (dx, dy, weight) in kernel {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                            continue;
                        }
                        work[(ny as usize * width + nx as usize) * channels + channel] += error * weight;
                    }
                }
            }
            let pixel = &mut raster.rgba[index * 4..index * 4 + 3];
            pixel[0] = to_byte(chosen[0]);
            pixel[1] = to_byte(chosen[1]);
            pixel[2] = to_byte(chosen[2]);
        }
    }
    raster
}

/// Returns the palette color closest to a wanted color.
fn nearest_color(palette: &[[f32; 3]], wanted: [f32; 3]) -> [f32; 3] {
    let mut best = palette[0];
    let mut best_distance = f32::MAX;
    for color in palette {
        let distance = (0..3).map(|c| (color[c] - wanted[c]).powi(2)).sum::<f32>();
        if distance < best_distance {
            best_distance = distance;
            best = *color;
        }
    }
    best
}

/// Picks `count` representative colors from the image by repeatedly splitting its color range.
fn median_cut_palette(raster: &Raster, count: usize) -> Vec<[f32; 3]> {
    let pixels = raster.rgba.len() / 4;
    let stride = (pixels / 50_000).max(1);
    let mut sample: Vec<[u8; 3]> = raster
        .rgba
        .chunks_exact(4)
        .step_by(stride)
        .filter(|pixel| pixel[3] > 0)
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    if sample.is_empty() {
        return vec![[0.0; 3], [1.0; 3]];
    }
    let mut boxes: Vec<Vec<[u8; 3]>> = vec![std::mem::take(&mut sample)];
    while boxes.len() < count {
        // Split the box with the widest spread in one channel.
        let Some((index, channel)) = boxes
            .iter()
            .enumerate()
            .filter(|(_, colors)| colors.len() > 1)
            .map(|(index, colors)| {
                let (channel, range) = (0..3)
                    .map(|channel| {
                        let low = colors.iter().map(|c| c[channel]).min().unwrap_or(0);
                        let high = colors.iter().map(|c| c[channel]).max().unwrap_or(0);
                        (channel, high - low)
                    })
                    .max_by_key(|(_, range)| *range)
                    .unwrap_or((0, 0));
                (index, channel, range)
            })
            .filter(|(_, _, range)| *range > 0)
            .max_by_key(|(_, _, range)| *range)
            .map(|(index, channel, _)| (index, channel))
        else {
            break;
        };
        let mut colors = boxes.swap_remove(index);
        colors.sort_unstable_by_key(|color| color[channel]);
        let upper = colors.split_off(colors.len() / 2);
        boxes.push(colors);
        boxes.push(upper);
    }
    boxes
        .iter()
        .filter(|colors| !colors.is_empty())
        .map(|colors| {
            let mut sum = [0.0f32; 3];
            for color in colors {
                for channel in 0..3 {
                    sum[channel] += f32::from(color[channel]);
                }
            }
            let n = colors.len() as f32 * 255.0;
            [sum[0] / n, sum[1] / n, sum[2] / n]
        })
        .collect()
}

/// Returns true when the dot at this spot of a screen cell is inked.
///
/// `fu` and `fv` are the position inside the cell from -0.5 to 0.5 and `darkness` the share of
/// the cell the ink should cover, so the dots add up to the right tone.
fn dot_inked(shape: HalftoneShapeV1, darkness: f32, fu: f32, fv: f32) -> bool {
    if darkness <= 0.0 {
        return false;
    }
    if darkness >= 1.0 {
        return true;
    }
    match shape {
        HalftoneShapeV1::Round => {
            if darkness <= std::f32::consts::FRAC_PI_4 {
                std::f32::consts::PI * (fu * fu + fv * fv) < darkness
            } else {
                // Past the point where the dots touch, the paper shows as dots in the corners.
                let (cu, cv) = (0.5 - fu.abs(), 0.5 - fv.abs());
                !(std::f32::consts::PI * (cu * cu + cv * cv) < 1.0 - darkness)
            }
        }
        HalftoneShapeV1::Square => fu.abs().max(fv.abs()) < darkness.sqrt() / 2.0,
        HalftoneShapeV1::Line => fv.abs() < darkness / 2.0,
    }
}

/// Returns how much of one output pixel a screen covers with ink, from 0 to 1.
fn screen_coverage(
    shape: HalftoneShapeV1,
    darkness: f32,
    x: f32,
    y: f32,
    (cos, sin): (f32, f32),
    cell: f32,
) -> f32 {
    if darkness <= 0.0 {
        return 0.0;
    }
    if darkness >= 1.0 {
        return 1.0;
    }
    let mut inked = 0;
    for i in 0..SUPERSAMPLES {
        for j in 0..SUPERSAMPLES {
            let px = x + (i as f32 + 0.5) / SUPERSAMPLES as f32;
            let py = y + (j as f32 + 0.5) / SUPERSAMPLES as f32;
            let u = (px * cos + py * sin) / cell;
            let v = (-px * sin + py * cos) / cell;
            if dot_inked(shape, darkness, u - u.floor() - 0.5, v - v.floor() - 0.5) {
                inked += 1;
            }
        }
    }
    inked as f32 / (SUPERSAMPLES * SUPERSAMPLES) as f32
}

fn angle_cos_sin(degrees: f64) -> (f32, f32) {
    let radians = degrees.to_radians() as f32;
    (radians.cos(), radians.sin())
}

fn parse_rgb(hex: &str, fallback: [f32; 3]) -> [f32; 3] {
    parse_hex_color(hex).map_or(fallback, |(r, g, b, _)| [r as f32, g as f32, b as f32])
}

/// Prints the image as one ink on white paper, using dots whose size follows the tone.
fn halftone(mut raster: Raster, params: &HalftoneParamsV1, dpi: f64) -> Raster {
    let cell = ((dpi / params.lpi.clamp(10.0, 300.0)) as f32).max(1.5);
    let angle = angle_cos_sin(params.angle_degrees);
    let ink = parse_rgb(&params.ink_color, [0.0; 3]);
    let width = raster.width as usize;
    for (index, pixel) in raster.rgba.chunks_exact_mut(4).enumerate() {
        if pixel[3] == 0 {
            continue;
        }
        let darkness = 1.0 - brightness(pixel);
        let (x, y) = ((index % width) as f32, (index / width) as f32);
        let coverage = screen_coverage(params.shape, darkness, x, y, angle, cell);
        for channel in 0..3 {
            pixel[channel] = to_byte(1.0 + (ink[channel] - 1.0) * coverage);
        }
    }
    raster
}

/// Cheap repeatable noise from -1 to 1 for the uneven look of newsprint ink.
fn noise(x: usize, y: usize) -> f32 {
    let mut hash = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x2c1b_3c6d);
    hash ^= hash >> 12;
    (hash & 0xffff) as f32 / 32767.5 - 1.0
}

/// Prints the image like a newspaper: a coarse screen, ink that spreads and sits slightly off.
fn newsprint(mut raster: Raster, params: &NewsprintParamsV1, dpi: f64) -> Raster {
    let cell = ((dpi / params.lpi.clamp(20.0, 200.0)) as f32).max(1.5);
    let paper = parse_rgb(&params.paper_tone, [0.95, 0.94, 0.90]);
    let gain = (params.dot_gain_percent / 100.0).clamp(0.0, 0.6) as f32;
    let offset = (params.misregistration_percent / 100.0).clamp(0.0, 1.0) as f32 * cell;
    // Cyan, magenta, yellow and black: screen angle, plate offset and the ink's color.
    let plates: &[(f64, (f32, f32), [f32; 3])] = if params.color {
        &[
            (15.0, (1.0, 0.0), [0.0, 0.68, 0.94]),
            (75.0, (0.0, 1.0), [0.93, 0.0, 0.55]),
            (0.0, (-1.0, -0.6), [1.0, 0.95, 0.0]),
            (45.0, (0.0, 0.0), [0.1, 0.1, 0.1]),
        ]
    } else {
        &[(45.0, (0.0, 0.0), [0.1, 0.1, 0.1])]
    };
    let width = raster.width as usize;
    for (index, pixel) in raster.rgba.chunks_exact_mut(4).enumerate() {
        if pixel[3] == 0 {
            continue;
        }
        let (x, y) = ((index % width) as f32, (index / width) as f32);
        let amounts = ink_amounts(pixel, params.color);
        let mut color = paper;
        for (plate, (angle, (shift_x, shift_y), ink)) in plates.iter().enumerate() {
            let wanted = amounts[if params.color { plate } else { 3 }];
            let grown = (wanted + gain * 4.0 * wanted * (1.0 - wanted)).clamp(0.0, 1.0);
            let uneven = (grown * (1.0 + 0.08 * noise(index % width, index / width))).clamp(0.0, 1.0);
            let coverage = screen_coverage(
                HalftoneShapeV1::Round,
                uneven,
                x + shift_x * offset,
                y + shift_y * offset,
                angle_cos_sin(*angle),
                cell,
            );
            for channel in 0..3 {
                color[channel] *= 1.0 - coverage * (1.0 - ink[channel]);
            }
        }
        pixel[0] = to_byte(color[0]);
        pixel[1] = to_byte(color[1]);
        pixel[2] = to_byte(color[2]);
    }
    raster
}

/// Splits a pixel into cyan, magenta, yellow and black amounts, or just black when not in color.
fn ink_amounts(pixel: &[u8], color: bool) -> [f32; 4] {
    if !color {
        return [0.0, 0.0, 0.0, 1.0 - brightness(pixel)];
    }
    let (r, g, b) = (
        channel_over_white(pixel, 0),
        channel_over_white(pixel, 1),
        channel_over_white(pixel, 2),
    );
    let black = 1.0 - r.max(g).max(b);
    if black >= 1.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let scale = 1.0 - black;
    [(1.0 - r - black) / scale, (1.0 - g - black) / scale, (1.0 - b - black) / scale, black]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(width: u32, height: u32, value: u8) -> Raster {
        let mut rgba = Vec::new();
        for _ in 0..width * height {
            rgba.extend_from_slice(&[value, value, value, 255]);
        }
        Raster { width, height, rgba }
    }

    fn mean_brightness(raster: &Raster) -> f32 {
        let total: f32 = raster.rgba.chunks_exact(4).map(brightness).sum();
        total / (raster.rgba.len() / 4) as f32
    }

    #[test]
    fn grayscale_keeps_the_requested_number_of_levels() {
        let mut raster = flat(16, 1, 0);
        for (index, pixel) in raster.rgba.chunks_exact_mut(4).enumerate() {
            pixel[0] = (index * 17) as u8;
            pixel[1] = (index * 17) as u8;
            pixel[2] = (index * 17) as u8;
        }
        let out = grayscale(raster, &GrayscaleParamsV1 { levels: 4 });
        let mut levels: Vec<u8> = out.rgba.chunks_exact(4).map(|p| p[0]).collect();
        levels.sort_unstable();
        levels.dedup();
        assert_eq!(levels.len(), 4);
    }

    #[test]
    fn black_and_white_dither_only_makes_black_and_white() {
        for algorithm in [DitherAlgorithmV1::FloydSteinberg, DitherAlgorithmV1::Atkinson, DitherAlgorithmV1::Ordered] {
            let out = dither(flat(32, 32, 128), &DitherParamsV1 { algorithm, color: false, palette_colors: 8 });
            assert!(out.rgba.chunks_exact(4).all(|p| p[0] == 0 || p[0] == 255), "{algorithm:?}");
            // The share of white pixels keeps the tone of the original.
            let mean = mean_brightness(&out);
            assert!((mean - 0.5).abs() < 0.1, "{algorithm:?} gave {mean}");
        }
    }

    #[test]
    fn color_dither_stays_within_the_palette_size() {
        let mut raster = flat(32, 32, 0);
        for (index, pixel) in raster.rgba.chunks_exact_mut(4).enumerate() {
            pixel[0] = (index % 32 * 8) as u8;
            pixel[1] = (index / 32 * 8) as u8;
            pixel[2] = 90;
        }
        let out = dither(raster, &DitherParamsV1 { algorithm: DitherAlgorithmV1::FloydSteinberg, color: true, palette_colors: 4 });
        let mut colors: Vec<[u8; 3]> = out.rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect();
        colors.sort_unstable();
        colors.dedup();
        assert!(colors.len() <= 4, "{} colors", colors.len());
    }

    #[test]
    fn halftone_dots_keep_the_tone_of_the_image() {
        for (value, shape) in [(64u8, HalftoneShapeV1::Round), (128, HalftoneShapeV1::Round), (200, HalftoneShapeV1::Square), (128, HalftoneShapeV1::Line)] {
            let params = HalftoneParamsV1 { shape, ..HalftoneParamsV1::default() };
            let out = halftone(flat(120, 120, value), &params, 300.0);
            let expected = f32::from(value) / 255.0;
            let mean = mean_brightness(&out);
            assert!((mean - expected).abs() < 0.05, "{shape:?} {value}: {mean} vs {expected}");
        }
    }

    #[test]
    fn halftone_leaves_white_blank_and_black_solid() {
        let params = HalftoneParamsV1::default();
        assert!(halftone(flat(20, 20, 255), &params, 300.0).rgba.chunks_exact(4).all(|p| p[0] == 255));
        assert!(halftone(flat(20, 20, 0), &params, 300.0).rgba.chunks_exact(4).all(|p| p[0] == 0));
    }

    #[test]
    fn newsprint_prints_on_toned_paper_and_keeps_transparency() {
        let mut raster = flat(8, 8, 255);
        raster.rgba[3] = 0;
        let out = newsprint(raster, &NewsprintParamsV1::default(), 300.0);
        // A white pixel shows the paper, which is not pure white.
        assert!(out.rgba[4] < 255);
        assert_eq!(out.rgba[3], 0);
    }

    #[test]
    fn black_and_white_newsprint_is_gray() {
        let params = NewsprintParamsV1 { color: false, ..NewsprintParamsV1::default() };
        let mut raster = flat(24, 24, 100);
        for pixel in raster.rgba.chunks_exact_mut(4) {
            pixel[0] = 200;
        }
        let out = newsprint(raster, &params, 300.0);
        let paper = parse_rgb(&params.paper_tone, [0.0; 3]);
        // With black ink alone, every pixel is the paper tone scaled equally, so the hue stays.
        for pixel in out.rgba.chunks_exact(4) {
            let ratio_r = f32::from(pixel[0]) / (paper[0] * 255.0);
            let ratio_b = f32::from(pixel[2]) / (paper[2] * 255.0);
            assert!((ratio_r - ratio_b).abs() < 0.1);
        }
    }
}
