//! Choosing which page sets, and which of their pages, an export or print job includes.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, prelude::*};

use crate::ui::workspace::page_layout::common::page_ranges::parse_page_ranges_within;
use crate::ui::workspace::page_layout::renderer::render_plan::PageSetPages;

/// One page set's controls.
struct SetRow {
    set: PageSetPages,
    check: gtk::CheckButton,
    entry: gtk::Entry,
    message: gtk::Label,
}

/// The outcome of the current choices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Selection {
    /// Every page of every page set.
    Everything,
    /// These zero-based page numbers (grid rows), in ascending order.
    Rows(Vec<usize>),
}

/// A list of page sets, each with an include switch and an optional page selection.
#[derive(Clone)]
pub(crate) struct PageSelectionPicker {
    widget: gtk::Box,
    summary: gtk::Label,
    rows: Rc<Vec<SetRow>>,
    listeners: Rc<RefCell<Vec<Rc<dyn Fn()>>>>,
}

impl PageSelectionPicker {
    /// Builds a picker for the given page sets, all included.
    pub(crate) fn new(sets: Vec<PageSetPages>) -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 12);
        let rows: Vec<SetRow> = sets
            .into_iter()
            .map(|set| {
                let row = Self::build_row(set);
                list.append(&Self::row_widget(&row));
                row
            })
            .collect();
        let summary = gtk::Label::new(None);
        summary.set_xalign(0.0);
        summary.set_wrap(true);
        widget.append(&list);
        widget.append(&summary);
        let picker = Self {
            widget,
            summary,
            rows: Rc::new(rows),
            listeners: Rc::new(RefCell::new(Vec::new())),
        };
        for row in picker.rows.iter() {
            let handler = picker.clone();
            row.check.connect_toggled(move |_| handler.changed());
            let handler = picker.clone();
            row.entry.connect_changed(move |_| handler.changed());
        }
        picker.refresh();
        picker
    }

    fn build_row(set: PageSetPages) -> SetRow {
        let check = gtk::CheckButton::with_label(&set.name);
        check.set_active(true);
        check.set_hexpand(true);
        let entry = gtk::Entry::new();
        entry.set_hexpand(true);
        entry.set_placeholder_text(Some(&format!(
            "All pages, or e.g. {}",
            Self::example_for(&set)
        )));
        let message = gtk::Label::new(None);
        message.set_xalign(0.0);
        message.set_wrap(true);
        SetRow { set, check, entry, message }
    }

    /// Suggests a selection that is valid for the set.
    fn example_for(set: &PageSetPages) -> String {
        match set.rows() {
            0 | 1 => set.first_row.to_string(),
            2 => format!("{}, {}", set.first_row, set.last_row()),
            _ => format!("{}, {}-{}", set.first_row, set.first_row + 1, set.last_row()),
        }
    }

    fn row_widget(row: &SetRow) -> gtk::Box {
        let block = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top.append(&row.check);
        let range = gtk::Label::new(Some(&if row.set.rows() == 1 {
            format!("page {}", row.set.first_row)
        } else {
            format!("pages {}\u{2013}{}", row.set.first_row, row.set.last_row())
        }));
        range.add_css_class("dim-label");
        top.append(&range);
        block.append(&top);
        row.entry.set_margin_start(28);
        block.append(&row.entry);
        row.message.set_margin_start(28);
        block.append(&row.message);
        block
    }

    /// Returns the picker's root widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        &self.widget
    }

    /// Calls `callback` whenever a choice changes.
    pub(crate) fn connect_changed<F: Fn() + 'static>(&self, callback: F) {
        self.listeners.borrow_mut().push(Rc::new(callback));
    }

    fn changed(&self) {
        self.refresh();
        let listeners: Vec<_> = self.listeners.borrow().clone();
        for listener in listeners {
            listener();
        }
    }

    /// Returns the chosen pages of one included set, or the message explaining what is wrong.
    fn pages_of(row: &SetRow) -> Result<Vec<usize>, String> {
        parse_page_ranges_within(&row.entry.text(), row.set.first_row, row.set.last_row())
    }

    /// Returns every zero-based page number chosen, or the first problem found.
    fn chosen_rows(&self) -> Result<Vec<usize>, String> {
        let mut rows = Vec::new();
        let mut any_included = false;
        for row in self.rows.iter().filter(|row| row.check.is_active()) {
            any_included = true;
            rows.extend(Self::pages_of(row).map_err(|message| format!("{}: {message}", row.set.name))?);
        }
        if !any_included {
            return Err("Select at least one page set.".to_string());
        }
        rows.sort_unstable();
        rows.dedup();
        Ok(rows)
    }

    /// Returns whether the current choices can be used.
    pub(crate) fn is_valid(&self) -> bool {
        self.chosen_rows().is_ok()
    }

    /// Returns the current selection, or `None` while it is not valid.
    pub(crate) fn selection(&self) -> Option<Selection> {
        let rows = self.chosen_rows().ok()?;
        let total: usize = self.rows.iter().map(|row| row.set.rows()).sum();
        Some(if rows.len() == total { Selection::Everything } else { Selection::Rows(rows) })
    }

    /// Updates the per-set messages and the summary line.
    fn refresh(&self) {
        for row in self.rows.iter() {
            row.entry.set_sensitive(row.check.is_active());
            row.message.remove_css_class("error");
            row.message.remove_css_class("dim-label");
            if !row.check.is_active() {
                row.message.set_text("");
                continue;
            }
            match Self::pages_of(row) {
                Ok(pages) if self.rows.len() > 1 && !row.entry.text().trim().is_empty() => {
                    row.message.add_css_class("dim-label");
                    row.message.set_text(&format!(
                        "{} {} selected.",
                        pages.len(),
                        if pages.len() == 1 { "page" } else { "pages" }
                    ));
                }
                Ok(_) => row.message.set_text(""),
                Err(message) => {
                    row.message.add_css_class("error");
                    row.message.set_text(&message);
                }
            }
        }
        self.summary.remove_css_class("error");
        self.summary.remove_css_class("dim-label");
        match self.chosen_rows() {
            Ok(rows) => {
                let sheets: usize = self
                    .rows
                    .iter()
                    .flat_map(|row| {
                        rows.iter().filter_map(move |page| {
                            (*page + 1 >= row.set.first_row)
                                .then(|| row.set.row_sheets.get(*page + 1 - row.set.first_row))
                                .flatten()
                                .copied()
                        })
                    })
                    .sum();
                self.summary.add_css_class("dim-label");
                self.summary.set_text(&if sheets > rows.len() {
                    format!(
                        "{} {} selected ({sheets} sheets). A page number prints every sheet in its row, such as 3A and 3B.",
                        rows.len(),
                        if rows.len() == 1 { "page" } else { "pages" }
                    )
                } else {
                    format!("{} {} selected.", rows.len(), if rows.len() == 1 { "page" } else { "pages" })
                });
            }
            // A problem inside one page set is already shown under that set.
            Err(_) if self.rows.iter().any(|row| row.check.is_active() && Self::pages_of(row).is_err()) => {
                self.summary.set_text("");
            }
            Err(message) => {
                self.summary.add_css_class("error");
                self.summary.set_text(&message);
            }
        }
    }
}

/// Asks which page sets and pages to print, then calls `on_accept` with the choice.
///
/// This is the step before the system print dialog, whose own page range cannot be hidden.
pub(crate) fn show_print_selection_dialog(
    parent: &gtk::ApplicationWindow,
    sets: Vec<PageSetPages>,
    on_accept: impl Fn(Selection) + 'static,
) {
    let window = gtk::Window::new();
    window.set_title(Some("Print"));
    window.set_modal(true);
    window.set_transient_for(Some(parent));
    window.set_default_size(520, 420);

    let picker = PageSelectionPicker::new(sets);
    let heading = gtk::Label::new(Some("Choose the pages to print"));
    heading.add_css_class("title-4");
    heading.set_xalign(0.0);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(20);
    content.set_margin_end(20);
    content.append(&heading);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_vexpand(true);
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_child(Some(picker.widget()));
    content.append(&scroller);

    let next = gtk::Button::with_label("Continue");
    next.add_css_class("suggested-action");
    {
        let (checked, next) = (picker.clone(), next.clone());
        let update = move || next.set_sensitive(checked.is_valid());
        update();
        picker.connect_changed(update);
    }
    let header = gtk::HeaderBar::new();
    header.pack_end(&next);
    window.set_titlebar(Some(&header));
    window.set_child(Some(&content));
    window.set_default_widget(Some(&next));

    {
        let (window, picker) = (window.clone(), picker.clone());
        next.connect_clicked(move |_| {
            if let Some(selection) = picker.selection() {
                window.close();
                on_accept(selection);
            }
        });
    }
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let window = window.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                window.close();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    window.present();
}
