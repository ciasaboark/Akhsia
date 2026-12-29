use std::collections::VecDeque;

use super::{
    ChartObjectV1, CurrentDateObjectV1, ImageFrameObjectV1, LineObjectV1, PageFrameV1, PageObjectV1, PageSetupV1,
    QueryTableFrameObjectV1, TextFrameObjectV1, WatermarkObjectV1,
};

/// Default number of reversible edits retained for one report editing session.
pub(crate) const DEFAULT_EDIT_HISTORY_LIMIT: usize = 300;

/// How long after one edit a similar one still folds into the same undo step.
pub(crate) const EDIT_MERGE_WINDOW: std::time::Duration = std::time::Duration::from_secs(1);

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
    /// Changed one chart's data or style.
    UpdateChart {
        /// Page definition that owns the changed object.
        page_id: String,
        /// Stable ID of the changed page object.
        object_id: String,
        /// Chart payload before the edit.
        before: ChartObjectV1,
        /// Chart payload after the edit.
        after: ChartObjectV1,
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
    /// Changed the page's size, orientation, units or margins.
    UpdatePageSetup {
        /// Page definition whose setup changed.
        page_id: String,
        /// Setup before the edit, and the page's size in points then.
        before: PageSetupV1,
        before_size: (f64, f64),
        /// Setup after the edit, and the page's size in points then.
        after: PageSetupV1,
        after_size: (f64, f64),
    },
    /// Several edits made by one action, undone and redone together.
    Batch(Vec<PageLayoutEdit>),
    /// Moved widgets in the stack of widgets that overlap on a page.
    ReorderStack {
        /// Page definition that owns the widgets.
        page_id: String,
        /// Each widget that changed place, with its stacking value before and after.
        changes: Vec<(String, i32, i32)>,
    },
    /// Added an object to the page layout, such as a duplicate of another widget.
    AddObject {
        /// Page definition the object was added to.
        page_id: String,
        /// The object that was added.
        object: PageObjectV1,
        /// Index the object was inserted at.
        index: usize,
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

impl PageLayoutEdit {
    /// Returns one edit standing for `self` followed by `next`, when they change the same thing
    /// and so can share an undo step: it starts from `self`'s "before" and ends at `next`'s "after".
    pub(crate) fn merged_with(&self, next: &Self) -> Option<Self> {
        macro_rules! merge {
            ($variant:ident) => {
                if let (
                    Self::$variant { page_id, object_id, before, .. },
                    Self::$variant { object_id: next_id, after, .. },
                ) = (self, next)
                    && object_id == next_id
                {
                    return Some(Self::$variant {
                        page_id: page_id.clone(),
                        object_id: object_id.clone(),
                        before: before.clone(),
                        after: after.clone(),
                    });
                }
            };
        }
        merge!(UpdateObjectFrame);
        merge!(UpdateTextFrame);
        merge!(UpdateCurrentDate);
        merge!(UpdateChart);
        merge!(UpdateWatermark);
        merge!(UpdateLine);
        merge!(UpdateImageFrame);
        merge!(UpdateQueryTable);
        // A batch continues another batch that touched the same things, such as nudging the same
        // group of widgets again.
        if let (Self::Batch(first), Self::Batch(second)) = (self, next)
            && first.len() == second.len()
        {
            let merged: Option<Vec<Self>> =
                first.iter().zip(second).map(|(first, second)| first.merged_with(second)).collect();
            return merged.map(Self::Batch);
        }
        None
    }

    /// Bundles edits made by one action into a single edit; one edit stands for itself.
    pub(crate) fn batch(mut edits: Vec<Self>) -> Option<Self> {
        match edits.len() {
            0 => None,
            1 => edits.pop(),
            _ => Some(Self::Batch(edits)),
        }
    }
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
    /// When the newest undo entry was last recorded or merged into, for folding rapid edits.
    last_recorded: Option<std::time::Instant>,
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
            last_recorded: None,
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
        self.last_recorded = None;
        while self.undo.len() > self.limit {
            self.undo.pop_front();
        }
    }

    /// Records an edit, or folds it into the newest entry when `merge` says they belong together
    /// and the newest one was recorded within `window` of `now`.
    ///
    /// A run of small edits, such as clicking a number field's arrow ten times, then undoes in one
    /// step and uses up one entry of the history instead of ten.
    pub(crate) fn record_merging<F>(&mut self, edit: T, now: std::time::Instant, window: std::time::Duration, merge: F)
    where
        F: Fn(&T, &T) -> Option<T>,
    {
        let recent = self.last_recorded.is_some_and(|at| now.saturating_duration_since(at) <= window);
        let merged = recent
            .then(|| self.undo.back().and_then(|entry| merge(&entry.edit, &edit)))
            .flatten();
        match merged {
            Some(merged) => {
                let after_revision = self.next_revision;
                self.next_revision += 1;
                if let Some(entry) = self.undo.back_mut() {
                    entry.edit = merged;
                    entry.after_revision = after_revision;
                }
                self.current_revision = after_revision;
                self.redo.clear();
            }
            None => self.record(edit),
        }
        self.last_recorded = Some(now);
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
        self.mark_saved_at(self.current_revision);
    }

    /// The revision the document is at, to tell [`Self::mark_saved_at`] what a save holds.
    pub(crate) fn revision(&self) -> u64 {
        self.current_revision
    }

    /// Marks the revision a save was made from as the clean baseline. Edits made while it was being
    /// saved are left as changes.
    pub(crate) fn mark_saved_at(&mut self, revision: u64) {
        self.saved_revision = revision;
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
        self.last_recorded = None;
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
        self.last_recorded = None;
        self.current_revision = entry.after_revision;
        self.undo.push_back(entry);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::EditHistory;
    use std::time::{Duration, Instant};

    #[test]
    fn rapid_similar_edits_share_one_undo_step_until_a_pause() {
        let mut history: EditHistory<(u32, u32)> = EditHistory::new(300);
        let merge = |first: &(u32, u32), next: &(u32, u32)| Some((first.0, next.1));
        let window = Duration::from_secs(1);
        let start = Instant::now();
        history.record_merging((0, 1), start, window, merge);
        history.record_merging((1, 2), start + Duration::from_millis(400), window, merge);
        history.record_merging((2, 3), start + Duration::from_millis(1300), window, merge);
        // More than a second after the last one, so this starts a new step.
        history.record_merging((3, 4), start + Duration::from_millis(2600), window, merge);
        let mut undone = Vec::new();
        while history.undo_with(|edit| undone.push(*edit)) {}
        assert_eq!(undone, vec![(3, 4), (0, 3)], "0 to 3 is one step, 3 to 4 another");
    }

    #[test]
    fn edits_that_do_not_merge_and_undo_in_between_start_new_steps() {
        let mut history: EditHistory<(u32, u32)> = EditHistory::new(300);
        let never = |_: &(u32, u32), _: &(u32, u32)| None;
        let window = Duration::from_secs(1);
        let start = Instant::now();
        history.record_merging((0, 1), start, window, never);
        history.record_merging((1, 2), start, window, never);
        assert!(history.undo_with(|_| {}));
        // After an undo the next edit never folds into what is left.
        let merge = |first: &(u32, u32), next: &(u32, u32)| Some((first.0, next.1));
        history.record_merging((5, 6), start, window, merge);
        let mut undone = Vec::new();
        while history.undo_with(|edit| undone.push(*edit)) {}
        assert_eq!(undone, vec![(5, 6), (0, 1)]);
    }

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

    /// An edit made while an earlier revision was being saved is still to be saved.
    #[test]
    fn an_edit_made_during_a_save_stays_unsaved() {
        let mut history: EditHistory<u32> = EditHistory::new(10);
        history.record(1);
        let saving = history.revision();
        history.record(2);
        history.mark_saved_at(saving);
        assert!(history.is_dirty());
        assert!(history.undo_with(|_| {}));
        assert!(!history.is_dirty(), "undoing it gives what was saved");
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
