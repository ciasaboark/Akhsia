//! What the assistant can do in the app, as a conversation sees it. Everything here runs on the GTK thread.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use akhsia_ai::agent::{Execution, Prepared};
use akhsia_ai::model::ToolCall;
use akhsia_ai::tools::Registry;

pub(crate) type Executing = Pin<Box<dyn Future<Output = Execution>>>;

pub(crate) trait Toolbox {
    /// The tools that exist.
    fn registry(&self) -> Arc<Registry>;

    /// What the model is told about the state of the app with each message. Nothing sensitive.
    fn app_context(&self) -> String;

    /// Checks a call and describes what it would do, or says why it is refused.
    fn prepare(&self, call: &ToolCall) -> Result<Prepared, String>;

    /// Carries out a call that was prepared, and approved where that is needed.
    fn execute(&self, call: ToolCall, prepared: Prepared) -> Executing;

    /// Follows a link into the app that the assistant gave and the user clicked.
    fn open_link(&self, target: &str) {
        log::debug!("No screen is known for an assistant link of {} characters.", target.len());
    }
}

/// An app with nothing the assistant can do in it: it can only talk.
#[derive(Default)]
pub(crate) struct NoTools(Arc<Registry>);

impl Toolbox for NoTools {
    fn registry(&self) -> Arc<Registry> {
        self.0.clone()
    }

    fn app_context(&self) -> String {
        String::new()
    }

    fn prepare(&self, call: &ToolCall) -> Result<Prepared, String> {
        Err(format!("There is no tool named {}.", call.name))
    }

    fn execute(&self, _: ToolCall, _: Prepared) -> Executing {
        Box::pin(async { Execution::Failed("There are no tools.".to_owned()) })
    }
}
