//! Modal progress and result feedback shared by connection-test entry points.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use relm4::gtk::{self, glib, prelude::*};
use crate::state::ConnectionProfile;

const TEST_TIMEOUT: Duration = Duration::from_secs(30);
const COUNTDOWN_DELAY: Duration = Duration::from_secs(5);

/// Tests a snapshot of unsaved settings without saving or touching report sessions.
pub(super) fn start(parent: &gtk::Window, profile: ConnectionProfile, button: &gtk::Button) {
    if !button.is_sensitive() { return; }
    button.set_sensitive(false);
    let dialog = TestDialog::new(parent, &profile.name);
    let weak_button = button.downgrade();
    dialog.window.connect_close_request(move |_| {
        if let Some(button) = weak_button.upgrade() { button.set_sensitive(true); }
        glib::Propagation::Proceed
    });
    dialog.window.present();
    let receiver = crate::query_execution::test_connection(profile, TEST_TIMEOUT);
    let started = Instant::now();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        if dialog.closed.get() || !dialog.window.is_visible() {
            // Never interrupt a driver's blocking authentication call through a
            // foreign thread. Ignore late results; the worker drops its session.
            return glib::ControlFlow::Break;
        }
        if dialog.poll(&receiver, started.elapsed()) { glib::ControlFlow::Break }
        else { glib::ControlFlow::Continue }
    });
}

/// One modal progresses from cancellable activity to a closable result. Its
/// receiver belongs to one probe, preventing late results from affecting others.
struct TestDialog {
    window: gtk::Window,
    spinner: gtk::Spinner,
    icon: gtk::Image,
    heading: gtk::Label,
    body: gtk::Label,
    details: gtk::Label,
    details_scroll: gtk::ScrolledWindow,
    countdown: gtk::Label,
    cancel: gtk::Button,
    close: gtk::Button,
    closed: Rc<Cell<bool>>,
}

impl TestDialog {
    /// Creates a modal transient for whichever window initiated the test.
    fn new(parent: &gtk::Window, name: &str) -> Self {
        let window = gtk::Window::builder().title("Test Connection")
            .transient_for(parent).modal(true).destroy_with_parent(true)
            .default_width(460).resizable(false).build();
        let header = gtk::HeaderBar::new();
        header.set_show_title_buttons(false);
        let cancel = gtk::Button::with_label("Cancel");
        let close = gtk::Button::with_label("Close");
        close.set_sensitive(false);
        header.pack_start(&cancel); header.pack_end(&close);
        window.set_titlebar(Some(&header));
        let content = gtk::Box::new(gtk::Orientation::Vertical, 16);
        content.set_margin_top(24); content.set_margin_bottom(24);
        content.set_margin_start(24); content.set_margin_end(24);
        let spinner = gtk::Spinner::new();
        spinner.set_size_request(40, 40); spinner.set_halign(gtk::Align::Center); spinner.start();
        let icon = gtk::Image::new(); icon.set_pixel_size(48); icon.set_visible(false);
        let heading = gtk::Label::new(Some("Testing connection…"));
        heading.add_css_class("title-3"); heading.set_wrap(true);
        let body = gtk::Label::new(Some(name)); body.set_wrap(true);
        body.set_wrap_mode(gtk::pango::WrapMode::WordChar); body.set_max_width_chars(52);
        let countdown = gtk::Label::new(None);
        countdown.add_css_class("dim-label"); countdown.set_wrap(true); countdown.set_visible(false);
        let details = gtk::Label::new(None);
        details.set_wrap(true); details.set_selectable(true); details.set_xalign(0.0);
        details.set_wrap_mode(gtk::pango::WrapMode::WordChar); details.set_max_width_chars(56);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::Automatic)
            .max_content_height(180).propagate_natural_height(true).child(&details).build();
        scroll.set_visible(false);
        for child in [spinner.upcast_ref::<gtk::Widget>(), icon.upcast_ref(), heading.upcast_ref(),
            body.upcast_ref(), countdown.upcast_ref(), scroll.upcast_ref()] { content.append(child); }
        window.set_child(Some(&content));
        let css = gtk::CssProvider::new();
        css.load_from_data("image.connection-test-success { color: @success_color; } image.connection-test-error { color: @error_color; }");
        gtk::style_context_add_provider_for_display(&gtk::prelude::WidgetExt::display(&window), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        let closed = Rc::new(Cell::new(false));
        let closed_on_request = closed.clone();
        window.connect_close_request(move |_| {
            closed_on_request.set(true); glib::Propagation::Proceed
        });
        for button in [&cancel, &close] {
            let weak = window.downgrade();
            button.connect_clicked(move |_| { if let Some(window) = weak.upgrade() { window.close(); } });
        }
        let keys = gtk::EventControllerKey::new();
        let weak = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                if let Some(window) = weak.upgrade() { window.close(); }
                glib::Propagation::Stop
            } else { glib::Propagation::Proceed }
        });
        window.add_controller(keys);
        Self { window, spinner, icon, heading, body, details, details_scroll: scroll, countdown, cancel, close, closed }
    }

    /// Injected elapsed time makes timeout/countdown tests deterministic. A
    /// canceled modal never consumes or displays a subsequently completed result.
    fn poll(&self, receiver: &Receiver<Result<(), String>>, elapsed: Duration) -> bool {
        if self.closed.get() { return true; }
        let result = receiver.try_recv();
        // The UI deadline also covers drivers which ignore login timeouts.
        // A result arriving at/after the deadline must not win a polling race;
        // retain any error detail while reporting the timed-out outcome.
        if elapsed >= TEST_TIMEOUT {
            let details = match &result { Ok(Err(error)) => Some(error.as_str()), _ => None };
            self.finish("Connection test timed out",
                "The database did not respond before the time limit. Check the server, network, and connection settings, then try again.", details, false);
            return true;
        }
        match result {
            Ok(Ok(())) => self.finish("Connection valid", "Successfully connected to the database.", None, true),
            Ok(Err(error)) => self.finish("Connection failed",
                "Unable to connect to the database. Check the connection settings and try again.", Some(&error), false),
            Err(TryRecvError::Disconnected) => self.finish("Connection failed",
                "The connection test could not complete.", None, false),
            Err(TryRecvError::Empty) => {
                if elapsed >= COUNTDOWN_DELAY {
                    let remaining = TEST_TIMEOUT.saturating_sub(elapsed).as_secs_f64().ceil() as u64;
                    self.countdown.set_text(&format!("The test will end automatically in {remaining} {}.",
                        if remaining == 1 { "second" } else { "seconds" }));
                    self.countdown.set_visible(true);
                }
                return false;
            }
        }
        true
    }

    /// Stops activity and shows the result in place. Selectable diagnostic text
    /// is never auto-selected. Semantic CSS colors follow live theme changes.
    fn finish(&self, heading: &str, body: &str, details: Option<&str>, success: bool) {
        self.spinner.stop(); self.spinner.set_visible(false); self.countdown.set_visible(false);
        self.icon.set_icon_name(Some(if success { "object-select-symbolic" } else { "dialog-error-symbolic" }));
        self.icon.add_css_class(if success { "connection-test-success" } else { "connection-test-error" });
        self.icon.set_visible(true);
        self.heading.set_text(heading); self.body.set_text(body);
        if let Some(text) = details.filter(|text| !text.trim().is_empty()) {
            self.details.set_text(text); self.details_scroll.set_visible(true);
        }
        self.cancel.set_visible(false); self.close.set_sensitive(true); self.close.grab_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finds controls by their user-facing label without relying on layout.
    fn find_button(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>() {
            if button.label().as_deref() == Some(label) { return Some(button.clone()); }
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if let Some(button) = find_button(&widget, label) { return Some(button); }
            child = widget.next_sibling();
        }
        None
    }

    /// A real backend completion must stay in the original modal. Closing the
    /// result restores the initiating button, while duplicate starts are ignored.
    #[gtk::test]
    fn real_probe_result_and_launcher_lifecycle() {
        let parent = gtk::Window::new();
        let button = gtk::Button::with_label("Test Connection");
        parent.set_child(Some(&button)); parent.present();
        let path = std::env::temp_dir().join(format!("akhsia-missing-probe-{}.sqlite", uuid::Uuid::new_v4()));
        let profile: ConnectionProfile = serde_json::from_value(serde_json::json!({
            "id":1,"name":"Probe","driver_name":"SQLite","connection_type":"sqlite",
            "fields":[{"key":"database_file","label":"Database File","value":path.to_str().unwrap(),
                "required":true,"mask_in_ui":false,"exclude_from_export":false}]
        })).unwrap();
        start(&parent, profile.clone(), &button);
        start(&parent, profile, &button);
        assert!(!button.is_sensitive());
        let dialogs: Vec<_> = gtk::Window::toplevels().iter::<glib::Object>().filter_map(Result::ok)
            .filter_map(|object| object.downcast::<gtk::Window>().ok())
            .filter(|window| window.title().as_deref() == Some("Test Connection")
                && window.transient_for().as_ref() == Some(&parent)).collect();
        assert_eq!(dialogs.len(), 1);
        let close = find_button(dialogs[0].upcast_ref(), "Close").unwrap();
        assert!(!close.is_sensitive());
        let deadline = Instant::now() + Duration::from_secs(3);
        while !close.is_sensitive() && Instant::now() < deadline {
            while glib::MainContext::default().iteration(false) {}
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(close.is_sensitive(), "A backend result must enable Close.");
        assert!(!button.is_sensitive(), "The parent remains blocked until the result is closed.");
        close.emit_clicked();
        assert!(button.is_sensitive());
        assert!(!path.exists(), "Testing a missing database must not create it.");
        parent.close();
    }

    /// Authentication needs the full thirty seconds. Close must stay disabled
    /// throughout progress; the countdown starts only after five seconds.
    #[gtk::test]
    fn progress_countdown_and_success_use_one_modal() {
        let parent = gtk::Window::new();
        let dialog = TestDialog::new(&parent, "Audit database");
        let (sender, receiver) = std::sync::mpsc::channel();
        assert!(dialog.window.is_modal());
        assert_eq!(dialog.window.transient_for().as_ref(), Some(&parent));
        assert!(!dialog.close.is_sensitive()); assert!(dialog.spinner.is_spinning());
        assert!(!dialog.poll(&receiver, Duration::from_secs(4))); assert!(!dialog.countdown.is_visible());
        assert!(!dialog.poll(&receiver, Duration::from_secs(5)));
        assert!(dialog.countdown.text().contains("25 seconds"));
        assert!(!dialog.poll(&receiver, Duration::from_millis(29900)));
        assert!(dialog.countdown.text().contains("1 second."));
        sender.send(Ok(())).unwrap();
        assert!(dialog.poll(&receiver, Duration::from_secs(29)));
        assert_eq!(dialog.heading.text(), "Connection valid");
        assert!(dialog.close.is_sensitive()); assert!(!dialog.cancel.is_visible());
        assert!(!dialog.spinner.is_spinning()); assert!(!dialog.countdown.is_visible());
        assert!(dialog.icon.has_css_class("connection-test-success"));
        dialog.window.close(); parent.close();
    }

    /// Timeout/errors yield closable results. Cancellation must suppress even
    /// a successful late result so it cannot reopen or change an abandoned test.
    #[gtk::test]
    fn failure_timeout_and_cancelled_late_results() {
        let parent = gtk::Window::new();
        let dialog = TestDialog::new(&parent, "Audit");
        let (_sender, receiver) = std::sync::mpsc::channel();
        assert!(dialog.poll(&receiver, TEST_TIMEOUT));
        assert_eq!(dialog.heading.text(), "Connection test timed out");
        assert!(dialog.close.is_sensitive()); assert!(dialog.icon.has_css_class("connection-test-error"));
        dialog.window.close();
        // A driver returning a successful result after the deadline must not
        // extend the promised time limit or replace the timeout with success.
        let dialog = TestDialog::new(&parent, "Late driver");
        let (sender, receiver) = std::sync::mpsc::channel();
        sender.send(Ok(())).unwrap();
        assert!(dialog.poll(&receiver, Duration::from_secs(31)));
        assert_eq!(dialog.heading.text(), "Connection test timed out");
        dialog.window.close();
        let dialog = TestDialog::new(&parent, "Audit");
        let (sender, receiver) = std::sync::mpsc::channel();
        sender.send(Err(String::from("Authentication failed (SQLSTATE 28000)."))).unwrap();
        assert!(dialog.poll(&receiver, Duration::from_secs(1)));
        assert!(dialog.details.text().contains("28000")); assert!(dialog.details.is_selectable());
        assert!(dialog.details_scroll.get_visible(), "Diagnostics must enable their scroll container even before the window is mapped.");
        assert!(dialog.close.is_sensitive()); dialog.window.close();
        let dialog = TestDialog::new(&parent, "Audit");
        let (sender, receiver) = std::sync::mpsc::channel();
        parent.present(); dialog.window.present();
        dialog.cancel.emit_clicked();
        assert!(dialog.closed.get(), "Cancel must actually dismiss the running modal.");
        sender.send(Ok(())).unwrap();
        assert!(dialog.poll(&receiver, Duration::from_secs(1)));
        assert!(!dialog.close.is_sensitive(), "Canceled tests must not display late results.");
        dialog.window.close(); parent.close();
    }
}
