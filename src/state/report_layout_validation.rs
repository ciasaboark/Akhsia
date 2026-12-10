use super::report_layout::{
    PageLayoutV1, PageObjectKindV1, PageObjectV1, ReportAssetsV1, ReportAttachmentsV1,
    get_referenced_attachment_hashes,
};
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
    attachments: &crate::state::ReportAttachmentsV1,
    query_uuids: &[uuid::Uuid],
) -> Vec<PageLayoutValidationError> {
    let mut errors = validate_page_layout(layout);

    for object in layout.objects.iter() {
        if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind {
            // Support both new source field and legacy asset_id field
            let asset_id = image_frame
                .source
                .attachment_hash()
                .or(image_frame.asset_id.as_deref())
                .unwrap_or("");
            if asset_id.is_empty() {
                errors.push(PageLayoutValidationError {
                    field: "objects.image_frame.source.embedded".to_string(),
                    message: "image attachment hash is required".to_string(),
                });
            } else if assets.find_image(asset_id).is_none() && !attachments.attachments.contains_key(asset_id) {
                errors.push(PageLayoutValidationError {
                    field: "objects.image_frame.source.embedded".to_string(),
                    message: "missing image asset".to_string(),
                });
            }
        } else if let PageObjectKindV1::QueryTable(query_table) = &object.kind {
            if query_table.query_id.trim().is_empty() {
                errors.push(PageLayoutValidationError {
                    field: "objects.query_table.query_name".to_string(),
                    message: "query is required".to_string(),
                });
            } else if !query_table
                .query_uuid()
                .is_some_and(|query_uuid| query_uuids.contains(&query_uuid))
            {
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
    use crate::state::report_layout_validation::{
        validate_attachment_metadata, validate_image_attachment_references, validate_page_layout,
        validate_page_layout_with_references, validate_report_for_save,
    };
    use crate::state::{
        CurrentDateObjectV1, FrameOriginV1, ImageFrameObjectV1, ImageSourceV1,
        InsetsV1, LengthUnitV1, LengthV1, LineObjectV1, PageDefinitionV1, PageFrameV1,
        PageLayoutV1, PageObjectKindV1, PageObjectV1, PageOrientationV1, PageSetupV1, PaperSizeV1,
        QueryTableFrameObjectV1, QueryTableObjectV1, RectV1, ReportAssetsV1,
        ReportAttachmentKindV1, ReportAttachmentV1, ReportAttachmentsV1, ReportLayout,
        ReportLayoutV5, StrokeV1, TableLayoutV1, TextAlignmentV1, TextFrameObjectV1,
        TextOverflowModeV1, TextRenderContextV1, TextRunV1, TextStyleV1, length_to_points,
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
                asset_id: None,
                source: ImageSourceV1::Embedded {
                    attachment_hash: "".to_string(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
                render: Default::default(),
            }),
        ));

        let errors = validate_page_layout_with_references(&layout, &ReportAssetsV1::default(), &Default::default(), &[]);

        let error = errors
            .iter()
            .find(|error| error.field == "objects.image_frame.source.embedded")
            .expect("Blank image asset IDs should be reported.");
        assert!(
            error.message.contains("image attachment hash is required"),
            "Got: {}",
            error.message
        );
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
                asset_id: Some("logo".to_string()),
                source: ImageSourceV1::Embedded {
                    attachment_hash: "logo".to_string(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
                render: Default::default(),
            }),
        ));
        let assets = ReportAssetsV1::default();

        let errors = validate_page_layout_with_references(&layout, &assets, &Default::default(), &[]);

        let error = errors
            .iter()
            .find(|error| error.field == "objects.image_frame.source.embedded")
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
                query_id: uuid::Uuid::new_v4().to_string(),
                table: QueryTableObjectV1::new(),
            }),
        ));
        let assets = ReportAssetsV1::default();
        let errors = validate_page_layout_with_references(&layout, &assets, &Default::default(), &[]);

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

    #[test]
    fn validate_image_attachment_references_rejects_missing_embedded_attachment() {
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
                asset_id: None,
                source: ImageSourceV1::Embedded {
                    attachment_hash: "missing-hash".to_string(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
                render: Default::default(),
            }),
        ));

        let attachments = ReportAttachmentsV1::default();

        let errors = validate_image_attachment_references(&layout.objects, &attachments);

        let error = errors
            .iter()
            .find(|error| error.field == "objects.image_frame.source.embedded")
            .expect("Missing embedded attachment should be reported.");
        assert!(
            error
                .message
                .contains("Missing embedded attachment reference")
        );
        assert!(error.message.contains("missing-hash"));
    }

    #[test]
    fn validate_image_attachment_references_accepts_an_image_widget_without_a_file() {
        let mut layout = PageLayoutV1::default();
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
                asset_id: None,
                source: ImageSourceV1::Embedded {
                    attachment_hash: String::new(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
                render: Default::default(),
            }),
        ));
        let errors = validate_image_attachment_references(&layout.objects, &ReportAttachmentsV1::default());
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn validate_image_attachment_references_accepts_referenced_attachment() {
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
                asset_id: None,
                source: ImageSourceV1::Embedded {
                    attachment_hash: "existing-hash".to_string(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
                render: Default::default(),
            }),
        ));

        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(
            "existing-hash".to_string(),
            ReportAttachmentV1 {
                source_hash: "existing-hash".to_string(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: None,
                height: None,
                data_base64: "data".to_string(),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );

        let errors = validate_image_attachment_references(&layout.objects, &attachments);

        assert!(
            errors.is_empty(),
            "Valid attachment reference should not produce errors, got: {:?}",
            errors
        );
    }

    #[test]
    fn validate_attachment_metadata_rejects_mismatched_source_hash() {
        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(
            "correct-hash".to_string(),
            ReportAttachmentV1 {
                source_hash: "wrong-hash".to_string(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: None,
                height: None,
                data_base64: "data".to_string(),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );

        let errors = validate_attachment_metadata(&attachments);

        assert_eq!(errors.len(), 1);
        assert!(errors[0].message.contains("Attachment hash mismatch"));
        assert!(errors[0].message.contains("correct-hash"));
        assert!(errors[0].message.contains("wrong-hash"));
    }

    #[test]
    fn validate_attachment_metadata_accepts_consistent_attachment() {
        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(
            "correct-hash".to_string(),
            ReportAttachmentV1 {
                source_hash: "correct-hash".to_string(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: None,
                height: None,
                data_base64: "data".to_string(),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );

        let errors = validate_attachment_metadata(&attachments);

        assert!(
            errors.is_empty(),
            "Consistent attachment should not produce errors, got: {:?}",
            errors
        );
    }

    #[test]
    fn validate_report_for_save_rejects_missing_embedded_attachment() {
        let layout = Some(PageLayoutV1 {
            layout_version: 1,
            page_setup: PageSetupV1::default(),
            page_definitions: vec![PageDefinitionV1::new_default(
                "page-1".to_string(),
                "Page 1".to_string(),
            )],
            objects: vec![PageObjectV1::new(
                "image-1".to_string(),
                "page-1".to_string(),
                RectV1::new(
                    LengthV1::points(1.0),
                    LengthV1::points(2.0),
                    LengthV1::points(100.0),
                    LengthV1::points(50.0),
                ),
                PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                    asset_id: None,
                    source: ImageSourceV1::Embedded {
                        attachment_hash: "missing-hash".to_string(),
                    },
                    background_color: None,
                    opacity_percent: 100,
                    fit_mode: Default::default(),
                    render: Default::default(),
                }),
            )],
        last_page_set_id: None,
});

        let attachments = ReportAttachmentsV1::default();

        let errors = validate_report_for_save(&layout, &attachments);

        assert!(
            !errors.is_empty(),
            "Missing embedded attachment should be detected"
        );
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("Missing embedded attachment reference"))
        );
    }

    #[test]
    fn validate_report_for_save_accepts_valid_report() {
        let layout = Some(PageLayoutV1 {
            layout_version: 1,
            page_setup: PageSetupV1::default(),
            page_definitions: vec![PageDefinitionV1::new_default(
                "page-1".to_string(),
                "Page 1".to_string(),
            )],
            objects: vec![PageObjectV1::new(
                "image-1".to_string(),
                "page-1".to_string(),
                RectV1::new(
                    LengthV1::points(1.0),
                    LengthV1::points(2.0),
                    LengthV1::points(100.0),
                    LengthV1::points(50.0),
                ),
                PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                    asset_id: None,
                    source: ImageSourceV1::Embedded {
                        attachment_hash: "valid-hash".to_string(),
                    },
                    background_color: None,
                    opacity_percent: 100,
                    fit_mode: Default::default(),
                    render: Default::default(),
                }),
            )],
        last_page_set_id: None,
});

        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(
            "valid-hash".to_string(),
            ReportAttachmentV1 {
                source_hash: "valid-hash".to_string(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: None,
                height: None,
                data_base64: "data".to_string(),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );

        let errors = validate_report_for_save(&layout, &attachments);

        assert!(
            errors.is_empty(),
            "Valid report should pass validation, got: {:?}",
            errors
        );
    }

    #[test]
    fn validate_report_for_save_accepts_report_without_layout() {
        let layout = None;
        let attachments = ReportAttachmentsV1::default();

        let errors = validate_report_for_save(&layout, &attachments);

        assert!(
            errors.is_empty(),
            "Report without layout should pass validation, got: {:?}",
            errors
        );
    }
}

/// Validates that all embedded image references point to existing attachments.
pub(crate) fn validate_image_attachment_references(
    objects: &[PageObjectV1],
    attachments: &ReportAttachmentsV1,
) -> Vec<PageLayoutValidationError> {
    let mut errors = Vec::new();
    let referenced_hashes = get_referenced_attachment_hashes(objects);
    let mut seen_hashes = HashSet::new();

    for hash in referenced_hashes {
        // An image widget with no file chosen yet has an empty reference and nothing to embed.
        if hash.is_empty() {
            continue;
        }
        if !seen_hashes.insert(hash.clone()) {
            // Already reported, skip duplicate validation
            continue;
        }

        if !attachments.attachments.contains_key(&hash) {
            errors.push(PageLayoutValidationError {
                field: "objects.image_frame.source.embedded".to_string(),
                message: format!("Missing embedded attachment reference: {}", hash),
            });
        }
    }

    errors
}

/// Validates attachment metadata consistency.
/// Returns errors if any attachment's source_hash does not match its actual content hash.
pub(crate) fn validate_attachment_metadata(
    attachments: &ReportAttachmentsV1,
) -> Vec<PageLayoutValidationError> {
    let mut errors = Vec::new();

    for (hash, attachment) in &attachments.attachments {
        if attachment.source_hash != *hash {
            errors.push(PageLayoutValidationError {
                field: format!("attachments.{}.source_hash", hash),
                message: format!(
                    "Attachment hash mismatch: key '{}' does not match source_hash '{}'",
                    hash, attachment.source_hash
                ),
            });
        }
    }

    errors
}

/// Validates a report definition before saving.
/// Checks that all embedded image references point to existing attachments
/// and that attachment metadata is consistent.
pub(crate) fn validate_report_for_save(
    layout: &Option<PageLayoutV1>,
    attachments: &ReportAttachmentsV1,
) -> Vec<PageLayoutValidationError> {
    let mut errors = Vec::new();

    if let Some(page_layout) = layout {
        errors.extend(validate_image_attachment_references(
            &page_layout.objects,
            attachments,
        ));
    }

    errors.extend(validate_attachment_metadata(attachments));

    errors
}
