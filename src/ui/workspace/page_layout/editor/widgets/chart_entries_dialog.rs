//! The list of every entry of a series, for when the tree shows only some of them or one is gone
//! from the data. An entry whose value is no longer in the query result can be deleted here, which
//! forgets its colour, style and label; the ones in the data cannot, since they are still drawn.

use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::ChartSeriesV1;

/// What the list shows for one entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EntryItem {
    /// The entry's key, the group values joined.
    pub(crate) key: String,
    /// What it is called.
    pub(crate) title: String,
    /// Whether its value is in the data now. One that is not can be deleted.
    pub(crate) in_data: bool,
    /// What is saved for it: "Colour, style and label", or empty when nothing is.
    pub(crate) saved: String,
}

/// Returns the items of a series' entries: the ones listed in the tree, then those that are gone.
pub(crate) fn items_of(
    series: &ChartSeriesV1,
    chart_type: crate::state::ChartTypeV1,
    result: Option<&crate::state::QueryResult>,
) -> Vec<EntryItem> {
    crate::chart_data::listed_entries(series, chart_type, result)
        .into_iter()
        .map(|(key, in_data)| {
            let entry = series.entries.get(&key);
            let mut saved = Vec::new();
            if entry.is_some_and(|entry| entry.color.is_some()) {
                saved.push("colour");
            }
            if entry.is_some_and(|entry| !entry.style.is_empty()) {
                saved.push("style");
            }
            if entry.is_some_and(|entry| !entry.name.is_empty()) {
                saved.push("label");
            }
            if entry.is_some_and(|entry| entry.hidden) {
                saved.push("hidden");
            }
            let saved = match saved.split_first() {
                None => String::new(),
                Some((first, rest)) => {
                    let mut text = first.to_string();
                    text[..1].make_ascii_uppercase();
                    for word in rest {
                        text.push_str(", ");
                        text.push_str(word);
                    }
                    text
                }
            };
            EntryItem { title: crate::chart_data::entry_title(series, &key), key, in_data, saved }
        })
        .collect()
}

/// Opens the list over `parent`. `on_delete` is told the key of an entry the user deleted.
pub(crate) fn present(parent: Option<&gtk::Window>, series_title: &str, items: Vec<EntryItem>, on_delete: Rc<dyn Fn(String)>) {
    let window = gtk::Window::builder().modal(true).title(format!("Entries \u{b7} {series_title}")).default_width(460).default_height(520).build();
    window.set_transient_for(parent);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let header = adw::HeaderBar::new();
    let done = gtk::Button::with_label("Done");
    done.add_css_class("suggested-action");
    header.pack_end(&done);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.set_margin_top(14);
    body.set_margin_bottom(14);
    body.set_margin_start(16);
    body.set_margin_end(16);
    let note = gtk::Label::new(Some("Entries whose value is no longer in the data can be deleted. That forgets the colour, style and label saved for them."));
    note.set_wrap(true);
    note.set_xalign(0.0);
    note.add_css_class("dim-label");
    body.append(&note);

    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    for item in items {
        let row = adw::ActionRow::builder().title(gtk::glib::markup_escape_text(&item.title)).activatable(false).build();
        let mut subtitle = Vec::new();
        if !item.in_data {
            subtitle.push("Not in the data".to_string());
        }
        if !item.saved.is_empty() {
            subtitle.push(item.saved.clone());
        }
        if !subtitle.is_empty() {
            row.set_subtitle(&gtk::glib::markup_escape_text(&subtitle.join(" \u{b7} ")));
        }
        if !item.in_data {
            let delete = gtk::Button::from_icon_name("user-trash-symbolic");
            delete.add_css_class("flat");
            delete.set_valign(gtk::Align::Center);
            delete.set_tooltip_text(Some("Delete this entry's saved settings"));
            let (list, row_ref, on_delete, key) = (list.downgrade(), row.downgrade(), on_delete.clone(), item.key.clone());
            delete.connect_clicked(move |_| {
                on_delete(key.clone());
                if let (Some(list), Some(row)) = (list.upgrade(), row_ref.upgrade()) {
                    list.remove(&row);
                }
            });
            row.add_suffix(&delete);
        }
        list.append(&row);
    }
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    scroller.set_child(Some(&list));
    body.append(&scroller);
    root.append(&body);
    // The header bar is the window's own title bar, so the window has one set of decorations.
    window.set_titlebar(Some(&header));
    super::chart_series_dialog::install_escape_closes(&window);
    window.set_child(Some(&root));
    let closing = window.downgrade();
    done.connect_clicked(move |_| {
        if let Some(window) = closing.upgrade() {
            window.close();
        }
    });
    window.present();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ChartEntryV1, ChartTypeV1, QueryColumnSourceV1, QueryResult, ResultCell, ResultColumn, ResultRow, ROLE_CATEGORIES, ROLE_SPLIT_BY, ROLE_VALUES};

    #[relm4::gtk::test]
    fn the_list_window_uses_the_header_bar_as_its_title_bar_and_closes_with_escape() {
        adw::init().unwrap();
        present(None, "Test entries window", Vec::new(), Rc::new(|_| {}));
        let window = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
            .find(|window| window.title().as_deref() == Some("Entries \u{b7} Test entries window"))
            .expect("the window is open");
        assert!(window.titlebar().is_some_and(|bar| bar.is::<adw::HeaderBar>()), "one set of window decorations");
        // Escape closes it, as it does when pressed with a control inside it focused.
        let controllers = window.observe_controllers();
        for index in 0..controllers.n_items() {
            if let Ok(keys) = controllers.item(index).unwrap().downcast::<gtk::EventControllerKey>() {
                keys.emit_by_name::<bool>("key-pressed", &[&gtk::gdk::Key::Escape, &0u32, &gtk::gdk::ModifierType::empty()]);
            }
        }
        assert!(!window.is_visible(), "Escape closed the window");
    }

    #[test]
    fn the_list_has_the_entries_shown_and_those_gone_and_says_what_is_saved_for_each() {
        let column = |name: &str| ResultColumn { name: name.to_string(), source: Some(format!("t.{name}")), kind: crate::formatting::DataKind::Text };
        let rows = [["Jan", "North", "1"], ["Jan", "South", "9"]];
        let result = QueryResult {
            columns: vec![column("Month"), column("Region"), column("Sales")],
            rows: rows.iter().map(|row| ResultRow { values: row.iter().map(|text| ResultCell::value(text.to_string())).collect() }).collect(),
            row_count: rows.len(),
        };
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = ChartSeriesV1 { id: "s".to_string(), query_id: uuid::Uuid::new_v4().to_string(), ..Default::default() };
        series.set_column(ROLE_CATEGORIES, Some(field("Month")));
        series.set_column(ROLE_VALUES, Some(field("Sales")));
        series.set_columns(ROLE_SPLIT_BY, vec![field("Region")]);
        series.entries.insert("South".to_string(), ChartEntryV1 { color: Some("#112233".to_string()), name: "Southern".to_string(), ..Default::default() });
        series.entries.insert("West".to_string(), ChartEntryV1 { hidden: true, ..Default::default() });
        let items = items_of(&series, ChartTypeV1::Line, Some(&result));
        let summary: Vec<(&str, bool, &str)> = items.iter().map(|item| (item.title.as_str(), item.in_data, item.saved.as_str())).collect();
        assert_eq!(summary, [("North", true, ""), ("South", true, "Colour, label"), ("West", false, "Hidden")]);
    }
}
