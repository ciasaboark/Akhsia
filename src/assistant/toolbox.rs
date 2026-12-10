//! What the assistant can do in the app, as a conversation sees it. Calls are made on the GTK thread, but what
//! carries them out may be elsewhere, so the answers are waited for.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use akhsia_ai::agent::{Cancelled, Prepared};
use akhsia_ai::model::ToolCall;
use akhsia_ai::tools::Registry;

use super::gates::{Gate, Offer, Permission, Subject, Thing};
use super::tools::{Change, Executed};

pub(crate) type Answer<T> = Pin<Box<dyn Future<Output = T>>>;

/// A call that passed its checks, and what the user may be offered when asked about it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Checked {
    pub(crate) prepared: Prepared,
    pub(crate) offer: Offer,
}

pub(crate) trait Toolbox {
    /// The tools that exist.
    fn registry(&self) -> Arc<Registry>;

    /// What the model is told about the state of the app with each message. Nothing sensitive.
    fn app_context(&self) -> Answer<String>;

    /// Checks a call and describes what it would do, or says why it is refused.
    fn prepare(&self, call: ToolCall) -> Answer<Result<Checked, String>>;

    /// Carries out a call that was prepared, and approved where that is needed. A call that was let through a gate
    /// names what it was let through for, and is not carried out unless that is still just what it needs. Nothing is
    /// started once `cancelled` says the turn was.
    fn execute(&self, call: ToolCall, prepared: Prepared, through: Option<Permission>, cancelled: Cancelled) -> Answer<Executed>;

    /// How each thing is now, as its gate sees it, or nothing when it can have no gate any more.
    fn states(&self, things: Vec<(Gate, Thing)>) -> Answer<Vec<Option<Subject>>>;

    /// The gates for a report that was just created.
    fn new_report_permissions(&self, report_id: u64) -> Answer<Vec<Permission>>;

    /// Whether a request for approval still describes what would happen.
    fn still_current(&self, call: ToolCall, prepared: Prepared) -> Answer<bool>;

    /// Takes changes back, in the order given, saying for each whether it was.
    fn revert(&self, changes: Vec<Change>) -> Answer<Vec<Result<(), String>>>;

    /// A new conversation begins.
    fn reset(&self) {}

    /// The turn is stopped or interrupted: the report runs the assistant started are cancelled too.
    fn stop_runs(&self) {}

    /// The open reports, by id, title and file, for completing and resolving references to them.
    fn open_reports(&self) -> Answer<Vec<super::commands::OpenReport>> {
        Box::pin(async { Vec::new() })
    }

    /// Follows a link into the app that the assistant gave and the user clicked.
    fn open_link(&self, target: &str);
}
