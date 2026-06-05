use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::details::PageSetDetailsPanel;
use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::editor::page_set_card;

thread_local! {
    /// Temporarily stores the edit callback for the most recently built page-set browser.
    static PENDING_EDIT_HANDLER: RefCell<Option<Rc<dyn Fn(PageSetSummary)>>> = RefCell::new(None);
}

/// Builds the top-level page set browser with cards and a details sidebar.
pub(crate) fn build(
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_title: &str,
) -> gtk::Widget {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    root.add_css_class("page-layout-workspace");
    root.set_hexpand(true);
    root.set_vexpand(true);

    let browser = gtk::Box::new(gtk::Orientation::Vertical, 0);
    browser.set_hexpand(true);
    browser.set_vexpand(true);
    browser.set_margin_top(12);
    browser.set_margin_bottom(12);
    browser.set_margin_start(12);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);

    let card_grid = gtk::FlowBox::new();
    card_grid.set_hexpand(true);
    card_grid.set_vexpand(true);
    card_grid.set_selection_mode(gtk::SelectionMode::None);
    card_grid.set_min_children_per_line(1);
    card_grid.set_max_children_per_line(4);
    card_grid.set_column_spacing(12);
    card_grid.set_row_spacing(12);
    card_grid.set_margin_top(2);
    card_grid.set_margin_bottom(2);
    card_grid.set_margin_start(2);
    card_grid.set_margin_end(2);
    scroller.set_child(Some(&card_grid));
    browser.append(&scroller);

    let details = PageSetDetailsPanel::new();
    let selected_index = Rc::new(Cell::new(0usize));
    details.set_page_set(page_sets.borrow().first());
    rebuild_cards(
        &card_grid,
        page_sets.clone(),
        report_title.to_string(),
        selected_index.clone(),
        details.clone(),
    );

    root.append(&browser);
    root.append(&details.widget());
    root.upcast()
}

/// Installs the callback invoked when a selected page set enters edit mode.
pub(crate) fn install_edit_handler(
    _widget: &gtk::Widget,
    on_edit: impl Fn(PageSetSummary) + 'static,
) {
    PENDING_EDIT_HANDLER.with(|handler| {
        handler.replace(Some(Rc::new(on_edit)));
    });
}

/// Rebuilds page set cards after the selection changes.
fn rebuild_cards(
    card_grid: &gtk::FlowBox,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_title: String,
    selected_index: Rc<Cell<usize>>,
    details: PageSetDetailsPanel,
) {
    while let Some(child) = card_grid.first_child() {
        card_grid.remove(&child);
    }

    let page_set_snapshot = page_sets.borrow().clone();
    for page_set in page_set_snapshot.iter() {
        let card_grid_for_callback = card_grid.clone();
        let page_sets_for_callback = page_sets.clone();
        let report_title_for_callback = report_title.clone();
        let selected_index_for_callback = selected_index.clone();
        let details_for_callback = details.clone();
        let page_sets_for_edit = page_sets.clone();
        let card_grid_for_delete = card_grid.clone();
        let page_sets_for_delete = page_sets.clone();
        let report_title_for_delete = report_title.clone();
        let selected_index_for_delete = selected_index.clone();
        let details_for_delete = details.clone();
        let card = page_set_card::build(
            page_set,
            &report_title,
            selected_index.get() == page_set.index,
            move |index| {
                selected_index_for_callback.set(index);
                details_for_callback.set_page_set(page_sets_for_callback.borrow().get(index));
                rebuild_cards(
                    &card_grid_for_callback,
                    page_sets_for_callback.clone(),
                    report_title_for_callback.clone(),
                    selected_index_for_callback.clone(),
                    details_for_callback.clone(),
                );
            },
            move |index| {
                let page_set = page_sets_for_edit.borrow().get(index).cloned();
                if let Some(page_set) = page_set {
                    PENDING_EDIT_HANDLER.with(|handler| {
                        if let Some(on_edit) = handler.borrow().as_ref() {
                            on_edit(page_set);
                        }
                    });
                }
            },
            move |index| {
                let Some(page_set) = page_sets_for_delete.borrow().get(index).cloned() else {
                    return;
                };
                let confirm_context = DeleteConfirmContext {
                    card_grid: card_grid_for_delete.clone(),
                    page_sets: page_sets_for_delete.clone(),
                    report_title: report_title_for_delete.clone(),
                    selected_index: selected_index_for_delete.clone(),
                    details: details_for_delete.clone(),
                };
                show_delete_page_set_confirmation_dialog(
                    &card_grid_for_delete,
                    page_set,
                    confirm_context,
                );
            },
        );
        card_grid.insert(&card, -1);
    }
}

/// Context needed to delete a page set and refresh the browser after confirmation.
#[derive(Clone)]
struct DeleteConfirmContext {
    card_grid: gtk::FlowBox,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_title: String,
    selected_index: Rc<Cell<usize>>,
    details: PageSetDetailsPanel,
}

/// Shows a confirmation dialog before removing one page set from the current view.
fn show_delete_page_set_confirmation_dialog<W: IsA<gtk::Widget>>(
    source_widget: &W,
    page_set: PageSetSummary,
    context: DeleteConfirmContext,
) {
    let Some(parent) = source_widget
        .root()
        .and_then(|root| root.downcast::<gtk::Window>().ok())
    else {
        delete_page_set(page_set.index, &context);
        return;
    };

    let dialog = gtk::Window::builder()
        .application(&relm4::main_application())
        .title("Delete Page Set")
        .default_width(420)
        .default_height(150)
        .modal(true)
        .transient_for(&parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let prompt = gtk::Label::new(Some(&format!("Delete page set \"{}\"?", page_set.name)));
    prompt.set_xalign(0.0);
    prompt.add_css_class("title-4");
    let detail = gtk::Label::new(Some(
        "This removes the page set from the current page layout view.",
    ));
    detail.set_xalign(0.0);
    detail.set_wrap(true);
    root.append(&prompt);
    root.append(&detail);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let cancel_button = gtk::Button::with_label("Cancel");
    let delete_button = gtk::Button::with_label("Delete");
    delete_button.add_css_class("destructive-action");
    footer.append(&cancel_button);
    footer.append(&delete_button);
    root.append(&footer);
    dialog.set_child(Some(&root));

    {
        let dialog = dialog.clone();
        cancel_button.connect_clicked(move |_| {
            dialog.close();
        });
    }

    {
        let dialog = dialog.clone();
        delete_button.connect_clicked(move |_| {
            delete_page_set(page_set.index, &context);
            dialog.close();
        });
    }

    dialog.present();
}

/// Removes one page set from the current browser state and refreshes selection.
fn delete_page_set(index: usize, context: &DeleteConfirmContext) {
    {
        let mut page_sets = context.page_sets.borrow_mut();
        if index >= page_sets.len() {
            return;
        }
        page_sets.remove(index);
        for (next_index, page_set) in page_sets.iter_mut().enumerate() {
            page_set.index = next_index;
        }
    }

    let remaining_len = context.page_sets.borrow().len();
    if remaining_len == 0 {
        context.selected_index.set(0);
        context.details.set_page_set(None);
    } else {
        context.selected_index.set(index.min(remaining_len - 1));
        context
            .details
            .set_page_set(context.page_sets.borrow().get(context.selected_index.get()));
    }

    rebuild_cards(
        &context.card_grid,
        context.page_sets.clone(),
        context.report_title.clone(),
        context.selected_index.clone(),
        context.details.clone(),
    );
}
