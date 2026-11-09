use std::collections::BTreeSet;

/// Identifies a selectable page widget or one of its selectable children.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SelectionTargetV1 {
    /// Selects a top-level widget on the page.
    Widget {
        /// Stable widget identifier.
        widget_id: String,
    },
    /// Selects one sub-component belonging to a widget.
    SubComponent {
        /// Stable widget identifier for the parent widget.
        widget_id: String,
        /// Stable child identifier within the parent widget.
        component_id: String,
    },
}

impl SelectionTargetV1 {
    /// Returns the widget ID that owns this target.
    pub(crate) fn widget_id(&self) -> &str {
        match self {
            Self::Widget { widget_id } | Self::SubComponent { widget_id, .. } => widget_id,
        }
    }

    /// Returns the selection scope this target belongs to.
    pub(crate) fn scope(&self) -> SelectionScopeV1 {
        match self {
            Self::Widget { .. } => SelectionScopeV1::TopLevelWidgets,
            Self::SubComponent {
                widget_id,
                component_id,
            } => SelectionScopeV1::WidgetSubComponents {
                widget_id: widget_id.clone(),
                group: sub_component_group(component_id),
            },
        }
    }
}

/// Identifies the range of selectable items that a shift-click should stay within.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SelectionScopeV1 {
    /// The range applies to top-level widgets only.
    TopLevelWidgets,
    /// The range applies to one widget's sub-components only.
    WidgetSubComponents {
        /// Stable widget identifier that owns the children.
        widget_id: String,
        /// Logical group name for the sub-components being edited.
        group: String,
    },
}

impl SelectionScopeV1 {
    /// Returns whether the supplied target belongs to this scope.
    pub(crate) fn matches_target(&self, target: &SelectionTargetV1) -> bool {
        match (self, target) {
            (Self::TopLevelWidgets, SelectionTargetV1::Widget { .. }) => true,
            (
                Self::WidgetSubComponents { widget_id, group },
                SelectionTargetV1::SubComponent {
                    widget_id: target_widget_id,
                    component_id,
                },
            ) => widget_id == target_widget_id && group == &sub_component_group(component_id),
            _ => false,
        }
    }
}

/// Stores the active selection set, anchor, and range scope for the page editor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SelectionState {
    selected_targets: Vec<SelectionTargetV1>,
    anchor: Option<SelectionTargetV1>,
    scope: Option<SelectionScopeV1>,
}

impl SelectionState {
    /// Creates an empty selection state.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Clears every selected target and range anchor.
    pub(crate) fn clear(&mut self) {
        self.selected_targets.clear();
        self.anchor = None;
        self.scope = None;
    }

    /// Returns the current selected targets in display order.
    pub(crate) fn selected_targets(&self) -> &[SelectionTargetV1] {
        &self.selected_targets
    }

    /// Returns the current selection scope.
    #[cfg(test)]
    pub(crate) fn scope(&self) -> Option<&SelectionScopeV1> {
        self.scope.as_ref()
    }

    /// Returns the first selected target, if any.
    pub(crate) fn primary_target(&self) -> Option<&SelectionTargetV1> {
        self.selected_targets.first()
    }

    /// Returns the first selected widget ID, regardless of whether the current target is a child.
    pub(crate) fn primary_widget_id(&self) -> Option<&str> {
        self.primary_target().map(SelectionTargetV1::widget_id)
    }

    /// Returns true when exactly one target is selected.
    pub(crate) fn is_single_selection(&self) -> bool {
        self.selected_targets.len() == 1
    }

    /// Replaces the current selection with one target.
    pub(crate) fn replace(&mut self, target: SelectionTargetV1) {
        self.scope = Some(target.scope());
        self.anchor = Some(target.clone());
        self.selected_targets = vec![target];
    }

    /// Replaces the selection with several targets, anchored on the first.
    pub(crate) fn replace_many(&mut self, targets: Vec<SelectionTargetV1>) {
        let Some(first) = targets.first().cloned() else {
            self.clear();
            return;
        };
        self.scope = Some(first.scope());
        self.anchor = Some(first);
        self.selected_targets = targets;
    }

    /// Toggles one target in the selection set.
    pub(crate) fn toggle(&mut self, target: SelectionTargetV1) {
        let scope = target.scope();
        if self.scope.as_ref().is_some_and(|current| current != &scope) {
            self.replace(target);
            return;
        }

        if let Some(position) = self
            .selected_targets
            .iter()
            .position(|selected| selected == &target)
        {
            self.selected_targets.remove(position);
        } else {
            self.selected_targets.push(target.clone());
        }

        self.anchor = Some(target);
        self.scope = Some(scope);
    }

    /// Extends the current selection from the anchor to the clicked target.
    pub(crate) fn extend(
        &mut self,
        target: SelectionTargetV1,
        ordered_targets: &[SelectionTargetV1],
    ) {
        let scope = target.scope();
        let Some(anchor) = self.anchor.clone() else {
            self.replace(target);
            return;
        };
        if anchor.scope() != scope {
            self.replace(target);
            return;
        }

        let scoped_targets = ordered_targets
            .iter()
            .filter(|candidate| scope.matches_target(candidate))
            .cloned()
            .collect::<Vec<_>>();

        let Some(anchor_index) = scoped_targets
            .iter()
            .position(|candidate| candidate == &anchor)
        else {
            self.replace(target);
            return;
        };
        let Some(target_index) = scoped_targets
            .iter()
            .position(|candidate| candidate == &target)
        else {
            self.replace(target);
            return;
        };

        let (start, end) = if anchor_index <= target_index {
            (anchor_index, target_index)
        } else {
            (target_index, anchor_index)
        };

        self.selected_targets = scoped_targets[start..=end].to_vec();
        self.scope = Some(scope);
        self.anchor = Some(anchor);
    }
}

/// Describes whether a property is exact, mixed, or unsupported for the selection.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SelectionPropertyStateV1<T> {
    /// No selected item supports the property.
    Unsupported,
    /// Every selected item supports the property and shares one exact value.
    Exact(T),
    /// Every selected item supports the property but the values differ.
    Mixed,
}

impl<T> SelectionPropertyStateV1<T> {
    /// Returns whether the property state represents mixed values.
    #[cfg(test)]
    pub(crate) fn is_mixed(&self) -> bool {
        matches!(self, Self::Mixed)
    }

    /// Returns the exact value when the property is not mixed or unsupported.
    #[cfg(test)]
    pub(crate) fn exact_value(&self) -> Option<&T> {
        match self {
            Self::Exact(value) => Some(value),
            Self::Unsupported | Self::Mixed => None,
        }
    }

    /// Returns the placeholder text for mixed values.
    #[cfg(test)]
    pub(crate) fn placeholder_text(&self) -> Option<&'static str> {
        match self {
            Self::Mixed => Some("varies"),
            Self::Unsupported | Self::Exact(_) => None,
        }
    }
}

impl<T: Clone + PartialEq> SelectionPropertyStateV1<T> {
    /// Builds a property state from one value per selected item.
    pub(crate) fn from_values(values: &[Option<T>]) -> Self {
        let Some(first) = values.first() else {
            return Self::Unsupported;
        };
        let Some(first_value) = first.clone() else {
            return Self::Unsupported;
        };
        for value in values.iter().skip(1) {
            let Some(value) = value else {
                return Self::Unsupported;
            };
            if *value != first_value {
                return Self::Mixed;
            }
        }
        Self::Exact(first_value)
    }
}

/// Applies one typed value to every supported item in the collection.
#[cfg(test)]
pub(crate) fn apply_value_to_supported_items<T: Clone>(values: &mut [Option<T>], next: T) {
    for value in values.iter_mut() {
        if value.is_some() {
            *value = Some(next.clone());
        }
    }
}

/// Returns the stable grouping string for one sub-component identifier.
fn sub_component_group(component_id: &str) -> String {
    component_id
        .split_once(':')
        .map(|(group, _)| group.to_string())
        .unwrap_or_else(|| "sub_component".to_string())
}

/// Returns the currently selected widget IDs without duplicate values.
pub(crate) fn selected_widget_ids(selection: &SelectionState) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut widget_ids = Vec::new();

    for target in selection.selected_targets() {
        let widget_id = target.widget_id().to_string();
        if seen.insert(widget_id.clone()) {
            widget_ids.push(widget_id);
        }
    }

    widget_ids
}

#[cfg(test)]
mod tests {
    use super::{
        SelectionPropertyStateV1, SelectionScopeV1, SelectionState, SelectionTargetV1,
        apply_value_to_supported_items,
    };

    /// Confirms ctrl-click toggles independent widget targets without disturbing the others.
    #[test]
    fn selection_model_ctrl_click_toggles_individual_items() {
        let mut state = SelectionState::new();
        let first = SelectionTargetV1::Widget {
            widget_id: "widget-1".to_string(),
        };
        let second = SelectionTargetV1::Widget {
            widget_id: "widget-2".to_string(),
        };

        /*
         * The selection state must preserve the original target when a second
         * widget is ctrl-clicked, then remove only the clicked item on the
         * next toggle.
         */
        state.replace(first.clone());
        state.toggle(second.clone());
        assert_eq!(state.selected_targets(), &[first.clone(), second.clone()]);

        state.toggle(first.clone());
        assert_eq!(state.selected_targets(), &[second]);
    }

    /// Confirms shift-click stays inside the current selection scope.
    #[test]
    fn selection_model_shift_click_ranges_within_the_current_scope() {
        let top_left = SelectionTargetV1::Widget {
            widget_id: "widget-1".to_string(),
        };
        let top_middle = SelectionTargetV1::Widget {
            widget_id: "widget-2".to_string(),
        };
        let top_right = SelectionTargetV1::Widget {
            widget_id: "widget-3".to_string(),
        };
        let header_one = SelectionTargetV1::SubComponent {
            widget_id: "query-table".to_string(),
            component_id: "header:0".to_string(),
        };
        let header_two = SelectionTargetV1::SubComponent {
            widget_id: "query-table".to_string(),
            component_id: "header:1".to_string(),
        };
        let column_one = SelectionTargetV1::SubComponent {
            widget_id: "query-table".to_string(),
            component_id: "column:0".to_string(),
        };
        let ordered_targets = vec![
            top_left.clone(),
            top_middle.clone(),
            top_right.clone(),
            header_one.clone(),
            header_two.clone(),
            column_one.clone(),
        ];

        /*
         * Top-level shift selection should ignore the nested query table rows
         * and only cover the widgets that live in the same top-level scope.
         */
        let mut state = SelectionState::new();
        state.replace(top_left.clone());
        state.extend(top_right.clone(), &ordered_targets);
        assert_eq!(
            state.selected_targets(),
            &[top_left.clone(), top_middle.clone(), top_right.clone()]
        );
        assert_eq!(state.scope(), Some(&SelectionScopeV1::TopLevelWidgets));

        /*
         * Sub-component shift selection should stay inside the sub-component
         * group that the last click established.
         */
        let mut sub_state = SelectionState::new();
        sub_state.replace(header_one.clone());
        sub_state.extend(header_two.clone(), &ordered_targets);
        assert_eq!(sub_state.selected_targets(), &[header_one, header_two]);
        assert_eq!(
            sub_state.scope(),
            Some(&SelectionScopeV1::WidgetSubComponents {
                widget_id: "query-table".to_string(),
                group: "header".to_string(),
            })
        );
    }

    /// Confirms mixed value state reports the placeholder text used by the inspector.
    #[test]
    fn aggregated_inspector_shows_mixed_value_placeholder_for_different_widths() {
        let widths = vec![Some(120.0), Some(144.0)];
        let state = SelectionPropertyStateV1::from_values(&widths);

        assert!(state.is_mixed());
        assert_eq!(state.placeholder_text(), Some("varies"));
        assert!(state.exact_value().is_none());
    }

    /// Confirms typing one property value applies the update to every supported selected item.
    #[test]
    fn aggregated_inspector_applies_typed_value_to_every_selected_widget() {
        let mut widths = vec![Some(120.0), Some(144.0)];

        /*
         * The inspector only shows shared properties. When the user types a new
         * width into a mixed-value field, every selected widget that supports
         * the field should receive the new value.
         */
        apply_value_to_supported_items(&mut widths, 200.0);

        assert_eq!(widths, vec![Some(200.0), Some(200.0)]);
    }
}
