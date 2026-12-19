//! Drawing the pages of a print job on worker threads while the user is still choosing a printer.
//!
//! The pages chosen before the system print dialog opened are drawn at once, and the dialog's own page range,
//! which is only known when the user presses Print, is applied to the finished document then. A page taken out
//! earlier could only be had back by drawing it again, so the whole document is kept until the choice is made.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use relm4::gtk::{self, glib};

use crate::export::progress::{ExportCancel, ExportEvent, ExportStatus, ProgressSink};
use crate::ui::blueprint::export_dialog::progress_dialog::{ProgressDialog, SHOW_AFTER_MS};
use crate::ui::workspace::page_layout::renderer::pdf_parallel::render_plan_pages_to_pdf_parallel;
use crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1;

/// The finished document, or why there is none.
type Printed = Result<Rc<Vec<u8>>, String>;
/// What is told when the pages being drawn make progress.
type StatusListener = Box<dyn Fn(&ExportStatus)>;
/// Where the worker leaves the finished document, or why there is none.
type Finished = Arc<Mutex<Option<Result<Vec<u8>, String>>>>;

/// How often the window looks at what the worker has said, in milliseconds.
const POLL_MS: u64 = 50;

type Ready = Box<dyn FnOnce(Printed)>;

enum State {
    Rendering(Vec<Ready>),
    Done(Printed),
}

struct Shared {
    /// The plan's page indexes that are being drawn, in order: the pages of the document.
    sheets: Vec<usize>,
    /// Tells the drawing to stop.
    cancel: ExportCancel,
    state: RefCell<State>,
    status: RefCell<ExportStatus>,
    on_status: RefCell<Option<StatusListener>>,
}

/// A print job being drawn.
#[derive(Clone)]
pub(crate) struct PrintRender {
    shared: Rc<Shared>,
}

impl PrintRender {
    /// Starts drawing `sheets` of the plan, which are the pages of the document, in the order given.
    pub(crate) fn start(plan: &PageRenderPlanV1, sheets: Vec<usize>) -> Self {
        Self::start_with(plan, sheets, ExportCancel::new())
    }

    /// Like [`PrintRender::start`], with the way of stopping it given.
    fn start_with(plan: &PageRenderPlanV1, sheets: Vec<usize>, cancel: ExportCancel) -> Self {
        let shared = Rc::new(Shared {
            sheets: sheets.clone(),
            cancel: cancel.clone(),
            state: RefCell::new(State::Rendering(Vec::new())),
            status: RefCell::new(ExportStatus::default()),
            on_status: RefCell::new(None),
        });
        let (sender, receiver) = std::sync::mpsc::channel();
        let finished: Finished = Arc::new(Mutex::new(None));
        {
            let (plan, finished) = (plan.clone(), finished.clone());
            std::thread::spawn(move || {
                let sink = ProgressSink::with_cancel(sender.clone(), cancel);
                let started = std::time::Instant::now();
                let bytes = render_plan_pages_to_pdf_parallel(&plan, Some(&sheets), &sink).map_err(|error| error.message);
                match &bytes {
                    Ok(_) => log::info!("{} pages were made ready to print in {} ms", sheets.len(), started.elapsed().as_millis()),
                    Err(message) if message == crate::export::progress::CANCELLED_MESSAGE => log::info!("Printing was cancelled"),
                    Err(message) => log::warn!("The pages to print could not be made: {message}"),
                }
                crate::analytics::track(
                    "print_pages_ready",
                    serde_json::json!({
                        "result": match &bytes {
                            Ok(_) => "ok",
                            Err(message) if message == crate::export::progress::CANCELLED_MESSAGE => "cancelled",
                            Err(_) => "failed",
                        },
                        "duration_ms": crate::analytics::millis(started.elapsed()),
                        "page_count": sheets.len(),
                    }),
                );
                let outcome = bytes.as_ref().map(|_| ()).map_err(Clone::clone);
                if let Ok(mut slot) = finished.lock() {
                    *slot = Some(bytes);
                }
                let _ = sender.send(ExportEvent::Finished(outcome));
            });
        }
        // The look-out keeps the job alive until the drawing is over, whether or not anyone is still holding it: whoever
        // asked for the document may have left, but the waiting that was registered is still to be answered.
        let shared_for_poll = shared.clone();
        glib::timeout_add_local(Duration::from_millis(POLL_MS), move || {
            let shared = &shared_for_poll;
            loop {
                match receiver.try_recv() {
                    Ok(ExportEvent::Progress(status)) => {
                        if let Some(listener) = shared.on_status.borrow().as_ref() {
                            listener(&status);
                        }
                        *shared.status.borrow_mut() = status;
                    }
                    Ok(ExportEvent::Finished(outcome)) => {
                        let result = match outcome {
                            Ok(()) => finished
                                .lock()
                                .ok()
                                .and_then(|mut slot| slot.take())
                                .unwrap_or_else(|| {
                                    crate::crash_reporting::report("print.pages_missing", "no_result");
                                    Err(String::from("The pages were not drawn."))
                                })
                                .map(Rc::new),
                            Err(message) => Err(message),
                        };
                        PrintRender { shared: shared.clone() }.finish(result);
                        return glib::ControlFlow::Break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => return glib::ControlFlow::Continue,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        crate::crash_reporting::report("print.worker_stopped", "disconnected");
                        PrintRender { shared: shared.clone() }.finish(Err(String::from("The pages were not drawn.")));
                        return glib::ControlFlow::Break;
                    }
                }
            }
        });
        Self { shared }
    }

    fn finish(&self, result: Printed) {
        let waiting = match std::mem::replace(&mut *self.shared.state.borrow_mut(), State::Done(result.clone())) {
            State::Rendering(waiting) => waiting,
            State::Done(_) => Vec::new(),
        };
        for ready in waiting {
            ready(result.clone());
        }
    }

    /// Tells the drawing to stop at the next page.
    pub(crate) fn cancel(&self) {
        self.shared.cancel.cancel();
    }

    /// The plan's page indexes that are the pages of the document, in order.
    pub(crate) fn sheets(&self) -> &[usize] {
        &self.shared.sheets
    }

    /// Whether the document is finished.
    pub(crate) fn is_ready(&self) -> bool {
        matches!(*self.shared.state.borrow(), State::Done(_))
    }

    /// What the worker has said it is doing, as the lines of a status.
    pub(crate) fn status(&self) -> ExportStatus {
        self.shared.status.borrow().clone()
    }

    /// Calls `listener` with each thing the worker says from now on.
    pub(crate) fn on_status(&self, listener: impl Fn(&ExportStatus) + 'static) {
        *self.shared.on_status.borrow_mut() = Some(Box::new(listener));
    }

    /// Calls `ready` with the whole document when it is finished: at once if it is. The document is not changed by
    /// anyone, so it can be asked for again.
    pub(crate) fn when_ready(&self, ready: impl FnOnce(Printed) + 'static) {
        let done = match &mut *self.shared.state.borrow_mut() {
            State::Rendering(waiting) => {
                waiting.push(Box::new(ready));
                return;
            }
            State::Done(result) => result.clone(),
        };
        ready(done);
    }
}

/// A dialog over the window the job was started from that says the pages are still being drawn, shown only if that
/// goes on past the usual delay, with a way to give up on the job.
pub(crate) struct PrintWaitDialog {
    dialog: ProgressDialog,
    cancelled: Rc<std::cell::Cell<bool>>,
}

impl PrintWaitDialog {
    /// Starts the wait for `render`, which shows the dialog after the delay unless it is closed first.
    pub(crate) fn start(parent: &gtk::ApplicationWindow, render: &PrintRender) -> Self {
        let dialog = ProgressDialog::new("Preparing pages", true);
        dialog.set_status(&render.status());
        {
            let dialog = dialog.clone();
            render.on_status(move |status| dialog.set_status(status));
        }
        let cancelled = Rc::new(std::cell::Cell::new(false));
        {
            let (render, dialog_for_cancel, cancelled) = (render.clone(), dialog.clone(), cancelled.clone());
            dialog.connect_cancel(move || {
                // Nothing is printed, and the pages that are still being drawn are stopped. Nothing is waited for: the
                // window it came from is where the user is back.
                cancelled.set(true);
                render.cancel();
                dialog_for_cancel.dismiss();
            });
        }
        dialog.present_after_delay(parent, SHOW_AFTER_MS);
        Self { dialog, cancelled }
    }

    /// Takes the dialog away, or stops it from being shown, because the pages are ready.
    pub(crate) fn close(&self) {
        self.dialog.dismiss();
    }

    /// Whether the user gave up on the job from the dialog.
    pub(crate) fn was_cancelled(&self) -> bool {
        self.cancelled.get()
    }

    /// Gives up on the job as the user would from the dialog.
    #[cfg(test)]
    pub(crate) fn cancel(&self) {
        self.dialog.click_close();
    }

    /// Whether the dialog was shown and is still.
    #[cfg(test)]
    pub(crate) fn is_shown(&self) -> bool {
        self.dialog.is_presented()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::workspace::page_layout::renderer::pdf_parallel::{keep_pages, test_plan};
    use lopdf::Document;

    fn pump(milliseconds: u64) {
        let context = glib::MainContext::default();
        let until = std::time::Instant::now() + Duration::from_millis(milliseconds);
        while std::time::Instant::now() < until {
            while context.iteration(false) {}
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[relm4::gtk::test]
    fn the_pages_are_drawn_while_waiting_and_the_whole_document_is_there_for_any_choice_of_pages() {
        let plan = test_plan(5);
        let render = PrintRender::start(&plan, vec![0, 1, 2, 3, 4]);
        let result: Rc<RefCell<Vec<Printed>>> = Rc::new(RefCell::new(Vec::new()));
        {
            let result = result.clone();
            render.when_ready(move |bytes| result.borrow_mut().push(bytes));
        }
        pump(3000);
        assert!(render.is_ready());
        assert_eq!(result.borrow().len(), 1, "told once, when it was done");
        let all = result.borrow()[0].clone().unwrap();
        assert_eq!(Document::load_mem(&all).unwrap().get_pages().len(), 5);
        // Asking again, even after pages have been taken out for a choice, gives all of them: another choice can be made.
        let first_choice = keep_pages(&all, &[0, 1]).unwrap();
        assert_eq!(Document::load_mem(&first_choice).unwrap().get_pages().len(), 2);
        let later: Rc<RefCell<Option<Printed>>> = Rc::new(RefCell::new(None));
        {
            let later = later.clone();
            render.when_ready(move |bytes| *later.borrow_mut() = Some(bytes));
        }
        let later = later.borrow_mut().take().expect("at once, since it is done").unwrap();
        assert_eq!(Document::load_mem(&later).unwrap().get_pages().len(), 5);
        assert_eq!(keep_pages(&later, &[2, 3, 4]).map(|bytes| Document::load_mem(&bytes).unwrap().get_pages().len()).unwrap(), 3);
    }

    #[relm4::gtk::test]
    fn a_waiter_is_answered_even_when_everyone_who_held_the_job_has_let_go_of_it() {
        let plan = test_plan(3);
        let answered: Rc<RefCell<Option<Printed>>> = Rc::new(RefCell::new(None));
        {
            let render = PrintRender::start(&plan, vec![0, 1, 2]);
            let answered = answered.clone();
            render.when_ready(move |bytes| *answered.borrow_mut() = Some(bytes));
            // The print dialog's callback ends here, and the job with it, as far as the caller is concerned.
        }
        pump(3000);
        let document = answered.borrow_mut().take().expect("the waiter was answered").unwrap();
        assert_eq!(Document::load_mem(&document).unwrap().get_pages().len(), 3);
    }

    #[relm4::gtk::test]
    fn drawing_that_fails_is_reported_to_whoever_is_waiting() {
        let plan = test_plan(2);
        // Pages that are not in the plan: nothing to draw.
        let render = PrintRender::start(&plan, vec![50]);
        let outcome: Rc<RefCell<Option<Printed>>> = Rc::new(RefCell::new(None));
        {
            let outcome = outcome.clone();
            render.when_ready(move |result| *outcome.borrow_mut() = Some(result));
        }
        pump(2000);
        assert!(matches!(outcome.borrow().as_ref(), Some(Err(_))));
    }

    #[relm4::gtk::test]
    fn the_user_can_give_up_on_the_wait_and_that_tells_the_drawing_to_stop() {
        let plan = test_plan(3);
        let parent = gtk::ApplicationWindow::new(&relm4::main_application());
        let render = PrintRender::start(&plan, vec![0, 1, 2]);
        let waiting = PrintWaitDialog::start(&parent, &render);
        assert!(!waiting.was_cancelled());
        assert!(!render.shared.cancel.is_cancelled());
        waiting.cancel();
        assert!(waiting.was_cancelled());
        assert!(render.shared.cancel.is_cancelled(), "the drawing was told to stop");
        pump(SHOW_AFTER_MS + 300);
        assert!(!waiting.is_shown(), "a dialog that was given up on is not shown after all");
    }

    #[relm4::gtk::test]
    fn drawing_that_was_told_to_stop_reports_that_it_was_cancelled() {
        let plan = test_plan(3);
        let cancel = ExportCancel::new();
        cancel.cancel();
        let render = PrintRender::start_with(&plan, vec![0, 1, 2], cancel);
        let outcome: Rc<RefCell<Option<Printed>>> = Rc::new(RefCell::new(None));
        {
            let outcome = outcome.clone();
            render.when_ready(move |result| *outcome.borrow_mut() = Some(result));
        }
        pump(3000);
        assert!(matches!(outcome.borrow().as_ref(), Some(Err(message)) if message == crate::export::progress::CANCELLED_MESSAGE));
    }

    #[relm4::gtk::test]
    fn the_waiting_dialog_is_shown_only_if_the_wait_goes_on_and_not_if_it_is_closed_first() {
        let plan = test_plan(1);
        let parent = gtk::ApplicationWindow::new(&relm4::main_application());
        let render = PrintRender::start(&plan, vec![0]);
        let quick = PrintWaitDialog::start(&parent, &render);
        quick.close();
        pump(SHOW_AFTER_MS + 300);
        assert!(!quick.is_shown(), "closed before the delay: never shown");
        let slow = PrintWaitDialog::start(&parent, &render);
        pump(SHOW_AFTER_MS + 300);
        assert!(slow.is_shown(), "still waiting after the delay");
        slow.close();
        assert!(!slow.is_shown());
    }
}
