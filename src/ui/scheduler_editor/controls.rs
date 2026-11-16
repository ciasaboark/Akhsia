//! Adwaita form controls with stable keys independent of display text.
use adw::prelude::*;
use relm4::gtk;
use std::{cell::RefCell, rc::Rc};
/// A preference dropdown with stable persistence keys.
#[derive(Clone)]
pub(super) struct Choice {
    pub(super) row: adw::ComboRow,
    ids: Rc<RefCell<Vec<String>>>,
    model: gtk::StringList,
}
impl Choice {
    /// Creates a boxed Adwaita dropdown row.
    pub(super) fn new(parent: &gtk::Box, title: &str, options: &[(&str, &str)]) -> Self {
        let model = gtk::StringList::new(&[]);
        let row = adw::ComboRow::builder().title(title).model(&model).build();
        row.set_use_markup(false);
        append_row(parent, &row);
        let value = Self {
            row,
            ids: Rc::new(RefCell::new(Vec::new())),
            model,
        };
        for (id, text) in options {
            value.append(Some(id), text);
        }
        if !options.is_empty() {
            value.set_active(Some(0));
        }
        value
    }
    /// Reads the selected stable key.
    pub(super) fn active_id(&self) -> Option<String> {
        self.ids.borrow().get(self.row.selected() as usize).cloned()
    }
    /// Restores a key, clearing selection if the referenced item disappeared.
    pub(super) fn set_active_id(&self, id: Option<&str>) -> bool {
        let index = id.and_then(|id| self.ids.borrow().iter().position(|v| v == id));
        self.set_active(index.map(|i| i as u32));
        index.is_some()
    }
    /// Selects an index or GTK's explicit invalid position.
    pub(super) fn set_active(&self, index: Option<u32>) {
        self.row
            .set_selected(index.unwrap_or(gtk::INVALID_LIST_POSITION));
    }
    /// Adds a display value and its corresponding stable key.
    pub(super) fn append(&self, id: Option<&str>, text: &str) {
        self.ids.borrow_mut().push(id.unwrap_or(text).into());
        self.model.append(text);
    }
    /// Clears report-dependent choices before replacement.
    pub(super) fn remove_all(&self) {
        self.ids.borrow_mut().clear();
        self.model.splice(0, self.model.n_items(), &[]);
    }
    /// Observes user selection changes.
    pub(super) fn connect_changed(&self, callback: impl Fn(&adw::ComboRow) + 'static) {
        self.row.connect_selected_notify(callback);
    }
    /// Hides the entire row including its label and surrounding box.
    pub(super) fn set_visible(&self, visible: bool) {
        if let Some(parent) = self.row.parent() {
            parent.set_visible(visible);
        }
    }
    /// Disables dependent choices while retaining their value.
    pub(super) fn set_sensitive(&self, sensitive: bool) {
        self.row.set_sensitive(sensitive);
    }
}
/// Gives preference rows themed corners, focus, and separators.
pub(super) fn append_row(parent: &gtk::Box, row: &impl IsA<gtk::ListBoxRow>) {
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    list.append(row.as_ref());
    parent.append(&list);
}
/// Creates a labeled Adwaita entry row.
pub(super) fn entry_row(parent: &gtk::Box, title: &str, help: &str) -> adw::EntryRow {
    let entry = adw::EntryRow::builder().title(title).build();
    entry.set_use_markup(false);
    entry.set_tooltip_text(Some(help));
    append_row(parent, &entry);
    entry
}
/// Builds independently scrolling steps with a fixed header/tab strip.
pub(super) fn page(stack: &adw::ViewStack, id: &str, title: &str, icon: &str) -> gtk::Box {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.set_margin_top(20);
    body.set_margin_bottom(20);
    body.set_margin_start(24);
    body.set_margin_end(24);
    let clamp = adw::Clamp::builder().maximum_size(720).child(&body).build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&clamp)
        .build();
    stack.add_titled_with_icon(&scroll, Some(id), title, icon);
    body
}
