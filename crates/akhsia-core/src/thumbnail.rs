//! Making a thumbnail of a report file from the preview that is saved in it.
//!
//! A saved `.akh` file carries a small preview image of its report. A thumbnail is that image, scaled down to the size
//! the file manager asked for. Nothing is drawn, and nothing here needs a window or the rest of the program, so the
//! file managers can ask for many thumbnails in a row without starting the application.
//!
//! The thumbnailer of each operating system and the application share this file, and each uses part of it. A
//! thumbnailer asks for the form its platform wants: [`thumbnail_png`] for a PNG file, [`thumbnail_rgba_from_bytes`]
//! for pixels that become a bitmap, or [`preview_image_from_bytes`] for the picture as it was saved.

use std::fmt;
use std::io::Cursor;
use std::path::Path;

use base64::Engine as _;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat};
use serde::Deserialize;

use crate::akh_wrapper::{self, AKH_FLAG_TEMPLATE};

/// The largest thumbnail that is made, in pixels on a side.
pub const MAX_SIZE: u32 = 4096;
/// A preview larger than this on a side is not a preview this program saved, and is not decoded.
const MAX_PREVIEW_SIDE: u32 = 8192;

/// Why no thumbnail was made.
#[derive(Debug, PartialEq, Eq)]
pub enum ThumbnailError {
    /// The file could not be read as a report file.
    Unreadable(String),
    /// The file is not a report: it is a page set template.
    NotAReport,
    /// The report was saved without a preview.
    NoPreview,
    /// The preview is not a usable PNG image.
    BadPreview(String),
}

impl fmt::Display for ThumbnailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "the file cannot be read: {why}"),
            Self::NotAReport => f.write_str("the file is a template, not a report"),
            Self::NoPreview => f.write_str("the report has no preview"),
            Self::BadPreview(why) => write!(f, "the preview cannot be used: {why}"),
        }
    }
}

/// The part of a report file that is looked at: its preview.
#[derive(Deserialize)]
struct ReportFile {
    preview: Option<Preview>,
}

/// The preview that is saved in a report file.
#[derive(Deserialize)]
struct Preview {
    mime_type: String,
    data_base64: String,
}

/// Makes a PNG thumbnail of the report file at `path` that fits within `size` pixels on a side, with its proportions
/// kept. A preview that is smaller already is not enlarged.
pub fn thumbnail_png(path: &Path, size: u32) -> Result<Vec<u8>, ThumbnailError> {
    encode_png(&fit(&preview_image(path)?, size))
}

/// A thumbnail as pixels: 8 bits each of red, green, blue and alpha (not premultiplied), row by row from the top left.
#[derive(Debug, PartialEq, Eq)]
pub struct RgbaThumbnail {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Makes a thumbnail of a report file, given as its bytes, that fits within `size` pixels on a side, as pixels. This
/// is what a thumbnail handler that is given a stream needs: nothing is written to disk on the way.
pub fn thumbnail_rgba_from_bytes(file: &[u8], size: u32) -> Result<RgbaThumbnail, ThumbnailError> {
    let picture = fit(&preview_image_from_bytes(file)?, size).to_rgba8();
    let (width, height) = picture.dimensions();
    Ok(RgbaThumbnail { width, height, pixels: picture.into_raw() })
}

/// The preview that is saved in the report file at `path`, as it was saved.
///
/// The picture is handed out as pixels, so that whoever needs it can turn it into what its platform asks for: a PNG
/// file, a bitmap handle, or a Quick Look image.
pub fn preview_image(path: &Path) -> Result<DynamicImage, ThumbnailError> {
    let bytes = std::fs::read(path).map_err(|error| ThumbnailError::Unreadable(error.to_string()))?;
    preview_image_from_bytes(&bytes)
}

/// The same from the bytes of a report file, such as a stream that a file manager hands over.
pub fn preview_image_from_bytes(file: &[u8]) -> Result<DynamicImage, ThumbnailError> {
    let file = akh_wrapper::read_unversioned_akh_bytes(file).map_err(|error| ThumbnailError::Unreadable(format!("{error:?}")))?;
    if file.flags & AKH_FLAG_TEMPLATE != 0 {
        return Err(ThumbnailError::NotAReport);
    }
    preview_image_from_payload(&file.payload)
}

/// The same from the JSON that a report file holds.
pub fn preview_image_from_payload(payload: &[u8]) -> Result<DynamicImage, ThumbnailError> {
    let json = std::str::from_utf8(payload).map_err(|error| ThumbnailError::Unreadable(error.to_string()))?;
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    let report: ReportFile = serde_json::from_str(json).map_err(|error| ThumbnailError::Unreadable(error.to_string()))?;
    let preview = report.preview.ok_or(ThumbnailError::NoPreview)?;
    if !preview.mime_type.eq_ignore_ascii_case("image/png") {
        return Err(ThumbnailError::BadPreview(format!("the preview is {}, not PNG", preview.mime_type)));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(preview.data_base64.trim())
        .map_err(|error| ThumbnailError::BadPreview(error.to_string()))?;
    decode_png(&bytes)
}

/// The same as [`thumbnail_png`], from the JSON that a report file holds.
pub fn thumbnail_from_payload(payload: &[u8], size: u32) -> Result<Vec<u8>, ThumbnailError> {
    encode_png(&fit(&preview_image_from_payload(payload)?, size))
}

/// Decodes a PNG that was saved as a preview.
pub fn decode_png(bytes: &[u8]) -> Result<DynamicImage, ThumbnailError> {
    let bad = |error: image::ImageError| ThumbnailError::BadPreview(error.to_string());
    // The size is read before the picture is decoded, so that a false one cannot take up the memory.
    let (width, height) = image::ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png)
        .into_dimensions()
        .map_err(bad)?;
    if width == 0 || height == 0 || width > MAX_PREVIEW_SIDE || height > MAX_PREVIEW_SIDE {
        return Err(ThumbnailError::BadPreview(format!("the preview is {width}x{height} pixels")));
    }
    image::load_from_memory_with_format(bytes, ImageFormat::Png).map_err(bad)
}

/// Scales a picture down to fit within `size` pixels on a side, with its proportions kept. A picture that fits is
/// not enlarged.
pub fn fit(picture: &DynamicImage, size: u32) -> DynamicImage {
    let size = size.clamp(1, MAX_SIZE);
    let (width, height) = picture.dimensions();
    if width > size || height > size { picture.resize(size, size, FilterType::Lanczos3) } else { picture.clone() }
}

/// Encodes a picture as a PNG.
pub fn encode_png(picture: &DynamicImage) -> Result<Vec<u8>, ThumbnailError> {
    let mut out = Cursor::new(Vec::new());
    picture.write_to(&mut out, ImageFormat::Png).map_err(|error| ThumbnailError::BadPreview(error.to_string()))?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::akh_wrapper::{RecoveryConfigV1, write_v1_akh, write_v1_akh_with_flags};

    /// A PNG of one colour.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(width, height, image::Rgba([200, 30, 30, 255])))
            .write_to(&mut out, ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    /// The JSON of a report that carries a preview.
    fn report_with(preview: &[u8]) -> String {
        format!(
            r#"{{"format_version": 8, "report": {{"title": "A report"}}, "preview": {{"mime_type": "image/png", "width": 1, "height": 1, "data_base64": "{}"}}}}"#,
            base64::engine::general_purpose::STANDARD.encode(preview)
        )
    }

    fn size_of(png_bytes: &[u8]) -> (u32, u32) {
        image::load_from_memory(png_bytes).unwrap().dimensions()
    }

    #[test]
    fn a_big_preview_is_scaled_down_with_its_proportions_kept() {
        let made = thumbnail_from_payload(report_with(&png(256, 128)).as_bytes(), 64).unwrap();
        assert_eq!(size_of(&made), (64, 32));
        let tall = thumbnail_from_payload(report_with(&png(100, 400)).as_bytes(), 128).unwrap();
        assert_eq!(size_of(&tall), (32, 128));
    }

    #[test]
    fn a_preview_that_is_small_already_is_not_enlarged() {
        let made = thumbnail_from_payload(report_with(&png(256, 137)).as_bytes(), 512).unwrap();
        assert_eq!(size_of(&made), (256, 137));
    }

    #[test]
    fn an_unusual_size_is_kept_within_bounds() {
        assert_eq!(size_of(&thumbnail_from_payload(report_with(&png(10, 10)).as_bytes(), 0).unwrap()), (1, 1));
        assert_eq!(size_of(&thumbnail_from_payload(report_with(&png(10, 10)).as_bytes(), u32::MAX).unwrap()), (10, 10));
    }

    #[test]
    fn a_report_without_a_preview_gets_no_thumbnail() {
        let json = br#"{"format_version": 8, "report": {"title": "A report"}}"#;
        assert_eq!(thumbnail_from_payload(json, 128), Err(ThumbnailError::NoPreview));
        let json = br#"{"format_version": 8, "preview": null}"#;
        assert_eq!(thumbnail_from_payload(json, 128), Err(ThumbnailError::NoPreview));
    }

    #[test]
    fn damaged_files_and_previews_are_errors_and_never_panics() {
        for payload in [&b""[..], b"not json", b"[]", b"{", &[0xff, 0xfe, 0x00][..]] {
            assert!(matches!(thumbnail_from_payload(payload, 128), Err(ThumbnailError::Unreadable(_))), "{payload:?}");
        }
        let not_base64 = br#"{"preview": {"mime_type": "image/png", "data_base64": "***"}}"#;
        assert!(matches!(thumbnail_from_payload(not_base64, 128), Err(ThumbnailError::BadPreview(_))));
        let not_png = report_with(b"this is not an image");
        assert!(matches!(thumbnail_from_payload(not_png.as_bytes(), 128), Err(ThumbnailError::BadPreview(_))));
        let truncated = report_with(&png(64, 64)[..40]);
        assert!(matches!(thumbnail_from_payload(truncated.as_bytes(), 128), Err(ThumbnailError::BadPreview(_))));
        let jpeg = r#"{"preview": {"mime_type": "image/jpeg", "data_base64": "AAAA"}}"#;
        assert!(matches!(thumbnail_from_payload(jpeg.as_bytes(), 128), Err(ThumbnailError::BadPreview(_))));
    }

    #[test]
    fn a_preview_with_a_huge_size_is_not_decoded() {
        // A PNG header that claims 60000 x 60000 pixels, in a file of a few dozen bytes.
        let mut header = png(1, 1);
        header[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        header[20..24].copy_from_slice(&60_000u32.to_be_bytes());
        let json = report_with(&header);
        assert!(matches!(thumbnail_from_payload(json.as_bytes(), 128), Err(ThumbnailError::BadPreview(_))));
    }

    #[test]
    fn a_report_file_on_disk_gets_a_thumbnail_and_a_template_does_not() {
        let dir = std::env::temp_dir().join(format!("akhsia-thumbnail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let report = dir.join("report.akh");
        write_v1_akh(&report, report_with(&png(256, 200)).as_bytes(), RecoveryConfigV1::default()).unwrap();
        assert_eq!(size_of(&thumbnail_png(&report, 128).unwrap()), (128, 100));

        let template = dir.join("template.akh");
        write_v1_akh_with_flags(&template, report_with(&png(256, 200)).as_bytes(), RecoveryConfigV1::default(), AKH_FLAG_TEMPLATE).unwrap();
        assert_eq!(thumbnail_png(&template, 128), Err(ThumbnailError::NotAReport));

        assert!(matches!(thumbnail_png(&dir.join("missing.akh"), 128), Err(ThumbnailError::Unreadable(_))));
        let garbage = dir.join("garbage.akh");
        std::fs::write(&garbage, b"\x00\x01\x02 not a report").unwrap();
        assert!(matches!(thumbnail_png(&garbage, 128), Err(ThumbnailError::Unreadable(_))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_preview_can_be_had_as_pixels_from_a_path_or_from_bytes() {
        let dir = std::env::temp_dir().join(format!("akhsia-thumbnail-bytes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let report = dir.join("report.akh");
        write_v1_akh(&report, report_with(&png(40, 30)).as_bytes(), RecoveryConfigV1::default()).unwrap();
        let from_path = preview_image(&report).unwrap();
        assert_eq!(from_path.dimensions(), (40, 30));
        let bytes = std::fs::read(&report).unwrap();
        assert_eq!(preview_image_from_bytes(&bytes).unwrap().dimensions(), (40, 30));
        // Reading from bytes is the same as reading from the file, and handles a report saved without the wrapper too.
        assert_eq!(preview_image_from_bytes(report_with(&png(8, 8)).as_bytes()).unwrap().dimensions(), (8, 8));
        assert!(preview_image_from_bytes(b"").is_err());
        let rgba = thumbnail_rgba_from_bytes(&bytes, 20).unwrap();
        assert_eq!((rgba.width, rgba.height), (20, 15));
        assert_eq!(rgba.pixels.len(), 20 * 15 * 4, "four bytes a pixel");
        assert_eq!(&rgba.pixels[..4], &[200, 30, 30, 255], "straight RGBA, as the preview was saved");
        assert!(thumbnail_rgba_from_bytes(b"not a report", 20).is_err());
        assert_eq!(fit(&from_path, 20).dimensions(), (20, 15));
        assert_eq!(fit(&from_path, 100).dimensions(), (40, 30));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
