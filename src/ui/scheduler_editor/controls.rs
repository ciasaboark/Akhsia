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
        row.set_expression(Some(&gtk::PropertyExpression::new(gtk::StringObject::static_type(), None::<&gtk::Expression>, "string")));
        // The default ComboRow popup ellipsizes long labels. Wrapping factories
        // keep both the selected time basis and popup choices fully readable.
        row.set_list_factory(Some(&choice_factory(42)));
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
        self.row.set_visible(visible);
        if let Some(parent) = self.row.parent() {
            if parent.widget_name() != "schedule-group" { parent.set_visible(visible); }
        }
    }
    /// Disables dependent choices while retaining their value.
    pub(super) fn set_sensitive(&self, sensitive: bool) {
        self.row.set_sensitive(sensitive);
    }
}

/// Uses bounded, wrapping labels instead of relying on a popup's default ellipsis.
fn choice_factory(width: i32) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .width_chars(18)
            .max_width_chars(width)
            .build();
        label.set_margin_top(6);
        label.set_margin_bottom(6);
        label.set_margin_start(6);
        label.set_margin_end(6);
        item.set_child(Some(&label));
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        if let (Some(value), Some(label)) = (
            item.item()
                .and_then(|value| value.downcast::<gtk::StringObject>().ok()),
            item.child()
                .and_then(|child| child.downcast::<gtk::Label>().ok()),
        ) {
            label.set_text(&value.string());
            label.set_tooltip_text(Some(&value.string()));
        }
    });
    factory
}
/// Gives preference rows themed corners, focus, and separators.
pub(super) fn append_row(parent: &gtk::Box, row: &impl IsA<gtk::ListBoxRow>) {
    if parent.widget_name() == "schedule-card" {
        if let Some(list) = parent.first_child().and_then(|child| child.downcast::<gtk::ListBox>().ok()) {
            list.append(row.as_ref());
            return;
        }
        let list = gtk::ListBox::new();
        list.set_widget_name("schedule-group");
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        list.append(row.as_ref());
        parent.append(&list);
        return;
    }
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

/// Inserts a field-local warning without breaking the shared boxed-list grouping.
pub(super) fn input_warning(owner: &impl IsA<gtk::Widget>) -> gtk::Label {
    let owner = owner.as_ref();
    let label = gtk::Label::builder().xalign(0.0).wrap(true).visible(false).build();
    label.add_css_class("error");
    if let Some(list) = owner.parent().and_then(|parent| parent.downcast::<gtk::ListBox>().ok()) {
        let row = gtk::ListBoxRow::builder().activatable(false).selectable(false).child(&label).visible(false).build();
        label.set_margin_start(12); label.set_margin_end(12);
        label.set_margin_top(6); label.set_margin_bottom(8);
        if let Some(owner) = owner.downcast_ref::<gtk::ListBoxRow>() { list.insert(&row, owner.index() + 1); }
    } else if let Some(parent) = owner.parent().and_then(|parent| parent.downcast::<gtk::Box>().ok()) {
        parent.insert_child_after(&label, Some(owner));
    }
    label
}
/// Updates one warning and removes its layout space when valid or inactive.
pub(super) fn show_input_warning(label: &gtk::Label, message: Option<&str>) {
    let message = message.unwrap_or("");
    label.set_text(message);
    label.set_visible(!message.is_empty());
    if let Some(row) = label.parent().and_then(|parent| parent.downcast::<gtk::ListBoxRow>().ok()) { row.set_visible(!message.is_empty()); }
}
