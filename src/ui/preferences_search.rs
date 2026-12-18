//! Searching the settings: which sections and which settings match what was typed.
//!
//! The pages of settings are built once, and this looks through what they hold: the title and the description of
//! each group, and every label in each of its rows. While something is typed, the sections that have no match are
//! left out of the sidebar, and within the others only the matching settings are shown. A match on the name of a
//! section, or of a group, shows all of it.

use adw::prelude::*;
use relm4::gtk;

/// A row of a group, and what is written in it.
struct RowIndex {
    row: gtk::Widget,
    /// What the row says, in lower case.
    text: String,
    /// Whether the row was shown before any search.
    was_visible: bool,
}

/// A group of settings and its rows.
struct GroupIndex {
    group: adw::PreferencesGroup,
    /// The title and the description, in lower case.
    text: String,
    rows: Vec<RowIndex>,
    was_visible: bool,
}

/// What is looked through in one page of settings.
pub(super) struct SectionIndex {
    /// The title of the section, in lower case.
    title: String,
    groups: Vec<GroupIndex>,
}

/// Looks through a page and notes what it holds.
pub(super) fn index_section(page: &adw::PreferencesPage) -> SectionIndex {
    let mut groups = Vec::new();
    collect_groups(page.upcast_ref(), &mut groups);
    SectionIndex { title: page.title().to_lowercase(), groups }
}

/// Finds the groups below a widget, without looking inside them.
fn collect_groups(widget: &gtk::Widget, found: &mut Vec<GroupIndex>) {
    if let Ok(group) = widget.clone().downcast::<adw::PreferencesGroup>() {
        let text = format!("{} {}", group.title(), group.description().unwrap_or_default()).to_lowercase();
        let rows = group_list(group.upcast_ref())
            .map(|list| {
                let mut rows = Vec::new();
                let mut child = list.first_child();
                while let Some(row) = child {
                    rows.push(RowIndex { text: label_text(&row), was_visible: row.is_visible(), row: row.clone() });
                    child = row.next_sibling();
                }
                rows
            })
            .unwrap_or_default();
        found.push(GroupIndex { was_visible: group.is_visible(), group, text, rows });
        return;
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        collect_groups(&next, found);
        child = next.next_sibling();
    }
}

/// The list that holds the rows of a group.
fn group_list(widget: &gtk::Widget) -> Option<gtk::ListBox> {
    if let Ok(list) = widget.clone().downcast::<gtk::ListBox>() {
        return Some(list);
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        if let Some(found) = group_list(&next) {
            return Some(found);
        }
        child = next.next_sibling();
    }
    None
}

/// Every text written in a row, in lower case: the title, the subtitle, and the labels of what is in it.
fn label_text(widget: &gtk::Widget) -> String {
    let mut text = String::new();
    collect_labels(widget, &mut text);
    text.to_lowercase()
}

fn collect_labels(widget: &gtk::Widget, text: &mut String) {
    if let Ok(label) = widget.clone().downcast::<gtk::Label>() {
        text.push_str(&label.text());
        text.push(' ');
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        collect_labels(&next, text);
        child = next.next_sibling();
    }
}

/// Shows what matches `query` in every section, and says which sections have any match. Nothing is left out for an
/// empty query.
pub(super) fn apply_query(sections: &[SectionIndex], query: &str) -> Vec<bool> {
    let query = query.trim().to_lowercase();
    sections
        .iter()
        .map(|section| {
            let section_matches = query.is_empty() || section.title.contains(&query);
            let mut any = section_matches;
            for group in &section.groups {
                let group_matches = section_matches || group.text.contains(&query);
                let mut shown_rows = 0;
                for row in &group.rows {
                    let matches = group_matches || row.text.contains(&query);
                    row.row.set_visible(row.was_visible && matches);
                    if row.was_visible && matches {
                        shown_rows += 1;
                    }
                }
                let shown = group.was_visible && (shown_rows > 0 || (group_matches && group.rows.is_empty()));
                group.group.set_visible(shown || (query.is_empty() && group.was_visible));
                any |= shown && group.was_visible;
            }
            any
        })
        .collect()
}
