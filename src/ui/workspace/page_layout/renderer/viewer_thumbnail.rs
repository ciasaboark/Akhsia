use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use crate::ui::workspace::page_layout::renderer::preview::{
    render_page_result_to_thumbnail_bitmap, render_page_thumbnail_result,
    thumbnail_bitmap_to_widget,
};
use crate::ui::workspace::page_layout::renderer::viewer_card::PageThumbnailTileV1;
use crate::ui::workspace::page_layout::renderer::viewer_state::PreviewPageRefV1;

/// One in-flight thumbnail render job and its assigned job id.
struct PageThumbnailJobV1 {
    /// Stable job identifier used to ignore stale results.
    job_id: u64,
    /// Page reference this job belongs to.
    page_ref: PreviewPageRefV1,
}

/// One completed thumbnail render job.
enum PageThumbnailJobMessageV1 {
    /// Thumbnail rendering completed for a page tile.
    Completed {
        /// Job identifier used to match the latest request.
        job_id: u64,
        /// Page reference that was rendered.
        page_ref: PreviewPageRefV1,
        /// Rendered thumbnail bitmap, or a render error.
        result: Result<crate::ui::workspace::page_layout::renderer::preview::ThumbnailBitmapV1, String>,
    },
}

/// Tracks the browser thumbnail render queue and the currently visible tiles.
pub(crate) struct ViewerThumbnailJobQueueV1 {
    /// Next job identifier assigned to a thumbnail request.
    next_job_id: u64,
    /// Latest pending job id for each visible page tile.
    pending_jobs: HashMap<PreviewPageRefV1, u64>,
    /// Completed job messages waiting to be applied on the GTK thread.
    receiver: Receiver<PageThumbnailJobMessageV1>,
    /// Sender used by worker threads to publish thumbnail results.
    sender: Sender<PageThumbnailJobMessageV1>,
}

impl ViewerThumbnailJobQueueV1 {
    /// Creates an empty thumbnail job queue.
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            next_job_id: 1,
            pending_jobs: HashMap::new(),
            receiver,
            sender,
        }
    }

    /// Clears pending job ids while keeping the worker channel alive.
    pub(crate) fn reset(&mut self) {
        self.pending_jobs.clear();
    }

    /// Schedules one thumbnail render request on a worker thread.
    pub(crate) fn schedule(
        &mut self,
        request: crate::ui::workspace::page_layout::renderer::preview::PageThumbnailRenderRequestV1,
    ) {
        let job = PageThumbnailJobV1 {
            job_id: self.next_job_id,
            page_ref: PreviewPageRefV1::new(&request.page_set_id, request.page_index),
        };
        self.next_job_id = self.next_job_id.saturating_add(1);
        self.pending_jobs
            .insert(job.page_ref.clone(), job.job_id);

        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = render_page_thumbnail_result(&request).and_then(|render_result| {
                render_page_result_to_thumbnail_bitmap(&render_result)
            });
            let _ = sender.send(PageThumbnailJobMessageV1::Completed {
                job_id: job.job_id,
                page_ref: job.page_ref,
                result,
            });
        });
    }

    /// Drains completed thumbnail jobs into the supplied page tiles.
    pub(crate) fn drain_completed_jobs(
        &mut self,
        page_tiles: &HashMap<PreviewPageRefV1, std::rc::Rc<PageThumbnailTileV1>>,
    ) {
        loop {
            match self.receiver.try_recv() {
                Ok(PageThumbnailJobMessageV1::Completed {
                    job_id,
                    page_ref,
                    result,
                }) => {
                    if self.pending_jobs.get(&page_ref) != Some(&job_id) {
                        continue;
                    }

                    if let Some(tile) = page_tiles.get(&page_ref) {
                        match result {
                            Ok(bitmap) => tile.show_thumbnail(
                                thumbnail_bitmap_to_widget(bitmap),
                            ),
                            Err(_) => tile.show_error(),
                        }
                    }
                    self.pending_jobs.remove(&page_ref);
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
    }
}
