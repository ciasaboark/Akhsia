/// Declares which shell-level actions one report view layout supports.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ReportViewCapabilities {
    /// Whether the view can copy selected content.
    pub(crate) supports_copy: bool,
    /// Whether the view can copy selected content with the skipped columns left empty.
    pub(crate) supports_copy_with_formatting: bool,
    /// Whether the view can cut selected content.
    pub(crate) supports_cut: bool,
    /// Whether the view can paste content.
    pub(crate) supports_paste: bool,
    /// Whether the view can search within the rendered report.
    pub(crate) supports_find: bool,
    /// Whether the view can print the rendered report.
    pub(crate) supports_print: bool,
    /// Whether the view can zoom its rendered content.
    pub(crate) supports_zoom: bool,
    /// Whether the view supports any concept of selection.
    pub(crate) supports_selection: bool,
    /// Whether the view can select all rendered content.
    pub(crate) supports_select_all: bool,
    /// Whether the view supports direct formatting of selected content.
    pub(crate) supports_formatting: bool,
    /// Whether the view can show a compact scroll-position minimap.
    pub(crate) supports_minimap: bool,
}

impl ReportViewCapabilities {
    /// Capability set for a renderer that deliberately opts into no shell actions.
    pub(crate) const NONE: Self = Self {
        supports_copy: false,
        supports_copy_with_formatting: false,
        supports_cut: false,
        supports_paste: false,
        supports_find: false,
        supports_print: false,
        supports_zoom: false,
        supports_selection: false,
        supports_select_all: false,
        supports_formatting: false,
        supports_minimap: false,
    };
}

/// Describes whether currently supported report-view actions can run right now.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ReportViewActionState {
    /// Whether the view currently has copyable content selected.
    pub(crate) can_copy: bool,
    /// Whether the view currently has cells selected that can be copied with formatting.
    pub(crate) can_copy_with_formatting: bool,
    /// Whether the view can currently cut selected content.
    pub(crate) can_cut: bool,
    /// Whether the view can currently paste content.
    pub(crate) can_paste: bool,
    /// Whether the view can currently search visible content.
    pub(crate) can_find: bool,
    /// Whether the view can currently print rendered content.
    pub(crate) can_print: bool,
    /// Whether the active report view can currently undo the latest edit.
    pub(crate) can_undo: bool,
    /// Whether the active report view can currently redo the latest undone edit.
    pub(crate) can_redo: bool,
    /// Whether the view can currently select all rendered content.
    pub(crate) can_select_all: bool,
    /// Whether the view can currently format the active selection.
    pub(crate) can_format: bool,
}
