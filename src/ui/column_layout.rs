//! Sizing the columns of a table-style row by priority.
//!
//! A row gives each column a width. When there is room to spare it goes first to the columns that
//! most deserve it, each up to the width of its widest content; a column that only takes what is
//! left (such as a description) grows once the others cannot. When there is too little room, the
//! columns that matter least give up their space first. [`distribute_columns`] is the rule, and
//! [`ColumnLayout`] applies it to the children of a widget, so that the header of a list and every
//! row of it, which share one set of [`ColumnSpec`]s, line up.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*};

/// How one column wants to be sized.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColumnSpec {
    /// The width it keeps while there is room for the columns that matter more.
    pub(crate) min: i32,
    /// The width of its widest content, which it does not grow beyond. `None` has no limit.
    pub(crate) max: Option<i32>,
    /// Its share of the room to spare, among the columns that have one. Zero takes no share, and
    /// the column only gets what is left once the others are at their widest.
    pub(crate) weight: f64,
    /// Which columns give up room first when there is too little: the lowest number first. A column
    /// that never shrinks has `u8::MAX`.
    pub(crate) shrink_rank: u8,
}

impl ColumnSpec {
    /// A column that is always exactly `width` wide.
    pub(crate) fn fixed(width: i32) -> Self {
        Self { min: width, max: Some(width), weight: 0.0, shrink_rank: u8::MAX }
    }
}

/// The widths of the columns in a row `available` pixels wide, with `spacing` between them.
///
/// - Every column starts at its minimum.
/// - Room to spare is shared by weight among the columns that have one, and a column that reaches
///   its maximum gives what it cannot use to the others.
/// - What is left after that goes to the columns that have no weight and no maximum.
/// - With too little room, the columns shrink in the order of their `shrink_rank`, down to nothing,
///   before the next rank is touched; a column that never shrinks keeps its width.
///
/// The widths add up to `available` less the spacing, unless every column has reached its maximum.
pub(crate) fn distribute_columns(available: i32, specs: &[ColumnSpec], spacing: i32) -> Vec<i32> {
    if specs.is_empty() {
        return Vec::new();
    }
    let gaps = spacing * (specs.len() as i32 - 1);
    let room = (available - gaps).max(0);
    let mut widths: Vec<i32> = specs.iter().map(|spec| spec.min.max(0)).collect();
    let wanted: i32 = widths.iter().sum();

    if wanted > room {
        // Too little room: take it back from the columns that matter least, one rank at a time.
        let mut deficit = wanted - room;
        let mut ranks: Vec<u8> = specs.iter().map(|spec| spec.shrink_rank).filter(|rank| *rank != u8::MAX).collect();
        ranks.sort_unstable();
        ranks.dedup();
        for rank in ranks {
            if deficit == 0 {
                break;
            }
            let members: Vec<usize> = (0..specs.len()).filter(|index| specs[*index].shrink_rank == rank).collect();
            let total: i32 = members.iter().map(|index| widths[*index]).sum();
            let take = deficit.min(total);
            if total > 0 {
                let mut taken = 0;
                for index in &members {
                    let share = (f64::from(take) * f64::from(widths[*index]) / f64::from(total)).floor() as i32;
                    widths[*index] -= share;
                    taken += share;
                }
                // What rounding left over comes off the widest member.
                let mut rest = take - taken;
                while rest > 0 {
                    let Some(widest) = members.iter().copied().max_by_key(|index| widths[*index]) else { break };
                    if widths[widest] == 0 {
                        break;
                    }
                    widths[widest] -= 1;
                    rest -= 1;
                }
            }
            deficit -= take;
        }
        return widths;
    }

    // Room to spare: first by weight, up to each column's maximum.
    let mut pool = room - wanted;
    loop {
        let active: Vec<usize> = (0..specs.len())
            .filter(|index| specs[*index].weight > 0.0 && specs[*index].max.is_none_or(|max| widths[*index] < max))
            .collect();
        let total_weight: f64 = active.iter().map(|index| specs[*index].weight).sum();
        if pool == 0 || active.is_empty() || total_weight <= 0.0 {
            break;
        }
        let mut given = 0;
        for index in &active {
            let share = (f64::from(pool) * specs[*index].weight / total_weight).floor() as i32;
            let share = specs[*index].max.map_or(share, |max| share.min(max - widths[*index]));
            widths[*index] += share;
            given += share;
        }
        if given == 0 {
            // Less than a pixel each: the first column that can take it gets what is left.
            if let Some(index) = active.first() {
                let share = specs[*index].max.map_or(pool, |max| pool.min(max - widths[*index]));
                widths[*index] += share;
                given = share;
            }
        }
        pool -= given;
        if given == 0 {
            break;
        }
    }
    // Then to the columns that take what is left.
    if pool > 0 {
        if let Some(index) = (0..specs.len()).find(|index| specs[*index].weight == 0.0 && specs[*index].max.is_none()) {
            widths[index] += pool;
        }
    }
    widths
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ColumnLayout {
        pub(super) specs: RefCell<Option<Rc<RefCell<Vec<ColumnSpec>>>>>,
        pub(super) spacing: Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ColumnLayout {
        const NAME: &'static str = "AkhColumnLayout";
        type Type = super::ColumnLayout;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for ColumnLayout {}

    impl ColumnLayout {
        fn specs(&self) -> Vec<ColumnSpec> {
            self.specs.borrow().as_ref().map(|specs| specs.borrow().clone()).unwrap_or_default()
        }

        fn children(widget: &gtk::Widget) -> Vec<gtk::Widget> {
            let mut children = Vec::new();
            let mut child = widget.first_child();
            while let Some(current) = child {
                child = current.next_sibling();
                if current.should_layout() {
                    children.push(current);
                }
            }
            children
        }
    }

    impl LayoutManagerImpl for ColumnLayout {
        fn request_mode(&self, _widget: &gtk::Widget) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, widget: &gtk::Widget, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let specs = self.specs();
            let children = Self::children(widget);
            let spacing = self.spacing.get();
            let gaps = spacing * (children.len() as i32 - 1).max(0);
            if orientation == gtk::Orientation::Horizontal {
                // As narrow as the columns' minimums, and as wide as their widest contents.
                let mut minimum = gaps;
                let mut natural = gaps;
                for (index, child) in children.iter().enumerate() {
                    let (_, child_natural, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
                    let spec = specs.get(index);
                    minimum += spec.map_or(0, |spec| spec.min);
                    natural += spec.and_then(|spec| spec.max).unwrap_or(child_natural);
                }
                return (minimum, natural.max(minimum), -1, -1);
            }
            // As tall as the tallest cell at the width it gets.
            let width = if for_size < 0 { self.measure(widget, gtk::Orientation::Horizontal, -1).1 } else { for_size };
            let widths = distribute_columns(width, &specs, spacing);
            let (mut minimum, mut natural) = (0, 0);
            for (index, child) in children.iter().enumerate() {
                let (child_minimum, child_natural, _, _) =
                    child.measure(gtk::Orientation::Vertical, widths.get(index).copied().unwrap_or(-1));
                minimum = minimum.max(child_minimum);
                natural = natural.max(child_natural);
            }
            (minimum, natural, -1, -1)
        }

        fn allocate(&self, widget: &gtk::Widget, width: i32, height: i32, baseline: i32) {
            let specs = self.specs();
            let spacing = self.spacing.get();
            let children = Self::children(widget);
            let widths = distribute_columns(width, &specs, spacing);
            let mut x = 0;
            for (index, child) in children.iter().enumerate() {
                let column = widths.get(index).copied().unwrap_or(0);
                let offset = gtk::gsk::Transform::new().translate(&gtk::graphene::Point::new(x as f32, 0.0));
                child.allocate(column, height, baseline, Some(offset));
                x += column + spacing;
            }
        }
    }
}

glib::wrapper! {
    /// Lays the children of a widget out as columns, one child to a column, by [`ColumnSpec`].
    pub struct ColumnLayout(ObjectSubclass<imp::ColumnLayout>) @extends gtk::LayoutManager;
}

impl ColumnLayout {
    /// A layout whose columns follow `specs`, which can be changed later (queue a resize of the
    /// widgets after that), with `spacing` pixels between them.
    pub(crate) fn new(specs: Rc<RefCell<Vec<ColumnSpec>>>, spacing: i32) -> Self {
        let layout: Self = glib::Object::new();
        layout.imp().specs.replace(Some(specs));
        layout.imp().spacing.set(spacing);
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The columns of the template list: name, description, paper size, last updated, actions.
    fn specs() -> Vec<ColumnSpec> {
        vec![
            ColumnSpec { min: 100, max: Some(300), weight: 0.6, shrink_rank: 2 },
            ColumnSpec { min: 0, max: None, weight: 0.0, shrink_rank: 0 },
            ColumnSpec { min: 80, max: Some(150), weight: 0.2, shrink_rank: 1 },
            ColumnSpec { min: 80, max: Some(120), weight: 0.2, shrink_rank: 1 },
            ColumnSpec::fixed(90),
        ]
    }

    const GAPS: i32 = 4 * 10;

    fn widths(available: i32) -> Vec<i32> {
        distribute_columns(available, &specs(), 10)
    }

    #[test]
    fn the_actions_column_always_has_the_width_it_needs() {
        for available in [100, 300, 500, 900, 2000] {
            assert_eq!(widths(available)[4], 90, "{available}");
        }
    }

    #[test]
    fn room_to_spare_goes_mostly_to_the_name_then_the_size_and_date() {
        // Minimums are 100 + 0 + 80 + 80 + 90, and the gaps 40. Ten more pixels to spare.
        let at_minimum = widths(100 + 80 + 80 + 90 + GAPS);
        assert_eq!(at_minimum, [100, 0, 80, 80, 90]);
        // A hundred more: 60 to the name, 20 to each of the others, and none to the description.
        let more = widths(100 + 80 + 80 + 90 + GAPS + 100);
        assert_eq!(more, [160, 0, 100, 100, 90]);
    }

    #[test]
    fn a_column_at_its_widest_passes_what_it_cannot_use_to_the_others() {
        // The date column stops at 120, so what it cannot use goes on to the name and the size.
        let wide = widths(100 + 80 + 80 + 90 + GAPS + 250);
        assert_eq!(wide[3], 120, "the date stops at its widest");
        assert!(wide[0] > 160 && wide[2] > 100);
        assert_eq!(wide[1], 0, "the description waits until the rest are at their widest");
    }

    #[test]
    fn the_description_only_grows_when_the_others_are_at_their_widest() {
        let all_at_most = 300 + 150 + 120 + 90 + GAPS;
        let at_most = widths(all_at_most);
        assert_eq!(at_most, [300, 0, 150, 120, 90]);
        let beyond = widths(all_at_most + 250);
        assert_eq!(beyond, [300, 250, 150, 120, 90]);
    }

    #[test]
    fn the_widths_fill_the_row() {
        for available in 330..1500 {
            let total: i32 = widths(available).iter().sum::<i32>() + GAPS;
            assert_eq!(total, available, "{available}");
        }
    }

    #[test]
    fn with_too_little_room_the_description_goes_first_then_the_size_and_date_then_the_name() {
        // At the minimums there is no description. Short of that, the size and date narrow together.
        let short = widths(100 + 80 + 80 + 90 + GAPS - 40);
        assert_eq!(short[1], 0);
        assert_eq!(short[2] + short[3], 120, "the size and date give up 40 between them");
        assert_eq!((short[0], short[4]), (100, 90), "the name and the actions keep their width");
        // With less room still the size and date are gone before the name is touched.
        let tiny = widths(100 + 90 + GAPS);
        assert_eq!((tiny[0], tiny[2], tiny[3], tiny[4]), (100, 0, 0, 90));
        // Only then does the name narrow, and the actions never do.
        let narrower = widths(60 + 90 + GAPS);
        assert_eq!((narrower[0], narrower[4]), (60, 90));
    }

    #[test]
    fn a_description_with_room_left_takes_all_of_it() {
        let specs = vec![ColumnSpec { min: 50, max: Some(60), weight: 1.0, shrink_rank: 1 }, ColumnSpec { min: 0, max: None, weight: 0.0, shrink_rank: 0 }];
        assert_eq!(distribute_columns(500, &specs, 10), [60, 430]);
    }
}
