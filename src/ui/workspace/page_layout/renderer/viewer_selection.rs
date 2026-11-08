use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;

use crate::ui::workspace::page_layout::renderer::viewer_state::{
    PreviewCanvasStateV1, PreviewPageRefV1,
};

pub(crate) enum PreviewClickActionV1 {
    SelectSingle,
    ToggleSelection,
    SelectRange,
}

pub(crate) fn resolve_click_action(modifiers: gtk::gdk::ModifierType) -> PreviewClickActionV1 {
    if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
        PreviewClickActionV1::SelectRange
    } else if modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
        PreviewClickActionV1::ToggleSelection
    } else {
        PreviewClickActionV1::SelectSingle
    }
}

pub(crate) fn ordered_page_index(
    ordered_pages: &[PreviewPageRefV1],
    page: &PreviewPageRefV1,
) -> Option<usize> {
    ordered_pages.iter().position(|p| p == page)
}

pub(crate) fn select_single_page(state: &mut PreviewCanvasStateV1, clicked_page: PreviewPageRefV1) {
    state.selection.focused_page = Some(clicked_page.clone());
    state.selection.selected_pages.clear();
    state.selection.selected_pages.insert(clicked_page.clone());
    state.selection.selection_anchor = Some(clicked_page);
}

pub(crate) fn toggle_page_selection(
    state: &mut PreviewCanvasStateV1,
    clicked_page: PreviewPageRefV1,
) {
    let is_selected = state.selection.selected_pages.contains(&clicked_page);

    if is_selected {
        state.selection.selected_pages.remove(&clicked_page);
    } else {
        state.selection.selected_pages.insert(clicked_page.clone());
    }

    state.selection.focused_page = Some(clicked_page.clone());
    state.selection.selection_anchor = Some(clicked_page);
}

pub(crate) fn select_page_range(
    state: &mut PreviewCanvasStateV1,
    anchor: &PreviewPageRefV1,
    target: &PreviewPageRefV1,
    ordered_pages: &[PreviewPageRefV1],
) {
    let anchor_index = ordered_page_index(ordered_pages, anchor);
    let target_index = ordered_page_index(ordered_pages, target);

    let (start_index, end_index) = match (anchor_index, target_index) {
        (Some(a), Some(t)) if a <= t => (a, t),
        (Some(a), Some(t)) => (t, a),
        _ => return,
    };

    state.selection.selected_pages.clear();
    for i in start_index..=end_index {
        if let Some(page) = ordered_pages.get(i) {
            state.selection.selected_pages.insert(page.clone());
        }
    }

    state.selection.focused_page = Some(target.clone());
    state.selection.selection_anchor = Some(anchor.clone());
}

#[cfg(test)]
pub(crate) fn clear_selection_keep_focus(state: &mut PreviewCanvasStateV1) {
    state.selection.selected_pages.clear();
    state.selection.selection_anchor = None;
}

pub(crate) fn handle_page_click(
    state: &Rc<RefCell<PreviewCanvasStateV1>>,
    clicked_page: PreviewPageRefV1,
    modifiers: gtk::gdk::ModifierType,
    ordered_pages: &[PreviewPageRefV1],
    refresh: &Rc<dyn Fn()>,
) {
    let action = resolve_click_action(modifiers);

    {
        let mut state_ref = state.borrow_mut();

        match action {
            PreviewClickActionV1::SelectSingle => {
                select_single_page(&mut state_ref, clicked_page);
            }
            PreviewClickActionV1::ToggleSelection => {
                toggle_page_selection(&mut state_ref, clicked_page);
            }
            PreviewClickActionV1::SelectRange => {
                let anchor = state_ref.selection.selection_anchor.clone();
                if let Some(anchor) = anchor {
                    select_page_range(&mut state_ref, &anchor, &clicked_page, ordered_pages);
                } else {
                    select_single_page(&mut state_ref, clicked_page);
                }
            }
        }
    }

    refresh();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_page(page_set_id: &str, index: usize) -> PreviewPageRefV1 {
        PreviewPageRefV1::new(page_set_id, index)
    }

    #[test]
    fn select_single_page_replaces_the_selection_with_one_page() {
        let mut state = PreviewCanvasStateV1::default();
        let clicked_page = make_page("set_a", 3);

        select_single_page(&mut state, clicked_page.clone());

        assert_eq!(state.selection.focused_page, Some(clicked_page.clone()));
        assert_eq!(state.selection.selected_pages.len(), 1);
        assert!(state.selection.selected_pages.contains(&clicked_page));
        assert_eq!(state.selection.selection_anchor, Some(clicked_page));
    }

    #[test]
    fn toggle_page_selection_adds_and_removes_the_clicked_page() {
        let mut state = PreviewCanvasStateV1::default();
        let page_a = make_page("set_a", 1);
        let page_b = make_page("set_a", 2);

        toggle_page_selection(&mut state, page_a.clone());
        assert!(state.selection.selected_pages.contains(&page_a));

        toggle_page_selection(&mut state, page_a.clone());
        assert!(!state.selection.selected_pages.contains(&page_a));

        toggle_page_selection(&mut state, page_b.clone());
        assert!(state.selection.selected_pages.contains(&page_b));
        assert_eq!(state.selection.focused_page, Some(page_b.clone()));
        assert_eq!(state.selection.selection_anchor, Some(page_b));
    }

    #[test]
    fn select_page_range_uses_row_major_order_between_anchor_and_target() {
        let mut state = PreviewCanvasStateV1::default();
        let pages = vec![
            make_page("set_a", 0),
            make_page("set_a", 1),
            make_page("set_a", 2),
            make_page("set_a", 3),
            make_page("set_a", 4),
        ];

        select_page_range(&mut state, &pages[1], &pages[3], &pages);
        assert!(state.selection.selected_pages.contains(&pages[1]));
        assert!(state.selection.selected_pages.contains(&pages[2]));
        assert!(state.selection.selected_pages.contains(&pages[3]));
        assert_eq!(state.selection.selected_pages.len(), 3);

        select_page_range(&mut state, &pages[3], &pages[1], &pages);
        assert!(state.selection.selected_pages.contains(&pages[1]));
        assert!(state.selection.selected_pages.contains(&pages[2]));
        assert!(state.selection.selected_pages.contains(&pages[3]));
    }

    #[test]
    fn clear_selection_keep_focus_removes_only_the_selected_pages() {
        let mut state = PreviewCanvasStateV1::default();
        let page_a = make_page("set_a", 1);
        let page_b = make_page("set_a", 2);

        state.selection.focused_page = Some(page_a.clone());
        state.selection.selected_pages.insert(page_a.clone());
        state.selection.selected_pages.insert(page_b.clone());
        state.selection.selection_anchor = Some(page_a.clone());

        clear_selection_keep_focus(&mut state);

        assert_eq!(state.selection.focused_page, Some(page_a));
        assert!(state.selection.selected_pages.is_empty());
        assert!(state.selection.selection_anchor.is_none());
    }
}
