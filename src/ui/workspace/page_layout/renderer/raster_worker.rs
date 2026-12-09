//! The raster output target: draws pages to pixels on a render worker.
//!
//! A worker draws at screen resolution and finishes each image before it returns, so a result is complete when it
//! reaches the window. The render pool decides how many workers there are; this decides what one of them does.
//! Workers are never on the main thread, and the image rendering that needs the main thread is not used here.

use std::sync::Arc;

use crate::render_pool::OutputTarget;
use crate::ui::workspace::page_layout::renderer::cairo_draw::{
    PageBitmapV1, render_page_bitmap, render_page_rect, render_page_thumbnail,
};
use crate::ui::workspace::page_layout::renderer::pdf::page_size_points;
use crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1;

/// A render asked for by the page set viewer. The generation says which page set view asked for it.
pub(crate) enum RasterTask {
    /// A whole page, `width_px` pixels wide.
    Page { generation: u64, plan: Arc<PageRenderPlanV1>, page_index: usize, width_px: u32 },
    /// A rectangle of a big page, in pixels of the page `width_px` wide.
    Detail {
        generation: u64,
        plan: Arc<PageRenderPlanV1>,
        page_index: usize,
        width_px: u32,
        rect: (i32, i32, i32, i32),
    },
    /// A small overview of a page for the minimap.
    Thumbnail { generation: u64, plan: Arc<PageRenderPlanV1>, page_index: usize, width_px: u32 },
}

/// What a render produced. A render that failed has no bitmap.
pub(crate) enum RasterOutput {
    Page { generation: u64, page_index: usize, width_px: u32, bitmap: Option<PageBitmapV1> },
    Detail {
        generation: u64,
        page_index: usize,
        width_px: u32,
        rect: (i32, i32, i32, i32),
        bitmap: Option<PageBitmapV1>,
    },
    Thumbnail { generation: u64, page_index: usize, width_px: u32, bitmap: Option<PageBitmapV1> },
}

fn run(task: RasterTask) -> RasterOutput {
    match task {
        RasterTask::Page { generation, plan, page_index, width_px } => RasterOutput::Page {
            generation,
            page_index,
            width_px,
            bitmap: render_page_bitmap(&plan, page_index, f64::from(width_px)).ok(),
        },
        RasterTask::Detail { generation, plan, page_index, width_px, rect } => {
            let page_width = plan
                .pages
                .get(page_index)
                .map_or(612.0, |page| page_size_points(&page.page_setup).0);
            let scale = f64::from(width_px) / page_width;
            RasterOutput::Detail {
                generation,
                page_index,
                width_px,
                rect,
                bitmap: render_page_rect(&plan, page_index, scale, rect).ok(),
            }
        }
        RasterTask::Thumbnail { generation, plan, page_index, width_px } => RasterOutput::Thumbnail {
            generation,
            page_index,
            width_px,
            bitmap: render_page_thumbnail(&plan, page_index, f64::from(width_px)).ok(),
        },
    }
}

/// The function each raster worker runs its tasks with.
pub(crate) fn raster_worker_factory()
-> impl Fn(OutputTarget) -> Box<dyn FnMut(RasterTask) -> RasterOutput + Send> + Send + Sync + 'static {
    |target| match target {
        OutputTarget::Raster => Box::new(run as fn(RasterTask) -> RasterOutput),
        OutputTarget::Pdf => unreachable!("the page set viewer does not ask for PDF output"),
    }
}
