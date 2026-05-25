use relm4::gtk;
use relm4::gtk::prelude::*;

/// Maximum visible characters for result tab labels.
#[allow(dead_code)]
const QUERY_TAB_LABEL_MAX_CHARS: usize = 30;

/// Returns the label shown for one query result tab.
#[allow(dead_code)]
pub(crate) fn query_tab_label(query_name: &str) -> String {
    let trimmed_name = query_name.trim();
    let source = if trimmed_name.is_empty() {
        "Untitled Query"
    } else {
        trimmed_name
    };

    let char_count = source.chars().count();
    if char_count <= QUERY_TAB_LABEL_MAX_CHARS {
        return source.to_string();
    }

    let visible_chars = QUERY_TAB_LABEL_MAX_CHARS.saturating_sub(1);
    let mut label = source.chars().take(visible_chars).collect::<String>();
    label.push('…');
    label
}

/// Builds the bottom query tab strip for a table-layout report.
pub(crate) fn build_query_tab_bar<F>(
    query_names: &[String],
    active_query_index: usize,
    on_select: F,
) -> gtk::Box
where
    F: Fn(usize) + Clone + 'static,
{
    let tab_bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    tab_bar.add_css_class("table-query-tab-bar");
    tab_bar.set_hexpand(true);

    if query_names.len() <= 1 {
        return tab_bar;
    }

    for (index, query_name) in query_names.iter().enumerate() {
        let button = gtk::Button::with_label(&query_tab_label(query_name));
        button.add_css_class("table-query-tab");
        if index == active_query_index {
            button.add_css_class("active-query-tab");
        }
        button.set_tooltip_text(Some(query_name));

        let on_select = on_select.clone();
        button.connect_clicked(move |_| {
            on_select(index);
        });
        tab_bar.append(&button);
    }

    tab_bar
}

#[cfg(test)]
mod tests {
    use super::query_tab_label;

    /// Confirms normal query names are shown unchanged.
    #[test]
    fn query_tab_label_keeps_short_names_unchanged() {
        /*
         * Short labels should not be decorated or padded. The tab strip should
         * reflect the query name the report author chose unless there is a
         * practical display constraint.
         */
        assert_eq!(
            query_tab_label("Default"),
            "Default",
            "Short query names should render exactly as entered."
        );
    }

    /// Confirms blank names receive a safe fallback label.
    #[test]
    fn query_tab_label_uses_fallback_for_blank_names() {
        /*
         * Storage validation should reject blank names, but defensive UI code
         * still needs a readable label if malformed or intermediate state
         * reaches the table layout.
         */
        assert_eq!(
            query_tab_label("   "),
            "Untitled Query",
            "Blank query names should not render as invisible tabs."
        );
    }

    /// Confirms long labels are truncated to the agreed maximum display length.
    #[test]
    fn query_tab_label_truncates_long_names_to_thirty_characters() {
        /*
         * Bottom tabs need a predictable maximum width so one verbose query
         * name does not crowd out every other result tab. The ellipsis counts
         * as one visible character in the 30-character budget.
         */
        let label = query_tab_label("This is a very long query name that should be clipped");

        assert_eq!(
            label.chars().count(),
            30,
            "Truncated query tab labels should be capped at 30 visible characters."
        );
        assert!(
            label.ends_with('…'),
            "Truncated query tab labels should end with an ellipsis."
        );
    }
}
