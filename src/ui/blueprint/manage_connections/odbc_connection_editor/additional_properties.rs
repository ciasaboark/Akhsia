//! Editable driver-specific properties kept independently of known driver/authentication fields.

use std::cell::RefCell;
use std::rc::Rc;
use relm4::gtk::{self, prelude::*};
use crate::odbc_properties::{PROPERTY_PREFIX, property_keyword, sensitive_keyword};
use crate::state::{ConnectionFieldValue, ConnectionProfile};

/// Owns the additional-property rows and their edit controls. Rebuilding known
/// driver fields never destroys these rows or their masking/export choices.
#[derive(Clone)]
pub(super) struct AdditionalPropertiesEditor {
    pub(super) widget: gtk::Box,
    rows: Rc<RefCell<Vec<PropertyRow>>>,
}

/// One literal ODBC keyword/value plus its privacy choices.
#[derive(Clone)]
struct PropertyRow {
    container: gtk::Box,
    key: gtk::Entry,
    value: gtk::Entry,
    secret: gtk::CheckButton,
    exclude: gtk::CheckButton,
}

impl AdditionalPropertiesEditor {
    /// Restores custom fields, including unknown keywords from older imported definitions.
    pub(super) fn new(profile: Option<&ConnectionProfile>) -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let heading = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = gtk::Label::new(Some("Additional Properties"));
        title.add_css_class("title-4");
        title.set_xalign(0.0);
        title.set_hexpand(true);
        heading.append(&title);
        let add = gtk::Button::with_label("Add Property");
        heading.append(&add);
        widget.append(&heading);
        let explanation = gtk::Label::new(Some("Driver-specific keywords. Existing connection fields and access mode cannot be overridden."));
        explanation.set_xalign(0.0);
        explanation.set_wrap(true);
        explanation.add_css_class("dim-label");
        widget.append(&explanation);
        let host = gtk::Box::new(gtk::Orientation::Vertical, 12);
        widget.append(&host);
        let rows = Rc::new(RefCell::new(Vec::new()));
        if let Some(profile) = profile {
            for field in &profile.fields {
                if property_keyword(field).is_some() { append_row(&host, &rows, Some(field)); }
            }
        }
        // Controls must not retain their own containing widget through signal closures.
        let weak_host = host.downgrade();
        let weak_rows = Rc::downgrade(&rows);
        add.connect_clicked(move |_| {
            if let (Some(host), Some(rows)) = (weak_host.upgrade(), weak_rows.upgrade()) {
                append_row(&host, &rows, None);
            }
        });
        Self { widget, rows }
    }

    /// Reads literal values without trimming whitespace. Completely unused rows are ignored;
    /// partially entered rows are retained so validation can explain the missing keyword.
    pub(super) fn fields(&self) -> Vec<ConnectionFieldValue> {
        self.rows.borrow().iter().filter_map(|row| {
            let key = row.key.text().trim().to_string();
            let value = row.value.text().to_string();
            if key.is_empty() && value.is_empty() { return None; }
            let secret = row.secret.is_active() || sensitive_keyword(&key);
            Some(ConnectionFieldValue {
                key: format!("{PROPERTY_PREFIX}{key}"), label: key, value,
                required: false, mask_in_ui: secret,
                exclude_from_export: secret || row.exclude.is_active(),
            })
        }).collect()
    }
}

/// Builds one row with weak removal callbacks and credential-aware masking defaults.
fn append_row(host: &gtk::Box, rows: &Rc<RefCell<Vec<PropertyRow>>>, field: Option<&ConnectionFieldValue>) {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let values = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let key = gtk::Entry::builder().placeholder_text("Property name").hexpand(true).build();
    let value = gtk::Entry::builder().placeholder_text("Value").hexpand(true).build();
    let remove = gtk::Button::from_icon_name("list-remove-symbolic");
    remove.set_tooltip_text(Some("Remove property"));
    values.append(&key);
    values.append(&value);
    values.append(&remove);
    container.append(&values);
    let privacy = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let secret = gtk::CheckButton::with_label("Secret");
    secret.set_tooltip_text(Some("Mask this value and exclude it from connection exports."));
    let exclude = gtk::CheckButton::with_label("Exclude from export");
    // New advanced properties are private by default; exporting one requires
    // explicitly opting in by clearing this checkbox. Saved choices remain intact.
    exclude.set_active(true);
    privacy.append(&secret);
    privacy.append(&exclude);
    container.append(&privacy);
    if let Some(field) = field {
        let keyword = property_keyword(field).unwrap();
        key.set_text(keyword);
        value.set_text(&field.value);
        secret.set_active(field.mask_in_ui || sensitive_keyword(keyword));
        exclude.set_active(field.exclude_from_export || secret.is_active());
    }
    value.set_visibility(!secret.is_active());
    exclude.set_sensitive(!secret.is_active());
    {
        let value = value.clone();
        let exclude = exclude.clone();
        let key = key.clone();
        secret.connect_toggled(move |check| {
            // Recognizable credential names cannot accidentally expose secrets
            // by unchecking a box; arbitrary secret names can be opted in too.
            if !check.is_active() && sensitive_keyword(&key.text()) {
                check.set_active(true);
                return;
            }
            value.set_visibility(!check.is_active());
            if check.is_active() { exclude.set_active(true); }
            exclude.set_sensitive(!check.is_active());
        });
    }
    {
        let secret = secret.downgrade();
        key.connect_changed(move |key| {
            if sensitive_keyword(&key.text()) {
                if let Some(secret) = secret.upgrade() { secret.set_active(true); }
            }
        });
    }
    {
        let weak_host = host.downgrade();
        let weak_rows = Rc::downgrade(rows);
        let weak_container = container.downgrade();
        remove.connect_clicked(move |_| {
            if let (Some(host), Some(rows), Some(container)) =
                (weak_host.upgrade(), weak_rows.upgrade(), weak_container.upgrade()) {
                rows.borrow_mut().retain(|row| row.container != container);
                host.remove(&container);
            }
        });
    }
    host.append(&container);
    rows.borrow_mut().push(PropertyRow { container, key, value, secret, exclude });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// User-entered property values, secrecy and removal must survive real widget editing.
    #[gtk::test]
    fn edits_masks_and_removes_property_rows() {
        let editor = AdditionalPropertiesEditor::new(None);
        let host = editor.widget.last_child().unwrap().downcast::<gtk::Box>().unwrap();
        append_row(&host, &editor.rows, None);
        assert!(editor.fields().is_empty(), "An untouched Add row must not become an empty keyword.");
        let row = editor.rows.borrow()[0].clone();
        row.key.set_text("VendorOption");
        row.value.set_text("public-value");
        assert!(row.exclude.is_active(), "New advanced properties must default to excluded.");
        assert!(editor.fields()[0].exclude_from_export);
        row.exclude.set_active(false);
        assert!(!editor.fields()[0].exclude_from_export,
            "A non-secret property can be explicitly opted into export.");
        row.key.set_text("VendorToken");
        row.value.set_text(" token;with}delimiters ");
        // Credential detection happens as the name changes, without waiting for Save.
        assert!(!gtk::prelude::EntryExt::is_visible(&row.value), "Credential values must be masked.");
        assert!(row.secret.is_active());
        let fields = editor.fields();
        assert_eq!(fields[0].value, " token;with}delimiters ");
        assert!(fields[0].mask_in_ui && fields[0].exclude_from_export);
        row.container.first_child().unwrap().last_child().unwrap()
            .downcast::<gtk::Button>().unwrap().emit_clicked();
        assert!(editor.fields().is_empty(), "Remove must remove the saved property as well as its widget.");
    }
}
