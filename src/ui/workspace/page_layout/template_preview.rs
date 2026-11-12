//! Pictures of a template: a good-quality rendering of its page for the Save as Template dialog,
//! and the small thumbnail stored in the file.
//!
//! A template has no data, so a query table would draw nothing and a database name would be empty.
//! The picture is drawn from a copy of the template that is given placeholder content: sample
//! columns and rows for each table, "Report Title", and "Database Name". The template itself is
//! not changed.

use crate::image_support::{DEFAULT_LOSSY_QUALITY, WEBP_MIME_TYPE, encode_webp};
use crate::state::template::{AktFileV1, TemplateThumbnailV1};
use crate::state::{
    PageLayoutV1, PageObjectKindV1, QueryResult, QueryTableColumnV1, ReportAssetsV1, TextRunV1,
};
use crate::state::{ResultCell, ResultColumn, ResultRow};
use crate::ui::workspace::page_layout::renderer::cairo_draw::{PageBitmapV1, render_page_bitmap};
use crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan;

/// The placeholder query every table of the picture is bound to. Tables only look up data under a
/// query's UUID, so this is one; it belongs to no real query.
const SAMPLE_QUERY: &str = "00000000-0000-4000-8000-0000000005a1";
/// The text standing in for the report's title.
const SAMPLE_REPORT_TITLE: &str = "Report Title";
/// The text standing in for a database name.
const SAMPLE_DATABASE_NAME: &str = "Database Name";
/// How many columns and rows the sample data has.
const SAMPLE_COLUMNS: usize = 6;
const SAMPLE_ROWS: usize = 80;
/// How wide a thumbnail stored in a template is.
pub(crate) const THUMBNAIL_WIDTH_PX: f64 = 600.0;

/// A copy of the template's layout with placeholder content, and the sample data its tables show.
pub(crate) fn placeholder_content(file: &AktFileV1) -> (PageLayoutV1, QueryResult) {
    let mut layout = file.page_layout.clone();
    for object in &mut layout.objects {
        match &mut object.kind {
            PageObjectKindV1::QueryTable(frame) => {
                // About one column for every 110 points of width, so a wide table looks wide.
                let width = crate::state::length_to_points(object.frame.to_top_left_rect().width);
                let columns = ((width / 110.0).round() as usize).clamp(2, SAMPLE_COLUMNS);
                frame.query_id = String::from(SAMPLE_QUERY);
                frame.table.columns = (1..=columns)
                    .map(|index| {
                        let mut column = QueryTableColumnV1::field(
                            format!("sample-{index}"),
                            format!("Column {index}"),
                            format!("Column {index}"),
                        );
                        // A new column has no width of its own; share the table's width.
                        column.width = width / columns as f64;
                        column
                    })
                    .collect();
            }
            PageObjectKindV1::TextFrame(frame) => {
                for run in &mut frame.runs {
                    if let TextRunV1::DatabaseName { label, .. } = run {
                        *label = Some(String::from(SAMPLE_DATABASE_NAME));
                    }
                }
            }
            _ => {}
        }
    }
    let sample = QueryResult {
        columns: (1..=SAMPLE_COLUMNS)
            .map(|index| ResultColumn { name: format!("Column {index}"), source: None })
            .collect(),
        rows: (1..=SAMPLE_ROWS)
            .map(|row| ResultRow {
                values: (1..=SAMPLE_COLUMNS)
                    .map(|column| ResultCell::value(format!("Sample {row}.{column}")))
                    .collect(),
            })
            .collect(),
        row_count: SAMPLE_ROWS,
    };
    (layout, sample)
}

/// Draws the template's page, `width_px` wide, with placeholder content.
pub(crate) fn render_template_page(file: &AktFileV1, width_px: f64) -> Result<PageBitmapV1, String> {
    let (layout, sample) = placeholder_content(file);
    let plan = derive_page_render_plan(
        SAMPLE_REPORT_TITLE,
        &[String::from(SAMPLE_QUERY)],
        &layout,
        &ReportAssetsV1::default(),
        &file.attachments,
        None,
        &[Some(&sample)],
    )
    .map_err(|error| format!("The template's page could not be laid out: {error:?}"))?;
    render_page_bitmap(&plan, 0, width_px)
}

/// The bitmap's pixels as straight (not premultiplied) RGBA, row by row with no padding.
pub(crate) fn bitmap_to_rgba(bitmap: &PageBitmapV1) -> Vec<u8> {
    let (width, height) = (bitmap.width.max(0) as usize, bitmap.height.max(0) as usize);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let line = &bitmap.pixels[row * bitmap.stride..row * bitmap.stride + width * 4];
        for pixel in line.chunks_exact(4) {
            // Cairo's ARGB32 is premultiplied and, on little-endian machines, stored as B, G, R, A.
            let (b, g, r, a) = if cfg!(target_endian = "little") {
                (pixel[0], pixel[1], pixel[2], pixel[3])
            } else {
                (pixel[3], pixel[2], pixel[1], pixel[0])
            };
            let unpremultiply = |channel: u8| {
                if a == 0 || a == 255 { channel } else { ((u32::from(channel) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8 }
            };
            rgba.extend_from_slice(&[unpremultiply(r), unpremultiply(g), unpremultiply(b), a]);
        }
    }
    rgba
}

/// The thumbnail stored in a template: its page with placeholder content, as lossy WebP.
pub(crate) fn make_thumbnail(file: &AktFileV1) -> Result<TemplateThumbnailV1, String> {
    let bitmap = render_template_page(file, THUMBNAIL_WIDTH_PX)?;
    let width = bitmap.width.max(1) as u32;
    let height = bitmap.height.max(1) as u32;
    let encoded = encode_webp(&bitmap_to_rgba(&bitmap), width, height, Some(DEFAULT_LOSSY_QUALITY))?;
    Ok(TemplateThumbnailV1 {
        mime_type: String::from(WEBP_MIME_TYPE),
        width,
        height,
        data_base64: base64_encode(&encoded),
    })
}

/// Base64 text of some bytes.
pub(crate) fn base64_encode(bytes: &[u8]) -> String {
    relm4::gtk::glib::base64_encode(bytes).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use relm4::gtk;
    use crate::state::template::{TemplateExportOptions, build_template};
    use crate::state::{
        LengthV1, PageDefinitionV1, PageObjectV1, QueryTableFrameObjectV1, QueryTableObjectV1, RectV1,
        ReportAttachmentsV1, TextFrameObjectV1,
    };

    /// A page set with a table and a database name, as a template: no query, no columns.
    fn template() -> AktFileV1 {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(String::from("set"), String::from("Set"))];
        let table_bounds = RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(120.0),
            LengthV1::points(540.0),
            LengthV1::points(500.0),
        );
        let name_bounds =
            RectV1::new(LengthV1::points(36.0), LengthV1::points(40.0), LengthV1::points(300.0), LengthV1::points(24.0));
        layout.objects = vec![
            PageObjectV1::new(
                String::from("table"),
                String::from("set"),
                table_bounds,
                PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                    query_id: String::from("q"),
                    table: QueryTableObjectV1::new(),
                }),
            ),
            PageObjectV1::new(
                String::from("name"),
                String::from("set"),
                name_bounds,
                PageObjectKindV1::TextFrame(TextFrameObjectV1::database_name_widget()),
            ),
        ];
        build_template(
            &layout,
            &ReportAttachmentsV1::default(),
            "set",
            "Sample",
            "",
            None,
            &TemplateExportOptions::default(),
            1,
            None,
        )
        .expect("builds")
        .0
    }

    #[test]
    fn placeholder_content_fills_the_copy_and_leaves_the_template_alone() {
        let file = template();
        let (layout, sample) = placeholder_content(&file);
        let table = layout
            .objects
            .iter()
            .find_map(|object| match &object.kind {
                PageObjectKindV1::QueryTable(frame) => Some(frame),
                _ => None,
            })
            .unwrap();
        assert_eq!(table.query_id, SAMPLE_QUERY);
        assert!((2..=SAMPLE_COLUMNS).contains(&table.table.columns.len()));
        assert_eq!(sample.rows.len(), SAMPLE_ROWS);
        // The template still has nothing in it.
        assert!(matches!(
            &file.page_layout.objects[0].kind,
            PageObjectKindV1::QueryTable(frame) if frame.query_id.is_empty() && frame.table.columns.is_empty()
        ));
    }

    #[gtk::test]
    fn the_page_is_drawn_with_content_and_the_right_shape() {
        let bitmap = render_template_page(&template(), 300.0).expect("renders");
        assert_eq!(bitmap.width, 300);
        assert_eq!(bitmap.height, 388, "US Letter is 8.5 by 11");
        let rgba = bitmap_to_rgba(&bitmap);
        assert_eq!(rgba.len(), 300 * 388 * 4);
        let inked = rgba.chunks_exact(4).filter(|pixel| pixel[0] < 200 || pixel[1] < 200 || pixel[2] < 200).count();
        assert!(inked > 500, "the table and the database name are drawn: {inked} dark pixels");
    }

    /// Writes the placeholder picture to `$TEMPLATE_PREVIEW_PNG`, to look at it. Run by hand.
    #[gtk::test]
    #[ignore]
    fn write_the_placeholder_picture() {
        let path = std::env::var("TEMPLATE_PREVIEW_PNG").expect("TEMPLATE_PREVIEW_PNG");
        let bitmap = render_template_page(&template(), 600.0).expect("renders");
        image::RgbaImage::from_raw(bitmap.width as u32, bitmap.height as u32, bitmap_to_rgba(&bitmap))
            .expect("an image")
            .save(path)
            .expect("the PNG");
    }

    #[gtk::test]
    fn the_thumbnail_is_a_webp_of_the_page() {
        let thumbnail = make_thumbnail(&template()).expect("thumbnail");
        assert_eq!(thumbnail.mime_type, "image/webp");
        assert_eq!((thumbnail.width, thumbnail.height), (600, 776));
        let bytes = relm4::gtk::glib::base64_decode(&thumbnail.data_base64);
        let decoded = crate::image_support::decode_image_bytes(&bytes, "image/webp", None).expect("decodes");
        assert_eq!((decoded.width, decoded.height), (600, 776));
        assert!(bytes.len() < 120_000, "a thumbnail is small: {} bytes", bytes.len());
    }
}
