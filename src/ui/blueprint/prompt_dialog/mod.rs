//! Blueprint-backed prompt dialog widgets.
//!
//! This module will host the reusable runtime prompt shell and the
//! type-specific prompt input widgets that the shell inserts on the fly.

pub(crate) mod prompt_dialog_shell;
pub(crate) mod string_prompt_input;
pub(crate) mod number_prompt_input;
pub(crate) mod date_prompt_input;
pub(crate) mod time_prompt_input;
pub(crate) mod date_time_prompt_input;
pub(crate) mod predefined_values_prompt_input;
