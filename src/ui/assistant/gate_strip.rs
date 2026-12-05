//! The open gates: a block between the header of the sidebar and the chat, with a tag for each, whose background drains
//! as its time runs out.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::cairo;
use relm4::gtk::glib;
use relm4::gtk::pango;

use super::tag_flow::TagFlow;
use crate::assistant::session::OpenGate;

/// A gate with less than this left is shown as about to close.
const SOON: Duration = Duration::from_secs(30);

/// Time left as minutes and seconds, counting a started second as a whole one.
fn clock(remaining: Duration) -> String {
    let seconds = remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

struct Tag {
    id: u64,
    widget: gtk::Grid,
    name: gtk::Label,
    time: gtk::Label,
    back: gtk::DrawingArea,
    /// How much of its time is left, and whether that is little.
    left: Rc<Cell<(f64, bool)>>,
}

fn background(context: &cairo::Context, width: f64, height: f64, (left, soon): (f64, bool)) -> Result<(), cairo::Error> {
    // A tag that has wrapped its text keeps corners of the usual size.
    let radius = (height / 2.0).min(16.0);
    context.new_sub_path();
    let quarter = std::f64::consts::FRAC_PI_2;
    context.arc(width - radius, radius, radius, -quarter, 0.0);
    context.arc(width - radius, height - radius, radius, 0.0, quarter);
    context.arc(radius, height - radius, radius, quarter, 2.0 * quarter);
    context.arc(radius, radius, radius, 2.0 * quarter, 3.0 * quarter);
    context.close_path();
    context.clip();
    let (r, g, b) = if soon { (1.0, 0.6, 0.0) } else { (0.15, 0.49, 0.88) };
    context.set_source_rgba(r, g, b, 0.14);
    context.paint()?;
    context.set_source_rgba(r, g, b, 0.3);
    context.rectangle(0.0, 0.0, width * left.clamp(0.0, 1.0), height);
    context.fill()
}

fn tag(gate: &OpenGate, close: &Rc<dyn Fn(u64)>) -> Tag {
    let left = Rc::new(Cell::new((1.0, false)));
    let back = gtk::DrawingArea::new();
    back.set_draw_func({
        let left = left.clone();
        move |_, context, width, height| {
            if background(context, f64::from(width), f64::from(height), left.get()).is_err() {
                log::debug!("A tag of an open gate could not be drawn.");
            }
        }
    });
    // Never cut short: what is allowed has to be readable in full.
    let name = gtk::Label::builder().wrap(true).wrap_mode(pango::WrapMode::WordChar).xalign(0.0).hexpand(true).build();
    // As wide at 9:59 as at 10:00, so that the layout does not change as time passes.
    let time = gtk::Label::builder().width_chars(5).xalign(1.0).css_classes(["numeric", "caption-heading"]).build();
    let shut = gtk::Button::builder().icon_name("window-close-symbolic").css_classes(["flat", "circular", "ai-gate-close"]).build();
    let spoken = format!("Stop allowing {}", gate.gate.title());
    shut.set_tooltip_text(Some(&spoken));
    shut.update_property(&[gtk::accessible::Property::Label(&spoken)]);
    let (close, id) = (close.clone(), gate.id);
    shut.connect_clicked(move |_| {
        let close = close.clone();
        // After the button has finished with the click, as closing takes it away.
        glib::idle_add_local_once(move || close(id));
    });
    let row = gtk::Box::builder().spacing(6).css_classes(["ai-gate"]).build();
    row.append(&name);
    row.append(&time);
    row.append(&shut);
    // The text over the background, in one cell: the cell is as tall as the text needs at the width it gets, which an
    // overlay does not manage for text that wraps.
    back.set_hexpand(true);
    let widget = gtk::Grid::new();
    widget.attach(&back, 0, 0, 1, 1);
    widget.attach(&row, 0, 0, 1, 1);
    Tag { id, widget, name, time, back, left }
}

#[derive(Clone)]
pub(super) struct GateStrip {
    pub(super) widget: gtk::Box,
    flow: TagFlow,
    tags: Rc<RefCell<Vec<Tag>>>,
    close: Rc<dyn Fn(u64)>,
}

impl GateStrip {
    pub(super) fn new(close: Rc<dyn Fn(u64)>, revoke_all: Rc<dyn Fn()>) -> Self {
        let title = gtk::Label::builder().label("Permissions").xalign(0.0).hexpand(true).css_classes(["heading"]).build();
        let revoke = gtk::Button::builder().label("Revoke All").css_classes(["flat", "ai-link"]).build();
        revoke.connect_clicked(move |_| {
            let revoke_all = revoke_all.clone();
            glib::idle_add_local_once(move || revoke_all());
        });
        let heading = gtk::Box::builder().spacing(6).build();
        heading.append(&title);
        heading.append(&revoke);
        let flow = TagFlow::new();
        flow.update_property(&[gtk::accessible::Property::Label("Approvals being remembered")]);
        let inside = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_top(6).margin_bottom(8).margin_start(8).margin_end(8).build();
        inside.append(&heading);
        inside.append(&flow);
        // Set apart from the conversation, which scrolls below it.
        let widget = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["ai-permissions"]).visible(false).build();
        widget.append(&inside);
        widget.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        Self { widget, flow, tags: Rc::default(), close }
    }

    /// Shows these gates. Tags that stay are kept, so that one can be closed while the time on it changes.
    pub(super) fn show(&self, gates: &[OpenGate]) {
        let mut tags = self.tags.borrow_mut();
        tags.retain(|tag| {
            let open = gates.iter().any(|gate| gate.id == tag.id);
            if !open {
                self.flow.remove(tag.id);
            }
            open
        });
        for gate in gates {
            let added = !tags.iter().any(|tag| tag.id == gate.id);
            if added {
                tags.push(tag(gate, &self.close));
            }
            let Some(tag) = tags.iter().find(|tag| tag.id == gate.id) else { continue };
            tag.name.set_label(&format!("{} · {}", gate.gate.title(), gate.names));
            tag.time.set_label(&clock(gate.remaining));
            tag.widget.set_tooltip_text(Some(&format!("{} without asking: {}", gate.gate.allows(), gate.subjects.join(", "))));
            tag.left.set((gate.remaining.as_secs_f64() / gate.gate.lasts().as_secs_f64(), gate.remaining <= SOON));
            tag.back.queue_draw();
            // Placed once its text is there to be measured.
            if added {
                self.flow.add(tag.id, &tag.widget);
            }
        }
        self.widget.set_visible(!tags.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::gates::Gate;

    fn open(id: u64, seconds: u64) -> OpenGate {
        OpenGate { id, gate: Gate::PageLayout, names: "Sales".into(), subjects: vec!["Sales".into()], remaining: Duration::from_secs(seconds) }
    }

    #[test]
    fn time_is_shown_in_minutes_and_seconds() {
        assert_eq!(clock(Duration::from_secs(600)), "10:00");
        assert_eq!(clock(Duration::from_millis(61_200)), "1:02");
        assert_eq!(clock(Duration::from_millis(1)), "0:01");
    }

    fn settle() {
        let until = std::time::Instant::now() + Duration::from_millis(500);
        while std::time::Instant::now() < until {
            if !glib::MainContext::default().iteration(false) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    #[gtk::test]
    fn a_tag_is_shown_for_each_open_gate_and_closes_it() {
        adw::init().unwrap();
        let closed = Rc::new(RefCell::new(Vec::new()));
        let revoked = Rc::new(Cell::new(0));
        let strip = GateStrip::new(
            {
                let closed = closed.clone();
                Rc::new(move |id| closed.borrow_mut().push(id))
            },
            {
                let revoked = revoked.clone();
                Rc::new(move || revoked.set(revoked.get() + 1))
            },
        );
        strip.show(&[]);
        assert!(!strip.widget.is_visible());
        strip.show(&[open(1, 600), open(2, 20)]);
        assert!(strip.widget.is_visible());
        assert_eq!(strip.tags.borrow().iter().map(|tag| (tag.time.label().to_string(), tag.left.get().1)).collect::<Vec<_>>(), [("10:00".to_owned(), false), ("0:20".to_owned(), true)]);
        let kept = strip.tags.borrow()[1].widget.clone();
        strip.show(&[open(2, 19)]);
        assert_eq!(strip.tags.borrow().len(), 1);
        assert_eq!(strip.tags.borrow()[0].widget, kept);
        let row = kept.last_child().unwrap();
        row.last_child().and_downcast::<gtk::Button>().unwrap().emit_clicked();
        let revoke = strip.widget.first_child().unwrap().first_child().unwrap().last_child().and_downcast::<gtk::Button>().unwrap();
        assert_eq!(revoke.label().unwrap(), "Revoke All");
        revoke.emit_clicked();
        while glib::MainContext::default().iteration(false) {}
        assert_eq!((closed.borrow().clone(), revoked.get()), (vec![2], 1));
        strip.show(&[]);
        assert!(!strip.widget.is_visible() && strip.flow.first_child().is_none());
    }

    #[gtk::test]
    fn the_tags_are_shown_in_full_in_rows_that_follow_the_width() {
        adw::init().unwrap();
        super::super::style::install();
        let strip = GateStrip::new(Rc::new(|_| {}), Rc::new(|| {}));
        let long = "A report with a name that goes on and on, much further than one line of the sidebar could ever hold";
        let named = |id, name: &str| OpenGate { names: name.into(), ..open(id, 600) };
        strip.show(&[named(1, "Sales"), named(2, "Stock"), named(3, long)]);
        // A chat that wants all the room there is.
        let chat = gtk::ScrolledWindow::builder().vexpand(true).build();
        chat.set_child(Some(&gtk::Box::builder().height_request(4000).build()));
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&strip.widget);
        column.append(&chat);
        let window = gtk::Window::new();
        window.set_child(Some(&column));
        let places = |width: i32| {
            window.set_default_size(width, 500);
            settle();
            strip.tags.borrow().iter().map(|tag| tag.widget.compute_bounds(&strip.flow).unwrap()).collect::<Vec<_>>()
        };
        window.present();
        let narrow = places(super::super::dock::OPEN_WIDTH);
        let full = strip.flow.width() as f32;
        assert!(narrow.iter().all(|place| place.x() == 0.0 && (place.width() - full).abs() < 1.0), "{narrow:?}");
        assert!(narrow[0].y() < narrow[1].y() && narrow[1].y() < narrow[2].y());
        assert!(narrow[2].height() > narrow[0].height(), "the long name wraps");
        assert!(strip.tags.borrow().iter().all(|tag| !tag.name.layout().is_ellipsized()));
        let text_in_place = || {
            for tag in strip.tags.borrow().iter() {
                for part in [tag.name.upcast_ref::<gtk::Widget>(), tag.time.upcast_ref(), tag.back.upcast_ref()] {
                    let bounds = part.compute_bounds(&tag.widget).unwrap();
                    assert!(bounds.y() >= -0.5 && bounds.y() + bounds.height() <= tag.widget.height() as f32 + 0.5, "{}: {bounds:?} in {}", tag.name.label(), tag.widget.height());
                }
                assert!(tag.widget.height() < 120, "{}", tag.widget.height());
                assert_eq!(tag.back.height(), tag.widget.height());
            }
        };
        text_in_place();
        let wide = places(900);
        assert!(wide[0].y() == wide[1].y() && wide[1].x() > wide[0].x(), "two short ones side by side: {wide:?}");
        assert!(wide[2].y() > wide[0].y());
        text_in_place();
        // Time passing and one of them leaving move nothing to another row.
        let before = wide[2].y();
        strip.show(&[named(2, "Stock"), named(3, long)]);
        settle();
        let after: Vec<_> = strip.tags.borrow().iter().map(|tag| tag.widget.compute_bounds(&strip.flow).unwrap()).collect();
        assert!(after[0].y() == 0.0 && after[1].y() == before, "{after:?}");
        window.close();
    }

    #[gtk::test]
    fn many_tags_are_all_shown_whatever_else_wants_the_room() {
        adw::init().unwrap();
        let strip = GateStrip::new(Rc::new(|_| {}), Rc::new(|| {}));
        strip.show(&(1..=8).map(|id| open(id, 600)).collect::<Vec<_>>());
        let chat = gtk::ScrolledWindow::builder().vexpand(true).build();
        chat.set_child(Some(&gtk::Box::builder().height_request(4000).build()));
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&strip.widget);
        column.append(&chat);
        let window = gtk::Window::new();
        window.set_child(Some(&column));
        window.set_default_size(super::super::dock::OPEN_WIDTH, 200);
        window.present();
        settle();
        let needed = strip.widget.measure(gtk::Orientation::Vertical, strip.widget.width()).0;
        assert!(strip.widget.height() >= needed && needed > 200, "{} of {needed}", strip.widget.height());
        window.close();
    }
}
