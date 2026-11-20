//! Blueprint-backed UI components used by Akhsia.
//!
//! This module is the staging area for production widgets that are being moved
//! off the legacy imperative GTK layout code and onto Blueprint templates.

pub(crate) mod alert_dialog;
pub(crate) mod color_setting_row;
pub(crate) mod discard_dialog;
pub(crate) mod error_dialog;
pub(crate) mod export_dialog;
pub(crate) mod manage_connections;
pub(crate) mod prompt_dialog;
pub(crate) mod rename_item_dialog;
pub(crate) mod resettable_row;
pub(crate) mod text_setting_row;
pub(crate) mod workspace_overlay;

pub(crate) use prompt_dialog::AkhPromptDialogShell;
