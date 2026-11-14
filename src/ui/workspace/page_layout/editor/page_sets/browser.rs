use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::details::PageSetDetailsPanel;
use crate::state::{
    PageDefinitionV1, PageObjectV1, PageSetupV1, ReportAssetsV1, ReportAttachmentsV1,
};
use crate::ui::WorkspaceInput;
use crate::ui::icon_dialog::{DELETE_PAGE_SET_ARTWORK, build_icon_dialog, dialog_question, dialog_text};
use crate::ui::workspace::page_layout::common::layout_adapter::{
    PageSetSummary, recompute_page_count_for_page_set,
};
use crate::ui::workspace::page_layout::editor::page_set_card;

/// Callbacks the card list needs from its host; installed before each rebuild.
#[derive(Clone)]
struct ListHandlers {
    edit: Rc<dyn Fn(usize)>,
    open: Rc<dyn Fn(usize)>,
    reorder: Rc<dyn Fn(usize, usize)>,
    /// Called after the last page set is deleted.
    emptied: Rc<dyn Fn()>,
    /// Asks before deleting the page set at an index.
    delete: Rc<dyn Fn(usize)>,
    /// Opens Save as Template for the page set at an index.
    save_template: Rc<dyn Fn(usize)>,
}

/// Shows the menu of one page set card at the pointer: Edit, Save As Template and Delete.
fn show_card_menu(
    anchor: &gtk::Widget,
    (x, y): (f64, f64),
    index: usize,
    edit: Rc<dyn Fn(usize)>,
    save_template: Rc<dyn Fn(usize)>,
    delete: Rc<dyn Fn(usize)>,
) {
    let popover = gtk::Popover::new();
    popover.set_parent(anchor);
    popover.set_has_arrow(false);
    popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    popover.connect_closed(|popover| popover.unparent());

    let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
    menu.set_margin_top(4);
    menu.set_margin_bottom(4);
    menu.set_margin_start(4);
    menu.set_margin_end(4);
    let item = |label: &str, danger: bool, action: Rc<dyn Fn(usize)>| {
        let button = gtk::Button::with_label(label);
        button.add_css_class("flat");
        if danger {
            button.add_css_class("error");
        }
        if let Some(text) = button.child().and_then(|child| child.downcast::<gtk::Label>().ok()) {
            text.set_xalign(0.0);
        }
        let popover = popover.downgrade();
        button.connect_clicked(move |_| {
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
            action(index);
        });
        button
    };
    menu.append(&item("Edit Page Set", false, edit));
    menu.append(&item("Save As Template\u{2026}", false, save_template));
    menu.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    menu.append(&item("Delete Page Set", true, delete));
    popover.set_child(Some(&menu));
    popover.popup();
}

thread_local! {
    /// Handlers for the most recently built page-set list.
    static LIST_HANDLERS: RefCell<Option<ListHandlers>> = const { RefCell::new(None) };
}

/// Builds the page set list: uniform cards that can be dragged to reorder, plus a details panel.
///
/// Double-clicking a card calls `on_open`; the details panel's Edit button calls `on_edit`.
pub(crate) fn build(
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_id: u64,
    report_title: &str,
    input_sender: relm4::Sender<WorkspaceInput>,
    on_edit: Rc<dyn Fn(usize)>,
    on_open: Rc<dyn Fn(usize)>,
    on_emptied: Rc<dyn Fn()>,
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
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);

    let card_grid = gtk::FlowBox::new();
    card_grid.set_hexpand(true);
    // Cards keep their own size and sit at the top; the grid does not stretch them.
    card_grid.set_vexpand(false);
    card_grid.set_valign(gtk::Align::Start);
    card_grid.set_homogeneous(true);
    card_grid.set_selection_mode(gtk::SelectionMode::None);
    card_grid.set_min_children_per_line(1);
    card_grid.set_max_children_per_line(12);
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
                let old_setup = existing.setup.clone();
                *existing = page_set.clone();
                existing.index = page_set.index;
                // A different paper size or orientation moves and resizes the widgets to fit.
                if crate::ui::workspace::page_layout::renderer::pdf::page_size_points(&old_setup)
                    != crate::ui::workspace::page_layout::renderer::pdf::page_size_points(&existing.setup)
                {
                    crate::ui::workspace::page_layout::common::page_adapt::adapt_objects_to_page_setup(
                        &mut existing.objects,
                        &old_setup,
                        &existing.setup,
                    );
                }
                // Renaming or reselecting changes nothing that moves pages; skip the pagination pass.
                if old_setup != existing.setup {
                    recompute_page_count_for_page_set(existing);
                }
            }
            let details_for_refresh = details_holder.borrow().as_ref().cloned();
            rebuild_cards(
                &card_grid,
                page_sets.clone(),
                report_title.clone(),
                selected_index.clone(),
                details_for_refresh.unwrap(),
            );
            input_sender.emit(WorkspaceInput::PageSetsEdited {
                report_id,
                page_layout: super::page_set_editor::page_layout_from_page_sets(
                    &page_sets.borrow(),
                ),
            });
        })
    });
    *details_holder.borrow_mut() = Some(details.clone());
    details.set_page_set(page_sets.borrow().first());

    // Reordering moves the dragged card to the target's position and saves.
    let reorder: Rc<dyn Fn(usize, usize)> = {
        let page_sets = page_sets.clone();
        let card_grid = card_grid.clone();
        let selected_index = selected_index.clone();
        let details = details.clone();
        let report_title = report_title.to_string();
        let input_sender = input_sender.clone();
        Rc::new(move |from: usize, to: usize| {
            {
                let mut sets = page_sets.borrow_mut();
                if from >= sets.len() || to >= sets.len() || from == to {
                    return;
                }
                let moved = sets.remove(from);
                sets.insert(to, moved);
                for (index, page_set) in sets.iter_mut().enumerate() {
                    page_set.index = index;
                }
            }
            selected_index.set(to);
            details.set_page_set(page_sets.borrow().get(to));
            rebuild_cards(
                &card_grid,
                page_sets.clone(),
                report_title.clone(),
                selected_index.clone(),
                details.clone(),
            );
            input_sender.emit(WorkspaceInput::PageSetsEdited {
                report_id,
                page_layout: super::page_set_editor::page_layout_from_page_sets(&page_sets.borrow()),
            });
        })
    };
    // Deleting and saving as a template are used by the buttons of the side panel and by the menu
    // of each card.
    let delete_at: Rc<dyn Fn(usize)> = {
        let card_grid = card_grid.clone();
        let page_sets = page_sets.clone();
        let report_title = report_title.to_string();
        let selected_index = selected_index.clone();
        let details = details.clone();
        let input_sender = input_sender.clone();
        Rc::new(move |index: usize| {
            let Some(page_set) = page_sets.borrow().get(index).cloned() else {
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
        })
    };
    let save_template_at: Rc<dyn Fn(usize)> = {
        let page_sets = page_sets.clone();
        let details = details.clone();
        Rc::new(move |index: usize| {
            let page_set = page_sets.borrow().get(index).cloned();
            if let Some(page_set) = page_set {
                super::page_set_editor::save_page_set_as_template(&details.widget(), page_set);
            }
        })
    };
    LIST_HANDLERS.with(|slot| {
        slot.replace(Some(ListHandlers {
            edit: on_edit.clone(),
            open: on_open,
            emptied: on_emptied,
            reorder,
            delete: delete_at.clone(),
            save_template: save_template_at.clone(),
        }));
    });
    rebuild_cards(
        &card_grid,
        page_sets.clone(),
        report_title.to_string(),
        selected_index.clone(),
        details.clone(),
    );

    {
        let selected_index = selected_index.clone();
        details.edit_button().connect_clicked(move |_| on_edit(selected_index.get()));
    }
    {
        let (selected_index, delete_at) = (selected_index.clone(), delete_at.clone());
        details.delete_button().connect_clicked(move |_| delete_at(selected_index.get()));
    }
    {
        let selected_index = selected_index.clone();
        details.template_button().connect_clicked(move |_| save_template_at(selected_index.get()));
    }

    // The details panel can be widened by dragging the divider; it never gets narrower than now.
    let split = crate::ui::workspace::split_panel::split_with_side_panel(
        "page-set-details",
        &browser,
        &details.widget(),
        true,
    );
    root.append(&split);
    root.upcast()
}

/// Rebuilds page set cards after the selection or order changes.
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
    let Some(handlers) = LIST_HANDLERS.with(|slot| slot.borrow().clone()) else {
        return;
    };

    let page_set_snapshot = page_sets.borrow().clone();
    for page_set in page_set_snapshot.iter() {
        // Selecting only restyles the cards; rebuilding them would swallow the second click
        // of a double click.
        let on_select = {
            let card_grid = card_grid.clone();
            let page_sets = page_sets.clone();
            let selected_index = selected_index.clone();
            let details = details.clone();
            move |index: usize| {
                if selected_index.get() == index && details.has_page_set() {
                    return;
                }
                selected_index.set(index);
                details.set_page_set(page_sets.borrow().get(index));
                let mut position = 0usize;
                let mut child = card_grid.first_child();
                while let Some(flow_child) = child {
                    if let Some(card) = flow_child
                        .downcast_ref::<gtk::FlowBoxChild>()
                        .and_then(|flow_child| flow_child.child())
                    {
                        if position == index {
                            card.add_css_class("page-set-card-selected");
                        } else {
                            card.remove_css_class("page-set-card-selected");
                        }
                    }
                    position += 1;
                    child = flow_child.next_sibling();
                }
            }
        };
        let on_open = {
            let open = handlers.open.clone();
            let on_select = on_select.clone();
            move |index: usize| {
                on_select(index);
                open(index);
            }
        };
        let reorder = handlers.reorder.clone();
        // A right click selects the card, then shows its menu.
        let on_context = {
            let on_select = on_select.clone();
            let (edit, save_template, delete) =
                (handlers.edit.clone(), handlers.save_template.clone(), handlers.delete.clone());
            move |index: usize, card: &gtk::Widget, x: f64, y: f64| {
                on_select(index);
                show_card_menu(card, (x, y), index, edit.clone(), save_template.clone(), delete.clone());
            }
        };
        let card = page_set_card::build(
            page_set,
            &report_title,
            selected_index.get() == page_set.index,
            page_set_card::PageSetCardActions {
                on_select: Box::new(on_select),
                on_open: Box::new(on_open),
                on_reorder: Box::new(move |from, to| reorder(from, to)),
                on_context: Box::new(on_context),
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
        query_result_column_names_by_query_id: Default::default(),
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

    // The shared shell keeps the artwork size and padding consistent with unsaved changes.
    let dialog = build_icon_dialog(Some(&parent), "Delete Page Set", DELETE_PAGE_SET_ARTWORK);
    let question = dialog_question("");
    // Escape user-defined names so only the name receives the intended bold markup.
    question.set_markup(&format!(
        "Delete page set <b>{}</b>?",
        gtk::glib::markup_escape_text(&page_set.name),
    ));
    dialog.content.append(&question);
    dialog.content.append(&dialog_text("This action cannot be undone."));

    let delete = gtk::Button::with_label("Delete");
    delete.add_css_class("destructive-action");
    dialog.actions.append(&delete);
    let window = dialog.window.clone();
    delete.connect_clicked(move |_| {
        window.close();
        delete_page_set(page_set.index, &context);
    });
    dialog.window.present();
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
    context.input_sender.emit(WorkspaceInput::PageSetsEdited {
        report_id: context.report_id,
        page_layout: super::page_set_editor::page_layout_from_page_sets(&context.page_sets.borrow()),
    });
    // With no page sets left the view goes back to the create-a-page-set prompt.
    if context.page_sets.borrow().is_empty()
        && let Some(handlers) = LIST_HANDLERS.with(|slot| slot.borrow().clone())
    {
        (handlers.emptied)();
    }
}
