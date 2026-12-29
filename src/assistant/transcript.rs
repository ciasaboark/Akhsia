//! What the chat shows, built up from the events of a conversation. Text is added to the current block as it arrives.

use std::rc::Rc;

use akhsia_ai::agent::{CallStatus, Preview};
use akhsia_ai::model::ToolCall;

use super::gates::Moment;
use super::times::{ItemTimes, TurnTimes, TurnTook};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoticeKind {
    Information,
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ApprovalState {
    Pending,
    Approved,
    /// Let through a gate the user had opened, which is named.
    AutoApproved(&'static str),
    Denied,
    /// Approved, and then it did not work.
    ApprovedButFailed,
    Expired,
    Cancelled,
    /// Withdrawn because the user wrote a message.
    Superseded,
    /// Approved, done, and then taken back.
    Reverted,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ChangeState {
    Applied,
    Reverted,
    /// It could not be taken back, and why.
    Kept(String),
}

/// One change the assistant made, as the chat lists it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChangeRow {
    pub(crate) id: String,
    pub(crate) call_id: String,
    pub(crate) label: String,
    pub(crate) state: ChangeState,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    User(String),
    Thinking(String),
    Response(String),
    /// `approved` says how a call that needed approval got it; `advice` is what the model was told to do next.
    Tool { call: ToolCall, outcome: Option<(CallStatus, String)>, approved: Option<&'static str>, advice: String },
    Approval { call: ToolCall, preview: Preview, state: ApprovalState },
    Notice { kind: NoticeKind, text: String },
    /// A failure, shortly and in full.
    Error { short: String, full: String },
    /// A limit on tool calls was reached.
    Continue(String),
    /// What a turn changed.
    Changes(Vec<ChangeRow>),
}

/// Which item a change touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Added(usize),
    Updated(usize),
}

pub(crate) struct Transcript {
    items: Vec<Item>,
    /// The times of each item. Always recorded, so that they can be shown for what is there already.
    times: Vec<ItemTimes>,
    turns: Vec<TurnTimes>,
    clock: Rc<dyn Fn() -> Moment>,
    /// The items that further text is added to.
    thinking: Option<usize>,
    response: Option<usize>,
}

impl Default for Transcript {
    fn default() -> Self {
        Self::timed_by(Rc::new(Moment::now))
    }
}

impl Transcript {
    /// An empty chat that takes its times from `clock`.
    pub(super) fn timed_by(clock: Rc<dyn Fn() -> Moment>) -> Self {
        Self { items: Vec::new(), times: Vec::new(), turns: Vec::new(), clock, thinking: None, response: None }
    }

    pub(crate) fn items(&self) -> &[Item] {
        &self.items
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::timed_by(self.clock.clone());
    }

    /// The times of an item. How long a request for approval waited is told with its turn, not here.
    pub(crate) fn times(&self, index: usize) -> Option<ItemTimes> {
        let mut times = *self.times.get(index)?;
        if matches!(self.items.get(index), Some(Item::Approval { .. })) {
            times.ended = None;
        }
        Some(times)
    }

    /// Starts a turn, which every item belongs to that is added before it ends. Only one runs at a time.
    pub(crate) fn begin_turn(&mut self) {
        self.turns.push(TurnTimes { first: self.items.len(), began: (self.clock)(), end: None });
    }

    pub(crate) fn end_turn(&mut self) {
        let (now, last) = ((self.clock)(), self.items.len().saturating_sub(1));
        if let Some(turn) = self.turns.last_mut().filter(|turn| turn.end.is_none()) {
            turn.end = Some((last, now));
        }
    }

    fn turn_took(&self, turn: &TurnTimes) -> TurnTook {
        let (last, now) = turn.end.unwrap_or_else(|| (self.items.len().saturating_sub(1), (self.clock)()));
        let covered = self.items.iter().zip(&self.times).take(last + 1).skip(turn.first);
        // One request waits at a time, so their waits never overlap.
        let waited = covered.filter(|(item, _)| matches!(item, Item::Approval { .. })).map(|(_, times)| times.by(now)).sum();
        TurnTook { total: now.since(turn.began), waited }
    }

    /// How long the turn took whose last item this is.
    pub(crate) fn turn_ended_at(&self, index: usize) -> Option<TurnTook> {
        self.turns.iter().rev().find(|turn| turn.end.is_some_and(|(last, _)| last == index)).map(|turn| self.turn_took(turn))
    }

    /// How long the running turn has taken so far.
    pub(crate) fn turn_running(&self) -> Option<TurnTook> {
        self.turns.last().filter(|turn| turn.end.is_none()).map(|turn| self.turn_took(turn))
    }

    /// Records that what an item stands for is over. Whatever happens to it later does not count.
    fn ended(&mut self, index: usize) {
        let now = (self.clock)();
        if let Some(times) = self.times.get_mut(index) {
            times.ended.get_or_insert(now);
        }
    }

    /// Ends the current thinking and response blocks, so that what comes next starts new ones.
    pub(crate) fn close_blocks(&mut self) {
        for index in [self.thinking.take(), self.response.take()].into_iter().flatten() {
            self.ended(index);
        }
    }

    /// Records that the current response has arrived in full.
    pub(crate) fn said(&mut self) {
        if let Some(index) = self.response {
            self.ended(index);
        }
    }

    pub(crate) fn push(&mut self, item: Item) -> Change {
        self.close_blocks();
        let at = (self.clock)();
        // A tool begins when it runs, which may be long after it was asked for.
        let begins = matches!(item, Item::Thinking(_) | Item::Response(_) | Item::Approval { state: ApprovalState::Pending, .. });
        self.times.push(ItemTimes { at, began: begins.then_some(at), ended: None });
        self.items.push(item);
        Change::Added(self.items.len() - 1)
    }

    pub(crate) fn add_thinking(&mut self, delta: &str) -> Change {
        if let Some(index) = self.thinking
            && let Some(Item::Thinking(text)) = self.items.get_mut(index)
        {
            text.push_str(delta);
            return Change::Updated(index);
        }
        let change = self.push(Item::Thinking(delta.to_owned()));
        self.thinking = Some(self.items.len() - 1);
        change
    }

    pub(crate) fn add_response(&mut self, delta: &str) -> Change {
        if let Some(index) = self.response
            && let Some(Item::Response(text)) = self.items.get_mut(index)
        {
            text.push_str(delta);
            return Change::Updated(index);
        }
        let change = self.push(Item::Response(delta.to_owned()));
        self.response = Some(self.items.len() - 1);
        change
    }

    fn find(&self, matches: impl Fn(&Item) -> bool) -> Option<usize> {
        self.items.iter().rposition(matches)
    }

    pub(crate) fn tool_requested(&mut self, call: ToolCall) -> Change {
        self.push(Item::Tool { call, outcome: None, approved: None, advice: String::new() })
    }

    /// Records that a call is being carried out, after any wait for approval.
    pub(crate) fn tool_started(&mut self, call_id: &str) {
        let now = (self.clock)();
        if let Some(index) = self.find(|item| matches!(item, Item::Tool { call, .. } if call.id == call_id))
            && let Some(times) = self.times.get_mut(index)
        {
            times.began = Some(now);
        }
    }

    /// Records how a call ended on its pill, and on its approval card when it had one.
    pub(crate) fn tool_finished(&mut self, call: &ToolCall, status: CallStatus, detail: &str) -> Vec<Change> {
        let mut changes = Vec::new();
        let agreed = self.items.iter().rev().find_map(|item| match item {
            Item::Approval { call: shown, state, .. } if shown.id == call.id => match state {
                ApprovalState::Approved | ApprovalState::ApprovedButFailed => Some("Approved"),
                ApprovalState::AutoApproved(_) => Some("Auto-approved"),
                _ => None,
            },
            _ => None,
        });
        if let Some(index) = self.find(|item| matches!(item, Item::Tool { call: shown, .. } if shown.id == call.id))
            && let Some(Item::Tool { outcome, approved, .. }) = self.items.get_mut(index)
        {
            *approved = agreed;
            *outcome = Some((status, detail.to_owned()));
            self.ended(index);
            changes.push(Change::Updated(index));
        }
        if let Some(index) = self.find(|item| matches!(item, Item::Approval { call: shown, .. } if shown.id == call.id))
            && let Some(Item::Approval { state, .. }) = self.items.get_mut(index)
        {
            let next = match (status, &state) {
                (CallStatus::Failed, ApprovalState::Approved | ApprovalState::AutoApproved(_)) => Some(ApprovalState::ApprovedButFailed),
                (CallStatus::Expired, _) => Some(ApprovalState::Expired),
                (CallStatus::Cancelled, ApprovalState::Pending | ApprovalState::Approved | ApprovalState::AutoApproved(_)) => Some(ApprovalState::Cancelled),
                (CallStatus::Superseded, ApprovalState::Pending | ApprovalState::Approved | ApprovalState::AutoApproved(_)) => Some(ApprovalState::Superseded),
                _ => None,
            };
            if let Some(next) = next {
                *state = next;
                self.ended(index);
                changes.push(Change::Updated(index));
            }
        }
        changes
    }

    /// Records what the model was told to do next on a call's card.
    pub(crate) fn tool_advised(&mut self, call_id: &str, text: String) -> Option<Change> {
        let index = self.find(|item| matches!(item, Item::Tool { call, .. } if call.id == call_id))?;
        let Some(Item::Tool { advice, .. }) = self.items.get_mut(index) else { return None };
        *advice = text;
        Some(Change::Updated(index))
    }

    /// A request for approval that can no longer be answered.
    pub(crate) fn expired(&mut self, call_id: &str) -> Option<Change> {
        self.unanswered(call_id, ApprovalState::Expired)
    }

    /// A request for approval withdrawn for a message from the user.
    pub(crate) fn superseded(&mut self, call_id: &str) -> Option<Change> {
        self.unanswered(call_id, ApprovalState::Superseded)
    }

    /// A request for approval of a response that was cancelled.
    pub(crate) fn cancelled(&mut self, call_id: &str) -> Option<Change> {
        self.unanswered(call_id, ApprovalState::Cancelled)
    }

    /// Settles a request for approval that is still open.
    fn unanswered(&mut self, call_id: &str, next: ApprovalState) -> Option<Change> {
        let index = self.find(|item| matches!(item, Item::Approval { call, .. } if call.id == call_id))?;
        match self.items.get_mut(index) {
            Some(Item::Approval { state, .. }) if *state == ApprovalState::Pending => {
                *state = next;
                self.ended(index);
                Some(Change::Updated(index))
            }
            _ => None,
        }
    }

    /// The lists that name any of these changes, to be drawn anew as they are.
    pub(crate) fn lists_of_changes(&self, ids: &[String]) -> Vec<Change> {
        let names_one = |item: &Item| matches!(item, Item::Changes(rows) if rows.iter().any(|row| ids.contains(&row.id)));
        self.items.iter().enumerate().filter(|(_, item)| names_one(item)).map(|(index, _)| Change::Updated(index)).collect()
    }

    /// Records what became of changes that were to be taken back. A card whose changes were all taken back says so.
    pub(crate) fn reverted(&mut self, outcomes: &[(String, ChangeState)]) -> Vec<Change> {
        let mut changed = Vec::new();
        let mut calls = Vec::new();
        for (index, item) in self.items.iter_mut().enumerate() {
            let Item::Changes(rows) = item else { continue };
            let mut touched = false;
            for row in rows.iter_mut() {
                if let Some((_, state)) = outcomes.iter().find(|(id, _)| *id == row.id) {
                    row.state = state.clone();
                    touched = true;
                }
            }
            if touched {
                changed.push(Change::Updated(index));
                for row in rows.iter() {
                    if rows.iter().filter(|other| other.call_id == row.call_id).all(|other| other.state == ChangeState::Reverted) {
                        calls.push((index, row.call_id.clone()));
                    }
                }
            }
        }
        // Some providers use the id of a call again, so the card meant is the last one before the list of changes.
        for (listed, call_id) in calls {
            let Some(index) = self.items[..listed].iter().rposition(|item| matches!(item, Item::Approval { call, .. } if call.id == call_id)) else {
                continue;
            };
            if let Some(Item::Approval { state, .. }) = self.items.get_mut(index)
                && matches!(state, ApprovalState::Approved | ApprovalState::AutoApproved(_))
            {
                *state = ApprovalState::Reverted;
                changed.push(Change::Updated(index));
            }
        }
        changed
    }

    /// Records the user's answer on a card.
    pub(crate) fn decided(&mut self, call_id: &str, approved: bool) -> Option<Change> {
        let index = self.find(|item| matches!(item, Item::Approval { call, .. } if call.id == call_id))?;
        match self.items.get_mut(index) {
            Some(Item::Approval { state, .. }) if *state == ApprovalState::Pending => {
                *state = if approved { ApprovalState::Approved } else { ApprovalState::Denied };
                self.ended(index);
                Some(Change::Updated(index))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call() -> ToolCall {
        ToolCall { id: "1".into(), name: "edit_query".into(), input: serde_json::json!({}) }
    }

    #[test]
    fn text_joins_the_current_block_until_something_else_comes() {
        let mut transcript = Transcript::default();
        assert_eq!(transcript.add_thinking("Hm"), Change::Added(0));
        assert_eq!(transcript.add_thinking("m"), Change::Updated(0));
        assert_eq!(transcript.add_response("Hel"), Change::Added(1));
        assert_eq!(transcript.add_response("lo"), Change::Updated(1));
        transcript.tool_requested(call());
        assert_eq!(transcript.add_response("Next"), Change::Added(3));
        assert_eq!(transcript.items()[1], Item::Response("Hello".into()));
    }

    #[test]
    fn a_card_follows_what_became_of_its_call() {
        let mut transcript = Transcript::default();
        transcript.tool_requested(call());
        let preview = Preview {
            title: "Allow query edit?".into(),
            description: Vec::new(),
            details: Vec::new(),
            warnings: Vec::new(),
            approve_label: "Allow Query Edit".into(),
            destructive: false,
        };
        transcript.push(Item::Approval { call: call(), preview, state: ApprovalState::Pending });
        assert_eq!(transcript.decided("1", true), Some(Change::Updated(1)));
        assert_eq!(transcript.decided("1", false), None, "an answer is given once");
        assert_eq!(transcript.tool_finished(&call(), CallStatus::Failed, "no").len(), 2);
        assert!(matches!(&transcript.items()[1], Item::Approval { state: ApprovalState::ApprovedButFailed, .. }));
        assert!(matches!(&transcript.items()[0], Item::Tool { approved: Some("Approved"), .. }));
    }

    #[test]
    fn times_leave_out_waiting_and_what_happens_after_a_turn() {
        use std::cell::Cell;
        use std::time::Duration;
        let (start, passed) = (Moment::now(), Rc::new(Cell::new(0)));
        let mut transcript = Transcript::timed_by({
            let passed = passed.clone();
            Rc::new(move || {
                let passed = Duration::from_secs(passed.get());
                Moment { steady: start.steady + passed, wall: start.wall + passed }
            })
        });
        let wait = |seconds| passed.set(passed.get() + seconds);
        let took = |transcript: &Transcript, index| transcript.times(index).unwrap().took().map(|took| took.as_secs());
        let turn = |took: Option<TurnTook>| took.map(|took| (took.total.as_secs(), took.waited.as_secs()));

        transcript.push(Item::Notice { kind: NoticeKind::Information, text: "Before".into() });
        wait(100);
        transcript.begin_turn();
        transcript.push(Item::User("Go".into()));
        wait(5);
        transcript.add_response("One ");
        wait(3);
        transcript.add_response("moment");
        transcript.said();
        wait(2);
        transcript.tool_requested(call());
        assert_eq!(took(&transcript, 2), Some(3), "it ended with its last words");
        let preview = Preview { title: String::new(), description: Vec::new(), details: Vec::new(), warnings: Vec::new(), approve_label: String::new(), destructive: false };
        transcript.push(Item::Approval { call: call(), preview, state: ApprovalState::Pending });
        wait(60);
        assert_eq!(turn(transcript.turn_running()), Some((70, 60)), "waiting counts while it lasts");
        transcript.decided("1", true);
        transcript.tool_started("1");
        wait(7);
        transcript.tool_finished(&call(), CallStatus::Succeeded, "");
        assert_eq!(took(&transcript, 3), Some(7), "only the run counts");
        assert_eq!(took(&transcript, 4), None, "the wait is told with the turn");
        assert_eq!(took(&transcript, 1), None);
        transcript.end_turn();
        wait(50);
        transcript.push(Item::Notice { kind: NoticeKind::Information, text: "After".into() });
        assert_eq!(turn(transcript.turn_ended_at(4)), Some((77, 60)));
        assert_eq!(turn(transcript.turn_ended_at(5)), None);
        assert!(transcript.turn_running().is_none());

        // A tool that never ran took no time.
        transcript.begin_turn();
        transcript.tool_requested(call());
        wait(4);
        transcript.tool_finished(&call(), CallStatus::Rejected, "");
        assert_eq!(took(&transcript, 6), None);
        transcript.clear();
        assert!(transcript.turn_running().is_none() && transcript.times(0).is_none());
    }
}
