//! The assistant's tools, carried out in the main window. Each call is posted to the window, which owns the state the
//! tools work on, and the answer is waited for.

use std::sync::{Arc, Mutex, PoisonError};

use akhsia_ai::agent::{Execution, Prepared};
use akhsia_ai::model::ToolCall;
use akhsia_ai::tools::Registry;
use relm4::tokio::sync::oneshot;

use super::toolbox::{Answer, Toolbox};
use super::tools::{self, AppAccess, Catalog, Change, Context, Executed, Link, Outcome, Seen};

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

const GONE: &str = "The window is closing, so this could not be done.";

impl Toolbox for WindowTools {
    fn registry(&self) -> Arc<Registry> {
        self.catalog.registry.clone()
    }

    fn app_context(&self) -> Answer<String> {
        let answer = self.ask(|app, seen, _| tools::describe_app(app, seen));
        Box::pin(async { answer.await.unwrap_or_default() })
    }

    fn prepare(&self, call: ToolCall) -> Answer<Result<Prepared, String>> {
        let answer = self.ask(move |app, seen, catalog| prepare(&call, &mut Context { app, seen, registry: &catalog.registry }, catalog));
        Box::pin(async { answer.await.unwrap_or_else(|| Err(GONE.to_owned())) })
    }

    fn execute(&self, call: ToolCall, prepared: Prepared) -> Answer<Executed> {
        let answer = self.ask(move |app, seen, catalog| match catalog.get(&call.name) {
            Some(tool) => (tool.run)(&mut Context { app, seen, registry: &catalog.registry }, &call.input, &prepared.ticket),
            None => Outcome::Done(Execution::Failed(format!("There is no tool named {}.", call.name)).into()),
        });
        Box::pin(async {
            match answer.await {
                Some(Outcome::Done(executed)) => executed,
                Some(Outcome::Later(work)) => work.await.into(),
                None => Execution::Failed(GONE.to_owned()).into(),
            }
        })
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
