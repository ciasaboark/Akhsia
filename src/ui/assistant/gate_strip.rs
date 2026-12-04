//! The open gates, as tags at the top of the chat whose background drains as their time runs out.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::cairo;
use relm4::gtk::glib;
use relm4::gtk::pango;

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
    widget: gtk::Overlay,
    name: gtk::Label,
    time: gtk::Label,
    back: gtk::DrawingArea,
    /// How much of its time is left, and whether that is little.
    left: Rc<Cell<(f64, bool)>>,
}

fn background(context: &cairo::Context, width: f64, height: f64, (left, soon): (f64, bool)) -> Result<(), cairo::Error> {
    let radius = height / 2.0;
    context.new_sub_path();
    context.arc(width - radius, radius, radius, -std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
    context.arc(radius, radius, radius, std::f64::consts::FRAC_PI_2, 3.0 * std::f64::consts::FRAC_PI_2);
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
    let name = gtk::Label::builder().ellipsize(pango::EllipsizeMode::Middle).max_width_chars(28).build();
    let time = gtk::Label::builder().css_classes(["numeric", "caption-heading"]).build();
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
    let widget = gtk::Overlay::new();
    widget.set_child(Some(&back));
    widget.add_overlay(&row);
    widget.set_measure_overlay(&row, true);
    Tag { id, widget, name, time, back, left }
}

#[derive(Clone)]
pub(super) struct GateStrip {
    pub(super) widget: gtk::FlowBox,
    tags: Rc<RefCell<Vec<Tag>>>,
    close: Rc<dyn Fn(u64)>,
}

impl GateStrip {
    pub(super) fn new(close: Rc<dyn Fn(u64)>) -> Self {
        let widget = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(4)
            .column_spacing(4)
            .row_spacing(4)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(8)
            .margin_end(8)
            .halign(gtk::Align::Start)
            .visible(false)
            .build();
        widget.update_property(&[gtk::accessible::Property::Label("Approvals being remembered")]);
        Self { widget, tags: Rc::default(), close }
    }

    /// Shows these gates. Tags that stay are kept, so that one can be closed while the time on it changes.
    pub(super) fn show(&self, gates: &[OpenGate]) {
        let mut tags = self.tags.borrow_mut();
        tags.retain(|tag| {
            let open = gates.iter().any(|gate| gate.id == tag.id);
            if !open && let Some(child) = tag.widget.parent() {
                self.widget.remove(&child);
            }
            open
        });
        for gate in gates {
            if !tags.iter().any(|tag| tag.id == gate.id) {
                let tag = tag(gate, &self.close);
                self.widget.insert(&tag.widget, -1);
                if let Some(child) = tag.widget.parent() {
                    child.set_focusable(false);
                }
                tags.push(tag);
            }
            let Some(tag) = tags.iter().find(|tag| tag.id == gate.id) else { continue };
            tag.name.set_label(&format!("{} · {}", gate.gate.title(), gate.names));
            tag.time.set_label(&clock(gate.remaining));
            tag.widget.set_tooltip_text(Some(&format!("{} without asking: {}", gate.gate.allows(), gate.subjects.join(", "))));
            tag.left.set((gate.remaining.as_secs_f64() / gate.gate.lasts().as_secs_f64(), gate.remaining <= SOON));
            tag.back.queue_draw();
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

    #[gtk::test]
    fn a_tag_is_shown_for_each_open_gate_and_closes_it() {
        adw::init().unwrap();
        let closed = Rc::new(RefCell::new(Vec::new()));
        let strip = GateStrip::new({
            let closed = closed.clone();
            Rc::new(move |id| closed.borrow_mut().push(id))
        });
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
        while glib::MainContext::default().iteration(false) {}
        assert_eq!(*closed.borrow(), [2]);
        strip.show(&[]);
        assert!(!strip.widget.is_visible() && strip.widget.first_child().is_none());
    }
}
