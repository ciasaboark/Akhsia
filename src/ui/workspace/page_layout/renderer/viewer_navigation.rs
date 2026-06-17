use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::renderer::viewer_state::{
    PreviewCanvasStateV1, PreviewPageRefV1,
};

const PAGE_TILES_PER_ROW: usize = 5;

pub(crate) enum PreviewNavigationDirectionV1 {
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
}

pub(crate) fn build_rendered_page_order(
    page_sets: &[PageSetSummary],
    _report_title: &str,
) -> Vec<PreviewPageRefV1> {
    let mut pages = Vec::new();
    for page_set in page_sets {
        for page_index in 0..page_set.page_count {
            pages.push(PreviewPageRefV1::new(&page_set.page_id, page_index));
        }
    }
    pages
}

pub(crate) fn move_focus_by_direction(
    state: &mut PreviewCanvasStateV1,
    direction: PreviewNavigationDirectionV1,
    ordered_pages: &[PreviewPageRefV1],
) -> Option<PreviewPageRefV1> {
    let current_focus = state.selection.focused_page.clone()?;
    let current_index = ordered_pages.iter().position(|p| p == &current_focus)?;

    let new_index = match direction {
        PreviewNavigationDirectionV1::Left => {
            if current_index == 0 {
                return None;
            }
            current_index - 1
        }
        PreviewNavigationDirectionV1::Right => {
            if current_index >= ordered_pages.len() - 1 {
                return None;
            }
            current_index + 1
        }
        PreviewNavigationDirectionV1::Up => {
            let row_width = find_row_width(current_index, ordered_pages);
            if current_index < row_width {
                return None;
            }
            current_index - row_width
        }
        PreviewNavigationDirectionV1::Down => {
            let row_width = find_row_width(current_index, ordered_pages);
            let next_row_start = current_index + row_width;
            if next_row_start >= ordered_pages.len() {
                return None;
            }
            next_row_start
        }
        PreviewNavigationDirectionV1::PageUp => {
            let current_page_set = find_page_set_index(&current_focus, ordered_pages)?;
            if current_page_set == 0 {
                return None;
            }
            let pages_in_sets_before: usize = (0..current_page_set)
                .map(|i| ordered_pages_for_page_set(i, ordered_pages).len())
                .sum();
            if pages_in_sets_before == 0 {
                return None;
            }
            pages_in_sets_before
                - ordered_pages_for_page_set(current_page_set - 1, ordered_pages).len()
        }
        PreviewNavigationDirectionV1::PageDown => {
            let current_page_set = find_page_set_index(&current_focus, ordered_pages)?;
            let total_page_sets = count_page_sets(ordered_pages);
            if current_page_set >= total_page_sets - 1 {
                return None;
            }
            let pages_in_sets_before: usize = (0..=current_page_set)
                .map(|i| ordered_pages_for_page_set(i, ordered_pages).len())
                .sum();
            if pages_in_sets_before >= ordered_pages.len() {
                return None;
            }
            pages_in_sets_before
        }
    };

    let new_page = ordered_pages[new_index].clone();
    state.selection.focused_page = Some(new_page.clone());
    Some(new_page)
}

fn find_row_width(_index: usize, _ordered_pages: &[PreviewPageRefV1]) -> usize {
    PAGE_TILES_PER_ROW
}

fn find_page_set_index(
    page: &PreviewPageRefV1,
    ordered_pages: &[PreviewPageRefV1],
) -> Option<usize> {
    let page_set_id = &page.page_set_id;
    let mut last_id: Option<&str> = None;
    let mut set_index = 0;
    for p in ordered_pages {
        if let Some(last) = last_id {
            if p.page_set_id != *last {
                set_index += 1;
            }
        }
        last_id = Some(&p.page_set_id);
        if p.page_set_id == *page_set_id {
            return Some(set_index);
        }
    }
    None
}

fn ordered_pages_for_page_set(
    set_index: usize,
    ordered_pages: &[PreviewPageRefV1],
) -> Vec<PreviewPageRefV1> {
    let mut pages = Vec::new();
    let mut current_set = 0;
    let mut last_id: Option<&str> = None;
    for p in ordered_pages {
        if let Some(last) = last_id {
            if p.page_set_id != *last {
                current_set += 1;
            }
        }
        last_id = Some(&p.page_set_id);
        if current_set == set_index {
            pages.push(p.clone());
        }
    }
    pages
}

fn count_page_sets(ordered_pages: &[PreviewPageRefV1]) -> usize {
    let mut count = 0;
    let mut last_id: Option<&str> = None;
    for p in ordered_pages {
        if let Some(last) = last_id {
            if p.page_set_id != *last {
                count += 1;
            }
        } else {
            count += 1;
        }
        last_id = Some(&p.page_set_id);
    }
    count
}

pub(crate) fn install_preview_key_controller(
    scroller: &gtk::ScrolledWindow,
    state: Rc<RefCell<PreviewCanvasStateV1>>,
    ordered_pages: Rc<RefCell<Vec<PreviewPageRefV1>>>,
    refresh: Rc<dyn Fn()>,
) {
    let key_controller = gtk::EventControllerKey::new();
    key_controller.connect_key_pressed(move |_, key_code, _, modifiers| {
        let direction = match (key_code, modifiers) {
            (gtk::gdk::Key::Left, _) => Some(PreviewNavigationDirectionV1::Left),
            (gtk::gdk::Key::Right, _) => Some(PreviewNavigationDirectionV1::Right),
            (gtk::gdk::Key::Up, _) => Some(PreviewNavigationDirectionV1::Up),
            (gtk::gdk::Key::Down, _) => Some(PreviewNavigationDirectionV1::Down),
            (gtk::gdk::Key::Page_Up, _) => Some(PreviewNavigationDirectionV1::PageUp),
            (gtk::gdk::Key::Page_Down, _) => Some(PreviewNavigationDirectionV1::PageDown),
            _ => None,
        };

        if let Some(dir) = direction {
            let mut state_ref = state.borrow_mut();
            move_focus_by_direction(&mut state_ref, dir, ordered_pages.borrow().as_ref());
            drop(state_ref);
            refresh();
            gtk::glib::Propagation::Stop
        } else {
            gtk::glib::Propagation::Proceed
        }
    });

    scroller.add_controller(key_controller);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_page(page_set_id: &str, index: usize) -> PreviewPageRefV1 {
        PreviewPageRefV1::new(page_set_id, index)
    }

    #[test]
    fn build_rendered_page_order_returns_pages_in_row_major_order() {
        let page_sets = vec![
            PageSetSummary {
                index: 0,
                page_id: "page-1".to_string(),
                name: "Page Set 1".to_string(),
                query_name: "query1".to_string(),
                page: crate::state::PageDefinitionV1::new_default(
                    "page-1".to_string(),
                    "Page 1".to_string(),
                ),
                setup: crate::state::PageSetupV1::default_letter_portrait(),
                objects: Vec::new(),
                assets: Rc::new(RefCell::new(crate::state::ReportAssetsV1::default())),
                attachments: Rc::new(RefCell::new(crate::state::ReportAttachmentsV1::default())),
                report_file_path: None,
                query_result_column_names: Vec::new(),
                query_result_column_names_by_query_name: std::collections::HashMap::new(),
                query_result: None,
                query_uuid: uuid::Uuid::nil(),
                page_count: 1,
            },
            PageSetSummary {
                index: 1,
                page_id: "page-2".to_string(),
                name: "Page Set 2".to_string(),
                query_name: "query2".to_string(),
                page: crate::state::PageDefinitionV1::new_default(
                    "page-2".to_string(),
                    "Page 2".to_string(),
                ),
                setup: crate::state::PageSetupV1::default_letter_portrait(),
                objects: Vec::new(),
                assets: Rc::new(RefCell::new(crate::state::ReportAssetsV1::default())),
                attachments: Rc::new(RefCell::new(crate::state::ReportAttachmentsV1::default())),
                report_file_path: None,
                query_result_column_names: Vec::new(),
                query_result_column_names_by_query_name: std::collections::HashMap::new(),
                query_result: None,
                query_uuid: uuid::Uuid::nil(),
                page_count: 1,
            },
        ];

        let order = build_rendered_page_order(&page_sets, "Test Report");

        assert_eq!(order.len(), 2);
        assert_eq!(order[0].page_set_id, "page-1");
        assert_eq!(order[1].page_set_id, "page-2");
    }

    #[test]
    fn move_focus_by_direction_left_moves_to_previous_page() {
        let mut state = PreviewCanvasStateV1::default();
        let pages = vec![
            make_page("set_a", 0),
            make_page("set_a", 1),
            make_page("set_a", 2),
        ];
        state.selection.focused_page = Some(pages[2].clone());

        let result =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Left, &pages);

        assert_eq!(result, Some(pages[1].clone()));
        assert_eq!(state.selection.focused_page, Some(pages[1].clone()));
    }

    #[test]
    fn move_focus_by_direction_right_moves_to_next_page() {
        let mut state = PreviewCanvasStateV1::default();
        let pages = vec![
            make_page("set_a", 0),
            make_page("set_a", 1),
            make_page("set_a", 2),
        ];
        state.selection.focused_page = Some(pages[0].clone());

        let result =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Right, &pages);

        assert_eq!(result, Some(pages[1].clone()));
        assert_eq!(state.selection.focused_page, Some(pages[1].clone()));
    }

    #[test]
    fn move_focus_by_direction_up_moves_by_five_tiles() {
        let mut state = PreviewCanvasStateV1::default();
        let pages = (0..10).map(|i| make_page("set_a", i)).collect::<Vec<_>>();
        state.selection.focused_page = Some(pages[7].clone());

        let result = move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Up, &pages);

        assert_eq!(result, Some(pages[2].clone()));
        assert_eq!(state.selection.focused_page, Some(pages[2].clone()));
    }

    #[test]
    fn move_focus_by_direction_down_moves_by_five_tiles() {
        let mut state = PreviewCanvasStateV1::default();
        let pages = (0..10).map(|i| make_page("set_a", i)).collect::<Vec<_>>();
        state.selection.focused_page = Some(pages[2].clone());

        let result =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Down, &pages);

        assert_eq!(result, Some(pages[7].clone()));
        assert_eq!(state.selection.focused_page, Some(pages[7].clone()));
    }

    #[test]
    fn move_focus_by_direction_returns_none_when_row_navigation_is_not_possible() {
        let mut state = PreviewCanvasStateV1::default();
        let pages = (0..5).map(|i| make_page("set_a", i)).collect::<Vec<_>>();

        let result_up =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Up, &pages);
        let result_down =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Down, &pages);

        assert!(result_up.is_none());
        assert!(result_down.is_none());
        assert!(state.selection.focused_page.is_none());
    }

    #[test]
    fn move_focus_by_direction_page_up_moves_to_previous_page_set() {
        let mut state = PreviewCanvasStateV1::default();
        let pages = vec![make_page("set_a", 0), make_page("set_b", 0)];
        state.selection.focused_page = Some(pages[1].clone());

        let result =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::PageUp, &pages);

        assert_eq!(result, Some(pages[0].clone()));
        assert_eq!(state.selection.focused_page, Some(pages[0].clone()));
    }

    #[test]
    fn move_focus_by_direction_page_down_moves_to_next_page_set() {
        let mut state = PreviewCanvasStateV1::default();
        let pages = vec![make_page("set_a", 0), make_page("set_b", 0)];
        state.selection.focused_page = Some(pages[0].clone());

        let result =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::PageDown, &pages);

        assert_eq!(result, Some(pages[1].clone()));
        assert_eq!(state.selection.focused_page, Some(pages[1].clone()));
    }

    #[test]
    fn move_focus_by_direction_returns_none_when_navigation_is_not_possible() {
        let mut state = PreviewCanvasStateV1::default();
        let pages = vec![make_page("set_a", 0)];

        let result_left =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Left, &pages);
        let result_right =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Right, &pages);
        let result_up =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Up, &pages);
        let result_down =
            move_focus_by_direction(&mut state, PreviewNavigationDirectionV1::Down, &pages);

        assert!(result_left.is_none());
        assert!(result_right.is_none());
        assert!(result_up.is_none());
        assert!(result_down.is_none());
        assert!(state.selection.focused_page.is_none());
    }
}
