//! The veil over the chat while files are dragged over it: a blurred copy of the chat behind it, under a white wash
//! that turns pink when the message is full. GTK's stylesheet has no blur, so the wash is drawn in code. The veil
//! fades in and out.

use std::cell::{Cell, RefCell};

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::gtk::subclass::prelude::*;
use relm4::gtk::{gdk, glib, graphene};

/// How far the chat behind the veil is blurred.
const BLUR_RADIUS: f64 = 14.0;
/// The white wash over the blurred chat.
const WASH: f32 = 0.55;
/// The pink wash over a full message, on top of the white one.
const FULL_WASH: (f32, f32, f32, f32) = (246.0 / 255.0, 97.0 / 255.0, 81.0 / 255.0, 0.35);
/// How long the veil takes to fade in or out.
const FADE_MS: u32 = 250;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct DropVeil {
        pub(super) source: RefCell<Option<gdk::Paintable>>,
        pub(super) revealed: Cell<bool>,
        pub(super) fade: RefCell<Option<adw::TimedAnimation>>,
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
    /// A box over the chat that shows a blurred copy of the chat behind it, under a white wash, with `content` in its middle.
    pub struct DropVeil(ObjectSubclass<imp::DropVeil>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Orientable, gtk::Buildable, gtk::ConstraintTarget, gtk::Accessible;
}

impl DropVeil {
    /// A veil that shows `source` blurred, with `content` centred in it. It starts hidden.
    pub fn new(source: &impl IsA<gtk::Widget>, content: &impl IsA<gtk::Widget>) -> Self {
        let veil: Self = glib::Object::new();
        veil.set_orientation(gtk::Orientation::Vertical);
        veil.set_halign(gtk::Align::Fill);
        veil.set_valign(gtk::Align::Fill);
        veil.append(content);
        *veil.imp().source.borrow_mut() = Some(gtk::WidgetPaintable::new(Some(source)).upcast());
        veil.set_opacity(0.0);
        veil.set_visible(false);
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

    /// Fades the veil in, unless it is already shown.
    pub fn reveal(&self) {
        if self.imp().revealed.replace(true) {
            return;
        }
        self.set_visible(true);
        self.fade(self.opacity(), 1.0, false);
    }

    /// Fades the veil out, and hides it at the end, unless it is already hidden.
    pub fn conceal(&self) {
        if !self.imp().revealed.replace(false) {
            return;
        }
        self.fade(self.opacity(), 0.0, true);
    }

    fn fade(&self, from: f64, to: f64, hide_at_end: bool) {
        if let Some(running) = self.imp().fade.take() {
            running.pause();
        }
        let target = adw::CallbackAnimationTarget::new({
            let veil = self.clone();
            move |value| veil.set_opacity(value)
        });
        let animation = adw::TimedAnimation::new(self, from, to, FADE_MS, target);
        if hide_at_end {
            let veil = self.clone();
            animation.connect_done(move |_| {
                if !veil.imp().revealed.get() {
                    veil.set_visible(false);
                }
            });
        }
        animation.play();
        *self.imp().fade.borrow_mut() = Some(animation);
    }

    fn imp(&self) -> &imp::DropVeil {
        imp::DropVeil::from_obj(self)
    }
}
