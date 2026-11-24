//! What an export tells the window while it works, so the window can say what is going on.
//!
//! An export runs on a worker thread and reports through a [`ProgressSink`]: what it is doing now, as a few
//! lines of text, and in the end whether it worked. The window shows the lines on a card if the export takes
//! long enough for that to be worth it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

/// What an export that was given up on reports as its failure, so that it can be told from one that went wrong.
pub(crate) const CANCELLED_MESSAGE: &str = "The export was cancelled.";

/// A way for the window to tell an export to stop. The export looks at it between pages, and stops at the next one.
#[derive(Clone, Debug, Default)]
pub(crate) struct ExportCancel(Arc<AtomicBool>);

impl ExportCancel {
    /// A token that has not been used.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Asks the export to stop.
    pub(crate) fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether the export was asked to stop.
    pub(crate) fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// What an export is doing now: a headline and, beneath it, a line for each part being worked on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ExportStatus {
    /// The lines to show, the first being the headline.
    pub(crate) lines: Vec<String>,
}

impl ExportStatus {
    /// A status of a single line.
    pub(crate) fn line(text: impl Into<String>) -> Self {
        Self { lines: vec![text.into()] }
    }
}

/// What an export sends to the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ExportEvent {
    /// What the export is doing now.
    Progress(ExportStatus),
    /// The export is over, and how it went.
    Finished(Result<(), String>),
}

/// Where an export reports what it is doing, and where it learns that it was told to stop. One that goes nowhere is
/// for exports nobody is watching.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProgressSink(Option<Sender<ExportEvent>>, ExportCancel);

impl ProgressSink {
    /// A sink that reports to the window through `sender`.
    #[cfg(test)]
    pub(crate) fn new(sender: Sender<ExportEvent>) -> Self {
        Self(Some(sender), ExportCancel::new())
    }

    /// A sink that reports to the window through `sender` and stops when `cancel` is used.
    pub(crate) fn with_cancel(sender: Sender<ExportEvent>, cancel: ExportCancel) -> Self {
        Self(Some(sender), cancel)
    }

    /// A sink that reports to nobody.
    pub(crate) fn none() -> Self {
        Self(None, ExportCancel::new())
    }

    /// Whether the export was told to stop.
    pub(crate) fn is_cancelled(&self) -> bool {
        self.1.is_cancelled()
    }

    /// Whether anybody is listening, so work that only makes a report can be skipped.
    pub(crate) fn is_listening(&self) -> bool {
        self.0.is_some()
    }

    /// Reports what the export is doing now. A window that has gone away is not an error.
    pub(crate) fn report(&self, status: ExportStatus) {
        if let Some(sender) = &self.0 {
            let _ = sender.send(ExportEvent::Progress(status));
        }
    }

    /// Reports a status of a single line.
    pub(crate) fn report_line(&self, text: impl Into<String>) {
        self.report(ExportStatus::line(text));
    }
}

/// How often a count of rows is reported: about a hundred times however many rows there are, and not for
/// every row, which would only flood the window.
pub(crate) fn rows_between_reports(total: usize) -> usize {
    (total / 100).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sink_with_a_listener_sends_and_one_without_does_not_mind() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let sink = ProgressSink::new(sender);
        assert!(sink.is_listening());
        sink.report_line("Working");
        assert_eq!(receiver.try_recv(), Ok(ExportEvent::Progress(ExportStatus::line("Working"))));
        ProgressSink::none().report_line("nobody hears this");
        assert!(!ProgressSink::none().is_listening());
        // A window that has gone away is not an error.
        drop(receiver);
        sink.report_line("still fine");
    }

    #[test]
    fn a_sink_tells_an_export_it_was_told_to_stop() {
        let (sender, _receiver) = std::sync::mpsc::channel();
        let cancel = ExportCancel::new();
        let sink = ProgressSink::with_cancel(sender, cancel.clone());
        assert!(!sink.is_cancelled());
        cancel.cancel();
        assert!(sink.is_cancelled());
        assert!(!ProgressSink::none().is_cancelled());
    }

    #[test]
    fn rows_are_reported_about_a_hundred_times() {
        assert_eq!(rows_between_reports(0), 1);
        assert_eq!(rows_between_reports(50), 1);
        assert_eq!(rows_between_reports(10_000), 100);
        assert_eq!(rows_between_reports(1_000_000), 10_000);
    }
}
