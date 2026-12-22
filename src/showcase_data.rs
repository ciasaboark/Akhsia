//! Writes the report, connections, templates and schedules the screenshots of the website's features page are taken from. It is
//! ignored by default. Run it by hand, after `docs/tools/features/make_showcase_database.py` has written the database,
//! with the work folder and the profile's folders in the environment:
//!
//! ```text
//! SHOWCASE_WORK=/tmp/akhsia-showcase \
//! XDG_CONFIG_HOME=$SHOWCASE_WORK/profile/config XDG_DATA_HOME=$SHOWCASE_WORK/profile/data \
//! cargo test write_feature_showcase -- --ignored
//! ```
//!
//! The database is read from `$SHOWCASE_WORK/db/larkspur.sqlite`, and the report is written to
//! `$SHOWCASE_WORK/reports/Regional Sales Review.akh`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::app_settings::PreferenceStore;
use crate::formatting::{ColumnDataFormatV1, NumberFormat, NumberMode};
use crate::report_storage::save_report;
use crate::state::{PromptDataType, PromptPredefinedValuesConfig, ReportPrompt};
use crate::state::{
    ChartEntryV1, ChartObjectV1, ChartSeriesV1, ChartSummaryV1, ChartTypeV1, ConnectionFieldValue, ConnectionProfile,
    ConnectionSchema, ConnectionSchemaSource, ConnectionType, CurrentDateObjectV1, LengthV1, LineObjectV1,
    PageDefinitionV1, PageLayoutV1, PageObjectKindV1, PageObjectV1, PageOrientationV1, PageSetupV1, QueryColumnSourceV1,
    QueryTableColumnV1, QueryTableFrameObjectV1, QueryTableObjectV1, ROLE_CATEGORIES, ROLE_LABELS,
    ROLE_SPLIT_BY, ROLE_VALUES, RectV1, ReportAssetsV1, ReportAttachmentsV1, ReportDefinition, ReportLayout,
    ReportQuery, StrokeV1, TextAlignmentV1, TextFrameObjectV1, TextRunV1, TextStyleV1,
};

/// The colours of the report: those of the website, and three that go with them.
const TEAL_DEEP: &str = "#0b4a52";
const TEAL: &str = "#0e6f7a";
const TEAL_LIGHT: &str = "#7fb8bd";
const GOLD: &str = "#d4a22b";
const TERRACOTTA: &str = "#c96f4a";
const SAGE: &str = "#8a9a5b";
const SKY: &str = "#4f9da6";
const MUTED: &str = "#5b6b6e";
const GRID: &str = "#e3e8e8";

/// The connection the report reads, as it is named in the profile.
const CONNECTION: &str = "Larkspur Sales";

/// What the queries sell: each line's quantity and price, less its discount.
const REVENUE: &str = "i.quantity * i.unit_price * (1 - i.discount)";

/// The joins every query shares, from the order lines to their region and category.
const FROM: &str = "FROM order_items i\n\
     JOIN orders o ON o.id = i.order_id\n\
     JOIN customers c ON c.id = o.customer_id\n\
     JOIN regions r ON r.id = c.region_id\n\
     JOIN products p ON p.id = i.product_id\n\
     JOIN categories cat ON cat.id = p.category_id";

/// The rows of the region the prompt asks for, or of every region.
const REGION_FILTER: &str = "(??region?? = 'All regions' OR r.name = ??region??)";

fn rect(x: f64, y: f64, width: f64, height: f64) -> RectV1 {
    RectV1::new(LengthV1::points(x), LengthV1::points(y), LengthV1::points(width), LengthV1::points(height))
}

fn style(size: f64, bold: bool, color: &str, alignment: TextAlignmentV1) -> TextStyleV1 {
    TextStyleV1 { font_size: LengthV1::points(size), bold, color: color.to_string(), alignment, ..TextStyleV1::default() }
}

fn text(runs: Vec<TextRunV1>, style: TextStyleV1) -> PageObjectKindV1 {
    PageObjectKindV1::TextFrame(TextFrameObjectV1 { runs, style, ..TextFrameObjectV1::default() })
}

fn literal(value: &str) -> TextRunV1 {
    TextRunV1::Literal { value: value.to_string() }
}

fn query(name: &str, sql: &str) -> ReportQuery {
    ReportQuery {
        query_uuid: ReportQuery::new_uuid(),
        name: name.to_string(),
        sql_variant: String::from("Generic SQL"),
        query_text: sql.to_string(),
        // As the query editor stores them: the region marker is a prompt, not text.
        query_parts: crate::ui::query_parts_from_rendered_text(sql, &[String::from("region")]),
        connection_name: Some(CONNECTION.to_string()),
    }
}

fn field(name: &str) -> QueryColumnSourceV1 {
    QueryColumnSourceV1::Field { source_id: None, name: name.to_string() }
}

/// A series reading `query`, with the given column in each role.
fn series(id: &str, query: &ReportQuery, roles: &[(&str, &str)], summary: ChartSummaryV1) -> ChartSeriesV1 {
    ChartSeriesV1 {
        id: id.to_string(),
        query_id: query.query_uuid.to_string(),
        roles: roles.iter().map(|(role, column)| (role.to_string(), vec![field(column)])).collect(),
        summary,
        ..ChartSeriesV1::default()
    }
}

/// Gives each entry of a series its colour, by the entry's key.
fn colours(series: &mut ChartSeriesV1, colours: &[(&str, &str)]) {
    for (key, colour) in colours {
        series.entries.insert(key.to_string(), ChartEntryV1 { color: Some(colour.to_string()), ..ChartEntryV1::default() });
    }
}

/// The look every chart shares: a left-aligned bold title, a quiet grid and small labels.
fn chart_style(title: &str, extra: &[(&str, Value)]) -> BTreeMap<String, Value> {
    let mut style: BTreeMap<String, Value> = [
        ("title.text", json!(title)),
        ("title.size", json!(12)),
        ("title.bold", json!(true)),
        ("title.color", json!(TEAL_DEEP)),
        ("title.align", json!("left")),
        ("legend.size", json!(9)),
        ("legend.color", json!(MUTED)),
        ("legend.marker", json!("round_rect")),
        ("x_axis.size", json!(9)),
        ("x_axis.color", json!(MUTED)),
        ("x_axis.line_color", json!(GRID)),
        ("y_axis.size", json!(9)),
        ("y_axis.color", json!(MUTED)),
        ("grid.color", json!(GRID)),
        ("chart.padding", json!(8)),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value))
    .collect();
    for (key, value) in extra {
        style.insert(key.to_string(), value.clone());
    }
    style
}

fn chart(chart_type: ChartTypeV1, series: Vec<ChartSeriesV1>, style: BTreeMap<String, Value>) -> PageObjectKindV1 {
    PageObjectKindV1::Chart(ChartObjectV1 { chart_type: Some(chart_type), series, style, ..ChartObjectV1::default() })
}

fn number(template: &str, mode: NumberMode) -> ColumnDataFormatV1 {
    ColumnDataFormatV1::Number {
        format: Some(NumberFormat { mode, template: template.to_string(), ..NumberFormat::default() }),
    }
}

fn sqlite_profile(id: u64, name: &str, description: &str, file: &Path) -> ConnectionProfile {
    ConnectionProfile {
        id,
        name: name.to_string(),
        description: Some(description.to_string()),
        connection_type: ConnectionType::Sqlite,
        driver_name: String::from("SQLite"),
        fields: vec![ConnectionFieldValue {
            key: String::from("database_file"),
            label: String::from("Database File"),
            value: file.to_string_lossy().into_owned(),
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
    }
}

fn odbc_profile(id: u64, name: &str, description: &str, driver: &str, server: &str, database: &str) -> ConnectionProfile {
    let value = |key: &str, label: &str, value: &str| ConnectionFieldValue {
        key: key.to_string(),
        label: label.to_string(),
        value: value.to_string(),
        required: true,
        mask_in_ui: false,
        exclude_from_export: false,
    };
    ConnectionProfile {
        id,
        name: name.to_string(),
        description: Some(description.to_string()),
        connection_type: ConnectionType::Odbc,
        driver_name: driver.to_string(),
        fields: vec![value("server", "Server", server), value("database", "Database", database)],
        allow_writes: false,
        supports_schemas: true,
        schemas: Vec::new(),
        schemas_fetched: false,
    }
}

/// The report: one landscape page that reviews the year's sales, for one region or all of them.
fn showcase_report() -> ReportDefinition {
    let monthly = query(
        "Monthly revenue",
        &format!(
            "SELECT strftime('%Y', o.ordered_on) AS year,\n\
             \x20      substr('JanFebMarAprMayJunJulAugSepOctNovDec', 3 * CAST(strftime('%m', o.ordered_on) AS INTEGER) - 2, 3) AS month,\n\
             \x20      ROUND(SUM({REVENUE}), 0) AS revenue\n\
             {FROM}\n\
             WHERE o.status <> 'cancelled' AND {REGION_FILTER}\n\
             GROUP BY year, strftime('%m', o.ordered_on)\n\
             ORDER BY year, strftime('%m', o.ordered_on)"
        ),
    );
    let by_region = query(
        "Revenue by region",
        &format!(
            "SELECT r.name AS region, cat.name AS category, ROUND(SUM({REVENUE}), 0) AS revenue\n\
             {FROM}\n\
             WHERE o.status <> 'cancelled' AND o.ordered_on >= '2026-01-01' AND {REGION_FILTER}\n\
             GROUP BY r.name, cat.name\n\
             ORDER BY SUM(SUM({REVENUE})) OVER (PARTITION BY r.name) DESC, cat.name"
        ),
    );
    let by_category = query(
        "Revenue by category",
        &format!(
            "SELECT cat.name AS category, ROUND(SUM({REVENUE}), 0) AS revenue\n\
             {FROM}\n\
             WHERE o.status <> 'cancelled' AND o.ordered_on >= '2026-01-01' AND {REGION_FILTER}\n\
             GROUP BY cat.name\n\
             ORDER BY revenue DESC"
        ),
    );
    let attainment = query(
        "Target attainment",
        &format!(
            "SELECT ROUND(100.0 * sold.revenue / goal.target, 1) AS attainment\n\
             FROM (SELECT SUM({REVENUE}) AS revenue\n\
             \x20     {}\n\
             \x20     WHERE o.status <> 'cancelled' AND o.ordered_on >= '2026-01-01' AND {REGION_FILTER}) AS sold,\n\
             \x20    (SELECT SUM(t.target) AS target\n\
             \x20     FROM sales_targets t JOIN regions r ON r.id = t.region_id\n\
             \x20     WHERE t.year = 2026 AND {REGION_FILTER}) AS goal",
            FROM.replace('\n', "\n      ")
        ),
    );
    let top_products = query(
        "Top products",
        &format!(
            "SELECT p.name AS product, SUM(i.quantity) AS units, ROUND(SUM({REVENUE}), 2) AS revenue\n\
             {FROM}\n\
             WHERE o.status <> 'cancelled' AND o.ordered_on >= '2026-01-01' AND {REGION_FILTER}\n\
             GROUP BY p.id\n\
             ORDER BY revenue DESC\n\
             LIMIT 8"
        ),
    );

    // Revenue by month, this year over last year.
    let mut trend = series("trend", &monthly, &[(ROLE_CATEGORIES, "month"), (ROLE_VALUES, "revenue"), (ROLE_SPLIT_BY, "year")], ChartSummaryV1::AsIs);
    colours(&mut trend, &[("2025", TEAL_LIGHT), ("2026", TEAL)]);
    for (key, value) in [("series.dash", json!("6,4")), ("series.marker", json!("none"))] {
        trend.entries.get_mut("2025").unwrap().style.insert(key.to_string(), value);
    }
    trend.entries.get_mut("2026").unwrap().style.insert(String::from("series.fill"), json!(true));
    let mut trend_chart = ChartObjectV1 {
        chart_type: Some(ChartTypeV1::Line),
        series: vec![trend],
        style: chart_style(
            "Monthly revenue, 2026 against 2025",
            &[("legend.position", json!("top")), ("legend.align", json!("right")), ("y_axis.prefix", json!("$")), ("y_axis.min", json!(0)), ("y_axis.max", json!(480000)), ("grid.dash", json!("4,3")), ("series.line_width", json!(2.5))],
        ),
        ..ChartObjectV1::default()
    };
    for (key, value) in [("series.smooth", json!(true)), ("series.marker", json!("circle")), ("series.marker_size", json!(4))] {
        trend_chart.series_style.insert(key.to_string(), value);
    }

    // The year's revenue against the target, on a dial.
    let gauge = chart(
        ChartTypeV1::Gauge,
        vec![{
            let mut s = series("attainment", &attainment, &[(ROLE_VALUES, "attainment")], ChartSummaryV1::Sum);
            s.name = String::from("of target");
            colours(&mut s, &[("", TEAL)]);
            s
        }],
        chart_style(
            "Revenue against target",
            &[
                ("gauge.min", json!(0)),
                ("gauge.max", json!(120)),
                ("gauge.arc", json!(16)),
                ("gauge.ticks", json!(6)),
                ("gauge.background", json!(GRID)),
                ("gauge.pointer", json!(false)),
                ("gauge.value_text", json!("{c}%")),
                ("legend.show", json!(false)),
            ],
        ),
    );

    // The year's revenue in each region, by category.
    let categories = [("Camping", TEAL), ("Apparel", SKY), ("Footwear", GOLD), ("Accessories", SAGE), ("Climbing", TERRACOTTA)];
    let mut regions = series("regions", &by_region, &[(ROLE_CATEGORIES, "region"), (ROLE_VALUES, "revenue"), (ROLE_SPLIT_BY, "category")], ChartSummaryV1::AsIs);
    colours(&mut regions, &categories);
    let region_chart = chart(
        ChartTypeV1::HorizontalBar,
        vec![regions],
        chart_style(
            "Revenue by region",
            // The categories' colours are explained by the legend of the chart beside it.
            &[("bars.stack", json!("stack")), ("legend.show", json!(false)), ("x_axis.prefix", json!("$")), ("y_axis.prefix", json!("$")), ("y_axis.min", json!(0)), ("y_axis.max", json!(1250000)), ("grid.dash", json!("4,3"))],
        ),
    );

    // The share of each category.
    let mut shares = series("shares", &by_category, &[(ROLE_LABELS, "category"), (ROLE_VALUES, "revenue")], ChartSummaryV1::Sum);
    colours(&mut shares, &categories);
    let share_chart = chart(
        ChartTypeV1::Pie,
        vec![shares],
        chart_style(
            "Share by category",
            &[
                ("pie.hole", json!(38)),
                ("pie.corner", json!(4)),
                ("pie.ring_gap", json!(2)),
                ("pie.labels.show", json!(false)),
                ("legend.position", json!("bottom")),
            ],
        ),
    );

    // The best-selling products, as a table.
    let mut table = QueryTableObjectV1::new();
    for (name, label, width, format) in [
        ("product", "Product", 112.0, ColumnDataFormatV1::Autodetect),
        ("units", "Units", 40.0, number("#,##0", NumberMode::Number)),
        ("revenue", "Revenue", 70.0, number("#,##0", NumberMode::Currency)),
    ] {
        let mut column = QueryTableColumnV1::field(format!("col-{name}"), name.to_string(), label.to_string());
        column.width = width;
        column.format = format;
        table.columns.push(column);
    }
    table.row_height = 19.0;
    table.header_height = 22.0;

    let mut layout = PageLayoutV1::default();
    let mut setup = PageSetupV1::default_letter_portrait();
    setup.orientation = PageOrientationV1::Landscape;
    layout.page_setup = setup.clone();
    let mut page = PageDefinitionV1::new_default(String::from("review"), String::from("Sales Review"));
    page.setup = Some(setup);
    (page.width, page.height) = (792.0, 612.0);
    page.query_id = Some(top_products.query_uuid.to_string());
    layout.page_definitions = vec![page];

    let gold_rule = StrokeV1 { color: GOLD.to_string(), width: LengthV1::points(2.0), ..StrokeV1::default() };
    let thin_rule = StrokeV1 { color: GRID.to_string(), width: LengthV1::points(1.0), ..StrokeV1::default() };
    let on = |id: &str, area: RectV1, kind: PageObjectKindV1| PageObjectV1::new(id.to_string(), String::from("review"), area, kind);
    let mut date = CurrentDateObjectV1::new(Some(String::from("MMMM D, YYYY")));
    date.style = style(9.5, false, MUTED, TextAlignmentV1::Right);
    layout.objects = vec![
        on("title", rect(36.0, 26.0, 470.0, 30.0), text(vec![TextRunV1::ReportTitle], style(22.0, true, TEAL_DEEP, TextAlignmentV1::Left))),
        on("subtitle", rect(36.0, 58.0, 470.0, 16.0), text(vec![literal("Larkspur Supply Co.  \u{b7}  Fiscal year 2026  \u{b7}  Revenue in US dollars")], style(10.0, false, MUTED, TextAlignmentV1::Left))),
        on("company", rect(520.0, 30.0, 236.0, 18.0), text(vec![literal("LARKSPUR SUPPLY CO.")], style(11.0, true, GOLD, TextAlignmentV1::Right))),
        on("date", rect(520.0, 52.0, 236.0, 16.0), PageObjectKindV1::CurrentDate(date)),
        on("rule", rect(36.0, 82.0, 720.0, 2.0), PageObjectKindV1::Line(LineObjectV1::horizontal(LengthV1::points(83.0), LengthV1::points(36.0), LengthV1::points(756.0), gold_rule))),
        on("trend", rect(36.0, 94.0, 486.0, 224.0), PageObjectKindV1::Chart(trend_chart)),
        on("gauge", rect(534.0, 94.0, 222.0, 224.0), gauge),
        on("divider", rect(36.0, 326.0, 720.0, 1.0), PageObjectKindV1::Line(LineObjectV1::horizontal(LengthV1::points(326.0), LengthV1::points(36.0), LengthV1::points(756.0), thin_rule))),
        on("regions", rect(36.0, 334.0, 270.0, 232.0), region_chart),
        on("shares", rect(314.0, 334.0, 200.0, 232.0), share_chart),
        on("top-heading", rect(530.0, 340.0, 226.0, 18.0), text(vec![literal("Top products")], style(12.0, true, TEAL_DEEP, TextAlignmentV1::Left))),
        on("top", rect(530.0, 362.0, 226.0, 200.0), PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 { query_id: top_products.query_uuid.to_string(), table })),
        on("footer", rect(36.0, 578.0, 400.0, 14.0), text(vec![literal("Prepared with Akhsia  \u{b7}  For internal use")], style(8.5, false, MUTED, TextAlignmentV1::Left))),
        on("page", rect(556.0, 578.0, 200.0, 14.0), {
            let mut number = TextFrameObjectV1::page_number("Page ", "", Default::default());
            number.style = style(8.5, false, MUTED, TextAlignmentV1::Right);
            PageObjectKindV1::TextFrame(number)
        }),
    ];

    let prompt = ReportPrompt {
        variable_name: String::from("region"),
        prompt_message: String::from("Which region should the review cover?"),
        help_text: Some(String::from("Choose one region, or all of them for the company as a whole.")),
        data_type: PromptDataType::PredefinedValues(PromptPredefinedValuesConfig {
            values: ["All regions", "Northeast", "Southeast", "Midwest", "Southwest", "West"].map(String::from).to_vec(),
        }),
    };
    let queries = vec![monthly, by_region, by_category, attainment, top_products];
    ReportDefinition {
        title: String::from("Regional Sales Review"),
        description: Some(String::from("Revenue for the year by month, region and category, against the year's targets")),
        author: Some(String::from("Dana Whitfield")),
        sql_variant: String::from("Generic SQL"),
        query_text: queries[0].query_text.clone(),
        query_parts: queries[0].query_parts.clone(),
        safe_mode: true,
        connection_name: Some(CONNECTION.to_string()),
        queries,
        selected_schema: None,
        layout: ReportLayout::Page,
        page_layout: Some(layout),
        assets: ReportAssetsV1::default(),
        attachments: ReportAttachmentsV1::default(),
        zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
        prompts: vec![prompt],
    }
}

#[test]
#[ignore]
fn write_feature_showcase() {
    let work = PathBuf::from(std::env::var("SHOWCASE_WORK").expect("SHOWCASE_WORK names the work folder"));
    let database = work.join("db/larkspur.sqlite");
    assert!(database.is_file(), "write the database first with docs/tools/features/make_showcase_database.py");
    std::fs::create_dir_all(work.join("reports")).unwrap();

    PreferenceStore::open()
        .expect("the profile's preferences open")
        .set_connection_profiles(vec![
            sqlite_profile(1, CONNECTION, "Orders, customers and targets for 2025 and 2026", &database),
            odbc_profile(2, "Finance Warehouse", "General ledger and budgets", "ODBC Driver 18 for SQL Server", "fin-sql01.larkspur.example", "FinanceDW"),
            odbc_profile(3, "Inventory", "Stock levels and purchase orders", "PostgreSQL Unicode", "inventory.larkspur.example", "inventory"),
            odbc_profile(4, "Web Store", "Online orders and returns", "MySQL ODBC 9.1 Unicode Driver", "shop-db.larkspur.example", "storefront"),
        ])
        .expect("the connection profiles are saved");

    let report = showcase_report();
    save_report(&work.join("reports/Regional Sales Review.akh"), &report, None).expect("the report is saved");
    write_templates(report.page_layout.as_ref().expect("the report has pages"));
    write_schedules(&work.join("reports/Regional Sales Review.akh"), &work.join("exports"));
}

/// Schedules the report a few ways, so the Scheduled Jobs window has something to show.
fn write_schedules(report: &Path, exports: &Path) {
    use crate::application_database::ApplicationDatabase;
    use crate::scheduler::configuration::{CatchUpSelection, JobConfiguration, MissedRunPolicy, PromptRule};
    use crate::scheduler::output::CollisionPolicy;
    use crate::scheduler::outputs::OutputDefinition;
    use crate::scheduler::outputs::file::{FileOptions, ScheduledExport};
    use crate::scheduler::recurrence::ScheduleRule;

    std::fs::create_dir_all(exports).unwrap();
    let job = |cron: &str, hint: &str, region: &str, filename: &str, export: ScheduledExport| JobConfiguration {
        version: 1,
        schedule: ScheduleRule::CronLocal { expression: cron.into() },
        missed: MissedRunPolicy::Latest,
        catch_up_selection: Some(CatchUpSelection::Newest),
        avoid_output_collisions: true,
        prompts: BTreeMap::from([(String::from("region"), PromptRule::Fixed(region.into()))]),
        schema: None,
        frequency_hint: Some(hint.into()),
        output: OutputDefinition::file(FileOptions {
            folder: exports.to_path_buf(),
            filename: filename.into(),
            collision: CollisionPolicy::NumberedSuffix,
            export,
            raw_values: false,
        }),
    };
    let pdf = || ScheduledExport::Pdf { page_set_id: None, page_set_ids: Some(vec![String::from("review")]) };
    let jobs = [
        ("Weekly sales review", job("0 7 * * 1", "weekly", "All regions", "Sales review ${year}-${month}-${day}.pdf", pdf()), true),
        ("Monthly board pack", job("0 6 1 * *", "monthly", "All regions", "Board pack ${year}-${month}.xlsx", ScheduledExport::Xlsx), true),
        ("West region daily orders", job("30 5 * * *", "daily", "West", "West orders ${year}-${month}-${day}.csv",
            ScheduledExport::Csv { query_index: 4, delimiter: b',', include_headers: true }), true),
        ("Northeast weekly review", job("0 8 * * 5", "weekly", "Northeast", "Northeast ${year}-${month}-${day}.pdf", pdf()), false),
    ];

    let runtime = relm4::tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let directory = ApplicationDatabase::data_directory().unwrap();
        let mut database = ApplicationDatabase::open(&directory).await.expect("the application database opens");
        let now = crate::scheduler::manager::now();
        for (name, configuration, enabled) in jobs {
            configuration.validate().expect("the schedule is valid");
            let configuration = serde_json::to_value(&configuration).unwrap();
            database.create_job(name, report, &configuration, enabled, now).await.expect("the schedule is saved");
        }
        database.close().await.unwrap();
    });
}

/// Saves page designs as templates in the profile: the sales review, and two more of other shapes.
fn write_templates(review: &PageLayoutV1) {
    use crate::state::template::{TemplateExportOptions, build_template};
    use crate::ui::workspace::page_layout::template_preview::make_thumbnail;

    let save = |layout: &PageLayoutV1, set: &str, title: &str, description: &str, updated_ms: u64| {
        let (mut file, _) = build_template(
            layout,
            &ReportAttachmentsV1::default(),
            set,
            title,
            description,
            Some("Dana Whitfield"),
            &TemplateExportOptions::default(),
            updated_ms,
            None,
        )
        .expect("the template is built");
        file.thumbnail = Some(make_thumbnail(&file).expect("a thumbnail"));
        let data = crate::application_database::ApplicationDatabase::data_directory().expect("a data folder");
        crate::template_catalog::TemplateCatalog::for_test(&data).save(None, &file, true).expect("the template is written");
    };
    save(review, "review", "Sales Review", "Landscape dashboard: trend, target dial, regions, categories and a top-ten table", 1_798_000_000_000);

    // A portrait statement: a heading, an address block, a table of lines and a footer.
    let portrait = |set: &str, name: &str, objects: Vec<PageObjectV1>| {
        let mut layout = PageLayoutV1::default();
        layout.page_setup = PageSetupV1::default_letter_portrait();
        let mut page = PageDefinitionV1::new_default(set.to_string(), name.to_string());
        page.setup = Some(PageSetupV1::default_letter_portrait());
        layout.page_definitions = vec![page];
        layout.objects = objects;
        layout
    };
    let on = |set: &str, id: &str, area: RectV1, kind: PageObjectKindV1| PageObjectV1::new(id.to_string(), set.to_string(), area, kind);
    let gold_rule = StrokeV1 { color: GOLD.to_string(), width: LengthV1::points(2.0), ..StrokeV1::default() };
    let mut columns = QueryTableObjectV1::new();
    for (name, width) in [("Item", 220.0), ("Quantity", 80.0), ("Price", 100.0), ("Amount", 120.0)] {
        let mut column = QueryTableColumnV1::field(format!("col-{name}"), name.to_string(), name.to_string());
        column.width = width;
        columns.columns.push(column);
    }
    let statement = portrait("statement", "Customer Statement", vec![
        on("statement", "title", rect(36.0, 40.0, 360.0, 30.0), text(vec![TextRunV1::ReportTitle], style(22.0, true, TEAL_DEEP, TextAlignmentV1::Left))),
        on("statement", "company", rect(396.0, 44.0, 180.0, 18.0), text(vec![literal("LARKSPUR SUPPLY CO.")], style(11.0, true, GOLD, TextAlignmentV1::Right))),
        on("statement", "rule", rect(36.0, 84.0, 540.0, 2.0), PageObjectKindV1::Line(LineObjectV1::horizontal(LengthV1::points(85.0), LengthV1::points(36.0), LengthV1::points(576.0), gold_rule.clone()))),
        on("statement", "address", rect(36.0, 104.0, 260.0, 60.0), text(vec![literal("Customer name\nStreet address\nCity, State ZIP")], style(10.0, false, MUTED, TextAlignmentV1::Left))),
        on("statement", "lines", rect(36.0, 190.0, 540.0, 480.0), PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 { query_id: String::from("q"), table: columns })),
        on("statement", "footer", rect(36.0, 740.0, 540.0, 14.0), text(vec![literal("Thank you for your business")], style(8.5, false, MUTED, TextAlignmentV1::Center))),
    ]);
    save(&statement, "statement", "Customer Statement", "Portrait statement with an address block and a table of order lines", 1_797_000_000_000);

    let snapshot = portrait("snapshot", "Inventory Snapshot", vec![
        on("snapshot", "title", rect(36.0, 40.0, 400.0, 30.0), text(vec![TextRunV1::ReportTitle], style(22.0, true, TEAL_DEEP, TextAlignmentV1::Left))),
        on("snapshot", "rule", rect(36.0, 84.0, 540.0, 2.0), PageObjectKindV1::Line(LineObjectV1::horizontal(LengthV1::points(85.0), LengthV1::points(36.0), LengthV1::points(576.0), gold_rule))),
        on("snapshot", "chart", rect(36.0, 100.0, 540.0, 260.0), chart(ChartTypeV1::Bar, Vec::new(), chart_style("Stock on hand by category", &[]))),
        on("snapshot", "table", rect(36.0, 380.0, 540.0, 340.0), PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 { query_id: String::from("q"), table: QueryTableObjectV1::new() })),
    ]);
    save(&snapshot, "snapshot", "Inventory Snapshot", "Portrait page with a chart above a table", 1_796_000_000_000);
}

