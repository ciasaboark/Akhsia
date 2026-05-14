/// Defines shell-level UI flags that are controlled by application state.
#[derive(Clone, Debug)]
pub(crate) struct UiState {
    /// Controls whether the main toolbar is visible.
    pub(crate) show_main_toolbar: bool,
    /// Controls whether the format toolbar is visible.
    pub(crate) show_format_toolbar: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            show_main_toolbar: true,
            show_format_toolbar: true,
        }
    }
}
