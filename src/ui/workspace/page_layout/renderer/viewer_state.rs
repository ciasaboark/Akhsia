use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct PreviewPageRefV1 {
    pub(crate) page_set_id: String,
    pub(crate) page_index: usize,
}

impl PreviewPageRefV1 {
    pub(crate) fn new(page_set_id: impl Into<String>, page_index: usize) -> Self {
        Self {
            page_set_id: page_set_id.into(),
            page_index,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreviewZoomPresetV1 {
    Custom,
    FitWidth,
    FitPage,
    FitSet,
}

impl PreviewZoomPresetV1 {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Custom => "Custom",
            Self::FitWidth => "Fit Width",
            Self::FitPage => "Fit Page",
            Self::FitSet => "Fit Set",
        }
    }

    pub(crate) fn from_index(index: u32) -> Self {
        match index {
            1 => Self::FitWidth,
            2 => Self::FitPage,
            3 => Self::FitSet,
            _ => Self::Custom,
        }
    }

    pub(crate) fn to_index(self) -> u32 {
        match self {
            Self::Custom => 0,
            Self::FitWidth => 1,
            Self::FitPage => 2,
            Self::FitSet => 3,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PreviewViewportStateV1 {
    pub(crate) zoom_preset: PreviewZoomPresetV1,
    pub(crate) custom_zoom_percent: f64,
    #[cfg(test)]
    pub(crate) scroll_x: f64,
    #[cfg(test)]
    pub(crate) scroll_y: f64,
}

impl Default for PreviewViewportStateV1 {
    fn default() -> Self {
        Self {
            zoom_preset: PreviewZoomPresetV1::Custom,
            custom_zoom_percent: 100.0,
            #[cfg(test)]
            scroll_x: 0.0,
            #[cfg(test)]
            scroll_y: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PreviewSelectionStateV1 {
    pub(crate) focused_page: Option<PreviewPageRefV1>,
    pub(crate) selected_pages: BTreeSet<PreviewPageRefV1>,
    pub(crate) selection_anchor: Option<PreviewPageRefV1>,
}

impl Default for PreviewSelectionStateV1 {
    fn default() -> Self {
        Self {
            focused_page: None,
            selected_pages: BTreeSet::new(),
            selection_anchor: None,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PreviewCanvasStateV1 {
    pub(crate) viewport: PreviewViewportStateV1,
    pub(crate) selection: PreviewSelectionStateV1,
}

impl Default for PreviewCanvasStateV1 {
    fn default() -> Self {
        Self {
            viewport: PreviewViewportStateV1::default(),
            selection: PreviewSelectionStateV1::default(),
        }
    }
}

impl PreviewCanvasStateV1 {
    pub(crate) fn new() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_canvas_state_defaults_to_custom_zoom_and_no_selection() {
        let state = PreviewCanvasStateV1::default();

        assert_eq!(state.viewport.zoom_preset, PreviewZoomPresetV1::Custom);
        assert_eq!(state.viewport.custom_zoom_percent, 100.0);
        #[cfg(test)]
        assert_eq!(state.viewport.scroll_x, 0.0);
        #[cfg(test)]
        assert_eq!(state.viewport.scroll_y, 0.0);

        assert!(state.selection.focused_page.is_none());
        assert!(state.selection.selected_pages.is_empty());
        assert!(state.selection.selection_anchor.is_none());
    }

    #[test]
    fn preview_page_ref_orders_by_page_set_then_index() {
        let ref_a1 = PreviewPageRefV1::new("set_a", 1);
        let ref_a0 = PreviewPageRefV1::new("set_a", 0);
        let ref_b0 = PreviewPageRefV1::new("set_b", 0);
        let ref_a2 = PreviewPageRefV1::new("set_a", 2);

        let mut pages = vec![
            ref_b0.clone(),
            ref_a2.clone(),
            ref_a0.clone(),
            ref_a1.clone(),
        ];
        pages.sort();

        assert_eq!(pages, vec![ref_a0, ref_a1, ref_a2, ref_b0]);
    }

    #[test]
    fn preview_zoom_preset_round_trips_between_index_and_label() {
        let presets = [
            PreviewZoomPresetV1::Custom,
            PreviewZoomPresetV1::FitWidth,
            PreviewZoomPresetV1::FitPage,
            PreviewZoomPresetV1::FitSet,
        ];

        for preset in presets {
            let index = preset.to_index();
            let restored = PreviewZoomPresetV1::from_index(index);
            assert_eq!(restored, preset);
            assert_eq!(restored.label(), preset.label());
        }
    }
}
