//! Choosing which page sets, and which of their pages, an export or print job includes.

use std::cell::RefCell;
use std::rc::Rc;

use crate::locale_format::format_count;
use crate::ui::workspace::page_layout::renderer::preview::{build_thumbnail_placeholder, thumbnail_bitmap_to_widget};
use crate::ui::workspace::page_layout::renderer::pdf::page_size_points;
use crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1;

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
    /// Cards show their own state and the window shows the total, so the summary only reports errors.
    compact: bool,
    rows: Rc<Vec<SetRow>>,
    listeners: Rc<RefCell<Vec<Rc<dyn Fn()>>>>,
}

impl PageSelectionPicker {
    /// Builds a picker for the given page sets, all included.
    pub(crate) fn new(sets: Vec<PageSetPages>) -> Self {
        let list = gtk::Box::new(gtk::Orientation::Vertical, 12);
        let rows: Vec<SetRow> = sets
            .into_iter()
            .map(|set| {
                let row = Self::build_row(set);
                list.append(&Self::row_widget(&row));
                row
            })
            .collect();
        // A report can have dozens of page sets, which would make the window taller than the screen, so
        // the list scrolls inside whatever room it is given and asks for little.
        list.set_margin_end(12);
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_propagate_natural_height(false);
        scroller.set_min_content_height(Self::LIST_MIN_HEIGHT_PX);
        scroller.set_vexpand(true);
        scroller.set_child(Some(&list));
        let picker = Self::assemble(scroller.upcast(), rows, false);
        picker.widget.set_vexpand(true);
        picker
    }

    /// The least height the list of page sets is given, in pixels, however many there are.
    const LIST_MIN_HEIGHT_PX: i32 = 160;

    /// Builds a picker that shows each page set as a card in a grid; clicking a card
    /// includes or excludes the set.
    pub(crate) fn new_cards(sets: Vec<PageSetPages>, plan: &Rc<PageRenderPlanV1>) -> Self {
        let grid = gtk::FlowBox::new();
        grid.set_selection_mode(gtk::SelectionMode::None);
        grid.set_homogeneous(true);
        grid.set_valign(gtk::Align::Start);
        grid.set_column_spacing(14);
        grid.set_row_spacing(14);
        grid.set_min_children_per_line(1);
        grid.set_max_children_per_line(12);
        // One copy of the plan is shared by the threads that draw the previews.
        let shared = std::sync::Arc::new((**plan).clone());
        let rows: Vec<SetRow> = sets
            .into_iter()
            .map(|set| {
                let row = Self::build_row(set);
                grid.append(&Self::card_widget(&row, &shared));
                row
            })
            .collect();
        Self::assemble(grid.upcast(), rows, true)
    }

    fn assemble(body: gtk::Widget, rows: Vec<SetRow>, compact: bool) -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let summary = gtk::Label::new(None);
        summary.set_xalign(0.0);
        summary.set_wrap(true);
        widget.append(&body);
        widget.append(&summary);
        let picker = Self {
            widget,
            summary,
            compact,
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

    /// Suggests a selection that is valid for the set; pages are numbered from 1 within each set.
    fn example_for(set: &PageSetPages) -> String {
        match set.rows() {
            0 | 1 => "1".to_string(),
            2 => "1, 2".to_string(),
            rows => format!("1, 2-{rows}"),
        }
    }

    /// Builds a card with the set's first page and its page entry below it.
    fn card_widget(row: &SetRow, plan: &std::sync::Arc<PageRenderPlanV1>) -> gtk::Box {
        const CARD_WIDTH_PX: i32 = 210;
        const CARD_HEIGHT_PX: i32 = 270;
        const PREVIEW_BOX: (f64, f64) = (160.0, 190.0);
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.set_size_request(CARD_WIDTH_PX, CARD_HEIGHT_PX);
        card.add_css_class("page-set-card");
        let name = gtk::Label::new(Some(&row.set.name));
        name.add_css_class("heading");
        name.set_margin_top(10);
        name.set_margin_start(10);
        name.set_margin_end(10);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name.set_single_line_mode(true);
        card.append(&name);

        // A blank page of the right proportions with a spinner, until the page is drawn on a worker thread.
        let preview = gtk::Box::new(gtk::Orientation::Vertical, 0);
        preview.set_halign(gtk::Align::Center);
        preview.set_valign(gtk::Align::Center);
        preview.set_vexpand(true);
        preview.set_margin_bottom(10);
        if let Some(page) = plan.pages.get(row.set.first_sheet) {
            let (width, height) = page_size_points(&page.page_setup);
            let scale = (PREVIEW_BOX.0 / width).min(PREVIEW_BOX.1 / height);
            let (width, height) = ((width * scale).ceil() as i32, (height * scale).ceil() as i32);
            preview.set_size_request(width, height);
            preview.append(&build_thumbnail_placeholder());
            sheet_previews::submit(plan.clone(), row.set.first_sheet, f64::from(width), preview.downgrade());
        }
        card.append(&preview);

        // The check button only holds the state; the card is what the user clicks.
        let check = row.check.clone();
        let click = gtk::GestureClick::new();
        click.connect_released(move |_, _, _, _| check.set_active(!check.is_active()));
        card.add_controller(click);
        let restyle = {
            let card = card.clone();
            move |active: bool| {
                if active {
                    card.add_css_class("page-set-card-selected");
                } else {
                    card.remove_css_class("page-set-card-selected");
                }
            }
        };
        restyle(row.check.is_active());
        row.check.connect_toggled(move |check| restyle(check.is_active()));

        // A long message wraps under its card instead of widening every card in the grid.
        row.message.set_width_chars(1);
        row.message.set_max_width_chars(26);
        row.message.set_natural_wrap_mode(gtk::NaturalWrapMode::Word);
        let block = gtk::Box::new(gtk::Orientation::Vertical, 4);
        block.set_halign(gtk::Align::Start);
        block.set_size_request(CARD_WIDTH_PX, -1);
        block.append(&card);
        block.append(&row.entry);
        block.append(&row.message);
        block
    }

    fn row_widget(row: &SetRow) -> gtk::Box {
        let block = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top.append(&row.check);
        let range = gtk::Label::new(Some(&if row.set.rows() == 1 {
            "1 page".to_string()
        } else {
            format!("{} pages", format_count(row.set.rows()))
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

    /// Returns the chosen pages of one included set as zero-based page numbers of the whole
    /// report, or the message explaining what is wrong. The user numbers a set's pages from 1.
    fn pages_of(row: &SetRow) -> Result<Vec<usize>, String> {
        let offset = row.set.first_row.saturating_sub(1);
        parse_page_ranges_within(&row.entry.text(), row.set.rows())
            .map(|pages| pages.into_iter().map(|page| page + offset).collect())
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

    /// Returns how many sheets the current choices print, counting 1A, 1B and 1C as three.
    pub(crate) fn sheet_count(&self) -> usize {
        self.chosen_rows().map_or(0, |rows| self.sheets_in(&rows))
    }

    fn sheets_in(&self, rows: &[usize]) -> usize {
        self.rows
            .iter()
            .flat_map(|row| {
                rows.iter().filter_map(move |page| {
                    (*page + 1 >= row.set.first_row)
                        .then(|| row.set.row_sheets.get(*page + 1 - row.set.first_row))
                        .flatten()
                        .copied()
                })
            })
            .sum()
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
                        format_count(pages.len()),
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
                let sheets = self.sheets_in(&rows);
                self.summary.add_css_class("dim-label");
                if self.compact {
                    self.summary.set_text("");
                    return;
                }
                self.summary.set_text(&if sheets > rows.len() {
                    format!(
                        "{} {} selected ({} sheets). A page number prints every sheet in its row, such as 3A and 3B.",
                        format_count(rows.len()),
                        if rows.len() == 1 { "page" } else { "pages" },
                        format_count(sheets)
                    )
                } else {
                    format!("{} {} selected.", format_count(rows.len()), if rows.len() == 1 { "page" } else { "pages" })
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

/// Returns `<n> pages` with the count written for the user's locale.
fn pages_text(count: usize) -> String {
    format!("{} {}", format_count(count), if count == 1 { "page" } else { "pages" })
}

/// Asks which page sets and pages to print, then calls `on_accept` with the choice.
///
/// This is the step before the system print dialog, whose own page range cannot be hidden.
/// Page sets are cards in a grid; the title bar shows how many sheets would print.
pub(crate) fn show_print_selection_dialog(
    parent: &gtk::ApplicationWindow,
    plan: Rc<PageRenderPlanV1>,
    on_accept: impl Fn(Selection) + 'static,
) {
    let window = gtk::Window::new();
    window.set_title(Some("Print"));
    window.set_modal(true);
    window.set_transient_for(Some(parent));
    window.set_default_size(760, 600);

    let picker = PageSelectionPicker::new_cards(plan.page_sets(), &plan);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(20);
    content.set_margin_end(20);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_vexpand(true);
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_child(Some(picker.widget()));
    content.append(&scroller);

    let next = gtk::Button::with_label("Continue");
    next.add_css_class("suggested-action");
    let total = gtk::Label::new(None);
    total.add_css_class("heading");
    {
        let (checked, next, total) = (picker.clone(), next.clone(), total.clone());
        let update = move || {
            next.set_sensitive(checked.is_valid());
            total.set_text(&pages_text(checked.sheet_count()));
        };
        update();
        picker.connect_changed(update);
    }
    let header = gtk::HeaderBar::new();
    crate::ui::dialog_header::add_cancel_closing(&header, &window);
    header.set_title_widget(Some(&total));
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

/// Draws the first page of each page set on up to [`MAX_WORKERS`] threads at once, in the order they were asked
/// for, and puts each in the card that asked.
mod sheet_previews {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::sync::Arc;

    use relm4::gtk::{self, gio, glib, prelude::*};

    use super::thumbnail_bitmap_to_widget;
    use crate::ui::workspace::page_layout::renderer::cairo_draw::render_page_bitmap;
    use crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1;

    /// How many previews are drawn at the same time.
    const MAX_WORKERS: usize = 3;
    /// The previews are drawn at this many pixels for each one they are shown at, for sharp screens.
    const RENDER_SCALE: f64 = 2.0;

    struct Queued {
        plan: Arc<PageRenderPlanV1>,
        sheet: usize,
        width: f64,
        host: glib::WeakRef<gtk::Box>,
    }

    #[derive(Default)]
    struct Pool {
        queue: VecDeque<Queued>,
        running: usize,
    }

    thread_local! {
        static POOL: RefCell<Pool> = RefCell::new(Pool::default());
    }

    /// Queues the drawing of a page into `host`, which is `width` pixels wide. A card that is gone by the time
    /// its turn comes is skipped.
    pub(super) fn submit(plan: Arc<PageRenderPlanV1>, sheet: usize, width: f64, host: glib::WeakRef<gtk::Box>) {
        POOL.with(|pool| pool.borrow_mut().queue.push_back(Queued { plan, sheet, width, host }));
        pump();
    }

    fn pump() {
        loop {
            let next = POOL.with(|pool| {
                let mut pool = pool.borrow_mut();
                if pool.running >= MAX_WORKERS {
                    return None;
                }
                while let Some(queued) = pool.queue.pop_front() {
                    if queued.host.upgrade().is_some() {
                        pool.running += 1;
                        return Some(queued);
                    }
                }
                None
            });
            let Some(Queued { plan, sheet, width, host }) = next else { return };
            glib::spawn_future_local(async move {
                let made = gio::spawn_blocking(move || render_page_bitmap(&plan, sheet, width * RENDER_SCALE)).await;
                POOL.with(|pool| pool.borrow_mut().running -= 1);
                // A page that could not be drawn stays blank rather than failing the dialog.
                if let (Some(host), Ok(Ok(bitmap))) = (host.upgrade(), made) {
                    while let Some(child) = host.first_child() {
                        host.remove(&child);
                    }
                    host.append(&thumbnail_bitmap_to_widget(bitmap));
                }
                pump();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PageSelectionPicker, PageSetPages, pages_text};
    use relm4::gtk::{self, prelude::*};

    fn sets(count: usize) -> Vec<PageSetPages> {
        (0..count).map(|n| PageSetPages { name: format!("Page set {}", n + 1), first_row: n + 1, first_sheet: n, row_sheets: vec![1] }).collect()
    }

    #[relm4::gtk::test]
    fn a_long_list_of_page_sets_scrolls_instead_of_making_the_window_taller() {
        let few = PageSelectionPicker::new(sets(2));
        let many = PageSelectionPicker::new(sets(60));
        let height = |picker: &PageSelectionPicker| picker.widget().measure(gtk::Orientation::Vertical, 500).1;
        assert!(height(&many) < 400, "sixty page sets ask for little room, not {}", height(&many));
        assert!(height(&few) < 400);
        assert!(many.widget().vexpands(), "and take what room there is");
        // All of them are still there to choose.
        assert_eq!(many.selection(), Some(super::Selection::Everything));
        assert_eq!(many.sheet_count(), 60);
    }

    #[relm4::gtk::test]
    fn the_cards_open_blank_and_get_their_pages_when_they_are_drawn() {
        use crate::ui::workspace::page_layout::renderer::pdf_parallel::test_plan;
        let plan = std::rc::Rc::new(test_plan(4));
        let picker = PageSelectionPicker::new_cards(sets(4), &plan);
        let blank = |picker: &PageSelectionPicker| {
            let mut count = 0;
            fn walk(widget: &gtk::Widget, count: &mut usize) {
                if widget.has_css_class("page-set-thumbnail-placeholder") {
                    *count += 1;
                }
                let mut child = widget.first_child();
                while let Some(next) = child {
                    walk(&next, count);
                    child = next.next_sibling();
                }
            }
            walk(picker.widget().upcast_ref(), &mut count);
            count
        };
        assert_eq!(blank(&picker), 4, "every card starts blank");
        let context = gtk::glib::MainContext::default();
        for _ in 0..400 {
            while context.iteration(false) {}
            if blank(&picker) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert_eq!(blank(&picker), 0, "and every page replaces its blank one");
    }

    #[test]
    fn page_counts_are_singular_or_plural() {
        assert_eq!(pages_text(1), "1 page");
        assert_eq!(pages_text(0), "0 pages");
        assert!(pages_text(12).ends_with(" pages"));
    }
}
