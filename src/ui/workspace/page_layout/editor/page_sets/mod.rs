//! Page-set browser and details panel widgets for the page-layout editor.

mod browser;
mod conversion_dialog;
mod details;
mod page_set_editor;

pub(crate) use browser::append_new_page_set;
pub(crate) use details::PageSetDetailsPanel;
pub(crate) use page_set_editor::{
    build_editor_toggle_groups, open_template_manager, page_layout_from_page_sets, save_page_set_as_template, show_page_set_editor,
    show_page_set_list,
};
