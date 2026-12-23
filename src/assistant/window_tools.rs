//! The assistant's tools, carried out in the main window. Each call is posted to the window, which owns the state the
//! tools work on, and the answer is waited for.

use std::sync::{Arc, Mutex, PoisonError};

use akhsia_ai::agent::{Cancelled, Execution, Prepared};
use akhsia_ai::model::ToolCall;
use akhsia_ai::tools::Registry;
use relm4::tokio::sync::oneshot;

use super::gates::{Gate, Offer, Permission, Subject, Thing};
use super::toolbox::{Answer, Checked, Toolbox};
use super::tools::{self, permissions, AppAccess, Catalog, Change, Context, Executed, Link, Outcome, Seen};

/// Work to be done where the state of the app is.
pub(crate) type Errand = Box<dyn FnOnce(&mut dyn AppAccess) + Send>;

/// Hands an errand to whoever has the state of the app.
pub(crate) type Post = Box<dyn Fn(Errand)>;

pub(crate) struct WindowTools {
    catalog: Arc<Catalog>,
    seen: Arc<Mutex<Seen>>,
    post: Post,
}

impl WindowTools {
    pub(crate) fn new(post: Post) -> Self {
        Self { catalog: tools::catalog(), seen: Arc::default(), post }
    }

    /// Does `work` with the app and waits for what it returns. Nothing is returned when the window is gone.
    fn ask<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut dyn AppAccess, &mut Seen, &Catalog) -> T + Send + 'static,
    ) -> Answer<Option<T>> {
        let (reply, answer) = oneshot::channel();
        let (catalog, seen) = (self.catalog.clone(), self.seen.clone());
        (self.post)(Box::new(move |app| {
            let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = reply.send(work(app, &mut seen, &catalog));
        }));
        Box::pin(async { answer.await.ok() })
    }
}

fn prepare(call: &ToolCall, context: &mut Context<'_>, catalog: &Catalog) -> Result<Prepared, String> {
    let tool = catalog.get(&call.name).ok_or_else(|| format!("There is no tool named {}.", call.name))?;
    (tool.prepare)(context, &call.input)
}

const WITHDRAWN: &str = "What this was allowed for changed before it ran, so nothing was done. Read it again.";
const STOPPED: &str = "The response was stopped before this ran, so nothing was done.";
const GONE: &str = "The window is closing, so this could not be done.";

impl Toolbox for WindowTools {
    fn stop_runs(&self) {
        (self.post)(Box::new(|app| app.cancel_assistant_runs()));
    }

    fn open_reports(&self) -> Answer<Vec<super::commands::OpenReport>> {
        // The reports viewed most recently come first, so that the list of them can show those first.
        let answer = self.ask(|app, _, _| {
            let mut reports: Vec<_> = app.state().loaded_reports.iter().collect();
            reports.sort_by_key(|report| std::cmp::Reverse(report.last_viewed));
            reports
                .into_iter()
                .map(|report| super::commands::OpenReport { id: report.id, title: report.title().to_owned(), file: report.file_path().map(std::path::Path::to_path_buf) })
                .collect()
        });
        Box::pin(async { answer.await.unwrap_or_default() })
    }

    fn registry(&self) -> Arc<Registry> {
        self.catalog.registry.clone()
    }

    fn app_context(&self) -> Answer<String> {
        let answer = self.ask(|app, seen, _| tools::describe_app(app, seen));
        Box::pin(async { answer.await.unwrap_or_default() })
    }

    fn prepare(&self, call: ToolCall) -> Answer<Result<Checked, String>> {
        let answer = self.ask(move |app, seen, catalog| {
            let prepared = prepare(&call, &mut Context { app: &mut *app, seen, registry: &catalog.registry }, catalog)?;
            // Looked at along with the checks, so that both speak of the same state of the app.
            let gated = catalog.registry.get(&call.name).is_some_and(|spec| spec.gated);
            let offer = if gated { permissions::offer(app, &call.name, &call.input) } else { Offer::Nothing };
            Ok(Checked { prepared, offer })
        });
        Box::pin(async { answer.await.unwrap_or_else(|| Err(GONE.to_owned())) })
    }

    fn execute(&self, call: ToolCall, prepared: Prepared, through: Option<Permission>, cancelled: Cancelled) -> Answer<Executed> {
        let answer = self.ask(move |app, seen, catalog| {
            // The errand may wait its turn, and the user may have stopped the response meanwhile.
            if cancelled.is_cancelled() {
                return Outcome::Done(Execution::Stale(STOPPED.to_owned()).into());
            }
            if let Some(through) = through
                && !matches!(permissions::offer(app, &call.name, &call.input), Offer::Remember(now) if now.same_as(&through))
            {
                return Outcome::Done(Execution::Stale(WITHDRAWN.to_owned()).into());
            }
            match catalog.get(&call.name) {
                Some(tool) => {
                    // Looked at in one step with the edit, so that a change by the user is never taken for part of it.
                    let before = permissions::before_edit(app, &call.name, &call.input);
                    let mut outcome = (tool.run)(&mut Context { app: &mut *app, seen, registry: &catalog.registry }, &call.input, &prepared.ticket);
                    if let Outcome::Done(executed) = &mut outcome {
                        executed.edit = before.and_then(|before| permissions::after_edit(app, before));
                    }
                    outcome
                }
                None => Outcome::Done(Execution::Failed(format!("There is no tool named {}.", call.name)).into()),
            }
        });
        Box::pin(async {
            match answer.await {
                Some(Outcome::Done(executed)) => executed,
                Some(Outcome::Later(work)) => work.await.into(),
                None => Execution::Failed(GONE.to_owned()).into(),
            }
        })
    }

    fn states(&self, things: Vec<(Gate, Thing)>) -> Answer<Vec<Result<Subject, String>>> {
        let count = things.len();
        let answer = self.ask(move |app, _, _| things.iter().map(|(gate, thing)| permissions::subject(app, *gate, thing)).collect());
        Box::pin(async move { answer.await.unwrap_or_else(|| vec![Err("the window is closing".to_owned()); count]) })
    }

    fn new_report_permissions(&self, report_id: u64) -> Answer<Vec<Permission>> {
        let answer = self.ask(move |app, _, _| permissions::for_new_report(app, report_id));
        Box::pin(async { answer.await.unwrap_or_default() })
    }

    fn still_current(&self, call: ToolCall, prepared: Prepared) -> Answer<bool> {
        let answer = self.ask(move |app, seen, catalog| {
            self::prepare(&call, &mut Context { app, seen, registry: &catalog.registry }, catalog)
                .is_ok_and(|now| now.ticket == prepared.ticket)
        });
        Box::pin(async { answer.await.unwrap_or(false) })
    }

    fn revert(&self, changes: Vec<Change>) -> Answer<Vec<Result<(), String>>> {
        let count = changes.len();
        let answer = self.ask(move |app, _, _| changes.iter().map(|change| tools::changes::revert(app, change)).collect::<Vec<_>>());
        Box::pin(async move { answer.await.unwrap_or_else(|| vec![Err(GONE.to_owned()); count]) })
    }

    fn reset(&self) {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    fn open_link(&self, target: &str) {
        match Link::parse(target) {
            Some(link) => (self.post)(Box::new(move |app| app.follow(link))),
            None => log::warn!("A link of the assistant leads nowhere."),
        }
    }
}
