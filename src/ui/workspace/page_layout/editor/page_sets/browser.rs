use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::details::PageSetDetailsPanel;
use crate::state::{
    PageDefinitionV1, PageObjectV1, PageSetupV1, ReportAssetsV1, ReportAttachmentsV1,
};
use crate::ui::WorkspaceInput;
use crate::ui::blueprint::discard_dialog::AkhDiscardDialog;
use crate::ui::workspace::page_layout::common::layout_adapter::{
    PageSetSummary, recompute_page_count_for_page_set,
};
use crate::ui::workspace::page_layout::editor::page_set_card;

thread_local! {
    /// Temporarily stores the edit callback for the most recently built page-set browser.
    static PENDING_EDIT_HANDLER: RefCell<Option<Rc<dyn Fn(PageSetSummary)>>> = RefCell::new(None);
}

/// Builds the top-level page set browser with cards and a details sidebar.
pub(crate) fn build(
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_id: u64,
    report_title: &str,
    input_sender: relm4::Sender<WorkspaceInput>,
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

    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    toolbar.set_margin_bottom(12);
    let title = gtk::Label::new(Some("Page Sets"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    toolbar.append(&title);
    let toolbar_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    toolbar_spacer.set_hexpand(true);
    toolbar.append(&toolbar_spacer);
    let move_earlier = gtk::Button::with_label("Move Earlier");
    move_earlier.set_tooltip_text(Some("Move the selected page set earlier in the list"));
    let move_later = gtk::Button::with_label("Move Later");
    move_later.set_tooltip_text(Some("Move the selected page set later in the list"));
    toolbar.append(&move_earlier);
    toolbar.append(&move_later);
    browser.append(&toolbar);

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

    let details_holder: Rc<RefCell<Option<PageSetDetailsPanel>>> = Rc::new(RefCell::new(None));
    let selected_index = Rc::new(Cell::new(0usize));
    let details = PageSetDetailsPanel::new({
        let page_sets = page_sets.clone();
        let card_grid = card_grid.clone();
        let selected_index = selected_index.clone();
        let report_title = report_title.to_string();
        let input_sender = input_sender.clone();
        let details_holder = details_holder.clone();
        Rc::new(move |page_set: PageSetSummary| {
            if let Some(existing) = page_sets.borrow_mut().get_mut(page_set.index) {
                *existing = page_set.clone();
                existing.index = page_set.index;
                recompute_page_count_for_page_set(existing);
            }
            let details_for_refresh = details_holder.borrow().as_ref().cloned();
            rebuild_cards(
                &card_grid,
                page_sets.clone(),
                report_title.clone(),
                selected_index.clone(),
                details_for_refresh.unwrap(),
            );
            input_sender.emit(WorkspaceInput::PageLayoutChanged {
                report_id,
                page_layout: super::page_set_editor::page_layout_from_page_sets(
                    &page_sets.borrow(),
                ),
            });
        })
    });
    *details_holder.borrow_mut() = Some(details.clone());
    details.set_page_set(page_sets.borrow().first());
    rebuild_cards(
        &card_grid,
        page_sets.clone(),
        report_title.to_string(),
        selected_index.clone(),
        details.clone(),
    );

    {
        let card_grid = card_grid.clone();
        let page_sets = page_sets.clone();
        let report_title = report_title.to_string();
        let selected_index = selected_index.clone();
        let details = details.clone();
        let input_sender = input_sender.clone();
        details.delete_button().connect_clicked(move |_| {
            let Some(page_set) = page_sets.borrow().get(selected_index.get()).cloned() else {
                return;
            };
            let confirm_context = DeleteConfirmContext {
                card_grid: card_grid.clone(),
                page_sets: page_sets.clone(),
                report_title: report_title.clone(),
                selected_index: selected_index.clone(),
                details: details.clone(),
                report_id,
                input_sender: input_sender.clone(),
            };
            show_delete_page_set_confirmation_dialog(&details.widget(), page_set, confirm_context);
        });
    }

    for (button, delta) in [(move_earlier, -1isize), (move_later, 1isize)] {
        let card_grid = card_grid.clone();
        let page_sets = page_sets.clone();
        let report_title = report_title.to_string();
        let selected_index = selected_index.clone();
        let details = details.clone();
        let input_sender = input_sender.clone();
        button.connect_clicked(move |_| {
            let from = selected_index.get();
            {
                let mut sets = page_sets.borrow_mut();
                let to = from as isize + delta;
                if to < 0 || to as usize >= sets.len() || from >= sets.len() {
                    return;
                }
                sets.swap(from, to as usize);
                for (index, page_set) in sets.iter_mut().enumerate() {
                    page_set.index = index;
                }
                selected_index.set(to as usize);
            }
            details.set_page_set(page_sets.borrow().get(selected_index.get()));
            rebuild_cards(
                &card_grid,
                page_sets.clone(),
                report_title.clone(),
                selected_index.clone(),
                details.clone(),
            );
            input_sender.emit(WorkspaceInput::PageLayoutChanged {
                report_id,
                page_layout: super::page_set_editor::page_layout_from_page_sets(&page_sets.borrow()),
            });
        });
    }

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
        );
        card_grid.insert(&card, -1);
    }
}

/// Appends a new empty page set to the browser state.
pub(crate) fn append_new_page_set(page_sets: &Rc<RefCell<Vec<PageSetSummary>>>) {
    let mut page_sets = page_sets.borrow_mut();
    let index = page_sets.len();
    let page_id = format!("page-{}", index + 1);
    let page_name = format!("Page {}", index + 1);
    page_sets.push(PageSetSummary {
        index,
        page_id: page_id.clone(),
        name: page_name.clone(),
        query_name: crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string(),
        page: PageDefinitionV1::new_default(page_id, page_name),
        setup: PageSetupV1::default_letter_portrait(),
        objects: Vec::<PageObjectV1>::new(),
        assets: Rc::new(RefCell::new(ReportAssetsV1::default())),
        attachments: Rc::new(RefCell::new(ReportAttachmentsV1::default())),
        report_file_path: None,
        query_result_column_names: Vec::new(),
        query_result_column_names_by_query_name: Default::default(),
        query_result: None,
        query_uuid: uuid::Uuid::nil(),
        page_count: 1,
    });
}

/// Context needed to delete a page set and refresh the browser after confirmation.
#[derive(Clone)]
struct DeleteConfirmContext {
    report_id: u64,
    input_sender: relm4::Sender<WorkspaceInput>,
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

    let dialog = AkhDiscardDialog::new(format!("Delete page set \"{}\"?", page_set.name))
        .with_title("Delete Page Set")
        .with_description("This removes the page set from the current page layout view.")
        .with_cancel_label("Cancel")
        .with_discard_label("Delete")
        .with_save_button_visible(false)
        .with_esc_closable(true)
        .on_discard(move || {
            delete_page_set(page_set.index, &context);
        });

    dialog.show_modal(&parent);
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
    context.input_sender.emit(WorkspaceInput::PageLayoutChanged {
        report_id: context.report_id,
        page_layout: super::page_set_editor::page_layout_from_page_sets(&context.page_sets.borrow()),
    });
}

#[cfg(test)]
mod tests {
    // TODO: Add comprehensive test for page-set delete dialog conversion
    // The implementation has been updated to use AkhDiscardDialog
}
