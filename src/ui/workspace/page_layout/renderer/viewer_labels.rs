pub(crate) fn page_labels_for_page_set(
    page_set: &crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary,
    report_title: &str,
) -> Vec<String> {
    let layout = crate::state::PageLayoutV1 {
        page_setup: page_set.setup.clone(),
        page_definitions: vec![page_set.page.clone()],
        objects: page_set.objects.clone(),
        ..crate::state::PageLayoutV1::default()
    };
    let assets = page_set.assets.borrow();
    let attachments = page_set.attachments.borrow();
    let query_names = vec![crate::ui::workspace::page_layout::common::layout_adapter::query_key(page_set.query_uuid)];
    let query_results = [page_set.query_result.as_ref()];
    let plan = crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan(
        report_title,
        &query_names,
        &layout,
        &assets,
        &attachments,
        page_set.report_file_path.as_deref(),
        &query_results,
    )
    .ok();

    let page_count = plan
        .map(|plan| {
            crate::ui::workspace::page_layout::renderer::render_plan::render_plan_pages(&plan)
                .len()
                .max(1)
        })
        .unwrap_or(1);
    page_number_labels(page_count)
}

fn page_number_labels(page_count: usize) -> Vec<String> {
    let page_count = page_count.max(1);
    let row_count = page_count.div_ceil(5).max(1);
    if row_count == 1 {
        return (1..=page_count).map(|index| index.to_string()).collect();
    }

    (0..page_count)
        .map(|index| {
            let row_index = index / 5;
            let column_index = index % 5;
            format!("{}{}", row_index + 1, excel_column_label(column_index))
        })
        .collect()
}

fn excel_column_label(mut index: usize) -> String {
    let mut label = String::new();
    loop {
        let remainder = index % 26;
        label.insert(0, (b'A' + remainder as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_number_labels_returns_numeric_labels_for_a_single_row() {
        let labels = page_number_labels(3);

        assert_eq!(labels.len(), 3);
        assert_eq!(labels[0], "1");
        assert_eq!(labels[1], "2");
        assert_eq!(labels[2], "3");
    }

    #[test]
    fn page_number_labels_returns_excel_style_labels_for_multiple_rows() {
        let labels = page_number_labels(7);

        assert_eq!(labels.len(), 7);
        assert_eq!(labels[0], "1A");
        assert_eq!(labels[1], "1B");
        assert_eq!(labels[2], "1C");
        assert_eq!(labels[3], "1D");
        assert_eq!(labels[4], "1E");
        assert_eq!(labels[5], "2A");
        assert_eq!(labels[6], "2B");
    }

    #[test]
    fn excel_column_label_continues_past_z() {
        assert_eq!(excel_column_label(0), "A");
        assert_eq!(excel_column_label(25), "Z");
        assert_eq!(excel_column_label(26), "AA");
        assert_eq!(excel_column_label(27), "AB");
        assert_eq!(excel_column_label(51), "AZ");
        assert_eq!(excel_column_label(52), "BA");
    }
}
