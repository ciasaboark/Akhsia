//! Renderer helpers for the page-layout subsystem.

pub(crate) mod cairo_draw;
pub(crate) mod chart_draw;
pub(crate) mod chart_placeholder;
mod chart_shapes;
pub(crate) mod grid_viewer;
mod page_stack;
pub(crate) mod image_processing;
pub(crate) mod raster_worker;
pub(crate) mod output;
pub(crate) mod page_selection;
pub(crate) mod page_set_intro;
pub(crate) mod page_renderer;
pub(crate) mod pdf;
pub(crate) mod pdf_parallel;
pub(crate) mod print_render;
pub(crate) mod preview;
pub(crate) mod redaction;
pub(crate) mod render_context;
pub(crate) mod render_plan;
pub(crate) mod render_result;
pub(crate) mod render_target;
pub(crate) mod report_preview;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) mod viewer;
pub(crate) mod viewer_card;
pub(crate) mod viewer_labels;
pub(crate) mod viewer_navigation;
pub(crate) mod viewer_selection;
pub(crate) mod viewer_state;
pub(crate) mod viewer_thumbnail;
pub(crate) mod viewer_viewport;
pub(crate) mod viewer_zoom;
pub(crate) mod widget_dispatch;
pub(crate) mod widget_render_contract;
pub(crate) mod widget_slice_context;
