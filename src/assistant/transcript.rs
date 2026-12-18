//! What the chat shows, built up from the events of a conversation. Text is added to the current block as it arrives.

use akhsia_ai::agent::{CallStatus, Preview};
use akhsia_ai::model::ToolCall;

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

#[derive(Debug, Default)]
pub(crate) struct Transcript {
    items: Vec<Item>,
    /// The items that further text is added to.
    thinking: Option<usize>,
    response: Option<usize>,
}

impl Transcript {
    pub(crate) fn items(&self) -> &[Item] {
        &self.items
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Ends the current thinking and response blocks, so that what comes next starts new ones.
    pub(crate) fn close_blocks(&mut self) {
        self.thinking = None;
        self.response = None;
    }

    pub(crate) fn push(&mut self, item: Item) -> Change {
        self.close_blocks();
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
                Some(Change::Updated(index))
            }
            _ => None,
        }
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
}
