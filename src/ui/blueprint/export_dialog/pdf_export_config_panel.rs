//! PDF configuration panel for the export dialog: page selection or a "needs a page layout" notice.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, prelude::*};

use crate::ui::workspace::page_layout::renderer::page_selection::{PageSelectionPicker, Selection};
use crate::ui::workspace::page_layout::renderer::render_plan::PageSetPages;

/// Shared mutable state behind the panel.
struct PanelState {
    picker: RefCell<Option<PageSelectionPicker>>,
    validity_callbacks: RefCell<Vec<Rc<dyn Fn(bool)>>>,
}

/// Panel shown when PDF is selected in the export dialog.
#[derive(Clone)]
pub(crate) struct AkhPdfExportConfigPanel {
    widget: gtk::Box,
    stack: gtk::Stack,
    options: gtk::Box,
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
        options.set_vexpand(true);
        stack.add_named(&options, Some("options"));
        widget.append(&stack);

        let panel = Self {
            widget,
            stack,
            options,
            state: Rc::new(PanelState {
                picker: RefCell::new(None),
                validity_callbacks: RefCell::new(Vec::new()),
            }),
        };
        panel.set_page_sets(None);
        panel
    }

    /// Returns the panel's root widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        &self.widget
    }

    /// Sets the page sets and their page numbers, or `None` when there is no page layout.
    pub(crate) fn set_page_sets(&self, sets: Option<Vec<PageSetPages>>) {
        while let Some(child) = self.options.first_child() {
            self.options.remove(&child);
        }
        match sets {
            Some(sets) if !sets.is_empty() => {
                let picker = PageSelectionPicker::new(sets);
                let panel = self.clone();
                picker.connect_changed(move || panel.emit_validity_changed());
                self.options.append(picker.widget());
                *self.state.picker.borrow_mut() = Some(picker);
                self.stack.set_visible_child_name("options");
            }
            _ => {
                *self.state.picker.borrow_mut() = None;
                self.stack.set_visible_child_name("unavailable");
            }
        }
        self.emit_validity_changed();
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
        self.state.picker.borrow().as_ref().is_some_and(PageSelectionPicker::is_valid)
    }

    /// Returns the selected zero-based page numbers, or `None` for all pages.
    pub(crate) fn selected_pages(&self) -> Option<Vec<usize>> {
        match self.state.picker.borrow().as_ref()?.selection()? {
            Selection::Everything => None,
            Selection::Rows(rows) => Some(rows),
        }
    }
}
