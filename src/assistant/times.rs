//! When the things in the chat happened and how long they took. For display only: the model is never told.

use std::time::Duration;

use super::gates::Moment;

/// The times of one item.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ItemTimes {
    /// When it appeared in the chat.
    pub(crate) at: Moment,
    /// When what it stands for began: text its arrival, a tool its run, a request for approval its wait.
    pub(crate) began: Option<Moment>,
    pub(crate) ended: Option<Moment>,
}

impl ItemTimes {
    /// How long it took, once that is known.
    pub(crate) fn took(&self) -> Option<Duration> {
        Some(self.ended?.since(self.began?))
    }

    /// How long it has gone on by `now`, or how long it took if it has ended.
    pub(super) fn by(&self, now: Moment) -> Duration {
        self.began.map_or(Duration::ZERO, |began| self.ended.unwrap_or(now).since(began))
    }
}

/// How long a turn took, or has taken so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TurnTook {
    /// From the user's message to the end, waiting included.
    pub(crate) total: Duration,
    /// How much of that was spent waiting for the user's approval.
    pub(crate) waited: Duration,
}

/// One turn: the items it covers, which are always next to each other, and its times.
#[derive(Clone, Copy, Debug)]
pub(super) struct TurnTimes {
    pub(super) first: usize,
    pub(super) began: Moment,
    /// The last item and the end, once it is over.
    pub(super) end: Option<(usize, Moment)>,
}
