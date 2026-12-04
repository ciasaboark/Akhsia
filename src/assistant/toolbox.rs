//! What the assistant can do in the app, as a conversation sees it. Calls are made on the GTK thread, but what
//! carries them out may be elsewhere, so the answers are waited for.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use akhsia_ai::agent::{Execution, Prepared};
use akhsia_ai::model::ToolCall;
use akhsia_ai::tools::Registry;

pub(crate) type Answer<T> = Pin<Box<dyn Future<Output = T>>>;

pub(crate) trait Toolbox {
    /// The tools that exist.
    fn registry(&self) -> Arc<Registry>;

    /// What the model is told about the state of the app with each message. Nothing sensitive.
    fn app_context(&self) -> Answer<String>;

    /// Checks a call and describes what it would do, or says why it is refused.
    fn prepare(&self, call: ToolCall) -> Answer<Result<Prepared, String>>;

    /// Carries out a call that was prepared, and approved where that is needed.
    fn execute(&self, call: ToolCall, prepared: Prepared) -> Answer<Execution>;

    /// A new conversation begins.
    fn reset(&self) {}

    /// Follows a link into the app that the assistant gave and the user clicked.
    fn open_link(&self, target: &str);
}
