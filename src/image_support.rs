use image::{DynamicImage, ImageFormat, RgbaImage};
use relm4::gtk;
use relm4::gtk::glib;
use std::path::{Path, PathBuf};

use crate::state::{ImageFitModeV1, ImageLinkPathV1, ImageSourceV1, ReportAttachmentsV1};

/// Maximum size for image imports in bytes (100 MB).
pub(crate) const MAX_IMAGE_SIZE_BYTES: usize = 100 * 1024 * 1024;

/// Maximum size for using original image without prompting (10 MB).
pub(crate) const IMAGE_SMALL_SIZE_BYTES: usize = 10 * 1024 * 1024;

/// Letter page width in points.
pub(crate) const LETTER_PAGE_WIDTH_POINTS: f64 = 612.0;

/// Standard image resize preset sizes as fractions of letter page width.
pub(crate) const PRESET_SMALL: f64 = LETTER_PAGE_WIDTH_POINTS / 8.0;
pub(crate) const PRESET_MEDIUM: f64 = LETTER_PAGE_WIDTH_POINTS / 4.0;
pub(crate) const PRESET_LARGE: f64 = LETTER_PAGE_WIDTH_POINTS / 2.0;
pub(crate) const PRESET_XLARGE: f64 = LETTER_PAGE_WIDTH_POINTS;

/// The most pixels a copy may have in total: a 4K frame, 3840 by 2160. Either side may be as long as that allows.
pub(crate) const MAX_COPY_PIXELS: u64 = 3840 * 2160;
/// The most a stored copy may be, once it is encoded.
pub(crate) const MAX_COPY_BYTES: usize = 20 * 1024 * 1024;

/// The format a copy of a picture is stored in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopyFormat {
    /// The PNG exactly as the user attached it.
    AsIs,
    WebpLossless,
    /// Lossy WebP at a quality from 1 to 100.
    WebpLossy(u8),
}

/// A copy of a picture, as a report would store it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RenderedCopy {
    pub(crate) bytes: Vec<u8>,
    pub(crate) mime_type: &'static str,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// Makes the copy of a PNG that a report would hold: the PNG as it is, or re-encoded as WebP, at its own size or resized
/// to `size`. A copy kept as it is cannot be resized.
pub(crate) fn render_copy(png: &[u8], format: CopyFormat, size: Option<(u32, u32)>) -> Result<RenderedCopy, String> {
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(String::from("Only PNG pictures can be copied from the chat."));
    }
    let decoded = decode_image_bytes(png, "image/png", None)?;
    let (width, height) = size.unwrap_or((decoded.width, decoded.height));
    if width == 0 || height == 0 {
        return Err(String::from("A picture needs a width and a height of at least 1 pixel."));
    }
    if u64::from(width) * u64::from(height) > MAX_COPY_PIXELS {
        return Err(format!(
            "{width}x{height} is {} pixels, more than the 3840x2160 (8,294,400 pixels) a picture may have.",
            u64::from(width) * u64::from(height)
        ));
    }
    let resized = (width, height) != (decoded.width, decoded.height);
    let rendered = match format {
        CopyFormat::AsIs => {
            if resized {
                return Err(String::from("A picture kept as it is cannot be resized. Choose a WebP format to resize it."));
            }
            RenderedCopy { bytes: png.to_vec(), mime_type: "image/png", width, height }
        }
        CopyFormat::WebpLossless | CopyFormat::WebpLossy(_) => {
            let rgba = if resized {
                let source = RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba)
                    .ok_or_else(|| String::from("The picture's pixels could not be read."))?;
                image::DynamicImage::ImageRgba8(source)
                    .resize_exact(width, height, image::imageops::FilterType::Lanczos3)
                    .to_rgba8()
                    .into_raw()
            } else {
                decoded.rgba
            };
            let quality = match format {
                CopyFormat::WebpLossy(quality) => Some(quality),
                _ => None,
            };
            RenderedCopy { bytes: encode_webp(&rgba, width, height, quality)?, mime_type: WEBP_MIME_TYPE, width, height }
        }
    };
    if rendered.bytes.len() > MAX_COPY_BYTES {
        return Err(String::from("The picture would be larger than 20 MB once encoded. Make it smaller or use a lossy format."));
    }
    Ok(rendered)
}

/// The key an embedded copy is stored under: the hash of the original file and the size the copy has. The format and
/// quality are not part of it, so a copy at the same size replaces the one a report already holds, and a copy at another
/// size is a separate copy.
pub(crate) fn embedded_copy_key(source_file_hash: &str, width: u32, height: u32) -> String {
    image_source_hash(format!("{source_file_hash} {width}x{height}").as_bytes())
}

/// Returns a stable source hash for raw image bytes using blake3.
pub(crate) fn image_source_hash(bytes: &[u8]) -> String {
    use blake3::Hasher;
    let mut hasher = Hasher::new();
    hasher.update(bytes);
    let hash = hasher.finalize();
    // Convert 32-byte hash to hex string without external crate
    let mut hex = String::with_capacity(64);
    for byte in hash.as_bytes() {
        hex.push_str(&format!("{:02x}", byte));
    }
    hex
}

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
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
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

/// Decodes one image attachment into RGBA pixels.
pub(crate) fn decode_image_attachment(
    attachment: &crate::state::ReportAttachmentV1,
) -> Result<DecodedImageV1, String> {
    let bytes = glib::base64_decode(&attachment.data_base64);

    decode_image_bytes(
        &bytes,
        &attachment.mime_type,
        attachment.original_filename.as_deref(),
    )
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

/// The MIME type of an embedded image that was re-encoded by `encode_webp`.
pub(crate) const WEBP_MIME_TYPE: &str = "image/webp";

/// The quality a lossy re-encode starts at, on a scale of 1 to 100.
pub(crate) const DEFAULT_LOSSY_QUALITY: u8 = 80;

/// Whether any pixel of RGBA data is not fully opaque.
pub(crate) fn has_transparency(rgba: &[u8]) -> bool {
    rgba.chunks_exact(4).any(|pixel| pixel[3] != 255)
}

/// Encodes RGBA pixels as WebP. `lossy_quality` of `Some(1..=100)` writes lossy WebP at that
/// quality; `None` writes lossless WebP. The alpha channel is kept in both, and left out of the
/// file when every pixel is opaque.
pub(crate) fn encode_webp(
    rgba: &[u8],
    width: u32,
    height: u32,
    lossy_quality: Option<u8>,
) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || rgba.len() != (width as usize) * (height as usize) * 4 {
        return Err(String::from("The image has no pixels to encode."));
    }
    let encoder = if has_transparency(rgba) {
        webp::Encoder::from_rgba(rgba, width, height)
    } else {
        // Without alpha the file is smaller as plain RGB.
        let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect();
        let encoded = match lossy_quality {
            Some(quality) => webp::Encoder::from_rgb(&rgb, width, height).encode(f32::from(quality.clamp(1, 100))),
            None => webp::Encoder::from_rgb(&rgb, width, height).encode_lossless(),
        };
        return Ok(encoded.to_vec());
    };
    let encoded = match lossy_quality {
        Some(quality) => encoder.encode(f32::from(quality.clamp(1, 100))),
        None => encoder.encode_lossless(),
    };
    Ok(encoded.to_vec())
}

/// Whether a WebP file holds lossy (VP8) image data, as opposed to lossless (VP8L). Anything that
/// is not a readable WebP file is reported as not lossy.
pub(crate) fn webp_is_lossy(bytes: &[u8]) -> bool {
    if bytes.len() < 16 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return false;
    }
    // The chunks follow the 12-byte header: a four-letter name, a little-endian size, the data.
    let mut offset = 12;
    while offset + 8 <= bytes.len() {
        let name = &bytes[offset..offset + 4];
        match name {
            b"VP8 " => return true,
            b"VP8L" => return false,
            _ => {}
        }
        let size = u32::from_le_bytes([bytes[offset + 4], bytes[offset + 5], bytes[offset + 6], bytes[offset + 7]])
            as usize;
        // Chunks are padded to an even length.
        offset = offset.saturating_add(8).saturating_add(size).saturating_add(size & 1);
    }
    false
}

/// Whether the source of an image was lossy: JPEG, or WebP with lossy data. Re-encoding such an
/// image losslessly would make it much larger, so the lossy option starts on for it.
pub(crate) fn source_is_lossy(mime_type: &str, bytes: &[u8]) -> bool {
    let mime_type = mime_type.to_ascii_lowercase();
    mime_type.contains("jpeg") || mime_type.contains("jpg") || (mime_type.contains("webp") && webp_is_lossy(bytes))
        || (mime_type.is_empty() && matches!(image::guess_format(bytes), Ok(ImageFormat::Jpeg)))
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

/// Returns the display path for an image based on link mode and report file path.
pub(crate) fn get_image_display_path(
    path: &ImageLinkPathV1,
    report_path: Option<&Path>,
) -> String {
    match path {
        ImageLinkPathV1::Absolute { .. } => path.display_string(),
        ImageLinkPathV1::Relative { .. } => {
            if let (Some(report_dir), Ok(relative)) = (report_path.and_then(Path::parent), path.to_path_buf()) {
                let resolved = report_dir.join(relative);
                if let Ok(rel) = resolved.strip_prefix(report_dir) {
                    // The separator after the dot is this system's, like those inside the path.
                    return format!(".{}{}", std::path::MAIN_SEPARATOR, rel.display());
                }
            }
            path.display_string()
        }
    }
}

/// Returns the default resize preset for an image based on its file size.
pub(crate) fn get_default_resize_preset(
    file_size: usize,
    original_width: u32,
    original_height: u32,
) -> Option<&'static str> {
    if file_size < IMAGE_SMALL_SIZE_BYTES {
        return Some("Use original size");
    }

    // Calculate pixel area to determine if standard sizes would exceed original
    let _original_pixels = (original_width as f64) * (original_height as f64);

    // Check each preset in descending order (largest first)
    // Only include presets that don't exceed original dimensions
    let max_width = (original_width as f64).max(1.0);
    let max_height = (original_height as f64).max(1.0);

    // Calculate preset dimensions (preserving aspect ratio)
    let xlarge_width = PRESET_XLARGE;
    let xlarge_height = xlarge_width * (max_height / max_width);

    let large_width = PRESET_LARGE;
    let large_height = large_width * (max_height / max_width);

    let medium_width = PRESET_MEDIUM;
    let medium_height = medium_width * (max_height / max_width);

    let small_width = PRESET_SMALL;
    let small_height = small_width * (max_height / max_width);

    // Return the largest available preset
    if xlarge_width <= max_width && xlarge_height <= max_height {
        Some("X-Large")
    } else if large_width <= max_width && large_height <= max_height {
        Some("Large")
    } else if medium_width <= max_width && medium_height <= max_height {
        Some("Medium")
    } else if small_width <= max_width && small_height <= max_height {
        Some("Small")
    } else {
        Some("Use original size")
    }
}

/// Returns available standard sizes that don't exceed original dimensions.
pub(crate) fn get_available_standard_sizes(
    original_width: u32,
    original_height: u32,
) -> Vec<&'static str> {
    let mut sizes = Vec::new();
    let max_width = (original_width as f64).max(1.0);
    let max_height = (original_height as f64).max(1.0);

    // Calculate aspect ratio
    let aspect_ratio = max_height / max_width;

    // Check each preset
    if PRESET_XLARGE <= max_width && (PRESET_XLARGE * aspect_ratio) <= max_height {
        sizes.push("X-Large");
    }
    if PRESET_LARGE <= max_width && (PRESET_LARGE * aspect_ratio) <= max_height {
        sizes.push("Large");
    }
    if PRESET_MEDIUM <= max_width && (PRESET_MEDIUM * aspect_ratio) <= max_height {
        sizes.push("Medium");
    }
    if PRESET_SMALL <= max_width && (PRESET_SMALL * aspect_ratio) <= max_height {
        sizes.push("Small");
    }

    sizes
}

/// Returns resized dimensions for a standard preset.
pub(crate) fn get_preset_dimensions(
    preset: &str,
    original_width: u32,
    original_height: u32,
) -> Option<(u32, u32)> {
    let max_width = (original_width as f64).max(1.0);
    let max_height = (original_height as f64).max(1.0);
    let aspect_ratio = max_height / max_width;

    let (width, height) = match preset {
        "X-Large" => (PRESET_XLARGE, PRESET_XLARGE * aspect_ratio),
        "Large" => (PRESET_LARGE, PRESET_LARGE * aspect_ratio),
        "Medium" => (PRESET_MEDIUM, PRESET_MEDIUM * aspect_ratio),
        "Small" => (PRESET_SMALL, PRESET_SMALL * aspect_ratio),
        "Use original size" => (max_width, max_height),
        _ => return None,
    };

    // Clamp to original dimensions
    let width = (width as u32).min(original_width);
    let height = (height as u32).min(original_height);

    Some((width, height))
}

/// Validates that image bytes are within the size limit.
pub(crate) fn validate_image_size(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_IMAGE_SIZE_BYTES {
        return Err(format!(
            "Image file is too large. Maximum size is {} MB.",
            MAX_IMAGE_SIZE_BYTES / (1024 * 1024)
        ));
    }
    Ok(())
}

/// Extracts pixel dimensions from image bytes without full decoding.
pub(crate) fn get_image_dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() > MAX_IMAGE_SIZE_BYTES {
        return Err(String::from("Image file is too large."));
    }

    if looks_like_svg("", None, bytes) {
        let options = resvg::usvg::Options::default();
        let tree = resvg::usvg::Tree::from_data(bytes, &options)
            .map_err(|error| format!("Unable to parse SVG image: {error}"))?;
        let size = tree.size().to_int_size();
        return Ok((size.width(), size.height()));
    }

    // Use the generic image crate API which automatically detects format
    let img =
        image::load_from_memory(bytes).map_err(|_| String::from("Unable to decode image."))?;

    Ok((img.width(), img.height()))
}

/// Sanitizes image bytes into canonical 32-bit PNG format.
pub(crate) fn sanitize_image_bytes(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() > MAX_IMAGE_SIZE_BYTES {
        return Err(String::from("Image file is too large."));
    }

    let decoded = decode_image_bytes(bytes, "", None)?;

    let mut cursor = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(
        RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba)
            .ok_or_else(|| String::from("Failed to create RGBA image"))?,
    )
    .write_to(&mut cursor, ImageFormat::Png)
    .map_err(|error| format!("Unable to encode image as PNG: {error}"))?;

    Ok(cursor.into_inner())
}

/// Detects whether an SVG file references external resources.
pub(crate) fn svg_has_external_references(bytes: &[u8]) -> Result<bool, String> {
    if !looks_like_svg("", None, bytes) {
        return Ok(false);
    }

    // Check for external href references in SVG
    // This is a conservative check that looks for href="..." patterns
    let svg_str = std::str::from_utf8(bytes).map_err(|_| String::from("SVG is not valid UTF-8"))?;

    // Look for href attributes that point to external resources
    // (excluding data: URIs which are inline)
    if svg_str.contains("href=\"http://") || svg_str.contains("href=\"https://") {
        return Ok(true);
    }

    // Check for href with file paths (not data: URIs)
    if svg_str.contains("href=\"") {
        // Simple heuristic: if there's an href without data: prefix, it might be external
        let has_href = svg_str.contains("href=\"");
        let has_data_uri = svg_str.contains("href=\"data:");
        if has_href && !has_data_uri {
            return Ok(true);
        }
    }

    Ok(false)
}

#[cfg(test)]
mod tests {
    fn test_png(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([200, 30, 30, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn a_copy_kept_as_it_is_is_the_png_unchanged() {
        let png = test_png(40, 30);
        let copy = render_copy(&png, CopyFormat::AsIs, None).unwrap();
        assert_eq!((copy.bytes.as_slice(), copy.mime_type, copy.width, copy.height), (png.as_slice(), "image/png", 40, 30));
        assert!(render_copy(&png, CopyFormat::AsIs, Some((20, 15))).is_err(), "a copy kept as it is is not resized");
    }

    #[test]
    fn a_copy_re_encoded_as_webp_has_the_size_asked_for() {
        let png = test_png(40, 30);
        let lossless = render_copy(&png, CopyFormat::WebpLossless, Some((80, 60))).unwrap();
        assert_eq!((lossless.mime_type, lossless.width, lossless.height), (WEBP_MIME_TYPE, 80, 60));
        let decoded = decode_image_bytes(&lossless.bytes, WEBP_MIME_TYPE, None).unwrap();
        assert_eq!((decoded.width, decoded.height), (80, 60));
        let lossy = render_copy(&png, CopyFormat::WebpLossy(DEFAULT_LOSSY_QUALITY), None).unwrap();
        assert_eq!((lossy.width, lossy.height), (40, 30));
        assert!(webp_is_lossy(&lossy.bytes) && !webp_is_lossy(&lossless.bytes));
    }

    #[test]
    fn a_copy_may_not_have_more_than_4k_pixels_or_be_something_other_than_a_png() {
        let png = test_png(4, 4);
        assert!(render_copy(&png, CopyFormat::WebpLossless, Some((3840, 2160))).is_ok());
        assert!(render_copy(&png, CopyFormat::WebpLossless, Some((3841, 2160))).is_err());
        assert!(render_copy(&png, CopyFormat::WebpLossless, Some((10_000, 800))).is_ok(), "a wide shape is fine while its total is within 4K");
        assert!(render_copy(&png, CopyFormat::WebpLossless, Some((10_000, 900))).is_err(), "but not when the total is over 4K");
        assert!(render_copy(&png, CopyFormat::WebpLossless, Some((0, 10))).is_err());
        assert!(render_copy(b"GIF89a", CopyFormat::AsIs, None).is_err());
    }

    #[test]
    fn an_embedded_copy_is_identified_by_its_original_file_and_its_size() {
        let original = image_source_hash(b"original bytes");
        let other = image_source_hash(b"another file");
        let at = |w: u32, h: u32| embedded_copy_key(&original, w, h);
        assert_eq!(at(800, 600), at(800, 600), "the same file at the same size is the same copy");
        assert_ne!(at(800, 600), at(600, 400), "another size is another copy");
        assert_ne!(at(800, 600), embedded_copy_key(&other, 800, 600), "another file is another copy");
        assert_ne!(at(800, 600), original, "a copy is not keyed by the original's bytes alone");
    }

    use super::*;

    /// Confirms the image hash function produces stable output.
    #[test]
    fn image_hash_function_is_stable_for_identical_bytes() {
        let bytes = b"test image data";
        let hash1 = image_source_hash(bytes);
        let hash2 = image_source_hash(bytes);

        assert_eq!(hash1, hash2);
    }

    /// Confirms oversized images are rejected before decode.
    #[test]
    fn image_bytes_over_100mb_are_rejected_before_decode() {
        let oversized = vec![0u8; MAX_IMAGE_SIZE_BYTES + 1];

        let result = validate_image_size(&oversized);

        assert!(result.is_err());
    }

    /// A smooth test picture, optionally with a see-through gradient in its alpha channel. Alpha
    /// never reaches zero, where WebP is allowed to change the color of the hidden pixel.
    fn test_picture(width: u32, height: u32, with_alpha: bool) -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let alpha = if with_alpha { 40 + (x * 3 % 200) as u8 } else { 255 };
                rgba.extend_from_slice(&[(x * 2 % 256) as u8, (y * 2 % 256) as u8, ((x + y) % 256) as u8, alpha]);
            }
        }
        rgba
    }

    /// Confirms lossless WebP gives back exactly the pixels it was given, alpha included.
    #[test]
    fn lossless_webp_round_trips_pixels_and_alpha() {
        let rgba = test_picture(64, 48, true);
        let bytes = encode_webp(&rgba, 64, 48, None).expect("encodes");
        let decoded = decode_image_bytes(&bytes, WEBP_MIME_TYPE, None).expect("decodes");
        assert_eq!((decoded.width, decoded.height), (64, 48));
        assert_eq!(decoded.rgba, rgba);
        assert!(!webp_is_lossy(&bytes));
    }

    /// Confirms lossy WebP keeps the alpha channel, and the colors close to the original.
    #[test]
    fn lossy_webp_keeps_the_alpha_channel() {
        let rgba = test_picture(64, 48, true);
        let bytes = encode_webp(&rgba, 64, 48, Some(80)).expect("encodes");
        let decoded = decode_image_bytes(&bytes, WEBP_MIME_TYPE, None).expect("decodes");
        assert!(webp_is_lossy(&bytes));
        for (before, after) in rgba.chunks_exact(4).zip(decoded.rgba.chunks_exact(4)) {
            assert_eq!(before[3], after[3], "the alpha is stored without loss");
            for channel in 0..3 {
                assert!(before[channel].abs_diff(after[channel]) < 40, "colors stay close");
            }
        }
    }

    /// Confirms an image with no transparency is written without an alpha channel.
    #[test]
    fn an_opaque_image_has_no_transparency_and_round_trips() {
        let rgba = test_picture(32, 32, false);
        assert!(!has_transparency(&rgba));
        assert!(has_transparency(&test_picture(32, 32, true)));
        let bytes = encode_webp(&rgba, 32, 32, None).expect("encodes");
        let decoded = decode_image_bytes(&bytes, WEBP_MIME_TYPE, None).expect("decodes");
        assert_eq!(decoded.rgba, rgba);
    }

    /// Confirms lossy WebP of a busy picture is smaller than lossless, and lower quality is smaller still.
    #[test]
    fn lossy_webp_is_smaller_than_lossless_and_shrinks_with_quality() {
        let mut rgba = Vec::new();
        let mut seed = 12345u32;
        for _ in 0..(128 * 128) {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 24) as u8;
            rgba.extend_from_slice(&[noise, noise.wrapping_add(40), noise / 2, 255]);
        }
        let lossless = encode_webp(&rgba, 128, 128, None).unwrap().len();
        let high = encode_webp(&rgba, 128, 128, Some(90)).unwrap().len();
        let low = encode_webp(&rgba, 128, 128, Some(30)).unwrap().len();
        assert!(high < lossless, "{high} < {lossless}");
        assert!(low < high, "{low} < {high}");
    }

    /// Confirms lossy sources are told from lossless ones by their bytes.
    #[test]
    fn lossy_sources_are_detected() {
        let rgba = test_picture(16, 16, false);
        let image = RgbaImage::from_raw(16, 16, rgba.clone()).unwrap();
        let mut jpeg = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(image.clone()).to_rgb8())
            .write_to(&mut jpeg, ImageFormat::Jpeg)
            .unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image).write_to(&mut png, ImageFormat::Png).unwrap();

        assert!(source_is_lossy("image/jpeg", &jpeg.into_inner()));
        assert!(!source_is_lossy("image/png", &png.into_inner()));
        assert!(source_is_lossy(WEBP_MIME_TYPE, &encode_webp(&rgba, 16, 16, Some(70)).unwrap()));
        assert!(!source_is_lossy(WEBP_MIME_TYPE, &encode_webp(&rgba, 16, 16, None).unwrap()));
        assert!(!webp_is_lossy(b"not a webp file at all"));
    }

    /// Confirms raster image sanitization returns PNG bytes with same dimensions.
    #[test]
    fn raster_image_sanitization_returns_png_bytes_with_same_dimensions() {
        // Create a small test image
        let rgba = RgbaImage::from_raw(10, 10, vec![255u8; 400]).unwrap();
        let mut cursor = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(rgba)
            .write_to(&mut cursor, ImageFormat::Png)
            .expect("Should encode test image");

        let bytes = cursor.into_inner();

        let sanitized = sanitize_image_bytes(&bytes).expect("Should sanitize test image");

        // Verify PNG signature
        assert_eq!(&sanitized[0..8], b"\x89PNG\r\n\x1a\n");

        // Verify dimensions
        let dimensions = get_image_dimensions(&sanitized).expect("Should get dimensions");
        assert_eq!(dimensions, (10, 10));
    }

    /// Confirms SVG with external references is detected.
    #[test]
    fn svg_external_reference_detection_returns_true_for_external_links() {
        let svg_with_external = r#"<svg xmlns="http://www.w3.org/2000/svg">
            <image href="external.png" x="0" y="0" width="100" height="100"/>
        </svg>"#;

        let has_external =
            svg_has_external_references(svg_with_external.as_bytes()).expect("Should parse SVG");

        assert!(has_external);
    }

    /// Confirms self-contained SVG without external references returns false.
    #[test]
    fn svg_without_external_reference_detection_returns_false_for_inline_only_svg() {
        let inline_svg = r#"<svg xmlns="http://www.w3.org/2000/svg">
            <rect x="0" y="0" width="100" height="100" fill="red"/>
        </svg>"#;

        let has_external =
            svg_has_external_references(inline_svg.as_bytes()).expect("Should parse SVG");

        assert!(!has_external);
    }

    /// Tagged absolute paths display their root and component list.
    #[test]
    fn image_link_mode_defaults_to_absolute_paths() {
        let path = ImageLinkPathV1::Absolute {
            root: crate::state::ImagePathRootV1::Posix,
            components: vec!["path".into(), "to".into(), "image.png".into()],
        };
        let display_path = get_image_display_path(&path, None);
        assert_eq!(display_path, "/path/to/image.png");
    }

    /// Confirms image link mode can generate relative display path.
    #[test]
    fn image_link_mode_can_generate_relative_display_path() {
        let report_path = Path::new("/home/user/report.akh");
        let source_path = ImageLinkPathV1::Relative {
            components: vec!["images".into(), "photo.png".into()],
        };
        let display_path = get_image_display_path(&source_path, Some(report_path));
        assert_eq!(display_path, if cfg!(windows) { r".\images\photo.png" } else { "./images/photo.png" });
    }

    /// Confirms image link mode preserves selected absolute path.
    #[test]
    fn image_link_mode_preserves_selected_absolute_path() {
        let path = ImageLinkPathV1::Absolute {
            root: crate::state::ImagePathRootV1::Posix,
            components: vec!["custom".into(), "path".into(), "to".into(), "image.png".into()],
        };
        let display_path = get_image_display_path(&path, None);
        assert_eq!(display_path, "/custom/path/to/image.png");
    }

    /// Relative paths remain visible even before a report location is available.
    #[test]
    fn image_link_mode_falls_back_to_absolute_when_no_report_path() {
        let path = ImageLinkPathV1::Relative {
            components: vec!["..".into(), "path".into(), "to".into(), "image.png".into()],
        };
        let display_path = get_image_display_path(&path, None);
        assert_eq!(display_path, "../path/to/image.png");
    }

    /// Confirms the standard size picker only offers presets that fit inside the source image.
    #[test]
    fn available_standard_sizes_exclude_upscaling_presets() {
        /*
         * The resize wizard should never offer a preset that makes the image
         * larger than its source dimensions. Small source images should have
         * no built-in downscale presets, while larger images should only list
         * presets that stay within the original width and height.
         */
        assert_eq!(
            get_available_standard_sizes(50, 50),
            Vec::<&'static str>::new()
        );
        assert_eq!(get_available_standard_sizes(100, 20), vec!["Small"]);
        assert_eq!(
            get_available_standard_sizes(900, 700),
            vec!["X-Large", "Large", "Medium", "Small"],
            "Only the presets that fit inside the source image should be listed."
        );

        /*
         * Verify the helper's contract directly so the dropdown can never
         * reintroduce an option that would upscale the source image.
         */
        for preset in get_available_standard_sizes(900, 700) {
            let dimensions = get_preset_dimensions(preset, 900, 700)
                .expect("preset dimensions should always resolve for listed presets");
            assert!(
                dimensions.0 <= 900 && dimensions.1 <= 700,
                "Preset {preset} would upscale the source image."
            );
        }
    }
}

/// Resolves an image source to renderable bytes.
/// Returns None if the image cannot be resolved or decoded.
pub(crate) fn resolve_image_source(
    source: &ImageSourceV1,
    attachments: &ReportAttachmentsV1,
    base_path: Option<&Path>,
) -> Result<DecodedImageV1, String> {
    match source {
        ImageSourceV1::Embedded { attachment_hash } => {
            if let Some(attachment) = attachments.attachments.get(attachment_hash) {
                decode_image_attachment(attachment)
            } else {
                Err(format!(
                    "Embedded image attachment not found: {}",
                    attachment_hash
                ))
            }
        }
        ImageSourceV1::Linked { path } => {
            let resolved_path: PathBuf = match path {
                ImageLinkPathV1::Absolute { .. } => path.to_path_buf()?,
                ImageLinkPathV1::Relative { .. } => {
                    if let Some(base) = base_path {
                        if let Some(base_dir) = base.parent() {
                            base_dir.join(path.to_path_buf()?)
                        } else {
                            return Err(String::from(
                                "Cannot resolve relative path without base directory",
                            ));
                        }
                    } else {
                        return Err(String::from(
                            "Cannot resolve relative path without report file path",
                        ));
                    }
                }
            };

            if !resolved_path.exists() {
                return Err(format!(
                    "Linked image file not found: {}",
                    resolved_path.display()
                ));
            }

            let bytes = std::fs::read(&resolved_path)
                .map_err(|e| format!("Unable to read linked image file: {e}"))?;

            let filename = resolved_path.file_name().and_then(|f| f.to_str());
            decode_image_bytes(&bytes, "", filename)
        }
    }
}

/// An image decoded once and kept as a ready-to-paint Cairo surface.
pub(crate) struct CachedImage {
    /// Original pixel width, used for fit calculations.
    pub(crate) width: u32,
    /// Original pixel height, used for fit calculations.
    pub(crate) height: u32,
    /// Surface for painting; downscaled when the original is very large.
    pub(crate) surface: gtk::cairo::ImageSurface,
}

/// Longest side kept for painting; larger photos are scaled down once.
const CACHED_IMAGE_MAX_SIDE: u32 = 3000;
/// Number of prepared images kept in memory.
const IMAGE_CACHE_LIMIT: usize = 12;

thread_local! {
    static IMAGE_CACHE: std::cell::RefCell<Vec<(String, std::rc::Rc<CachedImage>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Returns a key that changes when the image source or a linked file changes.
pub(crate) fn image_cache_key(source: &ImageSourceV1, base_path: Option<&Path>) -> String {
    let mut key = format!("{source:?}");
    if let ImageSourceV1::Linked { path } = source {
        let resolved = match path {
            ImageLinkPathV1::Absolute { .. } => path.to_path_buf().ok(),
            ImageLinkPathV1::Relative { .. } => base_path
                .and_then(Path::parent)
                .and_then(|dir| path.to_path_buf().ok().map(|relative| dir.join(relative))),
        };
        if let Some(modified) = resolved
            .and_then(|path| std::fs::metadata(path).ok())
            .and_then(|meta| meta.modified().ok())
        {
            key.push_str(&format!("@{modified:?}"));
        }
    }
    key
}

/// Resolves an image and returns its prepared surface, decoding and converting only once.
pub(crate) fn cached_image(
    source: &ImageSourceV1,
    attachments: &ReportAttachmentsV1,
    base_path: Option<&Path>,
) -> Result<std::rc::Rc<CachedImage>, String> {
    let key = image_cache_key(source, base_path);
    if let Some(hit) = IMAGE_CACHE.with(|cache| {
        cache
            .borrow()
            .iter()
            .find(|(candidate, _)| *candidate == key)
            .map(|(_, image)| image.clone())
    }) {
        return Ok(hit);
    }
    let decoded = resolve_image_source(source, attachments, base_path)?;
    if decoded.width == 0 || decoded.height == 0 {
        return Err(String::from("Decoded image is empty."));
    }
    let (width, height) = (decoded.width, decoded.height);
    let longest = width.max(height);
    let prepared = if longest > CACHED_IMAGE_MAX_SIDE {
        let scale = f64::from(CACHED_IMAGE_MAX_SIDE) / f64::from(longest);
        let new_width = ((f64::from(width) * scale).round() as u32).max(1);
        let new_height = ((f64::from(height) * scale).round() as u32).max(1);
        let source_image = RgbaImage::from_raw(width, height, decoded.rgba)
            .ok_or_else(|| String::from("Decoded image has inconsistent pixel data."))?;
        let resized = image::imageops::resize(
            &source_image,
            new_width,
            new_height,
            image::imageops::FilterType::Triangle,
        );
        DecodedImageV1 {
            width: new_width,
            height: new_height,
            rgba: resized.into_raw(),
        }
    } else {
        decoded
    };
    let surface = decoded_image_to_cairo_surface(&prepared)?;
    let image = std::rc::Rc::new(CachedImage { width, height, surface });
    IMAGE_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= IMAGE_CACHE_LIMIT {
            cache.remove(0);
        }
        cache.push((key, image.clone()));
    });
    Ok(image)
}
