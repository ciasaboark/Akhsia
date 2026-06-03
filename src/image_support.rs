use image::{DynamicImage, ImageFormat, RgbaImage};
use relm4::gtk;
use relm4::gtk::glib;
use std::path::Path;

use crate::state::{ImageAssetV1, ImageFitModeV1};

/// Stores one decoded image in RGBA pixel form for editor and export rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DecodedImageV1 {
    /// Decoded image width in pixels.
    pub(crate) width: u32,
    /// Decoded image height in pixels.
    pub(crate) height: u32,
    /// Raw RGBA pixels in row-major order.
    pub(crate) rgba: Vec<u8>,
}

/// Stores the final placement of a fitted image inside a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ImagePlacementV1 {
    /// Left edge of the rendered image in frame coordinates.
    pub(crate) x: f64,
    /// Top edge of the rendered image in frame coordinates.
    pub(crate) y: f64,
    /// Rendered image width.
    pub(crate) width: f64,
    /// Rendered image height.
    pub(crate) height: f64,
}

impl DecodedImageV1 {
    /// Returns the decoded image as an `image` crate buffer.
    pub(crate) fn as_rgba_image(&self) -> Option<RgbaImage> {
        RgbaImage::from_raw(self.width, self.height, self.rgba.clone())
    }
}

/// Decodes one embedded image asset into RGBA pixels.
pub(crate) fn decode_image_asset(asset: &ImageAssetV1) -> Result<DecodedImageV1, String> {
    let bytes = glib::base64_decode(&asset.data_base64);

    decode_image_bytes(&bytes, &asset.mime_type, asset.original_filename.as_deref())
}

/// Returns a MIME type for image bytes when the file chooser needs to persist a new asset.
pub(crate) fn guess_image_mime_type(
    bytes: &[u8],
    original_filename: Option<&str>,
) -> Option<String> {
    if looks_like_svg("", original_filename, bytes) {
        return Some(String::from("image/svg+xml"));
    }

    let format = image::guess_format(bytes).ok()?;
    let mime_type = match format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::Gif => "image/gif",
        ImageFormat::WebP => "image/webp",
        ImageFormat::Tiff => "image/tiff",
        ImageFormat::Bmp => "image/bmp",
        ImageFormat::Ico => "image/x-icon",
        ImageFormat::Pnm => "image/x-portable-anymap",
        ImageFormat::Tga => "image/x-tga",
        ImageFormat::Dds => "image/vnd.ms-dds",
        ImageFormat::Hdr => "image/vnd.radiance",
        ImageFormat::Farbfeld => "image/farbfeld",
        ImageFormat::Avif => "image/avif",
        ImageFormat::Qoi => "image/qoi",
        ImageFormat::OpenExr => "image/aces",
        _ => return None,
    };
    Some(mime_type.to_string())
}

/// Returns the filename component for one chosen file path.
pub(crate) fn file_name_for_path(path: &Path) -> Option<String> {
    path.file_name().map(|name| name.to_string_lossy().to_string())
}

/// Decodes raw image bytes into RGBA pixels.
pub(crate) fn decode_image_bytes(
    bytes: &[u8],
    mime_type: &str,
    original_filename: Option<&str>,
) -> Result<DecodedImageV1, String> {
    if looks_like_svg(mime_type, original_filename, bytes) {
        return decode_svg_bytes(bytes);
    }

    if let Ok(dynamic_image) = image::load_from_memory(bytes) {
        return Ok(dynamic_image_to_decoded_image(dynamic_image));
    }

    if looks_like_svg(mime_type, original_filename, bytes) {
        return decode_svg_bytes(bytes);
    }

    Err(String::from(
        "Unable to decode image bytes as a supported raster or SVG format.",
    ))
}

/// Returns a Cairo image surface for one decoded RGBA image.
pub(crate) fn decoded_image_to_cairo_surface(
    decoded: &DecodedImageV1,
) -> Result<gtk::cairo::ImageSurface, String> {
    if decoded.width == 0 || decoded.height == 0 {
        return Err(String::from("Decoded image is empty."));
    }

    let mut pixels = decoded.rgba.clone();
    rgba_to_premultiplied_bgra(&mut pixels);
    let stride = decoded.width.saturating_mul(4);
    gtk::cairo::ImageSurface::create_for_data(
        pixels,
        gtk::cairo::Format::ARgb32,
        decoded.width as i32,
        decoded.height as i32,
        stride as i32,
    )
    .map_err(|error| format!("Unable to create Cairo image surface: {error}"))
}

/// Converts one decoded RGBA image into raw RGB bytes and an alpha mask for PDF output.
pub(crate) fn decoded_image_to_pdf_bytes(decoded: &DecodedImageV1) -> (Vec<u8>, Vec<u8>) {
    let mut rgb = Vec::with_capacity(decoded.rgba.len() / 4 * 3);
    let mut alpha = Vec::with_capacity(decoded.rgba.len() / 4);

    for pixel in decoded.rgba.chunks_exact(4) {
        rgb.push(pixel[0]);
        rgb.push(pixel[1]);
        rgb.push(pixel[2]);
        alpha.push(pixel[3]);
    }

    (rgb, alpha)
}

/// Returns whether the payload likely contains SVG data.
fn looks_like_svg(mime_type: &str, original_filename: Option<&str>, bytes: &[u8]) -> bool {
    if mime_type.to_ascii_lowercase().contains("svg") {
        return true;
    }

    if original_filename
        .and_then(|name| name.rsplit('.').next())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
    {
        return true;
    }

    let trimmed = bytes
        .iter()
        .skip_while(|byte| byte.is_ascii_whitespace())
        .copied()
        .take(32)
        .collect::<Vec<_>>();
    trimmed.starts_with(b"<svg") || trimmed.starts_with(b"<?xml")
}

/// Decodes one SVG payload into RGBA pixels.
fn decode_svg_bytes(bytes: &[u8]) -> Result<DecodedImageV1, String> {
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(bytes, &options)
        .map_err(|error| format!("Unable to parse SVG image: {error}"))?;
    let size = tree.size().to_int_size();
    let width = size.width();
    let height = size.height();
    if width == 0 || height == 0 {
        return Err(String::from("SVG image has no renderable size."));
    }

    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| String::from("Unable to allocate SVG render pixmap."))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );

    Ok(DecodedImageV1 {
        width,
        height,
        rgba: pixmap.take(),
    })
}

/// Converts decoded RGBA pixels into premultiplied BGRA data for Cairo.
fn rgba_to_premultiplied_bgra(pixels: &mut [u8]) {
    for pixel in pixels.chunks_exact_mut(4) {
        let red = pixel[0] as u32;
        let green = pixel[1] as u32;
        let blue = pixel[2] as u32;
        let alpha = pixel[3] as u32;
        let premultiplied_red = ((red * alpha) + 127) / 255;
        let premultiplied_green = ((green * alpha) + 127) / 255;
        let premultiplied_blue = ((blue * alpha) + 127) / 255;
        pixel[0] = premultiplied_blue as u8;
        pixel[1] = premultiplied_green as u8;
        pixel[2] = premultiplied_red as u8;
        pixel[3] = alpha as u8;
    }
}

/// Converts one decoded raster image from the `image` crate into RGBA pixels.
fn dynamic_image_to_decoded_image(image: DynamicImage) -> DecodedImageV1 {
    let rgba = image.to_rgba8();
    DecodedImageV1 {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    }
}

/// Converts a decoded image into PNG bytes for fallback integrations.
pub(crate) fn decoded_image_to_png_bytes(decoded: &DecodedImageV1) -> Result<Vec<u8>, String> {
    let Some(image) = decoded.as_rgba_image() else {
        return Err(String::from("Decoded image is empty."));
    };

    let mut cursor = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|error| format!("Unable to encode image as PNG: {error}"))?;
    Ok(cursor.into_inner())
}

/// Fits one image into a frame using the requested object-fit policy.
pub(crate) fn fit_image_to_frame(
    fit_mode: ImageFitModeV1,
    frame_width: f64,
    frame_height: f64,
    image_width: u32,
    image_height: u32,
) -> ImagePlacementV1 {
    let intrinsic_width = image_width.max(1) as f64;
    let intrinsic_height = image_height.max(1) as f64;

    match fit_mode {
        ImageFitModeV1::None => ImagePlacementV1 {
            x: 0.0,
            y: 0.0,
            width: intrinsic_width,
            height: intrinsic_height,
        },
        ImageFitModeV1::Fill => ImagePlacementV1 {
            x: 0.0,
            y: 0.0,
            width: frame_width.max(0.0),
            height: frame_height.max(0.0),
        },
        ImageFitModeV1::Contain => {
            let scale = (frame_width / intrinsic_width)
                .min(frame_height / intrinsic_height)
                .min(1.0)
                .max(0.0);
            let width = intrinsic_width * scale;
            let height = intrinsic_height * scale;
            ImagePlacementV1 {
                x: ((frame_width - width) / 2.0).max(0.0),
                y: ((frame_height - height) / 2.0).max(0.0),
                width,
                height,
            }
        }
        ImageFitModeV1::Cover => {
            let scale = (frame_width / intrinsic_width)
                .max(frame_height / intrinsic_height)
                .max(0.0);
            let width = intrinsic_width * scale;
            let height = intrinsic_height * scale;
            ImagePlacementV1 {
                x: (frame_width - width) / 2.0,
                y: (frame_height - height) / 2.0,
                width,
                height,
            }
        }
    }
}
