//! Moving a widget through the stack of widgets that overlap on a page.

use crate::state::PageObjectV1;

/// How a widget moves in the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StackMove {
    /// In front of every other widget.
    ToFront,
    /// One step toward the front.
    Raise,
    /// One step toward the back.
    Lower,
    /// Behind every other widget.
    ToBack,
}

/// One widget's stacking value before and after a move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StackChange {
    pub(crate) object_id: String,
    pub(crate) before: i32,
    pub(crate) after: i32,
}

/// Works out the new stacking values when widget `object_id` moves.
///
/// Widgets are put in order by their stacking value, with ties settled by id as the editor draws
/// them, and the moved one is taken out and put back in its new place. Every widget then gets its
/// position in that order as its value, so the values stay distinct. Only widgets whose value
/// changed are returned; the list is empty when the widget cannot move that way, for example when
/// it is already at the front.
pub(crate) fn stack_changes(objects: &[PageObjectV1], object_id: &str, movement: StackMove) -> Vec<StackChange> {
    let mut order: Vec<&PageObjectV1> = objects.iter().collect();
    order.sort_by(|a, b| a.z_index.cmp(&b.z_index).then_with(|| a.id.cmp(&b.id)));
    let Some(position) = order.iter().position(|object| object.id == object_id) else {
        return Vec::new();
    };
    let target = match movement {
        StackMove::ToFront => order.len() - 1,
        StackMove::Raise => (position + 1).min(order.len() - 1),
        StackMove::Lower => position.saturating_sub(1),
        StackMove::ToBack => 0,
    };
    if target == position {
        return Vec::new();
    }
    let moved = order.remove(position);
    order.insert(target, moved);
    order
        .iter()
        .enumerate()
        .filter_map(|(index, object)| {
            let after = index as i32;
            (object.z_index != after).then(|| StackChange {
                object_id: object.id.clone(),
                before: object.z_index,
                after,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{StackMove, stack_changes};
    use crate::state::{LengthV1, PageObjectKindV1, PageObjectV1, RectV1, TextFrameObjectV1};

    fn object(id: &str, z_index: i32) -> PageObjectV1 {
        let mut object = PageObjectV1::new(
            id.to_string(),
            "page-1".to_string(),
            RectV1::new(LengthV1::points(0.0), LengthV1::points(0.0), LengthV1::points(10.0), LengthV1::points(10.0)),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal(id.to_string())),
        );
        object.z_index = z_index;
        object
    }

    /// The ids from back to front after applying the changes.
    fn order_after(objects: &[PageObjectV1], id: &str, movement: StackMove) -> Vec<String> {
        let changes = stack_changes(objects, id, movement);
        let mut result: Vec<(i32, String)> = objects
            .iter()
            .map(|object| {
                let z = changes
                    .iter()
                    .find(|change| change.object_id == object.id)
                    .map_or(object.z_index, |change| change.after);
                (z, object.id.clone())
            })
            .collect();
        result.sort();
        result.into_iter().map(|(_, id)| id).collect()
    }

    #[test]
    fn a_widget_moves_one_step_or_all_the_way() {
        let objects = vec![object("a", 0), object("b", 1), object("c", 2), object("d", 3)];
        assert_eq!(order_after(&objects, "b", StackMove::Raise), ["a", "c", "b", "d"]);
        assert_eq!(order_after(&objects, "c", StackMove::Lower), ["a", "c", "b", "d"]);
        assert_eq!(order_after(&objects, "b", StackMove::ToFront), ["a", "c", "d", "b"]);
        assert_eq!(order_after(&objects, "c", StackMove::ToBack), ["c", "a", "b", "d"]);
    }

    #[test]
    fn a_widget_that_cannot_move_that_way_changes_nothing() {
        let objects = vec![object("a", 0), object("b", 1)];
        assert!(stack_changes(&objects, "b", StackMove::ToFront).is_empty());
        assert!(stack_changes(&objects, "b", StackMove::Raise).is_empty());
        assert!(stack_changes(&objects, "a", StackMove::Lower).is_empty());
        assert!(stack_changes(&objects, "a", StackMove::ToBack).is_empty());
        assert!(stack_changes(&objects, "missing", StackMove::Raise).is_empty());
    }

    #[test]
    fn equal_stacking_values_are_settled_the_way_the_editor_draws_them() {
        // Both are at 0, so "a" is drawn first (behind) and raising "a" puts it in front of "b".
        let objects = vec![object("b", 0), object("a", 0)];
        assert_eq!(order_after(&objects, "a", StackMove::Raise), ["b", "a"]);
        // Only the values that changed are reported, with their old and new numbers.
        let changes = stack_changes(&objects, "a", StackMove::Raise);
        assert!(changes.iter().all(|change| change.before != change.after));
    }
}
