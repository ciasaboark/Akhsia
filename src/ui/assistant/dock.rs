//! Where the AI assistant panel sits: beside the contents of the main window, or in a window of its own.
//!
//! The title bar button opens the panel where it was last shown. A docked panel can be detached into its own window,
//! and a detached one can be attached back to the main window while that window is visible. Where it was last shown is
//! remembered in the preferences, so that the button opens it the same way after a restart.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::glib;

use crate::app_settings::AssistantPlacement;
use crate::assistant::service::AssistantService;
use crate::assistant::session::ChatSession;
use crate::assistant::toolbox::Toolbox;

/// The width the docked panel opens with.
pub(super) const OPEN_WIDTH: i32 = 480;
/// The size the panel's own window opens with.
const DETACHED_SIZE: (i32, i32) = (OPEN_WIDTH, 760);
/// The stock icon of the button that moves the panel back beside the main window.
const ATTACH_ICON: &str = "sidebar-show-right-symbolic";

/// Where the panel was last shown, and how that is kept for the next start.
pub(crate) struct PanelPlacement {
    /// Where the panel opens from the button the first time, and after a restart.
    pub(crate) initial: AssistantPlacement,
    /// Called each time the panel moves, so that the choice is saved.
    pub(crate) remember: Rc<dyn Fn(AssistantPlacement)>,
}

/// The folder the chat's + button last attached a file from, and how a new one is kept for the next start.
#[derive(Clone)]
pub(crate) struct AttachFolder {
    /// The folder the picker starts in, or none to start from the home folder.
    pub(crate) remembered: Rc<RefCell<Option<String>>>,
    /// Called with each file the user attaches from, so that its folder is saved.
    pub(crate) remember: Rc<dyn Fn(std::path::PathBuf)>,
}

impl AttachFolder {
    /// A folder that is not remembered: the picker starts in the home folder, and a choice is not kept.
    #[cfg(test)]
    pub(crate) fn none() -> Self {
        Self { remembered: Rc::default(), remember: Rc::new(|_| {}) }
    }
}

struct Dock {
    service: AssistantService,
    toolbox: Rc<dyn Toolbox>,
    open_settings: Rc<dyn Fn()>,
    attach_folder: AttachFolder,
    /// The main window.
    window: gtk::ApplicationWindow,
    /// The contents of the main window, with the docked panel beside them.
    paned: gtk::Paned,
    /// The title bar button that opens the panel; it is hidden while the panel is shown.
    toggle: gtk::ToggleButton,
    /// The parts of the panel's header. While the panel is docked they are in its header; while it is in its own window,
    /// the panel's header is hidden and the window's title bar holds the new conversation button.
    chrome: super::panel::Chrome,
    /// The panel's own window, made once and shown only while the panel is detached.
    detached: gtk::Window,
    /// The title bar of the detached window.
    own_header: gtk::HeaderBar,
    /// In the detached window's title bar: moves the panel back beside the main window.
    attach_button: gtk::Button,
    panel: RefCell<Option<gtk::Widget>>,
    session: RefCell<Option<ChatSession>>,
    /// Whether the panel is shown, in `placement`.
    open: Cell<bool>,
    /// Where the panel is, or was last shown.
    placement: Cell<AssistantPlacement>,
    /// Set while the panel moves between the two places, so that the conversation does not see it go.
    moving: Cell<bool>,
    remember: Rc<dyn Fn(AssistantPlacement)>,
    /// How much wider the window was made to hold the docked panel.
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

    /// Tells the conversation whether the user has the panel in front of them: docked while the main window is shown,
    /// or detached while its own window is.
    fn tell_whether_shown(&self) {
        if self.moving.get() {
            return;
        }
        let shown = self.open.get()
            && match self.placement.get() {
                AssistantPlacement::Docked => self.window.is_visible(),
                AssistantPlacement::Detached => self.detached.is_visible(),
            };
        if let Some(session) = self.session.borrow().clone() {
            session.set_shown(shown);
        }
    }

    /// The controls that depend on where the panel is: the detach button only while it is docked, and the attach button
    /// only while the main window can take the panel back.
    fn update_controls(&self) {
        let docked = self.placement.get() == AssistantPlacement::Docked;
        let chrome = &self.chrome;
        chrome.header.set_visible(docked);
        chrome.separator.set_visible(docked);
        chrome.detach.set_visible(docked);
        self.attach_button.set_visible(self.window.is_visible());
    }

    /// Makes the panel and its conversation, the first time the panel is opened.
    fn ensure_panel(&self) {
        if self.panel.borrow().is_some() {
            return;
        }
        // Nothing of the conversation exists until it is first opened.
        let session = ChatSession::new(self.service.clone(), self.toolbox.clone());
        let close: Rc<dyn Fn()> = {
            let toggle = self.toggle.downgrade();
            Rc::new(move || {
                if let Some(toggle) = toggle.upgrade() {
                    toggle.set_active(false);
                }
            })
        };
        let panel = super::panel::build(session.clone(), close, self.open_settings.clone(), self.attach_folder.clone(), &self.chrome);
        *self.session.borrow_mut() = Some(session);
        *self.panel.borrow_mut() = Some(panel);
    }

    /// Shows the panel where it was last shown.
    fn show(&self) {
        if self.open.get() {
            return;
        }
        self.ensure_panel();
        self.open.set(true);
        match self.placement.get() {
            AssistantPlacement::Docked => self.dock_panel(),
            AssistantPlacement::Detached => self.float_panel(),
        }
        self.tell_whether_shown();
        self.update_controls();
    }

    /// Takes the panel away from wherever it is, and the conversation stops working on it.
    fn hide(&self) {
        if !self.open.get() {
            return;
        }
        // Before the panel goes, while it can still show what this does to the conversation.
        if let Some(session) = self.session.borrow().clone() {
            session.set_shown(false);
        }
        self.open.set(false);
        match self.placement.get() {
            AssistantPlacement::Docked => self.undock_panel(),
            AssistantPlacement::Detached => self.unfloat_panel(),
        }
        // The title bar button comes back. This calls `hide` again, which now does nothing.
        self.toggle.set_active(false);
        self.update_controls();
    }

    /// Puts the panel beside the contents of the main window, widening the window when it can.
    fn dock_panel(&self) {
        let Some(panel) = self.panel.borrow().clone() else { return };
        if panel.parent().is_some() {
            return;
        }
        let (before, height) = self.size();
        let content = self.paned.width();
        let widen = self.can_widen(OPEN_WIDTH);
        self.paned.set_end_child(Some(&panel));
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

    /// Takes the docked panel out, and gives back the width it took from the window.
    fn undock_panel(&self) {
        if self.paned.end_child().is_none() {
            return;
        }
        // All that the sidebar takes, the handle beside it included.
        let width = self.paned.width() - self.paned.start_child().map_or(0, |content| content.width());
        self.paned.set_end_child(None::<&gtk::Widget>);
        if self.widened.replace(0) > 0 && !self.window.is_maximized() && !self.window.is_fullscreen() {
            let (before, height) = self.size();
            self.window.set_default_size((before - width).max(600), height);
        }
    }

    /// Puts the panel in its own window, and shows that.
    fn float_panel(&self) {
        let Some(panel) = self.panel.borrow().clone() else { return };
        if panel.parent().is_some() {
            return;
        }
        self.detached.set_child(Some(&panel));
        self.detached.present();
    }

    /// Takes the panel out of its own window, and hides that.
    fn unfloat_panel(&self) {
        self.detached.set_child(None::<&gtk::Widget>);
        self.detached.set_visible(false);
    }

    /// Moves the open panel into its own window.
    fn detach(&self) {
        if !self.open.get() || self.placement.get() == AssistantPlacement::Detached {
            return;
        }
        self.moving.set(true);
        self.undock_panel();
        self.placement.set(AssistantPlacement::Detached);
        (self.remember)(AssistantPlacement::Detached);
        self.float_panel();
        self.moving.set(false);
        self.tell_whether_shown();
        self.update_controls();
    }

    /// Moves the open panel out of its own window, back beside the contents of the main window.
    fn attach_back(&self) {
        if !self.open.get() || self.placement.get() == AssistantPlacement::Docked {
            return;
        }
        self.moving.set(true);
        self.unfloat_panel();
        self.placement.set(AssistantPlacement::Docked);
        (self.remember)(AssistantPlacement::Docked);
        self.dock_panel();
        self.moving.set(false);
        self.tell_whether_shown();
        self.update_controls();
    }
}

/// The title bar button is there to open the panel: while the assistant is enabled and the panel is not shown.
fn show_toggle(toggle: &gtk::ToggleButton, enabled: bool) {
    toggle.set_visible(enabled && !toggle.is_active());
}

/// Puts the assistant beside `content`, and returns what the window should show. `widened` is kept at how much wider the
/// window is for the docked panel.
pub(crate) fn attach(
    service: &AssistantService,
    toolbox: Rc<dyn Toolbox>,
    window: &gtk::ApplicationWindow,
    header: &gtk::HeaderBar,
    content: &impl IsA<gtk::Widget>,
    widened: Rc<Cell<i32>>,
    open_settings: Rc<dyn Fn()>,
    attach_folder: AttachFolder,
    placement: PanelPlacement,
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
    let chrome = super::panel::Chrome::new();
    let attach_button = gtk::Button::builder()
        .icon_name(ATTACH_ICON)
        .tooltip_text("Re-dock to Main Window")
        .css_classes(["flat"])
        .build();
    // The window draws its own controls at the far right. The re-dock button is packed first, so it sits to their left.
    let own_header = gtk::HeaderBar::new();
    own_header.set_show_title_buttons(true);
    own_header.pack_end(&attach_button);
    own_header.pack_start(&chrome.title_new_conversation);
    let detached = gtk::Window::builder().title("Assistant").default_width(DETACHED_SIZE.0).default_height(DETACHED_SIZE.1).build();
    detached.set_titlebar(Some(&own_header));
    if let Some(application) = window.application() {
        detached.set_application(Some(&application));
    }
    let dock = Rc::new(Dock {
        service: service.clone(),
        toolbox,
        open_settings,
        attach_folder,
        window: window.clone(),
        paned: paned.clone(),
        toggle: toggle.clone(),
        chrome: chrome.clone(),
        detached: detached.clone(),
        own_header: own_header.clone(),
        attach_button: attach_button.clone(),
        panel: RefCell::new(None),
        session: RefCell::new(None),
        open: Cell::new(false),
        placement: Cell::new(placement.initial),
        moving: Cell::new(false),
        remember: placement.remember,
        widened,
    });
    dock.update_controls();
    // A window that is put away, to the tray for one, takes a docked panel with it. A detached panel stays on screen.
    window.connect_visible_notify({
        let dock = Rc::downgrade(&dock);
        move |_| {
            if let Some(dock) = dock.upgrade() {
                dock.update_controls();
                dock.tell_whether_shown();
            }
        }
    });
    detached.connect_visible_notify({
        let dock = Rc::downgrade(&dock);
        move |_| {
            if let Some(dock) = dock.upgrade() {
                dock.tell_whether_shown();
            }
        }
    });
    // Closing the panel's window closes the panel; the window is kept, and only hidden.
    detached.connect_close_request({
        let dock: Weak<Dock> = Rc::downgrade(&dock);
        move |_| {
            if let Some(dock) = dock.upgrade() {
                dock.hide();
            }
            glib::Propagation::Stop
        }
    });
    attach_button.connect_clicked({
        let dock = Rc::downgrade(&dock);
        move |_| {
            if let Some(dock) = dock.upgrade() {
                dock.attach_back();
            }
        }
    });
    chrome.detach.connect_clicked({
        let dock = Rc::downgrade(&dock);
        move |_| {
            if let Some(dock) = dock.upgrade() {
                dock.detach();
            }
        }
    });
    toggle.connect_toggled({
        let (service, dock) = (service.clone(), dock.clone());
        move |toggle| {
            if toggle.is_active() {
                dock.show();
            } else {
                dock.hide();
            }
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
    use crate::app_settings::AssistantPlacement;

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
        let docked = attach(&service, fixture.toolbox(), &window, &header, &content, Rc::default(), Rc::new(|| {}), AttachFolder::none(), PanelPlacement { initial: AssistantPlacement::Docked, remember: Rc::new(|_| {}) });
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
        let docked = attach(&service, fixture.toolbox(), &window, &header, &content, Rc::default(), Rc::new(|| {}), AttachFolder::none(), PanelPlacement { initial: AssistantPlacement::Docked, remember: Rc::new(|_| {}) });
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

    /// The window and the title bar button of a dock, for the tests below.
    struct Docked {
        window: gtk::ApplicationWindow,
        header: gtk::HeaderBar,
        docked: gtk::Widget,
        remembered: Rc<RefCell<Vec<AssistantPlacement>>>,
        toggle: gtk::ToggleButton,
    }

    fn dock_in_a_window(initial: AssistantPlacement, fixture: &Fixture) -> Docked {
        let window = gtk::ApplicationWindow::builder().default_width(900).default_height(700).build();
        let header = gtk::HeaderBar::new();
        window.set_titlebar(Some(&header));
        let service = fixture.session.service().clone();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let remembered: Rc<RefCell<Vec<AssistantPlacement>>> = Rc::default();
        let placement = PanelPlacement {
            initial,
            remember: {
                let remembered = remembered.clone();
                Rc::new(move |placement| remembered.borrow_mut().push(placement))
            },
        };
        let docked = attach(&service, fixture.toolbox(), &window, &header, &content, Rc::default(), Rc::new(|| {}), AttachFolder::none(), placement);
        window.set_child(Some(&docked));
        window.present();
        settle();
        let toggle = find::<gtk::ToggleButton>(header.upcast_ref(), &|toggle| toggle.icon_name().is_some_and(|name| name == crate::icons::AI_ICON_NAME)).unwrap();
        Docked { window, header, docked: docked.upcast(), remembered, toggle }
    }

    fn by_tooltip_opt(root: &gtk::Widget, wanted: &str) -> Option<gtk::Button> {
        find::<gtk::Button>(root, &|button| button.tooltip_text().is_some_and(|text| text == wanted))
    }

    fn by_tooltip(root: &gtk::Widget, wanted: &str) -> gtk::Button {
        find::<gtk::Button>(root, &|button| button.tooltip_text().is_some_and(|text| text == wanted)).unwrap()
    }

    /// The window of the detached panel: the window titled "Assistant", which the main window is not.
    fn assistant_window() -> gtk::Window {
        let windows = gtk::Window::toplevels();
        (0..windows.n_items())
            .filter_map(|index| windows.item(index).and_downcast::<gtk::Window>())
            .find(|window| window.title().as_deref() == Some("Assistant"))
            .unwrap()
    }

    /// The window that holds the panel's conversation.
    fn window_of_panel(root: &gtk::Widget) -> gtk::Window {
        find::<gtk::TextView>(root, &|_| true).unwrap().root().and_downcast::<gtk::Window>().unwrap()
    }

    #[gtk::test]
    fn the_panel_moves_into_its_own_window_and_back_while_the_main_window_is_shown() {
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let Docked { window, docked, remembered, toggle, .. } = dock_in_a_window(AssistantPlacement::Docked, &fixture);
        toggle.set_active(true);
        settle();
        let input = find::<gtk::TextView>(docked.upcast_ref(), &|_| true).unwrap();
        assert_eq!(window_of_panel(&docked).upcast::<gtk::Widget>(), window.clone().upcast::<gtk::Widget>());

        let detach = by_tooltip(&docked, "Open in Its Own Window");
        assert!(detach.is_visible(), "a docked panel can be detached");
        detach.emit_clicked();
        settle();
        assert_eq!(remembered.borrow().as_slice(), [AssistantPlacement::Detached]);
        let own = input.root().and_downcast::<gtk::Window>().unwrap();
        assert!(own != window, "the panel is in a window of its own");
        assert_eq!(own.title().as_deref(), Some("Assistant"));
        assert!(own.is_visible() && !detach.is_visible() && !toggle.is_visible(), "the title bar button waits until the panel is shut");
        // In its own window the panel has no header of its own: the new conversation button is in the window's title bar.
        let title_bar = own.titlebar().and_downcast::<gtk::HeaderBar>().unwrap();
        assert!(by_tooltip(title_bar.upcast_ref(), "New Conversation").is_visible());
        assert!(find::<gtk::Image>(own.upcast_ref(), &|image| image.icon_name().is_some_and(|name| name == crate::icons::AI_ICON_NAME)).is_some_and(|image| !image.is_visible()));
        assert!(window.is_visible(), "the main window stays");

        // The control to attach it back is in the window's own title bar, and it is only shown while the main window is.
        let attach = by_tooltip(own.upcast_ref(), "Re-dock to Main Window");
        assert!(attach.is_visible());
        window.set_visible(false);
        settle();
        assert!(!attach.is_visible(), "nothing to attach to while the main window is away");
        assert!(own.is_visible(), "a detached panel stays on screen");
        window.set_visible(true);
        settle();
        assert!(attach.is_visible());

        attach.emit_clicked();
        settle();
        assert_eq!(remembered.borrow().as_slice(), [AssistantPlacement::Detached, AssistantPlacement::Docked]);
        assert!(!own.is_visible(), "the window goes once the panel is back");
        assert_eq!(input.root().and_downcast::<gtk::Window>().unwrap(), window);
        assert!(detach.is_visible() && !toggle.is_visible() && toggle.is_active());
        assert!(find::<gtk::Image>(docked.upcast_ref(), &|image| image.icon_name().is_some_and(|name| name == crate::icons::AI_ICON_NAME)).is_some_and(|image| image.is_visible()));
        assert!(find::<gtk::HeaderBar>(docked.upcast_ref(), &|_| true).is_none(), "the panel's own header is back");
        assert!(by_tooltip(&docked, "New Conversation").is_visible());
        window.destroy();
        own.destroy();
    }

    #[gtk::test]
    fn closing_the_detached_window_closes_the_panel_and_the_button_opens_it_where_it_was_left() {
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let Docked { window, docked, remembered, toggle, .. } = dock_in_a_window(AssistantPlacement::Docked, &fixture);
        toggle.set_active(true);
        settle();
        let input = find::<gtk::TextView>(docked.upcast_ref(), &|_| true).unwrap();
        by_tooltip(&docked, "Open in Its Own Window").emit_clicked();
        settle();
        let own = input.root().and_downcast::<gtk::Window>().unwrap();
        assert!(find::<gtk::TextView>(window.upcast_ref(), &|_| true).is_none(), "the panel left the main window");
        // Closing the window is closing the panel: the title bar button comes back, and the panel stops.
        own.close();
        settle();
        assert!(!own.is_visible() && !toggle.is_active() && toggle.is_visible());
        assert_eq!(remembered.borrow().last(), Some(&AssistantPlacement::Detached));

        // The button opens it where it was last shown, which is its own window.
        toggle.set_active(true);
        settle();
        assert!(own.is_visible() && !toggle.is_visible());
        assert!(find::<gtk::TextView>(window.upcast_ref(), &|_| true).is_none(), "not beside the main window");
        window.destroy();
        own.destroy();
    }

    #[gtk::test]
    fn a_panel_last_shown_in_its_own_window_opens_there() {
        adw::init().unwrap();
        crate::icons::register();
        let fixture = Fixture::on(glib::MainContext::default(), vec![retitle(1, "A")]);
        let Docked { window, docked, toggle, .. } = dock_in_a_window(AssistantPlacement::Detached, &fixture);
        assert!(toggle.is_visible() && !toggle.is_active());
        toggle.set_active(true);
        settle();
        assert!(find::<gtk::TextView>(docked.upcast_ref(), &|_| true).is_none());
        let own = assistant_window();
        assert!(own.is_visible() && own != window);
        own.close();
        settle();
        window.destroy();
        own.destroy();
    }
}
