use super::report_layout::{PageLayoutV1, PageObjectKindV1, ReportAssetsV1};
use std::collections::HashSet;

/// Human-readable validation error for report layout files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PageLayoutValidationError {
    /// Field name that has the validation error.
    pub(crate) field: String,
    /// Human-readable error message.
    pub(crate) message: String,
}

/// Validates a page layout and returns any validation errors found.
pub(crate) fn validate_page_layout(layout: &PageLayoutV1) -> Vec<PageLayoutValidationError> {
    let mut errors: Vec<PageLayoutValidationError> = Vec::new();
    let mut seen_object_ids = HashSet::new();

    if layout.layout_version != 1 {
        errors.push(PageLayoutValidationError {
            field: "layout_version".to_string(),
            message: "layout_version must be 1".to_string(),
        });
    }

    if layout.page_definitions.is_empty() {
        errors.push(PageLayoutValidationError {
            field: "page_definitions".to_string(),
            message: "page_definitions must have at least one page".to_string(),
        });
    }

    // Object references are validated later with report-level context.
    for object in layout.objects.iter() {
        if object.id.trim().is_empty() {
            errors.push(PageLayoutValidationError {
                field: "objects.id".to_string(),
                message: "object id is required".to_string(),
            });
        } else if !seen_object_ids.insert(object.id.as_str()) {
            errors.push(PageLayoutValidationError {
                field: "objects.id".to_string(),
                message: "duplicate object id".to_string(),
            });
        }

        if object.page_id.trim().is_empty() {
            errors.push(PageLayoutValidationError {
                field: "objects.page_id".to_string(),
                message: "page id is required".to_string(),
            });
        }

        if object.frame.width.value <= 0.0 {
            errors.push(PageLayoutValidationError {
                field: "objects.frame.width".to_string(),
                message: "width must be positive".to_string(),
            });
        }

        if object.frame.height.value <= 0.0 {
            errors.push(PageLayoutValidationError {
                field: "objects.frame.height".to_string(),
                message: "height must be positive".to_string(),
            });
        }
    }

    errors
}

/// Validates a page layout with report-level references available.
pub(crate) fn validate_page_layout_with_references(
    layout: &PageLayoutV1,
    assets: &ReportAssetsV1,
    query_names: &[String],
) -> Vec<PageLayoutValidationError> {
    let mut errors = validate_page_layout(layout);

    for object in layout.objects.iter() {
        if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind {
            let asset_id = image_frame.asset_id.trim();
            if asset_id.is_empty() {
                errors.push(PageLayoutValidationError {
                    field: "objects.image_frame.asset_id".to_string(),
                    message: "image asset id is required".to_string(),
                });
            } else if assets.find_image(asset_id).is_none() {
                errors.push(PageLayoutValidationError {
                    field: "objects.image_frame.asset_id".to_string(),
                    message: "missing image asset".to_string(),
                });
            }
        } else if let PageObjectKindV1::QueryTable(query_table) = &object.kind {
            let query_name = query_table.query_name.trim();
            if query_name.is_empty() {
                errors.push(PageLayoutValidationError {
                    field: "objects.query_table.query_name".to_string(),
                    message: "query name is required".to_string(),
                });
            } else if !query_names.iter().any(|name| name == query_name) {
                errors.push(PageLayoutValidationError {
                    field: "objects.query_table.query_name".to_string(),
                    message: "missing query".to_string(),
                });
            }
        }
    }

    errors
}

#[cfg(test)]
mod tests {
    use crate::state::report_layout::{
        ImageFrameObjectV1, LengthV1, PageDefinitionV1, PageLayoutV1, PageObjectKindV1,
        PageObjectV1, QueryTableFrameObjectV1, QueryTableObjectV1, RectV1, ReportAssetsV1,
        TextFrameObjectV1, TextRunV1,
    };
    use crate::state::report_layout_validation::{
        validate_page_layout, validate_page_layout_with_references,
    };

    #[test]
    fn validate_page_layout_rejects_wrong_layout_version() {
        let mut layout = PageLayoutV1::default();
        layout.layout_version = 99;
        /*
         * This test isolates the version error. A valid page definition keeps
         * the assertion from accidentally depending on the empty-page check.
         */
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));

        let errors = validate_page_layout(&layout);

        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].field, "layout_version");
        assert!(errors[0].message.contains("must be 1"));
    }

    #[test]
    fn validate_page_layout_rejects_empty_page_definitions() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions.clear();

        let errors = validate_page_layout(&layout);

        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].field, "page_definitions");
        assert!(errors[0].message.contains("at least one page"));
    }

    #[test]
    fn validate_page_layout_rejects_blank_object_identity() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));

        layout.objects.push(PageObjectV1::new(
            "   ".to_string(),
            "".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "Hello".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        ));

        let errors = validate_page_layout(&layout);

        assert!(errors.iter().any(|e| e.field == "objects.id"));
        assert!(errors.iter().any(|e| e.field == "objects.page_id"));
    }

    #[test]
    fn validate_page_layout_rejects_non_positive_object_size() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));

        layout.objects.push(PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(0.0),
                LengthV1::points(-1.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "Hello".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        ));

        let errors = validate_page_layout(&layout);

        assert!(errors.iter().any(|e| e.field == "objects.frame.width"));
        assert!(errors.iter().any(|e| e.field == "objects.frame.height"));
    }

    #[test]
    fn validate_page_layout_rejects_blank_image_asset_id() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));
        layout.objects.push(PageObjectV1::new(
            "image-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                asset_id: " ".to_string(),
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
            }),
        ));

        let errors = validate_page_layout_with_references(&layout, &ReportAssetsV1::default(), &[]);

        let error = errors
            .iter()
            .find(|error| error.field == "objects.image_frame.asset_id")
            .expect("Blank image asset IDs should be reported.");
        assert!(error.message.contains("image asset id is required"));
    }

    #[test]
    fn validate_page_layout_rejects_missing_image_asset_reference() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));
        layout.objects.push(PageObjectV1::new(
            "image-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                asset_id: "logo".to_string(),
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
            }),
        ));
        let assets = ReportAssetsV1::default();

        let errors = validate_page_layout_with_references(&layout, &assets, &[]);

        let error = errors
            .iter()
            .find(|error| error.field == "objects.image_frame.asset_id")
            .expect("Missing image asset references should be reported.");
        assert!(error.message.contains("missing image asset"));
    }

    #[test]
    fn validate_page_layout_rejects_missing_query_table_reference() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));
        layout.objects.push(PageObjectV1::new(
            "query-table-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_name: "sales".to_string(),
                table: QueryTableObjectV1::new(),
            }),
        ));
        let assets = ReportAssetsV1::default();
        let query_names: Vec<String> = Vec::new();

        let errors = validate_page_layout_with_references(&layout, &assets, &query_names);

        let error = errors
            .iter()
            .find(|error| error.field == "objects.query_table.query_name")
            .expect("Missing query table references should be reported.");
        assert!(error.message.contains("missing query"));
    }

    #[test]
    fn validate_page_layout_rejects_duplicate_object_ids() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));

        for y in [2.0, 60.0] {
            layout.objects.push(PageObjectV1::new(
                "duplicate".to_string(),
                "page-1".to_string(),
                RectV1::new(
                    LengthV1::points(1.0),
                    LengthV1::points(y),
                    LengthV1::points(100.0),
                    LengthV1::points(50.0),
                ),
                PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                    runs: vec![TextRunV1::Literal {
                        value: "Hello".to_string(),
                    }],
                    ..TextFrameObjectV1::literal(String::new())
                }),
            ));
        }

        let errors = validate_page_layout(&layout);

        let error = errors
            .iter()
            .find(|error| error.field == "objects.id")
            .expect("Duplicate object IDs should be reported.");
        assert!(error.message.contains("duplicate object id"));
    }
}
