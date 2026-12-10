//! Writes the files the template UAT runs on: a sample report with two page sets, the images it
//! uses, and a connection profile for the sample database. It is ignored by default. Run it by
//! hand with the work folder and the profile's folders in the environment:
//!
//! ```text
//! UAT_WORK=/tmp/claude-akt-templates \
//! XDG_CONFIG_HOME=$UAT_WORK/profile/config XDG_DATA_HOME=$UAT_WORK/profile/data \
//! cargo test write_template_uat_data -- --ignored
//! ```

use std::path::PathBuf;

use crate::app_settings::PreferenceStore;
use crate::image_support::{encode_webp, image_source_hash};
use crate::report_storage::save_report;
use crate::state::{
    ConnectionFieldValue, ConnectionProfile, ConnectionSchema, ConnectionSchemaSource, ConnectionType,
    ImageFrameObjectV1, ImageLinkPathKindV1, ImageLinkPathV1, ImageSourceV1, LengthV1, PageDefinitionV1, PageLayoutV1,
    PageObjectKindV1, PageObjectV1, PageSetupV1, QueryPart, QueryTableColumnV1, QueryTableFrameObjectV1,
    QueryTableObjectV1, RectV1, ReportAssetsV1, ReportAttachmentKindV1, ReportAttachmentV1, ReportAttachmentsV1,
    ReportDefinition, ReportLayout, ReportQuery, TextFrameObjectV1, TextRunV1, WatermarkObjectV1,
};

fn rect(x: f64, y: f64, width: f64, height: f64) -> RectV1 {
    RectV1::new(LengthV1::points(x), LengthV1::points(y), LengthV1::points(width), LengthV1::points(height))
}

fn literal(text: &str) -> TextFrameObjectV1 {
    TextFrameObjectV1 { runs: vec![TextRunV1::Literal { value: text.to_string() }], ..Default::default() }
}

fn gradient(width: u32, height: u32, hue: u8) -> image::RgbaImage {
    image::RgbaImage::from_fn(width, height, |x, y| {
        image::Rgba([hue.wrapping_add((x * 255 / width) as u8), (y * 255 / height) as u8, 160, 255])
    })
}

/// Writes two more templates, of other page sizes, into the templates folder of the profile, for
/// trying the sort and the page size filter of the Manage Templates window.
#[test]
#[ignore]
fn write_extra_uat_templates() {
    use crate::state::template::{TemplateExportOptions, build_template};
    use crate::state::{PageOrientationV1, PaperSizeV1};
    use crate::ui::workspace::page_layout::template_preview::make_thumbnail;

    let make = |title: &str, description: &str, paper_size: PaperSizeV1, orientation: PageOrientationV1, updated_ms: u64| {
        let mut layout = PageLayoutV1::default();
        let mut setup = PageSetupV1::default_letter_portrait();
        setup.paper_size = paper_size;
        setup.orientation = orientation;
        layout.page_setup = setup.clone();
        let mut page = PageDefinitionV1::new_default(String::from("set"), title.to_string());
        page.setup = Some(setup);
        layout.page_definitions = vec![page];
        layout.objects = vec![
            PageObjectV1::new(String::from("heading"), String::from("set"), rect(36.0, 36.0, 400.0, 30.0),
                PageObjectKindV1::TextFrame(literal(title))),
            PageObjectV1::new(String::from("table"), String::from("set"), rect(36.0, 90.0, 420.0, 300.0),
                PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                    query_id: String::from("q"),
                    table: QueryTableObjectV1::new(),
                })),
        ];
        let (mut file, _) = build_template(
            &layout,
            &ReportAttachmentsV1::default(),
            "set",
            title,
            description,
            Some("Ravi Patel"),
            &TemplateExportOptions::default(),
            updated_ms,
            None,
        )
        .expect("the template is built");
        file.thumbnail = Some(make_thumbnail(&file).expect("a thumbnail"));
        let data = crate::application_database::ApplicationDatabase::data_directory().expect("a data folder");
        crate::template_catalog::TemplateCatalog::for_test(&data).save(None, &file, true).expect("the template is written");
    };
    make("A4 Brochure", "Landscape A4 for brochures", PaperSizeV1::A4, PageOrientationV1::Landscape, 1_700_000_000_000);
    make("Tabloid Poster", "Large format, portrait", PaperSizeV1::Tabloid, PageOrientationV1::Portrait, 1_900_000_000_000);
}

#[test]
#[ignore]
fn write_template_uat_data() {
    let work = PathBuf::from(std::env::var("UAT_WORK").expect("UAT_WORK names the work folder"));
    let images = work.join("akh/images");
    std::fs::create_dir_all(&images).unwrap();
    std::fs::create_dir_all(work.join("akh/reports")).unwrap();

    // Images: a logo on disk (linked from the report), and a banner embedded in it.
    let logo = images.join("logo.png");
    gradient(160, 48, 20).save(&logo).unwrap();
    let banner = gradient(96, 32, 120);
    let banner_bytes = encode_webp(banner.as_raw(), 96, 32, None).unwrap();
    let banner_hash = image_source_hash(&banner_bytes);
    let mut attachments = ReportAttachmentsV1::default();
    attachments.attachments.insert(
        banner_hash.clone(),
        ReportAttachmentV1 {
            source_hash: banner_hash.clone(),
            kind: ReportAttachmentKindV1::Image,
            mime_type: String::from("image/webp"),
            width: Some(96),
            height: Some(32),
            data_base64: relm4::gtk::glib::base64_encode(&banner_bytes).to_string(),
            original_filename: Some(String::from("C:/Users/jane/Pictures/banner.webp")),
            source_file_hash: None,
            added_ms: None,
        },
    );
    // An image no widget uses: it must not end up in a template.
    let spare = gradient(16, 16, 200);
    let spare_bytes = encode_webp(spare.as_raw(), 16, 16, None).unwrap();
    let spare_hash = image_source_hash(&spare_bytes);
    attachments.attachments.insert(
        spare_hash.clone(),
        ReportAttachmentV1 {
            source_hash: spare_hash,
            kind: ReportAttachmentKindV1::Image,
            mime_type: String::from("image/webp"),
            width: Some(16),
            height: Some(16),
            data_base64: relm4::gtk::glib::base64_encode(&spare_bytes).to_string(),
            original_filename: Some(String::from("unused.webp")),
            source_file_hash: None,
            added_ms: None,
        },
    );

    // The connection profile, in the profile's own preferences file.
    let database = work.join("db/sales.sqlite");
    let profile = ConnectionProfile {
        id: 1,
        name: String::from("Sales DB"),
        description: Some(String::from("Sample sales database for the template UAT")),
        connection_type: ConnectionType::Sqlite,
        driver_name: String::from("SQLite"),
        fields: vec![ConnectionFieldValue {
            key: String::from("database_file"),
            label: String::from("Database File"),
            value: database.to_string_lossy().into_owned(),
            required: true,
            mask_in_ui: false,
            exclude_from_export: false,
        }],
        allow_writes: false,
        supports_schemas: false,
        schemas: vec![ConnectionSchema {
            name: String::from("main"),
            enabled: true,
            source: ConnectionSchemaSource::User,
            alias: None,
        }],
        schemas_fetched: false,
    };
    PreferenceStore::open()
        .expect("the profile's preferences open")
        .set_connection_profiles(vec![profile])
        .expect("the connection profile is saved");

    // The report: one query, two page sets.
    let sql = "SELECT o.id, c.name AS customer, p.name AS product, o.quantity, o.ordered_on, o.status \
               FROM orders o JOIN customers c ON c.id = o.customer_id JOIN products p ON p.id = o.product_id \
               ORDER BY o.id";
    let query = ReportQuery {
        query_uuid: ReportQuery::new_uuid(),
        name: String::from("Orders"),
        sql_variant: String::from("Generic SQL"),
        query_text: sql.to_string(),
        query_parts: QueryPart::from_query_text(sql.to_string()),
        connection_name: Some(String::from("Sales DB")),
    };
    let query_id = query.query_uuid.to_string();

    let mut layout = PageLayoutV1::default();
    let mut summary = PageDefinitionV1::new_default(String::from("set-a"), String::from("Sales Summary"));
    summary.query_id = Some(query_id.clone());
    summary.setup = Some(PageSetupV1::default_letter_portrait());
    let mut notes = PageDefinitionV1::new_default(String::from("set-b"), String::from("Customer Notes"));
    notes.setup = Some(PageSetupV1::default_letter_portrait());
    layout.page_definitions = vec![summary, notes];

    let mut table = QueryTableObjectV1::new();
    for (index, name) in ["id", "customer", "product", "quantity", "ordered_on", "status"].into_iter().enumerate() {
        let mut column = QueryTableColumnV1::field(format!("col-{index}"), name.to_string(), name.to_string());
        column.width = if name == "id" { 36.0 } else { 88.0 };
        table.columns.push(column);
    }
    let mut database_name = TextFrameObjectV1::database_name_widget();
    for run in &mut database_name.runs {
        if let TextRunV1::DatabaseName { query_id: id, .. } = run {
            *id = query_id.clone();
        }
    }
    let image = |source| {
        PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
            asset_id: None,
            source,
            background_color: None,
            opacity_percent: 100,
            fit_mode: Default::default(),
            render: Default::default(),
        })
    };
    let watermark = WatermarkObjectV1::new();
    layout.objects = vec![
        PageObjectV1::new(String::from("title"), String::from("set-a"), rect(36.0, 30.0, 360.0, 28.0),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::report_title_widget())),
        PageObjectV1::new(String::from("dbname"), String::from("set-a"), rect(36.0, 62.0, 300.0, 18.0),
            PageObjectKindV1::TextFrame(database_name)),
        PageObjectV1::new(String::from("note"), String::from("set-a"), rect(36.0, 86.0, 300.0, 18.0),
            PageObjectKindV1::TextFrame(literal("Confidential \u{2013} for internal use only"))),
        PageObjectV1::new(String::from("table"), String::from("set-a"), rect(36.0, 120.0, 540.0, 520.0),
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 { query_id: query_id.clone(), table })),
        PageObjectV1::new(String::from("logo-abs"), String::from("set-a"), rect(420.0, 24.0, 150.0, 45.0),
            image(ImageSourceV1::Linked {
                path: ImageLinkPathV1::from_path(&logo, ImageLinkPathKindV1::Absolute).expect("fixture image path"),
            })),
        PageObjectV1::new(String::from("logo-rel"), String::from("set-a"), rect(420.0, 72.0, 150.0, 45.0),
            image(ImageSourceV1::Linked {
                path: ImageLinkPathV1::Relative {
                    components: vec!["..".into(), "images".into(), "logo.png".into()],
                },
            })),
        PageObjectV1::new(String::from("banner"), String::from("set-a"), rect(36.0, 660.0, 180.0, 60.0),
            image(ImageSourceV1::Embedded { attachment_hash: banner_hash })),
        PageObjectV1::new(String::from("mark"), String::from("set-a"), rect(0.0, 0.0, 612.0, 792.0),
            PageObjectKindV1::Watermark(watermark)),
        PageObjectV1::new(String::from("notes-text"), String::from("set-b"), rect(36.0, 36.0, 400.0, 60.0),
            PageObjectKindV1::TextFrame(literal("Customer notes go here."))),
    ];

    let report = ReportDefinition {
        title: String::from("Quarterly Sales Report"),
        description: Some(String::from("Sample report for the template UAT")),
        author: Some(String::from("Jane Tester")),
        sql_variant: query.sql_variant.clone(),
        query_text: query.query_text.clone(),
        query_parts: query.query_parts.clone(),
        safe_mode: true,
        connection_name: Some(String::from("Sales DB")),
        queries: vec![query],
        selected_schema: None,
        layout: ReportLayout::Page,
        page_layout: Some(layout),
        assets: ReportAssetsV1::default(),
        attachments,
        zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
        prompts: Vec::new(),
    };
    save_report(&work.join("akh/reports/sales.akh"), &report, None).expect("the sample report is saved");
}

/// Writes `future.akh`: a report with a text widget, a watermark saved by a newer version and a
/// widget of a type this build does not know, for trying the warnings by hand. Run with
/// `UAT_WORK` set, like the test above.
#[test]
#[ignore]
fn write_widget_version_uat_file() {
    use crate::state::{PageSetupV1, QueryPart, ReportLayout};
    let work = PathBuf::from(std::env::var("UAT_WORK").expect("UAT_WORK names the work folder"));
    let path = work.join("akh/reports/future.akh");

    let mut layout = PageLayoutV1 {
        layout_version: 1,
        page_setup: PageSetupV1::default_letter_portrait(),
        page_definitions: vec![PageDefinitionV1::new_default(String::from("set-a"), String::from("Mixed Widgets"))],
        objects: Vec::new(),
        last_page_set_id: None,
    };
    layout.page_definitions[0].setup = Some(PageSetupV1::default_letter_portrait());
    layout.objects.push(PageObjectV1::new(
        String::from("text"),
        String::from("set-a"),
        rect(36.0, 36.0, 300.0, 24.0),
        PageObjectKindV1::TextFrame(literal("A text widget at the current version")),
    ));
    layout.objects.push(PageObjectV1::new(
        String::from("mark"),
        String::from("set-a"),
        rect(0.0, 0.0, 612.0, 792.0),
        PageObjectKindV1::Watermark(WatermarkObjectV1::new()),
    ));
    let report = ReportDefinition {
        title: String::from("Widgets From The Future"),
        description: None,
        author: None,
        sql_variant: String::from("Generic SQL"),
        query_text: String::from("select 1"),
        query_parts: QueryPart::from_query_text(String::from("select 1")),
        safe_mode: true,
        connection_name: None,
        queries: Vec::new(),
        selected_schema: None,
        layout: ReportLayout::Page,
        page_layout: Some(layout),
        assets: ReportAssetsV1::default(),
        attachments: ReportAttachmentsV1::default(),
        zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
        prompts: Vec::new(),
    };
    save_report(&path, &report, None).expect("the report is saved");

    // Rewrite the saved file by hand: the watermark gets a newer version, and a chart is added.
    let wrapped = crate::akh_wrapper::read_unversioned_akh(&path).expect("the file reads");
    let mut json: serde_json::Value = serde_json::from_slice(&wrapped.payload).expect("the payload is JSON");
    fn objects(value: &mut serde_json::Value) -> Option<&mut Vec<serde_json::Value>> {
        match value {
            serde_json::Value::Object(map) => {
                if map.get("objects").is_some_and(serde_json::Value::is_array) {
                    return map.get_mut("objects").and_then(serde_json::Value::as_array_mut);
                }
                map.values_mut().find_map(objects)
            }
            serde_json::Value::Array(items) => items.iter_mut().find_map(objects),
            _ => None,
        }
    }
    let list = objects(&mut json).expect("the layout has objects");
    let frame = list[0]["frame"].clone();
    for object in list.iter_mut() {
        if object["type"] == "watermark" {
            object["config"]["version"] = serde_json::json!(5);
            object["config"]["glow"] = serde_json::json!({ "radius": 4 });
        }
    }
    list.push(serde_json::json!({
        "id": "chart", "page_id": "set-a", "z_index": 4, "frame": frame, "type": "bar_chart",
        "config": { "version": 2, "series": [{ "field": "amount" }] },
    }));
    crate::akh_wrapper::write_v1_akh(
        &path,
        &serde_json::to_vec(&json).unwrap(),
        crate::akh_wrapper::RecoveryConfigV1::default(),
    )
    .expect("the edited file is written");
}

/// Rewrites a copy of a real report for trying the newer-version warnings by hand. It moves every
/// widget's settings under `config` (version 1), then gives a few widgets a higher version and a
/// property this build does not know. Run with `UAT_SRC` (the report to copy) and `UAT_OUT` set.
#[test]
#[ignore]
fn write_report_with_newer_widgets() {
    let source = PathBuf::from(std::env::var("UAT_SRC").expect("UAT_SRC names the report to copy"));
    let output = PathBuf::from(std::env::var("UAT_OUT").expect("UAT_OUT names the file to write"));
    let wrapped = crate::akh_wrapper::read_unversioned_akh(&source).expect("the report reads");
    let mut json: serde_json::Value = serde_json::from_slice(&wrapped.payload).expect("the payload is JSON");
    fn objects(value: &mut serde_json::Value) -> Option<&mut Vec<serde_json::Value>> {
        match value {
            serde_json::Value::Object(map) => {
                if map.get("objects").is_some_and(serde_json::Value::is_array) {
                    return map.get_mut("objects").and_then(serde_json::Value::as_array_mut);
                }
                map.values_mut().find_map(objects)
            }
            serde_json::Value::Array(items) => items.iter_mut().find_map(objects),
            _ => None,
        }
    }
    let newer = ["widget-3", "query-table-1-3", "widget-6", "header-divider-3"];
    json["format_version"] = serde_json::json!(8);
    for object in objects(&mut json).expect("the report has page objects") {
        let map = object.as_object_mut().expect("an object");
        let kind = map.remove("kind").expect("a version 7 widget has a kind");
        let mut config = serde_json::Map::new();
        for key in map.keys().cloned().collect::<Vec<_>>() {
            if !["id", "page_id", "frame", "z_index", "visible", "locked"].contains(&key.as_str()) {
                config.insert(key.clone(), map.remove(&key).unwrap());
            }
        }
        let is_newer = newer.contains(&map["id"].as_str().unwrap_or_default());
        config.insert("version".to_string(), serde_json::json!(if is_newer { 9 } else { 1 }));
        if is_newer {
            config.insert("added_in_version_9".to_string(), serde_json::json!({ "glow": 3, "mode": "fancy" }));
        }
        // Widgets named in UAT_UNKNOWN (comma separated ids) become a type this build does not know.
        let id = map["id"].as_str().unwrap_or_default().to_string();
        let unknown = std::env::var("UAT_UNKNOWN").unwrap_or_default();
        if unknown.split(',').any(|name| !name.is_empty() && name == id) {
            config.insert("version".to_string(), serde_json::json!(2));
            config.insert("chart_series".to_string(), serde_json::json!([{ "field": "amount" }]));
            map.insert("type".to_string(), serde_json::json!("bar_chart"));
        } else {
            map.insert("type".to_string(), kind);
        }
        map.insert("config".to_string(), serde_json::Value::Object(config));
    }
    crate::akh_wrapper::write_v1_akh(
        &output,
        &serde_json::to_vec(&json).unwrap(),
        crate::akh_wrapper::RecoveryConfigV1::default(),
    )
    .expect("the rewritten report is written");
}

/// Writes `heavy.akh` to `UAT_OUT`: a query of about fifteen hundred generated rows, a line chart over them and a
/// dithered photograph, so that the page set viewer has real drawing to do when it is zoomed and panned. Run it
/// like the tests above.
#[test]
#[ignore]
fn write_heavy_uat_report() {
    use crate::state::{
        ChartObjectV1, ChartSeriesV1, ChartTypeV1, DitherAlgorithmV1, DitherParamsV1, ImageRenderMethodV1,
        ImageRenderV1, QueryColumnSourceV1, ROLE_CATEGORIES, ROLE_VALUES,
    };
    let output = PathBuf::from(std::env::var("UAT_OUT").expect("UAT_OUT names the file to write"));

    let sql = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1500) \
               SELECT i AS id, 'Customer ' || i AS customer, (i * 37) % 997 AS amount, \
               'Region ' || (i % 7) AS region, 'Status ' || (i % 3) AS status, (i * i) % 211 AS score FROM n";
    let query = ReportQuery {
        query_uuid: ReportQuery::new_uuid(),
        name: String::from("Heavy"),
        sql_variant: String::from("Generic SQL"),
        query_text: sql.to_string(),
        query_parts: QueryPart::from_query_text(sql.to_string()),
        connection_name: Some(String::from("Sales DB")),
    };
    let query_id = query.query_uuid.to_string();

    // Noise has no smooth areas, so dithering it takes real work.
    let photo = image::RgbaImage::from_fn(1200, 800, |x, y| {
        let noise = (x.wrapping_mul(2_654_435_761).wrapping_add(y.wrapping_mul(40_503)) >> 8) as u8;
        image::Rgba([noise, (x * 255 / 1200) as u8, (y * 255 / 800) as u8, 255])
    });
    let photo_bytes = encode_webp(photo.as_raw(), 1200, 800, None).unwrap();
    let photo_hash = image_source_hash(&photo_bytes);
    let mut attachments = ReportAttachmentsV1::default();
    attachments.attachments.insert(
        photo_hash.clone(),
        ReportAttachmentV1 {
            source_hash: photo_hash.clone(),
            kind: ReportAttachmentKindV1::Image,
            mime_type: String::from("image/webp"),
            width: Some(1200),
            height: Some(800),
            data_base64: relm4::gtk::glib::base64_encode(&photo_bytes).to_string(),
            original_filename: Some(String::from("photo.webp")),
            source_file_hash: None,
            added_ms: None,
        },
    );

    let mut summary = PageDefinitionV1::new_default(String::from("set-a"), String::from("Customer Ledger"));
    summary.query_id = Some(query_id.clone());
    summary.setup = Some(PageSetupV1::default_letter_portrait());
    let mut layout = PageLayoutV1::default();
    layout.page_definitions = vec![summary];

    let mut table = QueryTableObjectV1::new();
    for (index, name) in ["id", "customer", "amount", "region", "status", "score"].into_iter().enumerate() {
        let mut column = QueryTableColumnV1::field(format!("col-{index}"), name.to_string(), name.to_string());
        column.width = if name == "id" { 40.0 } else { 88.0 };
        table.columns.push(column);
    }

    let mut series = ChartSeriesV1 { id: String::from("amount"), query_id: query_id.clone(), ..Default::default() };
    series.set_column(ROLE_CATEGORIES, Some(QueryColumnSourceV1::Field { source_id: None, name: String::from("id") }));
    series.set_column(ROLE_VALUES, Some(QueryColumnSourceV1::Field { source_id: None, name: String::from("amount") }));
    let chart = ChartObjectV1 { chart_type: Some(ChartTypeV1::Line), series: vec![series], ..Default::default() };

    let photo_frame = PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
        asset_id: None,
        source: ImageSourceV1::Embedded { attachment_hash: photo_hash },
        background_color: None,
        opacity_percent: 100,
        fit_mode: Default::default(),
        render: ImageRenderV1 {
            method: ImageRenderMethodV1::Dither(DitherParamsV1 {
                algorithm: DitherAlgorithmV1::FloydSteinberg,
                color: true,
                palette_colors: 16,
            }),
            dpi: 300,
        },
    });
    layout.objects = vec![
        PageObjectV1::new(String::from("title"), String::from("set-a"), rect(36.0, 30.0, 360.0, 28.0),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::report_title_widget())),
        PageObjectV1::new(String::from("table"), String::from("set-a"), rect(36.0, 80.0, 540.0, 300.0),
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 { query_id: query_id.clone(), table })),
        PageObjectV1::new(String::from("chart"), String::from("set-a"), rect(36.0, 400.0, 540.0, 300.0),
            PageObjectKindV1::Chart(chart)),
        PageObjectV1::new(String::from("photo"), String::from("set-a"), rect(36.0, 720.0, 240.0, 160.0), photo_frame),
    ];

    let report = ReportDefinition {
        title: String::from("Heavy Layout Fixture"),
        description: Some(String::from("Text, a chart and a dithered image, for judging the page viewer")),
        author: None,
        sql_variant: query.sql_variant.clone(),
        query_text: query.query_text.clone(),
        query_parts: query.query_parts.clone(),
        safe_mode: true,
        connection_name: Some(String::from("Sales DB")),
        queries: vec![query],
        selected_schema: None,
        layout: ReportLayout::Page,
        page_layout: Some(layout),
        assets: ReportAssetsV1::default(),
        attachments,
        zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
        prompts: Vec::new(),
    };
    save_report(&output, &report, None).expect("the heavy report is saved");
}
