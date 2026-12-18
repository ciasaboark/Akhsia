//! Keeps the dividers of a toolbar from standing side by side, first, or last.
//!
//! A toolbar puts a divider between its groups of controls, but a group can be hidden, which would leave two dividers
//! next to each other or one at an end. [`keep_dividers_single`] shows a divider only when there is something shown on
//! both sides of it and the divider before it is not the thing shown just before.

use relm4::gtk::{self, prelude::*};

/// Shows or hides the dividers of `bar` now, and again whenever one of its other children is shown or hidden.
///
/// Call it once the children are in the bar. Controls added afterwards are not watched.
pub(crate) fn keep_dividers_single(bar: &gtk::Box) {
    tidy(bar);
    let mut child = bar.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if !widget.is::<gtk::Separator>() {
            let bar = bar.downgrade();
            widget.connect_visible_notify(move |_| {
                if let Some(bar) = bar.upgrade() {
                    tidy(&bar);
                }
            });
        }
    }
}

/// Whether each divider of `children` is shown, in order, given whether each child other than a divider is shown.
/// The entries for children that are not dividers are `None`.
fn divider_visibility(children: &[(bool, bool)]) -> Vec<Option<bool>> {
    // Each child is (is a divider, is shown); a divider's own state is not looked at.
    let mut shown_before = false;
    let mut result = Vec::with_capacity(children.len());
    for (index, (is_divider, shown)) in children.iter().enumerate() {
        if *is_divider {
            let content_after = children[index + 1..].iter().any(|(is_divider, shown)| !is_divider && *shown);
            let show = shown_before && content_after;
            if show {
                shown_before = false;
            }
            result.push(Some(show));
        } else {
            if *shown {
                shown_before = true;
            }
            result.push(None);
        }
    }
    result
}

fn tidy(bar: &gtk::Box) {
    let mut widgets = Vec::new();
    let mut child = bar.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        widgets.push(widget);
    }
    let states: Vec<(bool, bool)> = widgets
        .iter()
        .map(|widget| (widget.is::<gtk::Separator>(), widget.get_visible()))
        .collect();
    for (widget, show) in widgets.iter().zip(divider_visibility(&states)) {
        if let Some(show) = show
            && widget.get_visible() != show
        {
            widget.set_visible(show);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_divider_needs_something_shown_on_each_side() {
        // [a] | [b hidden] | [c]: the two dividers would stand side by side.
        let shown = divider_visibility(&[(false, true), (true, true), (false, false), (true, true), (false, true)]);
        assert_eq!(shown, vec![None, Some(true), None, Some(false), None]);
        // Nothing before the first or after the last.
        let shown = divider_visibility(&[(true, true), (false, true), (true, true)]);
        assert_eq!(shown, vec![Some(false), None, Some(false)]);
        // Nothing shown at all.
        assert_eq!(divider_visibility(&[(false, false), (true, true), (false, false)]), vec![None, Some(false), None]);
    }

    #[relm4::gtk::test]
    fn dividers_follow_the_controls_being_shown_and_hidden() {
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let (a, b, c) = (gtk::Button::new(), gtk::Button::new(), gtk::Button::new());
        let (first, second) = (gtk::Separator::new(gtk::Orientation::Vertical), gtk::Separator::new(gtk::Orientation::Vertical));
        for widget in [a.upcast_ref::<gtk::Widget>(), first.upcast_ref(), b.upcast_ref(), second.upcast_ref(), c.upcast_ref()] {
            bar.append(widget);
        }
        keep_dividers_single(&bar);
        assert!(first.get_visible() && second.get_visible());
        b.set_visible(false);
        assert!(first.get_visible() != second.get_visible(), "only one of the two is left between the groups");
        c.set_visible(false);
        assert!(!first.get_visible() && !second.get_visible(), "none is left at the end");
        b.set_visible(true);
        assert!(first.get_visible() && !second.get_visible());
    }
}
