//! Page-set browser and details panel widgets for the page-layout editor.

mod browser;
mod details;
mod page_set_editor;

pub(crate) use browser::{build, install_edit_handler};
pub(crate) use details::PageSetDetailsPanel;
pub(crate) use page_set_editor::show_page_set_list;
