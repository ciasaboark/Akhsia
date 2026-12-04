//! What a saved preview shows of the data in a report.
//!
//! The preview that is saved in a report file travels with it, and file managers show it as the file's thumbnail, so
//! it can show things the owner would not want to hand out with the file. A preview is therefore drawn under a
//! [`RedactionPolicy`], which decides for each kind of content whether it is drawn as it is, as a placeholder, or not
//! at all. The redaction happens while the page is drawn: text that was drawn and then blurred is still in the pixels.
//!
//! The drawing code asks [`treatment`] about the content it is about to draw. When no policy is in force, which is
//! the case for everything but a preview, the answer is always [`Treatment::Show`], so printing, exporting and the
//! viewer are not affected.
//!
//! The policy is replaceable: [`SkeletonPolicy`] draws placeholder bars where the data would be, and a policy that
//! draws only the structure of a table is another implementation of the same trait.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::cairo;

/// A kind of content that a preview may hide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    /// The label of a table column.
    HeaderCell,
    /// A value in a table.
    BodyCell,
    /// A chart, whose shape shows the values it draws.
    Chart,
    /// An image placed on the page. It is not data of the report, but it may be anything.
    Picture,
}

/// What is drawn for a piece of content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Treatment {
    /// The content, as it is.
    Show,
    /// A placeholder of about the same size, which shows where the content is but not what it says.
    Skeleton,
    /// Nothing.
    Hide,
}

/// Decides how each kind of content is drawn in a preview.
pub(crate) trait RedactionPolicy {
    /// How `content` is drawn.
    fn treatment(&self, content: Content) -> Treatment;
}

/// Draws everything as it is.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ShowEverything;

impl RedactionPolicy for ShowEverything {
    fn treatment(&self, _: Content) -> Treatment {
        Treatment::Show
    }
}

/// Draws the data of a report as placeholder bars, like a page that is still loading.
///
/// The bars have the width that the text would have had, so the layout of the page is recognisable, and the columns
/// and the lengths of the values can be seen, but not the characters.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SkeletonPolicy {
    /// How the labels of the columns are drawn. They are data too: a column can be named after what it holds.
    pub(crate) headers: Treatment,
    /// How images placed on the page are drawn.
    pub(crate) pictures: Treatment,
}

impl Default for SkeletonPolicy {
    fn default() -> Self {
        Self { headers: Treatment::Skeleton, pictures: Treatment::Show }
    }
}

impl RedactionPolicy for SkeletonPolicy {
    fn treatment(&self, content: Content) -> Treatment {
        match content {
            Content::HeaderCell => self.headers,
            Content::Picture => self.pictures,
            Content::BodyCell | Content::Chart => Treatment::Skeleton,
        }
    }
}

thread_local! {
    /// The policy that the drawing on this thread is under, if any.
    static ACTIVE: RefCell<Option<Rc<dyn RedactionPolicy>>> = const { RefCell::new(None) };
}

/// Keeps a policy in force on this thread until it is dropped, and then puts back the one that was.
pub(crate) struct RedactionGuard {
    previous: Option<Rc<dyn RedactionPolicy>>,
}

impl Drop for RedactionGuard {
    fn drop(&mut self) {
        let previous = self.previous.take();
        ACTIVE.with(|active| *active.borrow_mut() = previous);
    }
}

/// Puts `policy` in force on this thread for what is drawn while the returned guard is held.
pub(crate) fn enter(policy: Rc<dyn RedactionPolicy>) -> RedactionGuard {
    let previous = ACTIVE.with(|active| active.borrow_mut().replace(policy));
    RedactionGuard { previous }
}

/// How `content` is to be drawn now: as it is unless a policy is in force that says otherwise.
pub(crate) fn treatment(content: Content) -> Treatment {
    ACTIVE.with(|active| active.borrow().as_ref().map_or(Treatment::Show, |policy| policy.treatment(content)))
}

/// Where the text of a cell is placed in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

/// A rectangle in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bar {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

/// The height of a bar, as a fraction of the height of a line of text.
const BAR_HEIGHT_OF_LINE: f64 = 0.5;
/// The narrowest bar, as a fraction of the height of a line of text, so that a short value is still seen.
const MIN_BAR_WIDTH_OF_LINE: f64 = 1.0;

/// The placeholder for text that is `text_width` wide and whose line is `line_height` high, in a cell at
/// (`x`, `y`) that is `width` by `height`. `None` when nothing is to be drawn.
pub(crate) fn skeleton_bar(x: f64, y: f64, width: f64, height: f64, text_width: f64, line_height: f64, align: Align) -> Option<Bar> {
    if !(width > 0.0 && height > 0.0 && text_width > 0.0 && line_height > 0.0) {
        return None;
    }
    let bar_width = text_width.max(line_height * MIN_BAR_WIDTH_OF_LINE).min(width);
    let bar_height = (line_height * BAR_HEIGHT_OF_LINE).min(height);
    let bar_x = match align {
        Align::Left => x,
        Align::Center => x + (width - bar_width) / 2.0,
        Align::Right => x + width - bar_width,
    };
    Some(Bar { x: bar_x, y: y + (height - bar_height) / 2.0, width: bar_width, height: bar_height })
}

/// The colour of a placeholder: a light grey that reads as text on a white page without competing with the layout.
const SKELETON_GREY: (f64, f64, f64) = (0.80, 0.82, 0.85);

/// Draws a placeholder bar with rounded ends.
pub(crate) fn draw_bar(cr: &cairo::Context, bar: Bar) {
    let radius = (bar.height / 2.0).min(bar.width / 2.0);
    let _ = cr.save();
    cr.set_source_rgb(SKELETON_GREY.0, SKELETON_GREY.1, SKELETON_GREY.2);
    cr.new_sub_path();
    cr.arc(bar.x + bar.width - radius, bar.y + radius, radius, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(bar.x + bar.width - radius, bar.y + bar.height - radius, radius, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(bar.x + radius, bar.y + bar.height - radius, radius, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(bar.x + radius, bar.y + radius, radius, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
    cr.close_path();
    let _ = cr.fill();
    let _ = cr.restore();
}

/// Draws a chart placeholder in a rectangle: bars of fixed heights, so that nothing of the data shows through.
pub(crate) fn draw_chart_skeleton(cr: &cairo::Context, x: f64, y: f64, width: f64, height: f64) {
    if !(width > 0.0 && height > 0.0) {
        return;
    }
    // The heights are the same for every chart, whatever it shows.
    const HEIGHTS: [f64; 7] = [0.45, 0.7, 0.55, 0.85, 0.6, 0.75, 0.5];
    let inset = width.min(height) * 0.08;
    let (area_x, area_y, area_width, area_height) = (x + inset, y + inset, (width - inset * 2.0).max(0.0), (height - inset * 2.0).max(0.0));
    let slot = area_width / HEIGHTS.len() as f64;
    for (index, fraction) in HEIGHTS.iter().enumerate() {
        let bar_height = area_height * fraction;
        let bar_width = slot * 0.6;
        draw_bar(
            cr,
            Bar {
                x: area_x + slot * index as f64 + (slot - bar_width) / 2.0,
                y: area_y + area_height - bar_height,
                width: bar_width,
                height: bar_height,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_shown_when_no_policy_is_in_force() {
        for content in [Content::HeaderCell, Content::BodyCell, Content::Chart] {
            assert_eq!(treatment(content), Treatment::Show);
        }
    }

    #[test]
    fn a_policy_is_in_force_only_while_its_guard_is_held() {
        {
            let _guard = enter(Rc::new(SkeletonPolicy::default()));
            assert_eq!(treatment(Content::BodyCell), Treatment::Skeleton);
        }
        assert_eq!(treatment(Content::BodyCell), Treatment::Show);
    }

    #[test]
    fn a_nested_policy_gives_way_to_the_one_before_it_again() {
        let _outer = enter(Rc::new(SkeletonPolicy::default()));
        {
            let _inner = enter(Rc::new(ShowEverything));
            assert_eq!(treatment(Content::Chart), Treatment::Show);
        }
        assert_eq!(treatment(Content::Chart), Treatment::Skeleton);
    }

    #[test]
    fn the_skeleton_policy_can_leave_the_headers_alone() {
        let policy = SkeletonPolicy { headers: Treatment::Show, ..SkeletonPolicy::default() };
        assert_eq!(policy.treatment(Content::HeaderCell), Treatment::Show);
        assert_eq!(policy.treatment(Content::BodyCell), Treatment::Skeleton);
        assert_eq!(policy.treatment(Content::Chart), Treatment::Skeleton);
    }

    #[test]
    fn a_bar_has_the_width_of_the_text_and_sits_where_the_text_would() {
        let left = skeleton_bar(10.0, 20.0, 100.0, 20.0, 40.0, 10.0, Align::Left).unwrap();
        assert_eq!((left.x, left.width), (10.0, 40.0));
        let right = skeleton_bar(10.0, 20.0, 100.0, 20.0, 40.0, 10.0, Align::Right).unwrap();
        assert_eq!((right.x, right.width), (70.0, 40.0));
        let center = skeleton_bar(10.0, 20.0, 100.0, 20.0, 40.0, 10.0, Align::Center).unwrap();
        assert_eq!((center.x, center.width), (40.0, 40.0));
        // Centred on the line, and thinner than the text is high.
        assert_eq!((left.y, left.height), (27.5, 5.0));
    }

    #[test]
    fn a_bar_never_leaves_its_cell() {
        let bar = skeleton_bar(0.0, 0.0, 30.0, 8.0, 500.0, 20.0, Align::Left).unwrap();
        assert_eq!(bar.width, 30.0);
        assert!(bar.height <= 8.0 && bar.y >= 0.0);
    }

    #[test]
    fn a_short_value_still_gets_a_bar_that_can_be_seen() {
        let bar = skeleton_bar(0.0, 0.0, 100.0, 20.0, 1.0, 10.0, Align::Left).unwrap();
        assert_eq!(bar.width, 10.0);
    }

    #[test]
    fn no_text_or_no_room_gets_no_bar() {
        assert_eq!(skeleton_bar(0.0, 0.0, 100.0, 20.0, 0.0, 10.0, Align::Left), None);
        assert_eq!(skeleton_bar(0.0, 0.0, 0.0, 20.0, 5.0, 10.0, Align::Left), None);
        assert_eq!(skeleton_bar(0.0, 0.0, 100.0, 0.0, 5.0, 10.0, Align::Left), None);
        assert_eq!(skeleton_bar(0.0, 0.0, 100.0, 20.0, f64::NAN, 10.0, Align::Left), None);
    }
}
