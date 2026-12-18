use super::report_layout::{
    CurrentDateObjectV1, LengthV1, LineObjectV1, PageDefinitionV1, PageLayoutV1, PageObjectKindV1,
    PageObjectV1, PageSetupV1, QueryTableFrameObjectV1, QueryTableObjectV1, RectV1, StrokeV1,
    TextAlignmentV1, TextFrameObjectV1, TextStyleV1,
};
use uuid::Uuid;

/// Builds the default page layout shell for a report query.
pub(crate) fn build_default_page_layout_for_query(query_name: String) -> PageLayoutV1 {
    build_default_page_layout_for_query_with_uuid(query_name, None)
}

/// Builds the default page layout shell for a report query with an optional UUID.
pub(crate) fn build_default_page_layout_for_query_with_uuid(
    query_name: String,
    query_uuid: Option<Uuid>,
) -> PageLayoutV1 {
    let mut layout = PageLayoutV1::default();
    layout.page_setup = PageSetupV1::default_letter_portrait();
    layout.page_definitions = vec![PageDefinitionV1::new_default(
        "page-1".to_string(),
        "Page 1".to_string(),
    )];
    let mut title_frame = TextFrameObjectV1::literal(query_name.clone());
    title_frame.style = TextStyleV1 {
        font_size: LengthV1::points(14.0),
        bold: true,
        alignment: TextAlignmentV1::Center,
        ..TextStyleV1::default()
    };
    layout.objects.push(PageObjectV1::new(
        "report-title".to_string(),
        "page-1".to_string(),
        RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(24.0),
            LengthV1::points(360.0),
            LengthV1::points(36.0),
        ),
        PageObjectKindV1::TextFrame(title_frame),
    ));
    let mut date_frame = CurrentDateObjectV1::new(Some(
        crate::formatting::moment::DEFAULT_CURRENT_DATE_PATTERN.to_string(),
    ));
    date_frame.style = TextStyleV1 {
        font_size: LengthV1::points(10.0),
        alignment: TextAlignmentV1::Right,
        ..TextStyleV1::default()
    };
    let mut generated_date = PageObjectV1::new(
        "generated-date".to_string(),
        "page-1".to_string(),
        RectV1::new(
            LengthV1::points(396.0),
            LengthV1::points(24.0),
            LengthV1::points(180.0),
            LengthV1::points(24.0),
        ),
        PageObjectKindV1::CurrentDate(date_frame),
    );
    generated_date.z_index = 1;
    layout.objects.push(generated_date);
    let mut header_divider = PageObjectV1::new(
        "header-divider".to_string(),
        "page-1".to_string(),
        RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(72.0),
            LengthV1::points(540.0),
            LengthV1::points(1.0),
        ),
        PageObjectKindV1::Line(LineObjectV1::horizontal(
            LengthV1::points(72.0),
            LengthV1::points(36.0),
            LengthV1::points(576.0),
            StrokeV1::default(),
        )),
    );
    header_divider.z_index = 2;
    layout.objects.push(header_divider);
    let mut query_table = PageObjectV1::new(
        "query-table-1".to_string(),
        "page-1".to_string(),
        RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(96.0),
            LengthV1::points(540.0),
            LengthV1::points(600.0),
        ),
        PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
            query_id: query_uuid.map(|uuid| uuid.to_string()).unwrap_or_default(),
            table: QueryTableObjectV1::new(),
        }),
    );
    query_table.z_index = 3;
    layout.objects.push(query_table);

    layout
}

/// Builds the default page layout shell for a list of report queries.
pub(crate) fn build_default_page_layout_for_queries(
    query_names: &[String],
    query_uuids: &[Uuid],
) -> PageLayoutV1 {
    let query_names = if query_names.is_empty() {
        vec![String::from("Query 1")]
    } else {
        query_names.to_vec()
    };

    let mut layout = PageLayoutV1::default();
    layout.page_setup = PageSetupV1::default_letter_portrait();

    for (index, query_name) in query_names.iter().enumerate() {
        let query_uuid = query_uuids.get(index).copied();
        let page_number = index + 1;
        let page_id = format!("page-{page_number}");
        let page_name = if query_name.trim().is_empty() {
            format!("Page Set {page_number}")
        } else {
            query_name.clone()
        };
        let mut query_layout =
            build_default_page_layout_for_query_with_uuid(query_name.clone(), query_uuid);

        layout
            .page_definitions
            .push(PageDefinitionV1::new_default(page_id.clone(), page_name));
        for object in &mut query_layout.objects {
            object.page_id = page_id.clone();
            object.id = format!("{}-{page_number}", object.id);
        }
        layout.objects.extend(query_layout.objects);
    }

    layout
}

#[cfg(test)]
mod tests {
    use super::build_default_page_layout_for_query;
    use crate::state::report_layout::{PageObjectKindV1, TextRunV1};

    #[test]
    fn build_default_page_layout_for_query_creates_one_letter_page_and_query_table() {
        /*
         * The default page report shell should be intentionally sparse at this
         * step: one letter page and one query table frame. Later plan files add
         * decorations without changing this base geometry.
         */
        let layout = build_default_page_layout_for_query("sales".to_string());

        assert_eq!(layout.layout_version, 1);
        assert_eq!(layout.page_definitions.len(), 1);
        assert_eq!(layout.page_definitions[0].id, "page-1");
        assert_eq!(layout.page_definitions[0].width, 612.0);
        assert_eq!(layout.page_definitions[0].height, 792.0);
        let query_table_object_count = layout
            .objects
            .iter()
            .filter(|object| matches!(object.kind, PageObjectKindV1::QueryTable(_)))
            .count();
        assert_eq!(query_table_object_count, 1);

        let query_table_object = layout
            .objects
            .iter()
            .find(|object| object.id == "query-table-1")
            .expect("default page layout should include query table object");
        assert_eq!(query_table_object.page_id, "page-1");
        assert_eq!(query_table_object.frame.x.value, 36.0);
        assert_eq!(query_table_object.frame.y.value, 96.0);

        match &query_table_object.kind {
            PageObjectKindV1::QueryTable(query_table) => {
                assert!(query_table.query_id.is_empty(), "A layout built without a query UUID leaves the table unbound.");
            }
            _ => panic!("expected default page object to be a query table"),
        }
    }

    #[test]
    fn build_default_page_layout_for_query_adds_header_date_divider_and_table_in_order() {
        /*
         * The default page report should have deterministic object order and
         * z-indexes so rendering and later persistence tests can compare the
         * generated layout without sorting or guessing.
         */
        let layout = build_default_page_layout_for_query("sales".to_string());
        let object_ids: Vec<&str> = layout
            .objects
            .iter()
            .map(|object| object.id.as_str())
            .collect();
        let z_indexes: Vec<i32> = layout.objects.iter().map(|object| object.z_index).collect();

        assert_eq!(
            object_ids,
            vec![
                "report-title",
                "generated-date",
                "header-divider",
                "query-table-1",
            ]
        );
        assert_eq!(z_indexes, vec![0, 1, 2, 3]);

        match &layout.objects[0].kind {
            PageObjectKindV1::TextFrame(text_frame) => {
                assert_eq!(
                    text_frame.runs,
                    vec![TextRunV1::Literal {
                        value: "sales".to_string(),
                    }]
                );
            }
            _ => panic!("expected first object to be a literal text frame"),
        }
        match &layout.objects[1].kind {
            PageObjectKindV1::CurrentDate(date) => {
                assert_eq!(
                    date.format.as_deref(),
                    Some(crate::formatting::moment::DEFAULT_CURRENT_DATE_PATTERN)
                );
            }
            _ => panic!("expected second object to be a current date object"),
        }
        assert!(matches!(layout.objects[2].kind, PageObjectKindV1::Line(_)));
        assert!(matches!(
            layout.objects[3].kind,
            PageObjectKindV1::QueryTable(_)
        ));
    }

    /// Confirms the default layout uses a plain editable text frame for the report title.
    #[test]
    fn default_page_layout_uses_plain_text_frame_for_report_title() {
        /*
         * The title should stay editable as ordinary text so a user can rename
         * it later without changing the widget type or losing text formatting.
         */
        let layout = build_default_page_layout_for_query("sales".to_string());
        let title = layout
            .objects
            .iter()
            .find(|object| object.id == "report-title")
            .expect("Default layout should include the report title object.");

        match &title.kind {
            PageObjectKindV1::TextFrame(text_frame) => {
                assert_eq!(
                    text_frame.runs,
                    vec![TextRunV1::Literal {
                        value: "sales".to_string(),
                    }]
                );
            }
            _ => panic!("The report title should be a literal text frame, not a generated widget."),
        }
    }
}
