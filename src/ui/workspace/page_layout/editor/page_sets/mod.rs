//! Page-set browser and details panel widgets for the page-layout editor.

mod browser;
mod conversion_dialog;
mod details;
mod page_set_editor;

pub(crate) use browser::{append_new_page_set, build, install_edit_handler};
pub(crate) use details::PageSetDetailsPanel;
pub(crate) use page_set_editor::show_page_set_list;
