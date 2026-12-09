//! The veil over the chat while files are dragged over it: a blurred copy of the chat behind it, under a white wash
//! that turns pink when the message is full. GTK's stylesheet has no blur, so the wash is drawn in code.

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::gtk::subclass::prelude::*;
use relm4::gtk::{gdk, glib, graphene};
use std::cell::RefCell;

/// How far the chat behind the veil is blurred.
const BLUR_RADIUS: f64 = 14.0;
/// The white wash over the blurred chat.
const WASH: f32 = 0.65;
/// The pink wash over a full message, on top of the white one.
const FULL_WASH: (f32, f32, f32, f32) = (246.0 / 255.0, 97.0 / 255.0, 81.0 / 255.0, 0.35);

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct DropVeil {
        pub(super) source: RefCell<Option<gdk::Paintable>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DropVeil {
        const NAME: &'static str = "AkhAssistantDropVeil";
        type Type = super::DropVeil;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for DropVeil {}

    impl WidgetImpl for DropVeil {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let (width, height) = (widget.width() as f32, widget.height() as f32);
            if width > 0.0 && height > 0.0 {
                let bounds = graphene::Rect::new(0.0, 0.0, width, height);
                if let Some(source) = self.source.borrow().as_ref() {
                    snapshot.push_blur(BLUR_RADIUS);
                    source.snapshot(snapshot, width as f64, height as f64);
                    snapshot.pop();
                }
                snapshot.append_color(&gdk::RGBA::new(1.0, 1.0, 1.0, WASH), &bounds);
                if widget.has_css_class("ai-drop-full") {
                    let (red, green, blue, alpha) = FULL_WASH;
                    snapshot.append_color(&gdk::RGBA::new(red, green, blue, alpha), &bounds);
                }
            }
            // The border and the text are drawn by the children and the stylesheet, over the wash.
            self.parent_snapshot(snapshot);
        }
    }

    impl BoxImpl for DropVeil {}
}

glib::wrapper! {
    /// A box over the chat that shows a blurred copy of the chat behind it, under a white wash.
    pub struct DropVeil(ObjectSubclass<imp::DropVeil>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Orientable, gtk::Buildable, gtk::ConstraintTarget, gtk::Accessible;
}

impl DropVeil {
    /// A veil that shows `source` blurred, with `text` in its middle.
    pub fn new(source: &impl IsA<gtk::Widget>, text: &gtk::Label) -> Self {
        let veil: Self = glib::Object::new();
        veil.set_orientation(gtk::Orientation::Vertical);
        veil.set_halign(gtk::Align::Fill);
        veil.set_valign(gtk::Align::Fill);
        text.set_halign(gtk::Align::Center);
        text.set_valign(gtk::Align::Center);
        veil.append(text);
        *veil.imp().source.borrow_mut() = Some(gtk::WidgetPaintable::new(Some(source)).upcast());
        veil
    }

    /// Turns the pink wash on or off, for a message that has no room for more images.
    pub fn set_full(&self, full: bool) {
        if full {
            self.add_css_class("ai-drop-full");
        } else {
            self.remove_css_class("ai-drop-full");
        }
    }

    fn imp(&self) -> &imp::DropVeil {
        imp::DropVeil::from_obj(self)
    }
}
