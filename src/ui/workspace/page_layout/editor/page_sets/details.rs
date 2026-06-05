use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::workspace::page_layout::common::layout_adapter::{
    page_setup_label, page_size_points, PageSetSummary,
};

/// Widgets that show metadata for the currently selected page set.
#[derive(Clone)]
pub(crate) struct PageSetDetailsPanel {
    root: gtk::Box,
    name_label: gtk::Label,
    page_id_label: gtk::Label,
    query_label: gtk::Label,
    page_size_label: gtk::Label,
    object_count_label: gtk::Label,
    generated_grid_label: gtk::Label,
}

impl PageSetDetailsPanel {
    /// Builds the right-side page set details panel.
    pub(crate) fn new() -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.add_css_class("page-layout-details");
        root.set_width_request(260);
        root.set_margin_top(12);
        root.set_margin_bottom(12);
        root.set_margin_end(12);

        let title = gtk::Label::new(Some("Page Set"));
        title.add_css_class("heading");
        title.set_xalign(0.0);
        root.append(&title);

        let name_label = detail_label();
        let page_id_label = detail_label();
        let query_label = detail_label();
        let page_size_label = detail_label();
        let object_count_label = detail_label();
        let generated_grid_label = detail_label();

        root.append(&label_pair("Name", &name_label));
        root.append(&label_pair("Page ID", &page_id_label));
        root.append(&label_pair("Query", &query_label));
        root.append(&label_pair("Page", &page_size_label));
        root.append(&label_pair("Objects", &object_count_label));
        root.append(&label_pair("Rendered grid", &generated_grid_label));

        let delete_button = gtk::Button::with_label("Delete Page Set");
        delete_button.set_sensitive(false);
        delete_button.set_tooltip_text(Some(
            "Page set deletion will be enabled after editable page layouts are stored in memory.",
        ));
        root.append(&delete_button);

        Self {
            root,
            name_label,
            page_id_label,
            query_label,
            page_size_label,
            object_count_label,
            generated_grid_label,
        }
    }

    /// Returns the panel root widget.
    pub(crate) fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }

    /// Replaces the displayed values with the selected page set's metadata.
    pub(crate) fn set_page_set(&self, page_set: Option<&PageSetSummary>) {
        let Some(page_set) = page_set else {
            self.name_label.set_label("No page set selected");
            self.page_id_label.set_label("-");
            self.query_label.set_label("-");
            self.page_size_label.set_label("-");
            self.object_count_label.set_label("-");
            self.generated_grid_label.set_label("-");
            return;
        };

        let (width, height) = page_size_points(&page_set.setup, &page_set.page);
        self.name_label.set_label(&page_set.name);
        self.page_id_label.set_label(&page_set.page_id);
        self.query_label.set_label(&page_set.query_name);
        self.page_size_label.set_label(&format!(
            "{} ({width:.0} x {height:.0} pt)",
            page_setup_label(&page_set.setup)
        ));
        self.object_count_label
            .set_label(&page_set.objects.len().to_string());
        self.generated_grid_label.set_label("1 x 1");
    }
}

/// Builds one value label for the details panel.
fn detail_label() -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

/// Builds a titled details row.
fn label_pair(title: &str, value: &gtk::Label) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let title_label = gtk::Label::new(Some(title));
    title_label.add_css_class("caption");
    title_label.set_xalign(0.0);
    row.append(&title_label);
    row.append(value);
    row
}
