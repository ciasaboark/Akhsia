//! The assistant's tools, carried out in the main window. Each call is posted to the window, which owns the state the
//! tools work on, and the answer is waited for. The templates and jobs are looked up before that and written after it,
//! as the window must not wait for the database.

use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use akhsia_ai::agent::{Cancelled, Execution, Prepared};
use akhsia_ai::model::ToolCall;
use akhsia_ai::tools::Registry;
use relm4::tokio::sync::oneshot;

use super::gates::{Gate, Offer, Permission, Subject, Thing};
use super::toolbox::{Answer, Checked, Toolbox};
use super::tools::stored::{self, Found, Need, Stored};
use super::tools::{self, permissions, AppAccess, Catalog, Change, Context, Executed, Link, Outcome, Seen, Target};

/// Work to be done where the state of the app is.
pub(crate) type Errand = Box<dyn FnOnce(&mut dyn AppAccess) + Send>;

/// Hands an errand to whoever has the state of the app.
pub(crate) type Post = Box<dyn Fn(Errand)>;

/// The way to the window, and what goes along with every errand.
#[derive(Clone)]
struct Window {
    catalog: Arc<Catalog>,
    seen: Arc<Mutex<Seen>>,
    post: Rc<dyn Fn(Errand)>,
}

impl Window {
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

    /// Has the windows that list templates show a change of one.
    fn changed(&self, target: &Target) {
        if matches!(target, Target::Template { .. }) {
            (self.post)(Box::new(|app| app.templates_changed()));
        }
    }
}

pub(crate) struct WindowTools {
    window: Window,
    /// The templates and jobs, which are not reached through the window: it must never wait for them.
    stored: Arc<dyn Stored>,
}

impl WindowTools {
    pub(crate) fn new(post: Post, stored: Arc<dyn Stored>) -> Self {
        Self { window: Window { catalog: tools::catalog(), seen: Arc::default(), post: Rc::from(post) }, stored }
    }

    /// The same as [`Window::ask`], with what is needed of the templates and jobs looked up before the window is asked.
    fn ask_knowing<T: Send + 'static>(
        &self,
        needs: Vec<Need>,
        work: impl FnOnce(&mut dyn AppAccess, &mut Seen, &Catalog, &Found) -> T + Send + 'static,
    ) -> Answer<Option<T>> {
        if needs.is_empty() {
            return self.window.ask(|app, seen, catalog| work(app, seen, catalog, &Found::default()));
        }
        let (window, stored) = (self.window.clone(), self.stored.clone());
        Box::pin(async move {
            let found = stored::find(&stored, needs).await;
            window.ask(move |app, seen, catalog| work(app, seen, catalog, &found)).await
        })
    }

    fn needs(&self, call: &ToolCall) -> Vec<Need> {
        self.window.catalog.get(&call.name).map(|tool| (tool.needs)(&call.input)).unwrap_or_default()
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
        (self.window.post)(Box::new(|app| app.cancel_assistant_runs()));
    }

    fn open_reports(&self) -> Answer<Vec<super::commands::OpenReport>> {
        // The reports viewed most recently come first, so that the list of them can show those first.
        let answer = self.window.ask(|app, _, _| {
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
        self.window.catalog.registry.clone()
    }

    fn app_context(&self) -> Answer<String> {
        let answer = self.window.ask(|app, seen, _| tools::describe_app(app, seen));
        Box::pin(async { answer.await.unwrap_or_default() })
    }

    fn prepare(&self, call: ToolCall) -> Answer<Result<Checked, String>> {
        let answer = self.ask_knowing(self.needs(&call), move |app, seen, catalog, found| {
            let prepared = prepare(&call, &mut Context { app: &mut *app, seen, registry: &catalog.registry, found }, catalog)?;
            // Looked at along with the checks, so that both speak of the same state of the app.
            let gated = catalog.registry.get(&call.name).is_some_and(|spec| spec.gated);
            let offer = if gated { permissions::offer(app, found, &call.name, &call.input) } else { Offer::Nothing };
            Ok(Checked { prepared, offer })
        });
        Box::pin(async { answer.await.unwrap_or_else(|| Err(GONE.to_owned())) })
    }

    fn execute(&self, call: ToolCall, prepared: Prepared, through: Option<Permission>, cancelled: Cancelled) -> Answer<Executed> {
        let answer = self.ask_knowing(self.needs(&call), move |app, seen, catalog, found| {
            // The errand may wait its turn, and the user may have stopped the response meanwhile.
            if cancelled.is_cancelled() {
                return Outcome::Done(Execution::Stale(STOPPED.to_owned()).into());
            }
            if let Some(through) = through
                && !matches!(permissions::offer(app, found, &call.name, &call.input), Offer::Remember(now) if now.same_as(&through))
            {
                return Outcome::Done(Execution::Stale(WITHDRAWN.to_owned()).into());
            }
            match catalog.get(&call.name) {
                Some(tool) => {
                    // Looked at in one step with the edit, so that a change by the user is never taken for part of it.
                    let before = permissions::before_edit(app, &call.name, &call.input);
                    let mut outcome = (tool.run)(&mut Context { app: &mut *app, seen, registry: &catalog.registry, found }, &call.input, &prepared.ticket);
                    if let Outcome::Done(executed) = &mut outcome {
                        executed.edit = before.and_then(|before| permissions::after_edit(app, before));
                    }
                    outcome
                }
                None => Outcome::Done(Execution::Failed(format!("There is no tool named {}.", call.name)).into()),
            }
        });
        let (window, stored) = (self.window.clone(), self.stored.clone());
        Box::pin(async move {
            match answer.await {
                Some(Outcome::Done(executed)) => executed,
                Some(Outcome::Later(work)) => work.await.into(),
                Some(Outcome::Stored(work)) => {
                    let executed = work(stored).await;
                    for change in &executed.changes {
                        window.changed(&change.target);
                    }
                    executed
                }
                None => Execution::Failed(GONE.to_owned()).into(),
            }
        })
    }

    fn states(&self, things: Vec<(Gate, Thing)>) -> Answer<Vec<Result<Subject, String>>> {
        let count = things.len();
        let needs = things.iter().filter_map(|(_, thing)| permissions::needs(thing)).collect();
        let answer = self.ask_knowing(needs, move |app, _, _, found| things.iter().map(|(gate, thing)| permissions::subject(app, found, *gate, thing)).collect());
        Box::pin(async move { answer.await.unwrap_or_else(|| vec![Err("the window is closing".to_owned()); count]) })
    }

    fn new_report_permissions(&self, report_id: u64) -> Answer<Vec<Permission>> {
        let answer = self.window.ask(move |app, _, _| permissions::for_new_report(app, report_id));
        Box::pin(async { answer.await.unwrap_or_default() })
    }

    fn still_current(&self, call: ToolCall, prepared: Prepared) -> Answer<bool> {
        let answer = self.ask_knowing(self.needs(&call), move |app, seen, catalog, found| {
            self::prepare(&call, &mut Context { app, seen, registry: &catalog.registry, found }, catalog)
                .is_ok_and(|now| now.ticket == prepared.ticket)
        });
        Box::pin(async { answer.await.unwrap_or(false) })
    }

    fn revert(&self, changes: Vec<Change>) -> Answer<Vec<Result<(), String>>> {
        let (window, stored) = (self.window.clone(), self.stored.clone());
        Box::pin(async move {
            let gone = || Err(GONE.to_owned());
            let mut results = Vec::with_capacity(changes.len());
            for change in changes {
                if !change.target.is_stored() {
                    results.push(window.ask(move |app, _, _| tools::changes::revert(app, &change)).await.unwrap_or_else(gone));
                    continue;
                }
                let target = change.target.clone();
                let result = match window.ask(move |app, _, _| tools::not_now(app, &target)).await {
                    Some(Ok(())) => stored::revert(&stored, &change).await,
                    Some(refused) => refused,
                    None => gone(),
                };
                if result.is_ok() {
                    window.changed(&change.target);
                }
                results.push(result);
            }
            results
        })
    }

    fn reset(&self) {
        self.window.seen.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    fn open_link(&self, target: &str) {
        match Link::parse(target) {
            Some(link) => (self.window.post)(Box::new(move |app| app.follow(link))),
            None => log::warn!("A link of the assistant leads nowhere."),
        }
    }
}
