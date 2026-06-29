use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use log::warn;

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
        /// Query name tied to the rendered page set.
        query_name: String,
        /// Query UUID tied to the rendered page set.
        query_uuid: uuid::Uuid,
        /// Display name for the page set.
        page_set_name: String,
        /// One-based page number for the failed or completed tile.
        page_number: usize,
        /// Shared render result, or a render error.
        result: Result<
            crate::ui::workspace::page_layout::renderer::render_result::PageRenderResultV1,
            String,
        >,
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

    /// Returns the most recent pending job id for one page tile, if any.
    pub(crate) fn pending_job_id(&self, page_ref: &PreviewPageRefV1) -> Option<u64> {
        self.pending_jobs.get(page_ref).copied()
    }

    /// Queues one thumbnail render request on a worker thread and returns its job id.
    pub(crate) fn enqueue_thumbnail_job(
        &mut self,
        request: crate::ui::workspace::page_layout::renderer::preview::PageThumbnailRenderRequestV1,
    ) -> u64 {
        let job = PageThumbnailJobV1 {
            job_id: self.next_job_id,
            page_ref: PreviewPageRefV1::new(&request.page_set_id, request.page_index),
        };
        self.next_job_id = self.next_job_id.saturating_add(1);
        self.pending_jobs.insert(job.page_ref.clone(), job.job_id);

        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = render_page_thumbnail_result(&request);
            let _ = sender.send(PageThumbnailJobMessageV1::Completed {
                job_id: job.job_id,
                page_ref: job.page_ref,
                query_name: request.query_name,
                query_uuid: request.query_uuid,
                page_set_name: request.page_set_name,
                page_number: request.page_index + 1,
                result,
            });
        });

        job.job_id
    }

    /// Cancels one pending thumbnail request if it is still tracked in the queue.
    pub(crate) fn cancel_thumbnail_job(&mut self, page_ref: &PreviewPageRefV1) -> bool {
        self.pending_jobs.remove(page_ref).is_some()
    }

    /// Replaces any pending thumbnail request for one page tile with a fresh job.
    pub(crate) fn supersede_thumbnail_job(
        &mut self,
        request: crate::ui::workspace::page_layout::renderer::preview::PageThumbnailRenderRequestV1,
    ) -> u64 {
        let page_ref = PreviewPageRefV1::new(&request.page_set_id, request.page_index);
        self.cancel_thumbnail_job(&page_ref);
        self.enqueue_thumbnail_job(request)
    }

    /// Schedules one thumbnail render request on a worker thread.
    pub(crate) fn schedule(
        &mut self,
        request: crate::ui::workspace::page_layout::renderer::preview::PageThumbnailRenderRequestV1,
    ) {
        self.supersede_thumbnail_job(request);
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
                    query_name,
                    query_uuid,
                    page_set_name,
                    page_number,
                    result,
                }) => {
                    if self.pending_job_id(&page_ref) != Some(job_id) {
                        continue;
                    }

                    if let Some(tile) = page_tiles.get(&page_ref) {
                        match result {
                            Ok(render_result) => {
                                match render_page_result_to_thumbnail_bitmap(&render_result) {
                                    Ok(bitmap) => {
                                        tile.show_thumbnail(thumbnail_bitmap_to_widget(bitmap))
                                    }
                                    Err(_) => {
                                        log_thumbnail_failure(
                                            &query_name,
                                            &query_uuid,
                                            &page_set_name,
                                            page_number,
                                        );
                                        tile.show_error();
                                    }
                                }
                            }
                            Err(_) => {
                                log_thumbnail_failure(
                                    &query_name,
                                    &query_uuid,
                                    &page_set_name,
                                    page_number,
                                );
                                tile.show_error();
                            }
                        }
                    }
                    self.pending_jobs.remove(&page_ref);
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
    }
}

/// Logs the minimal context needed to diagnose one failed thumbnail job.
fn log_thumbnail_failure(
    query_name: &str,
    query_uuid: &uuid::Uuid,
    page_set_name: &str,
    page_number: usize,
) {
    warn!(
        "{}",
        thumbnail_failure_message(query_name, query_uuid, page_set_name, page_number)
    );
}

/// Formats the lightweight warning emitted when thumbnail rendering fails.
fn thumbnail_failure_message(
    query_name: &str,
    query_uuid: &uuid::Uuid,
    page_set_name: &str,
    page_number: usize,
) -> String {
    format!(
        "thumbnail render failed for query='{query_name}' uuid='{query_uuid}' page_set='{page_set_name}' page={page_number}"
    )
}

#[cfg(test)]
mod tests {
    use super::ViewerThumbnailJobQueueV1;
    use crate::ui::workspace::page_layout::common::layout_adapter::{
        DefaultQueryPageSetSpecV1, build_default_page_set_for_query,
    };
    use crate::ui::workspace::page_layout::renderer::preview::build_page_thumbnail_request;
    use crate::ui::workspace::page_layout::renderer::viewer_state::PreviewPageRefV1;
    use std::collections::HashMap;

    #[test]
    fn thumbnail_failure_message_keeps_the_context_short_and_specific() {
        let message =
            super::thumbnail_failure_message("Query 1", &uuid::Uuid::nil(), "Page Set 1", 3);

        assert!(message.contains("Query 1"));
        assert!(message.contains(&uuid::Uuid::nil().to_string()));
        assert!(message.contains("Page Set 1"));
        assert!(message.contains("page=3"));
    }

    /// Confirms the thumbnail queue tracks the most recent job id for one page tile.
    #[test]
    fn enqueue_thumbnail_job_tracks_pending_job_id() {
        let mut queue = ViewerThumbnailJobQueueV1::new();
        let assets = crate::state::ReportAssetsV1::default();
        let attachments = crate::state::ReportAttachmentsV1::default();
        let page_set = build_default_page_set_for_query(
            &DefaultQueryPageSetSpecV1 {
                query_name: "Query 1".to_string(),
                query_uuid: uuid::Uuid::nil(),
                query_result: None,
                page_set_index: 0,
                report_file_path: None,
            },
            &assets,
            &attachments,
        );
        let page_ref = PreviewPageRefV1::new(&page_set.page_id, 0);
        assert!(
            queue.pending_job_id(&page_ref).is_none(),
            "A new queue should not track any pending jobs."
        );
        let request = build_page_thumbnail_request(&page_set, "Report", 0);

        let job_id = queue.enqueue_thumbnail_job(request);
        assert_eq!(queue.pending_job_id(&page_ref), Some(job_id));
    }

    /// Confirms a newer thumbnail request supersedes the prior one for the same tile.
    #[test]
    fn supersede_thumbnail_job_replaces_previous_job_id() {
        let mut queue = ViewerThumbnailJobQueueV1::new();
        let assets = crate::state::ReportAssetsV1::default();
        let attachments = crate::state::ReportAttachmentsV1::default();
        let page_set = build_default_page_set_for_query(
            &DefaultQueryPageSetSpecV1 {
                query_name: "Query 1".to_string(),
                query_uuid: uuid::Uuid::nil(),
                query_result: None,
                page_set_index: 0,
                report_file_path: None,
            },
            &assets,
            &attachments,
        );
        let request = build_page_thumbnail_request(&page_set, "Report", 0);
        let page_ref = PreviewPageRefV1::new(&page_set.page_id, 0);

        let first_job_id = queue.enqueue_thumbnail_job(request.clone());
        let second_job_id = queue.supersede_thumbnail_job(request);

        assert_ne!(first_job_id, second_job_id);
        assert_eq!(queue.pending_job_id(&page_ref), Some(second_job_id));
    }

    /// Confirms cancellation removes one page tile without touching unrelated tiles.
    #[test]
    fn cancel_thumbnail_job_only_removes_one_page_tile() {
        let mut queue = ViewerThumbnailJobQueueV1::new();
        let assets = crate::state::ReportAssetsV1::default();
        let attachments = crate::state::ReportAttachmentsV1::default();
        let page_set_a = build_default_page_set_for_query(
            &DefaultQueryPageSetSpecV1 {
                query_name: "Query A".to_string(),
                query_uuid: uuid::Uuid::nil(),
                query_result: None,
                page_set_index: 0,
                report_file_path: None,
            },
            &assets,
            &attachments,
        );
        let page_ref_a = PreviewPageRefV1::new(&page_set_a.page_id, 0);
        let page_set_b = build_default_page_set_for_query(
            &DefaultQueryPageSetSpecV1 {
                query_name: "Query B".to_string(),
                query_uuid: uuid::Uuid::nil(),
                query_result: None,
                page_set_index: 1,
                report_file_path: None,
            },
            &assets,
            &attachments,
        );
        let page_ref_b = PreviewPageRefV1::new(&page_set_b.page_id, 0);
        queue.enqueue_thumbnail_job(build_page_thumbnail_request(&page_set_a, "Report", 0));
        queue.enqueue_thumbnail_job(build_page_thumbnail_request(&page_set_b, "Report", 0));

        assert_ne!(page_set_a.page_id, page_set_b.page_id);
        assert!(
            queue.pending_job_id(&page_ref_a).is_some(),
            "The first page tile should be tracked before cancellation."
        );
        assert!(
            queue.pending_job_id(&page_ref_b).is_some(),
            "The second page tile should be tracked before cancellation."
        );
        assert!(queue.cancel_thumbnail_job(&page_ref_a));
        assert_eq!(queue.pending_job_id(&page_ref_a), None);
        assert!(queue.pending_job_id(&page_ref_b).is_some());
    }

    /// Confirms a failed thumbnail can be retried on a later invalidation.
    #[test]
    fn failed_thumbnail_request_can_be_replaced_by_a_later_successful_request() {
        let mut queue = ViewerThumbnailJobQueueV1::new();
        let assets = crate::state::ReportAssetsV1::default();
        let attachments = crate::state::ReportAttachmentsV1::default();
        let page_set = build_default_page_set_for_query(
            &DefaultQueryPageSetSpecV1 {
                query_name: "Query Retry".to_string(),
                query_uuid: uuid::Uuid::new_v4(),
                query_result: None,
                page_set_index: 0,
                report_file_path: None,
            },
            &assets,
            &attachments,
        );
        let page_ref = PreviewPageRefV1::new(&page_set.page_id, 0);
        let page_tiles: HashMap<
            PreviewPageRefV1,
            std::rc::Rc<
                crate::ui::workspace::page_layout::renderer::viewer_card::PageThumbnailTileV1,
            >,
        > = HashMap::new();

        let mut failing_request = build_page_thumbnail_request(&page_set, "Report", 0);
        failing_request.page_layout.page_definitions.clear();
        let failed_job_id = queue.enqueue_thumbnail_job(failing_request);

        for _ in 0..50 {
            queue.drain_completed_jobs(&page_tiles);
            if queue.pending_job_id(&page_ref).is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        assert!(queue.pending_job_id(&page_ref).is_none());

        let retry_job_id =
            queue.enqueue_thumbnail_job(build_page_thumbnail_request(&page_set, "Report", 0));
        assert_ne!(failed_job_id, retry_job_id);
        assert_eq!(queue.pending_job_id(&page_ref), Some(retry_job_id));
    }
}
