//! Lays the tags of open permissions out in rows, each tag stretched to share its row, without ever cutting a tag's
//! text. Tags come and go on their own, so a layout is kept: at the same width a tag stays in its row. Only a change
//! of width packs them anew.

use std::cell::RefCell;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*};

/// The narrowest a tag is made while another could stand beside it. Two of these do not fit in the sidebar at the
/// width it opens with, where every tag therefore has a row of its own.
pub(super) const MIN_TAG: i32 = 250;

const GAP: i32 = 6;

/// A tag to be placed, and the width it needs to show its text on one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Need {
    pub(super) id: u64,
    pub(super) width: i32,
}

/// Which tags are in which row, for the width they were arranged for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Packing {
    width: i32,
    rows: Vec<Vec<u64>>,
}

fn needed(row: &[u64], needs: &[Need]) -> i32 {
    let widths: i32 = row.iter().filter_map(|id| needs.iter().find(|need| need.id == *id)).map(|need| need.width.max(MIN_TAG)).sum();
    widths + GAP * (row.len() as i32 - 1).max(0)
}

fn fits_beside(row: &[u64], id: u64, width: i32, needs: &[Need]) -> bool {
    let mut longer = row.to_vec();
    longer.push(id);
    needed(&longer, needs) <= width
}

impl Packing {
    /// The layout for these tags at this width, starting from the one there is.
    pub(super) fn arranged(&self, needs: &[Need], width: i32) -> Self {
        let there = |id: &u64| needs.iter().any(|need| need.id == *id);
        let mut rows = self.rows.clone();
        for row in &mut rows {
            row.retain(there);
        }
        rows.retain(|row| !row.is_empty());
        if width != self.width {
            // In the order they are seen in, so that a tag moves no further than it has to.
            let mut packed: Vec<Vec<u64>> = Vec::new();
            for id in rows.into_iter().flatten() {
                match packed.last_mut() {
                    Some(row) if fits_beside(row, id, width, needs) => row.push(id),
                    _ => packed.push(vec![id]),
                }
            }
            rows = packed;
        } else {
            // A text may have grown: what no longer fits starts a row of its own, just below.
            let mut index = 0;
            while index < rows.len() {
                let mut over = Vec::new();
                while rows[index].len() > 1 && needed(&rows[index], needs) > width {
                    over.extend(rows[index].pop());
                }
                if !over.is_empty() {
                    over.reverse();
                    rows.insert(index + 1, over);
                }
                index += 1;
            }
        }
        // New tags take the first room there is, so that no other tag changes rows.
        for need in needs {
            if rows.iter().any(|row| row.contains(&need.id)) {
                continue;
            }
            match rows.iter_mut().find(|row| fits_beside(row, need.id, width, needs)) {
                Some(row) => row.push(need.id),
                None => rows.push(vec![need.id]),
            }
        }
        Self { width, rows }
    }

    /// The tags of each row with their widths, which fill the row.
    pub(super) fn widths(&self, needs: &[Need]) -> Vec<Vec<(u64, i32)>> {
        self.rows
            .iter()
            .map(|row| {
                let count = row.len() as i32;
                if count == 1 {
                    return vec![(row[0], self.width)];
                }
                // What is to spare is shared alike.
                let spare = (self.width - needed(row, needs)).max(0);
                row.iter()
                    .enumerate()
                    .map(|(index, id)| {
                        let own = needs.iter().find(|need| need.id == *id).map_or(MIN_TAG, |need| need.width.max(MIN_TAG));
                        (*id, own + spare / count + i32::from((index as i32) < spare % count))
                    })
                    .collect()
            })
            .collect()
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct TagFlow {
        pub(super) tags: RefCell<Vec<(u64, gtk::Widget)>>,
        pub(super) packing: RefCell<Packing>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TagFlow {
        const NAME: &'static str = "AkhAssistantTagFlow";
        type Type = super::TagFlow;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for TagFlow {
        fn dispose(&self) {
            for (_, tag) in self.tags.borrow_mut().drain(..) {
                tag.unparent();
            }
        }
    }

    impl TagFlow {
        fn needs(&self) -> Vec<Need> {
            self.tags.borrow().iter().map(|(id, tag)| Need { id: *id, width: tag.measure(gtk::Orientation::Horizontal, -1).1 }).collect()
        }

        /// Where every tag goes at `width`, as its place and size, and the height of the whole.
        fn places(&self, width: i32) -> (Packing, Vec<(gtk::Widget, gtk::Allocation)>, i32) {
            let needs = self.needs();
            let packing = self.packing.borrow().arranged(&needs, width);
            let tags = self.tags.borrow();
            let mut places = Vec::new();
            let mut top = 0;
            for row in packing.widths(&needs) {
                let row: Vec<(&gtk::Widget, i32)> =
                    row.into_iter().filter_map(|(id, width)| tags.iter().find(|(of, _)| *of == id).map(|(_, tag)| (tag, width))).collect();
                let height = row.iter().map(|(tag, width)| tag.measure(gtk::Orientation::Vertical, *width).1).max().unwrap_or(0);
                let mut left = 0;
                for (tag, width) in row {
                    places.push((tag.clone(), gtk::Allocation::new(left, top, width, height)));
                    left += width + GAP;
                }
                top += height + GAP;
            }
            (packing, places, (top - GAP).max(0))
        }
    }

    impl WidgetImpl for TagFlow {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let narrowest = self.tags.borrow().iter().map(|(_, tag)| tag.measure(gtk::Orientation::Horizontal, -1).0).max().unwrap_or(0);
            if orientation == gtk::Orientation::Horizontal {
                // No wider than it has to be: the tags fit the sidebar, not the other way round.
                return (narrowest, narrowest, -1, -1);
            }
            let (_, _, height) = self.places(if for_size < 0 { narrowest.max(MIN_TAG) } else { for_size });
            // All of it, always: the permissions are never squeezed.
            (height, height, -1, -1)
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let (packing, places, _) = self.places(width);
            *self.packing.borrow_mut() = packing;
            for (tag, place) in places {
                tag.size_allocate(&place, -1);
            }
        }
    }
}

glib::wrapper! {
    pub struct TagFlow(ObjectSubclass<imp::TagFlow>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl TagFlow {
    pub(super) fn new() -> Self {
        glib::Object::new()
    }

    pub(super) fn add(&self, id: u64, tag: &impl IsA<gtk::Widget>) {
        let tag = tag.clone().upcast::<gtk::Widget>();
        tag.set_parent(self);
        self.imp().tags.borrow_mut().push((id, tag));
        self.queue_resize();
    }

    pub(super) fn remove(&self, id: u64) {
        let removed: Vec<gtk::Widget> = {
            let mut tags = self.imp().tags.borrow_mut();
            let removed = tags.iter().filter(|(of, _)| *of == id).map(|(_, tag)| tag.clone()).collect();
            tags.retain(|(of, _)| *of != id);
            removed
        };
        for tag in removed {
            tag.unparent();
        }
        self.queue_resize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needs(tags: &[(u64, i32)]) -> Vec<Need> {
        tags.iter().map(|(id, width)| Need { id: *id, width: *width }).collect()
    }

    fn rows(packing: &Packing) -> Vec<Vec<u64>> {
        packing.rows.clone()
    }

    /// The width of the tags in the sidebar as it opens.
    const OPEN: i32 = super::super::dock::OPEN_WIDTH - 2 * 8;

    #[test]
    fn each_tag_has_a_row_of_its_own_in_the_sidebar_as_it_opens() {
        let tags = needs(&[(1, 80), (2, 90), (3, 400), (4, 900)]);
        let packing = Packing::default().arranged(&tags, OPEN);
        assert_eq!(rows(&packing), [[1], [2], [3], [4]]);
        assert!(packing.widths(&tags).iter().all(|row| row[0].1 == OPEN));
    }

    #[test]
    fn a_wider_sidebar_puts_side_by_side_only_what_shows_all_its_text() {
        let tags = needs(&[(1, 100), (2, 120), (3, 520), (4, 300), (5, 100)]);
        let packing = Packing::default().arranged(&tags, 800);
        // The last one still finds room in the first row.
        assert_eq!(rows(&packing), [vec![1, 2, 5], vec![3], vec![4]]);
        for row in packing.widths(&tags) {
            assert_eq!(row.iter().map(|(_, width)| width).sum::<i32>() + GAP * (row.len() as i32 - 1), 800, "{row:?}");
            for (id, width) in &row {
                assert!(*width >= tags.iter().find(|need| need.id == *id).unwrap().width, "{row:?}");
            }
        }
        // Three where three fit.
        assert_eq!(rows(&Packing::default().arranged(&needs(&[(1, 10), (2, 10), (3, 10)]), 780)), [[1, 2, 3]]);
    }

    #[test]
    fn tags_do_not_change_rows_when_others_come_and_go() {
        let all = [(1, 300), (2, 300), (3, 300), (4, 300), (5, 300)];
        let packing = Packing::default().arranged(&needs(&all), 620);
        assert_eq!(rows(&packing), [vec![1, 2], vec![3, 4], vec![5]]);
        // The first leaves: nothing is pulled up into its place.
        let without = needs(&all[1..]);
        let packing = packing.arranged(&without, 620);
        assert_eq!(rows(&packing), [vec![2], vec![3, 4], vec![5]]);
        // A new one fills the room that was left.
        let mut more = without.clone();
        more.push(Need { id: 6, width: 280 });
        let packing = packing.arranged(&more, 620);
        assert_eq!(rows(&packing), [vec![2, 6], vec![3, 4], vec![5]]);
        // A row that is emptied goes, and the others keep what they hold.
        let fewer: Vec<Need> = more.iter().copied().filter(|need| need.id != 3 && need.id != 4).collect();
        assert_eq!(rows(&packing.arranged(&fewer, 620)), [vec![2, 6], vec![5]]);
        // Nothing changes at all when nothing comes or goes.
        assert_eq!(packing.arranged(&more, 620), packing);
    }

    #[test]
    fn a_grown_text_moves_only_what_no_longer_fits() {
        let packing = Packing::default().arranged(&needs(&[(1, 300), (2, 300), (3, 300), (4, 300)]), 620);
        let grown = needs(&[(1, 500), (2, 300), (3, 300), (4, 300)]);
        assert_eq!(rows(&packing.arranged(&grown, 620)), [vec![1], vec![2], vec![3, 4]]);
    }

    #[test]
    fn a_change_of_width_packs_anew_and_going_back_gives_the_same() {
        let tags = needs(&[(1, 300), (2, 300), (3, 300)]);
        let wide = Packing::default().arranged(&tags, 940);
        assert_eq!(rows(&wide), [[1, 2, 3]]);
        let narrow = wide.arranged(&tags, OPEN);
        assert_eq!(rows(&narrow), [[1], [2], [3]]);
        assert_eq!(narrow.arranged(&tags, 940), wide);
    }
}
