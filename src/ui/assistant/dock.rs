//! Where the chat sidebar sits: to the right of the main window's contents, opened from its title bar.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::glib;

use crate::assistant::service::AssistantService;
use crate::assistant::session::ChatSession;
use crate::assistant::toolbox::Toolbox;

/// The width the sidebar opens with.
pub(super) const OPEN_WIDTH: i32 = 480;

struct Dock {
    window: gtk::ApplicationWindow,
    paned: gtk::Paned,
    panel: RefCell<Option<gtk::Widget>>,
    session: RefCell<Option<ChatSession>>,
    /// How much wider the window was made to hold the sidebar.
    widened: Rc<Cell<i32>>,
}

impl Dock {
    /// The size of the window in the terms it is set in. Its allocated width and height leave out any border the
    /// toolkit draws, so setting those back would shrink the window a little each time.
    fn size(&self) -> (i32, i32) {
        match self.window.default_size() {
            (width, height) if width > 0 && height > 0 => (width, height),
            _ => (self.window.width(), self.window.height()),
        }
    }

    /// Whether the window can grow by `extra` and still fit on its screen.
    fn can_widen(&self, extra: i32) -> bool {
        if self.window.is_maximized() || self.window.is_fullscreen() {
            return false;
        }
        let Some(surface) = self.window.surface() else { return false };
        let screen = gtk::prelude::WidgetExt::display(&self.window).monitor_at_surface(&surface);
        screen.is_some_and(|screen| self.size().0 + extra <= screen.geometry().width())
    }

    /// Tells the conversation whether the user has it in front of them.
    fn tell_whether_shown(&self) {
        let shown = self.window.is_visible() && self.paned.end_child().is_some();
        let session = self.session.borrow().clone();
        if let Some(session) = session {
            session.set_shown(shown);
        }
    }

    fn open(&self) {
        let Some(panel) = self.panel.borrow().clone() else { return };
        if panel.parent().is_some() {
            return;
        }
        let (before, height) = self.size();
        let content = self.paned.width();
        let widen = self.can_widen(OPEN_WIDTH);
        self.paned.set_end_child(Some(&panel));
        self.tell_whether_shown();
        let wanted = if widen {
            self.window.set_default_size(before + OPEN_WIDTH, height);
            self.widened.set(OPEN_WIDTH);
            content + OPEN_WIDTH
        } else {
            self.widened.set(0);
            content
        };
        self.paned.set_position((wanted - OPEN_WIDTH).max(0));
        // The window takes a few frames to grow, and the divider is placed again once it has.
        let frames = Cell::new(0);
        self.paned.add_tick_callback(move |paned, _| {
            frames.set(frames.get() + 1);
            if paned.width() >= wanted - 4 || frames.get() > 30 {
                paned.set_position((paned.width() - OPEN_WIDTH).max(0));
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }

    fn close(&self) {
        if self.paned.end_child().is_none() {
            return;
        }
        // All that the sidebar takes, the handle beside it included.
        let width = self.paned.width() - self.paned.start_child().map_or(0, |content| content.width());
        // Before the panel goes, while it can still show what this does to the conversation.
        let session = self.session.borrow().clone();
        if let Some(session) = session {
            session.set_shown(false);
        }
        self.paned.set_end_child(None::<&gtk::Widget>);
        if self.widened.replace(0) > 0 && !self.window.is_maximized() && !self.window.is_fullscreen() {
            let (before, height) = self.size();
            self.window.set_default_size((before - width).max(600), height);
        }
    }
}

/// The button in the title bar is there to open the sidebar: while the assistant is enabled and the sidebar is closed.
fn show_toggle(toggle: &gtk::ToggleButton, enabled: bool) {
    toggle.set_visible(enabled && !toggle.is_active());
}

/// Puts the assistant beside `content`, and returns what the window should show. `widened` is kept at how much wider the window is for the sidebar.
pub(crate) fn attach(
    service: &AssistantService,
    toolbox: Rc<dyn Toolbox>,
    window: &gtk::ApplicationWindow,
    header: &gtk::HeaderBar,
    content: &impl IsA<gtk::Widget>,
    widened: Rc<Cell<i32>>,
    open_settings: Rc<dyn Fn()>,
) -> gtk::Widget {
    content.set_hexpand(true);
    let paned = gtk::Paned::builder()
        .orientation(gtk::Orientation::Horizontal)
        .start_child(content)
        .resize_start_child(true)
        .resize_end_child(false)
        .shrink_start_child(false)
        .shrink_end_child(false)
        .build();
    let toggle = gtk::ToggleButton::builder()
        .icon_name(crate::icons::AI_ICON_NAME)
        .tooltip_text("AI Assistant")
        .visible(false)
        .build();
    header.pack_end(&toggle);
    let dock = Rc::new(Dock { window: window.clone(), paned: paned.clone(), panel: RefCell::new(None), session: RefCell::new(None), widened });
    // A window that is put away, to the tray for one, takes the sidebar with it.
    window.connect_visible_notify({
        let dock = Rc::downgrade(&dock);
        move |_| {
            if let Some(dock) = dock.upgrade() {
                dock.tell_whether_shown();
            }
        }
    });
    toggle.connect_toggled({
        let (service, dock) = (service.clone(), dock.clone());
        move |toggle| {
            if !toggle.is_active() {
                dock.close();
                show_toggle(toggle, service.preferences().enabled);
                return;
            }
            // Nothing of the conversation exists until it is first opened.
            if dock.panel.borrow().is_none() {
                let session = ChatSession::new(service.clone(), toolbox.clone());
                let close: Rc<dyn Fn()> = {
                    let toggle = toggle.downgrade();
                    Rc::new(move || {
                        if let Some(toggle) = toggle.upgrade() {
                            toggle.set_active(false);
                        }
                    })
                };
                *dock.session.borrow_mut() = Some(session.clone());
                let panel = super::panel::build(session, close, open_settings.clone());
                *dock.panel.borrow_mut() = Some(panel);
            }
            dock.open();
            // While the sidebar is open, the icon is in its header instead.
            show_toggle(toggle, service.preferences().enabled);
        }
    });
    let follow: Rc<dyn Fn()> = {
        let (service, toggle) = (service.clone(), toggle.downgrade());
        Rc::new(move || {
            let (service, toggle) = (service.clone(), toggle.clone());
            glib::idle_add_local_once(move || {
                let Some(toggle) = toggle.upgrade() else { return };
                let enabled = service.preferences().enabled;
                if !enabled {
                    toggle.set_active(false);
                }
                show_toggle(&toggle, enabled);
            });
        })
    };
    service.listen(&follow);
    follow();
    paned.connect_destroy(move |_| {
        let _ = &follow;
    });
    paned.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::session::gate_tests::{Fixture, retitle};
    use akhsia_ai::scripted::Step;

    fn find<T: IsA<gtk::Widget>>(widget: &gtk::Widget, wanted: &dyn Fn(&T) -> bool) -> Option<T> {
        if let Some(found) = widget.downcast_ref::<T>().filter(|found| wanted(found)) {
            return Some(found.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if let Some(found) = find(&widget, wanted) {
                return Some(found);
            }
            child = widget.next_sibling();
        }
        None
    }

    fn settle() {
        while glib::MainContext::default().iteration(false) {}
    }

    #[gtk::test]
    fn the_icon_is_in_the_title_bar_only_while_the_sidebar_is_closed() {
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let window = gtk::ApplicationWindow::builder().build();
        let header = gtk::HeaderBar::new();
        window.set_titlebar(Some(&header));
        let service = fixture.session.service().clone();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let docked = attach(&service, fixture.toolbox(), &window, &header, &content, Rc::default(), Rc::new(|| {}));
        window.set_child(Some(&docked));
        window.present();
        settle();
        let toggle = find::<gtk::ToggleButton>(header.upcast_ref(), &|toggle| toggle.icon_name().is_some_and(|name| name == crate::icons::AI_ICON_NAME)).unwrap();
        assert!(gtk::IconTheme::for_display(&gtk::prelude::WidgetExt::display(&window)).has_icon(crate::icons::AI_ICON_NAME));
        let in_sidebar = || find::<gtk::Image>(docked.upcast_ref(), &|image| image.icon_name().is_some_and(|name| name == crate::icons::AI_ICON_NAME));
        assert!(toggle.get_visible() && in_sidebar().is_none());

        toggle.set_active(true);
        settle();
        assert!(!toggle.get_visible() && in_sidebar().is_some());

        let close = find::<gtk::Button>(docked.upcast_ref(), &|button| button.tooltip_text().is_some_and(|text| text == "Close")).unwrap();
        close.emit_clicked();
        settle();
        assert!(toggle.get_visible() && !toggle.is_active() && in_sidebar().is_none());

        // Switching the assistant off closes the sidebar and leaves no icon; on again brings back only the button.
        toggle.set_active(true);
        fixture.preferences(|preferences| preferences.enabled = false);
        settle();
        assert!(!toggle.get_visible() && in_sidebar().is_none());
        fixture.preferences(|preferences| preferences.enabled = true);
        settle();
        assert!(toggle.get_visible() && in_sidebar().is_none());
        window.destroy();
    }

    #[gtk::test]
    fn closing_the_sidebar_or_hiding_the_window_cancels_the_turn() {
        adw::init().unwrap();
        crate::icons::register();
        // A cancelled turn asks the model for nothing more.
        let steps = vec![Step::calls(&[retitle(1, "A")]), Step::calls(&[retitle(1, "B")])];
        let fixture = Fixture::scripted(glib::MainContext::default(), steps);
        let window = gtk::ApplicationWindow::builder().default_width(900).default_height(700).build();
        let header = gtk::HeaderBar::new();
        window.set_titlebar(Some(&header));
        let service = fixture.session.service().clone();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let docked = attach(&service, fixture.toolbox(), &window, &header, &content, Rc::default(), Rc::new(|| {}));
        window.set_child(Some(&docked));
        window.present();
        settle();
        let toggle = find::<gtk::ToggleButton>(header.upcast_ref(), &|toggle| toggle.icon_name().is_some_and(|name| name == crate::icons::AI_ICON_NAME)).unwrap();
        let button = |wanted: &str| {
            find::<gtk::Button>(docked.upcast_ref(), &|button| button.label().is_some_and(|label| label == wanted) || button.tooltip_text().is_some_and(|text| text == wanted))
        };
        let wait = |done: &dyn Fn() -> bool| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while !done() {
                assert!(std::time::Instant::now() < deadline, "the chat did not get there");
                if !glib::MainContext::default().iteration(false) {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            }
        };
        toggle.set_active(true);
        settle();
        let ask = || {
            let input = find::<gtk::TextView>(docked.upcast_ref(), &|_| true).unwrap();
            input.buffer().set_text("Rename it");
            button("Send").unwrap().emit_clicked();
            wait(&|| button("Allow Report Edit").is_some_and(|button| button.is_sensitive()));
        };
        ask();
        let allow = button("Allow Report Edit").unwrap();
        button("Close").unwrap().emit_clicked();
        // A click on the card that is gone does nothing.
        allow.emit_clicked();
        settle();
        toggle.set_active(true);
        wait(&|| button("Send").is_some());
        assert_eq!(fixture.title(1), "Sales");

        ask();
        let allow = button("Allow Report Edit").unwrap();
        window.set_visible(false);
        allow.emit_clicked();
        window.set_visible(true);
        settle();
        assert_eq!(fixture.title(1), "Sales");
        window.destroy();
    }
}
