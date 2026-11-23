use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::glib;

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

/// The query a tab strip last showed as selected, kept on the strip so that choosing a tab from code is
/// not taken for the user choosing it.
const SELECTED_QUERY_KEY: &str = "akh-selected-query";

/// Builds the bottom query tab strip for a table-layout report.
///
/// The strip is a libadwaita tab bar, so a report with more tabs than fit scrolls it, with arrows at the
/// ends that appear only when more tabs are out of view, and the selected tab is kept in view. The tabs
/// have no content of their own: choosing one tells `on_select`, which shows that query.
pub(crate) fn build_query_tab_bar<F>(
    query_names: &[String],
    active_query_index: usize,
    on_select: F,
) -> gtk::Box
where
    F: Fn(usize) + Clone + 'static,
{
    let tab_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    tab_bar.add_css_class("table-query-tab-bar");
    tab_bar.set_hexpand(true);

    if query_names.len() <= 1 {
        return tab_bar;
    }

    let view = adw::TabView::new();
    for query_name in query_names {
        let page = view.append(&gtk::Box::new(gtk::Orientation::Vertical, 0));
        page.set_title(&query_tab_label(query_name));
        page.set_tooltip(query_name);
    }
    // The tabs are not documents; there is nothing to close.
    view.connect_close_page(|view, page| {
        view.close_page_finish(page, false);
        glib::Propagation::Stop
    });

    let strip = adw::TabBar::new();
    strip.set_view(Some(&view));
    strip.set_autohide(false);
    strip.set_expand_tabs(false);
    strip.set_inverted(true);
    strip.set_hexpand(true);
    strip.add_css_class("table-query-tabs");
    tab_bar.append(&strip);

    let selected = Rc::new(Cell::new(active_query_index.min(query_names.len() - 1)));
    view.set_selected_page(&view.nth_page(selected.get() as i32));
    // The bar scrolls to a tab when it is selected, but the first selection comes before it has a size, so
    // once it is on screen the selected tab is chosen again to bring it into view.
    {
        let (view, selected) = (view.clone(), selected.clone());
        tab_bar.connect_map(move |_| {
            let (view, selected) = (view.clone(), selected.clone());
            glib::idle_add_local_once(move || {
                let target = selected.get();
                if view.n_pages() > 1 {
                    selected.set(if target == 0 { 1 } else { 0 });
                    view.set_selected_page(&view.nth_page(selected.get() as i32));
                    selected.set(target);
                    view.set_selected_page(&view.nth_page(target as i32));
                }
            });
        });
    }
    {
        let selected = selected.clone();
        view.connect_selected_page_notify(move |view| {
            let Some(page) = view.selected_page() else { return };
            let index = view.page_position(&page) as usize;
            if index != selected.get() {
                selected.set(index);
                on_select(index);
            }
        });
    }
    // SAFETY: the value is only read back as the same type by `select_query_tab`.
    unsafe {
        tab_bar.set_data(SELECTED_QUERY_KEY, (view, selected));
    }
    tab_bar
}

/// Shows a tab as the selected one without reporting it as chosen by the user.
pub(crate) fn select_query_tab(tab_bar: &gtk::Box, query_index: usize) {
    // SAFETY: the value was stored by `build_query_tab_bar` with this type.
    let Some(stored) = (unsafe { tab_bar.data::<(adw::TabView, Rc<Cell<usize>>)>(SELECTED_QUERY_KEY) }) else { return };
    let (view, selected) = unsafe { stored.as_ref() };
    if (query_index as i32) < view.n_pages() {
        selected.set(query_index);
        view.set_selected_page(&view.nth_page(query_index as i32));
    }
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

    #[relm4::gtk::test]
    fn choosing_a_tab_reports_it_and_selecting_one_from_code_does_not() {
        use super::*;
        adw::init().unwrap();
        let chosen = Rc::new(std::cell::RefCell::new(Vec::new()));
        let names: Vec<String> = (1..=5).map(|n| format!("Query {n}")).collect();
        let bar = {
            let chosen = chosen.clone();
            build_query_tab_bar(&names, 1, move |index| chosen.borrow_mut().push(index))
        };
        select_query_tab(&bar, 3);
        assert!(chosen.borrow().is_empty(), "showing a tab from code is not the user choosing it");
        let stored = unsafe { bar.data::<(adw::TabView, Rc<Cell<usize>>)>(SELECTED_QUERY_KEY) }.unwrap();
        let (view, _) = unsafe { stored.as_ref() };
        assert_eq!(view.page_position(&view.selected_page().unwrap()), 3);
        view.set_selected_page(&view.nth_page(4));
        assert_eq!(*chosen.borrow(), vec![4], "the user choosing a tab is reported once");
    }

    #[relm4::gtk::test]
    fn a_report_with_one_query_has_no_tabs() {
        use relm4::gtk::prelude::*;
        let bar = super::build_query_tab_bar(&[String::from("Only")], 0, |_| {});
        assert!(bar.first_child().is_none());
    }
}
