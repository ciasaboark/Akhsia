//! PDF configuration panel for the export dialog: page selection or a "needs a page layout" notice.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, prelude::*};

use crate::ui::workspace::page_layout::common::page_ranges::parse_page_ranges;

/// Shared mutable state behind the panel.
struct PanelState {
    page_count: Cell<Option<usize>>,
    sheet_count: Cell<usize>,
    validity_callbacks: RefCell<Vec<Rc<dyn Fn(bool)>>>,
}

/// Panel shown when PDF is selected in the export dialog.
#[derive(Clone)]
pub(crate) struct AkhPdfExportConfigPanel {
    widget: gtk::Box,
    stack: gtk::Stack,
    summary_label: gtk::Label,
    some_pages: gtk::CheckButton,
    entry: gtk::Entry,
    message_label: gtk::Label,
    state: Rc<PanelState>,
}

impl AkhPdfExportConfigPanel {
    /// Builds the panel; call `set_page_count` to say whether a page layout exists.
    pub(crate) fn new() -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.set_margin_start(14);
        widget.set_margin_end(14);
        widget.set_margin_top(10);
        widget.set_hexpand(true);
        widget.set_vexpand(true);
        let stack = gtk::Stack::new();
        stack.set_vexpand(true);

        let unavailable = gtk::Box::new(gtk::Orientation::Vertical, 8);
        unavailable.set_valign(gtk::Align::Center);
        unavailable.set_halign(gtk::Align::Center);
        unavailable.set_margin_top(40);
        unavailable.set_margin_bottom(40);
        let icon = gtk::Image::from_icon_name("document-page-setup-symbolic");
        icon.set_pixel_size(48);
        icon.add_css_class("dim-label");
        let title = gtk::Label::new(Some("PDF export needs a page layout"));
        title.add_css_class("title-3");
        let detail = gtk::Label::new(Some(
            "This report only has the table layout. Switch to Page Layout and add a page set to export a PDF, or choose CSV or XLSX.",
        ));
        detail.set_wrap(true);
        detail.set_justify(gtk::Justification::Center);
        detail.set_max_width_chars(48);
        detail.add_css_class("dim-label");
        unavailable.append(&icon);
        unavailable.append(&title);
        unavailable.append(&detail);
        stack.add_named(&unavailable, Some("unavailable"));

        let options = gtk::Box::new(gtk::Orientation::Vertical, 10);
        options.set_margin_top(8);
        let summary_label = gtk::Label::new(None);
        summary_label.set_xalign(0.0);
        summary_label.set_wrap(true);
        summary_label.set_max_width_chars(60);
        let all_pages = gtk::CheckButton::with_label("All pages");
        all_pages.set_active(true);
        let some_pages = gtk::CheckButton::with_label("Pages:");
        some_pages.set_group(Some(&all_pages));
        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("e.g. 1, 3, 5-10, 30, 50-99"));
        entry.set_hexpand(true);
        entry.set_sensitive(false);
        let custom_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        custom_row.append(&some_pages);
        custom_row.append(&entry);
        let message_label = gtk::Label::new(None);
        message_label.set_xalign(0.0);
        message_label.set_wrap(true);
        options.append(&summary_label);
        options.append(&all_pages);
        options.append(&custom_row);
        options.append(&message_label);
        stack.add_named(&options, Some("options"));
        widget.append(&stack);

        let panel = Self {
            widget,
            stack,
            summary_label,
            some_pages,
            entry,
            message_label,
            state: Rc::new(PanelState {
                page_count: Cell::new(None),
                sheet_count: Cell::new(0),
                validity_callbacks: RefCell::new(Vec::new()),
            }),
        };
        panel.revalidate();
        let handler = panel.clone();
        panel.some_pages.connect_toggled(move |_| handler.revalidate());
        let handler = panel.clone();
        panel.entry.connect_changed(move |_| handler.revalidate());
        panel
    }

    /// Returns the panel's root widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        &self.widget
    }

    /// Sets how many pages the page layout produces, or `None` when there is no page layout.
    pub(crate) fn set_page_count(&self, page_count: Option<usize>) {
        self.state.page_count.set(page_count);
        self.revalidate();
    }

    /// Sets the total number of printed sheets, so the summary can explain page rows.
    pub(crate) fn set_sheet_count(&self, sheets: usize) {
        self.state.sheet_count.set(sheets);
        self.revalidate();
    }

    /// Registers a callback for validity changes.
    pub(crate) fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F) {
        self.state.validity_callbacks.borrow_mut().push(Rc::new(callback));
    }

    /// Reports the current validity to every listener.
    pub(crate) fn emit_validity_changed(&self) {
        let valid = self.is_valid();
        let callbacks: Vec<_> = self.state.validity_callbacks.borrow().clone();
        for callback in callbacks {
            callback(valid);
        }
    }

    /// Returns whether the current selection can be exported.
    pub(crate) fn is_valid(&self) -> bool {
        let Some(count) = self.state.page_count.get() else {
            return false;
        };
        !self.some_pages.is_active() || parse_page_ranges(&self.entry.text(), count).is_ok()
    }

    /// Returns the selected zero-based page indexes, or `None` for all pages.
    pub(crate) fn selected_pages(&self) -> Option<Vec<usize>> {
        let count = self.state.page_count.get()?;
        if self.some_pages.is_active() {
            parse_page_ranges(&self.entry.text(), count).ok()
        } else {
            None
        }
    }

    /// Updates the visible state and tells listeners about validity.
    fn revalidate(&self) {
        match self.state.page_count.get() {
            None => self.stack.set_visible_child_name("unavailable"),
            Some(count) => {
                self.stack.set_visible_child_name("options");
                let sheets = self.state.sheet_count.get();
                let noun = if count == 1 { "page" } else { "pages" };
                self.summary_label.set_text(&if sheets > count {
                    format!(
                        "This report has {count} {noun} ({sheets} sheets). A page number prints every sheet in its row, such as 3A and 3B."
                    )
                } else {
                    format!("This report has {count} {noun}.")
                });
                self.entry.set_sensitive(self.some_pages.is_active());
                self.message_label.remove_css_class("error");
                self.message_label.remove_css_class("dim-label");
                if !self.some_pages.is_active() {
                    self.message_label.set_text("");
                } else {
                    match parse_page_ranges(&self.entry.text(), count) {
                        Ok(pages) => {
                            self.message_label.add_css_class("dim-label");
                            self.message_label.set_text(&format!(
                                "{} {} selected.",
                                pages.len(),
                                if pages.len() == 1 { "page" } else { "pages" }
                            ));
                        }
                        Err(message) => {
                            self.message_label.add_css_class("error");
                            self.message_label.set_text(&message);
                        }
                    }
                }
            }
        }
        self.emit_validity_changed();
    }
}
