use std::collections::VecDeque;

use super::{
    CurrentDateObjectV1, ImageFrameObjectV1, LineObjectV1, PageFrameV1, PageObjectV1, QueryTableFrameObjectV1,
    TextFrameObjectV1, WatermarkObjectV1,
};

/// Default number of reversible edits retained for one report editing session.
pub(crate) const DEFAULT_EDIT_HISTORY_LIMIT: usize = 100;

/// Reversible edits that can be tracked for one open report.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub(crate) enum ReportEdit {
    /// Edit made to the report's page layout model.
    PageLayout(PageLayoutEdit),
}

/// Reversible edits that target page layout objects.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PageLayoutEdit {
    /// Changed the origin point, placement, or size of one page object.
    UpdateObjectFrame {
        /// Page definition that owns the changed object.
        page_id: String,
        /// Stable ID of the changed page object.
        object_id: String,
        /// Frame before the edit.
        before: PageFrameV1,
        /// Frame after the edit.
        after: PageFrameV1,
    },
    /// Changed one text frame's content or visual style.
    UpdateTextFrame {
        /// Page definition that owns the changed object.
        page_id: String,
        /// Stable ID of the changed page object.
        object_id: String,
        /// Text frame payload before the edit.
        before: TextFrameObjectV1,
        /// Text frame payload after the edit.
        after: TextFrameObjectV1,
    },
    /// Changed one current-date object's content or visual style.
    UpdateCurrentDate {
        /// Page definition that owns the changed object.
        page_id: String,
        /// Stable ID of the changed page object.
        object_id: String,
        /// Current-date payload before the edit.
        before: CurrentDateObjectV1,
        /// Current-date payload after the edit.
        after: CurrentDateObjectV1,
    },
    /// Changed one watermark's preset, text, or visual style.
    UpdateWatermark {
        /// Page definition that owns the changed object.
        page_id: String,
        /// Stable ID of the changed page object.
        object_id: String,
        /// Watermark payload before the edit.
        before: WatermarkObjectV1,
        /// Watermark payload after the edit.
        after: WatermarkObjectV1,
    },
    /// Changed one line's end points or stroke.
    UpdateLine {
        /// Page definition that owns the changed object.
        page_id: String,
        /// Stable ID of the changed page object.
        object_id: String,
        /// Line payload before the edit.
        before: LineObjectV1,
        /// Line payload after the edit.
        after: LineObjectV1,
    },
    /// Changed one image frame's asset or visual style.
    UpdateImageFrame {
        /// Page definition that owns the changed object.
        page_id: String,
        /// Stable ID of the changed page object.
        object_id: String,
        /// Image payload before the edit.
        before: ImageFrameObjectV1,
        /// Image payload after the edit.
        after: ImageFrameObjectV1,
    },
    /// Changed one query-table object's columns or per-column styling.
    UpdateQueryTable {
        /// Page definition that owns the changed object.
        page_id: String,
        /// Stable ID of the changed page object.
        object_id: String,
        /// Query-table payload before the edit.
        before: QueryTableFrameObjectV1,
        /// Query-table payload after the edit.
        after: QueryTableFrameObjectV1,
    },
    /// Locked or unlocked one page object, which stops it being moved, changed or deleted.
    SetLocked {
        /// Page definition that owns the object.
        page_id: String,
        /// Stable ID of the page object.
        object_id: String,
        /// Whether the object was locked before the edit.
        before: bool,
        /// Whether the object is locked after the edit.
        after: bool,
    },
    /// Removed an object from the page layout.
    DeleteObject {
        /// Page definition that owned the deleted object.
        page_id: String,
        /// Full object snapshot needed to undo deletion.
        object: PageObjectV1,
        /// Original object index used to restore authoring order on undo.
        index: usize,
    },
}

/// Stores bounded in-memory undo and redo stacks for one editable document.
#[derive(Clone, Debug)]
pub(crate) struct EditHistory<T> {
    /// Older edits that can be undone, ordered from oldest to newest.
    undo: VecDeque<HistoryEntry<T>>,
    /// Edits that can be replayed after an undo, ordered from oldest to newest.
    redo: Vec<HistoryEntry<T>>,
    /// Revision represented by the currently visible document state.
    current_revision: u64,
    /// Revision that matched the last successfully saved document state.
    saved_revision: u64,
    /// Monotonic revision assigned to the next newly recorded edit.
    next_revision: u64,
    /// Maximum number of undo entries retained in memory.
    limit: usize,
}

/// Stores one reversible edit and the revision transition it represents.
#[derive(Clone, Debug)]
struct HistoryEntry<T> {
    /// Reversible command payload.
    edit: T,
    /// Revision before this edit was applied.
    before_revision: u64,
    /// Revision after this edit was applied.
    after_revision: u64,
}

impl<T> Default for EditHistory<T> {
    fn default() -> Self {
        Self::new(DEFAULT_EDIT_HISTORY_LIMIT)
    }
}

impl<T> EditHistory<T> {
    /// Creates an empty history with a bounded undo stack.
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            undo: VecDeque::new(),
            redo: Vec::new(),
            current_revision: 0,
            saved_revision: 0,
            next_revision: 1,
            limit: limit.max(1),
        }
    }

    /// Records a completed user edit and clears redo entries made stale by it.
    pub(crate) fn record(&mut self, edit: T) {
        let after_revision = self.next_revision;
        self.next_revision += 1;
        self.undo.push_back(HistoryEntry {
            edit,
            before_revision: self.current_revision,
            after_revision,
        });
        self.current_revision = after_revision;
        self.redo.clear();
        while self.undo.len() > self.limit {
            self.undo.pop_front();
        }
    }

    /// Returns whether an undo operation can be performed.
    #[allow(dead_code)]
    pub(crate) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Returns whether a redo operation can be performed.
    #[allow(dead_code)]
    pub(crate) fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Returns whether the current revision differs from the last saved revision.
    pub(crate) fn is_dirty(&self) -> bool {
        self.current_revision != self.saved_revision
    }

    /// Marks the current revision as the clean baseline after a successful save.
    pub(crate) fn mark_saved(&mut self) {
        self.saved_revision = self.current_revision;
    }

    /// Applies an undo closure to the latest edit and moves it onto the redo stack.
    pub(crate) fn undo_with<F>(&mut self, mut undo: F) -> bool
    where
        F: FnMut(&T),
    {
        let Some(entry) = self.undo.pop_back() else {
            return false;
        };

        /*
         * Keep the exact edit object for redo. The closure receives an
         * immutable view so edit-specific code cannot accidentally change the
         * command while reversing it.
         */
        undo(&entry.edit);
        self.current_revision = entry.before_revision;
        self.redo.push(entry);
        true
    }

    /// Applies a redo closure to the latest undone edit and restores it to undo history.
    pub(crate) fn redo_with<F>(&mut self, mut redo: F) -> bool
    where
        F: FnMut(&T),
    {
        let Some(entry) = self.redo.pop() else {
            return false;
        };

        redo(&entry.edit);
        self.current_revision = entry.after_revision;
        self.undo.push_back(entry);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::EditHistory;

    #[test]
    fn record_limits_undo_entries_and_discards_oldest_edits() {
        let mut history = EditHistory::new(2);
        history.record(1);
        history.record(2);
        history.record(3);

        /*
         * A bounded history prevents one long editing session from retaining
         * unbounded report snapshots or edit commands. The newest entries are
         * the ones users can still reasonably expect to undo.
         */
        let mut undone = Vec::new();
        assert!(history.undo_with(|edit| undone.push(*edit)));
        assert!(history.undo_with(|edit| undone.push(*edit)));
        assert!(!history.undo_with(|edit| undone.push(*edit)));
        assert_eq!(
            undone,
            vec![3, 2],
            "Only the two newest edits should remain undoable."
        );
    }

    #[test]
    fn record_clears_redo_entries_after_a_new_edit() {
        let mut history = EditHistory::new(100);
        history.record("first");
        assert!(history.undo_with(|_| {}));
        assert!(history.can_redo());

        /*
         * Once the user makes a new edit after undoing, the old redo branch no
         * longer describes the document's current timeline.
         */
        history.record("second");

        assert!(!history.can_redo());
        assert!(history.can_undo());
    }

    #[test]
    fn undo_and_redo_apply_callbacks_in_expected_order() {
        let mut history = EditHistory::new(100);
        let mut value = 0;
        history.record(5);

        assert!(history.undo_with(|edit| value -= *edit));
        assert_eq!(value, -5);

        assert!(history.redo_with(|edit| value += *edit));
        assert_eq!(value, 0);
    }

    #[test]
    fn dirty_state_tracks_current_revision_against_saved_revision() {
        let mut history = EditHistory::new(100);

        /*
         * Dirty state is not the same as undo availability. A saved edit is
         * clean until the user moves the history cursor away from that saved
         * revision by undoing or redoing.
         */
        assert!(!history.is_dirty());
        history.record("change title");
        assert!(history.is_dirty());

        history.mark_saved();
        assert!(!history.is_dirty());

        assert!(history.undo_with(|_| {}));
        assert!(history.is_dirty());

        history.mark_saved();
        assert!(!history.is_dirty());

        assert!(history.redo_with(|_| {}));
        assert!(history.is_dirty());
    }
}
