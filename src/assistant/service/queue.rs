//! The assistant's work in the application database, one piece after another and never on the GTK thread.
//!
//! Work is done in the order it was given, so what is read has everything that was written before it. The database is
//! shared with the scheduler and the templates and can be busy for a while, which is why no window waits for it.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use relm4::tokio;
use relm4::tokio::runtime::Handle;
use relm4::tokio::sync::{mpsc, oneshot};

use crate::application_services::SharedDatabase;

/// An answer that can be waited for anywhere. The work is done whether or not anything waits.
pub(crate) type Asked<T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send>>;

type Work = Pin<Box<dyn Future<Output = ()> + Send>>;

#[derive(Clone)]
pub(crate) struct DatabaseQueue {
    database: SharedDatabase,
    work: mpsc::UnboundedSender<Work>,
}

impl DatabaseQueue {
    pub(crate) fn new(database: SharedDatabase, runtime: &Handle) -> Self {
        let (work, mut waiting) = mpsc::unbounded_channel::<Work>();
        runtime.spawn(async move {
            while let Some(next) = waiting.recv().await {
                // In a task of its own, so that a panic does not end the queue.
                let _ = tokio::spawn(next).await;
            }
        });
        Self { database, work }
    }

    /// Gives work to the queue and returns its answer. It is in the queue once this returns.
    pub(crate) fn ask<T, F>(&self, work: impl FnOnce(SharedDatabase) -> F) -> Asked<T>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, String>> + Send + 'static,
    {
        let (reply, answer) = oneshot::channel();
        let work = work(self.database.clone());
        let _ = self.work.send(Box::pin(async move {
            let _ = reply.send(work.await);
        }));
        Box::pin(async { answer.await.unwrap_or_else(|_| Err(String::from("The application's database could not be used."))) })
    }

    /// Gives work to the queue that nothing waits for. A failure is logged as `failed`.
    pub(crate) fn write<F>(&self, failed: &'static str, work: impl FnOnce(SharedDatabase) -> F)
    where
        F: Future<Output = Result<(), String>> + Send + 'static,
    {
        let work = work(self.database.clone());
        let _ = self.work.send(Box::pin(async move {
            if work.await.is_err() {
                log::warn!("{failed}");
            }
        }));
    }

    /// Waits until everything given so far is done, for at most `patience`. Returns whether it is.
    pub(crate) fn finish(&self, runtime: &Handle, patience: Duration) -> bool {
        let done = self.ask(|_| async { Ok(()) });
        runtime.block_on(async { tokio::time::timeout(patience, done).await.is_ok() })
    }
}
