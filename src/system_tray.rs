//! Optional tray integration with an explicit host check before permitting hidden operation.

use adw::prelude::*;
use relm4::gtk::{self, gio, glib};
use std::{cell::RefCell, rc::Rc};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

/// The icon and the hold that keeps the application running while it is hidden, once there is a tray to show it in.
type TrayState = Rc<RefCell<Option<(TrayIcon, gio::ApplicationHoldGuard)>>>;

/// How often the tray setting and the desktop's tray are checked, in timer ticks of 200 ms: every 5 seconds.
const CHECK_EVERY_TICKS: u32 = 25;

/// Owns only this application's icon, hold guard, and event source.
pub(crate) struct TrayController {
    state: TrayState,
    timer: Option<glib::SourceId>,
}
impl TrayController {
    /// Starts polling on the GTK thread; native creation occurs after its event loop starts.
    pub(crate) fn install(
        application: &gtk::Application,
        main: &gtk::ApplicationWindow,
        input: relm4::Sender<crate::app::AppInput>,
        autostart: bool,
    ) -> Self {
        let state: TrayState = Rc::new(RefCell::new(None));
        let local_state = state.clone();
        let application = application.downgrade();
        let main = main.downgrade();
        let mut ticks = 0u32;
        let tracker = Rc::new(RefCell::new(HostTracker::default()));
        // Whether a check of the desktop's tray is still waiting for its answer, so that only one is asked at a time.
        let checking = Rc::new(std::cell::Cell::new(false));
        // At an automatic start at login the window waits, hidden, for the first decision about the tray: shown
        // minimized if there is none, so that the app can still be found.
        let initial_login = Rc::new(std::cell::Cell::new(autostart));
        let timer = glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
            let (Some(application), Some(main)) = (application.upgrade(), main.upgrade()) else {
                return glib::ControlFlow::Break;
            };
            if ticks % CHECK_EVERY_TICKS == 0 {
                let enabled = crate::app_settings::PreferenceStore::open()
                    .is_ok_and(|store| store.settings().scheduler.tray_enabled);
                if !enabled {
                    tracker.borrow_mut().reset();
                    apply(&local_state, &application, &main, &initial_login, false);
                } else if !checking.get() {
                    checking.set(true);
                    let (state, tracker, checking, initial_login) =
                        (local_state.clone(), tracker.clone(), checking.clone(), initial_login.clone());
                    let (application, main) = (application.downgrade(), main.downgrade());
                    glib::spawn_future_local(async move {
                        let answer = ask_host().await;
                        checking.set(false);
                        let Some(available) = tracker.borrow_mut().record(answer) else {
                            return;
                        };
                        if let (Some(application), Some(main)) = (application.upgrade(), main.upgrade()) {
                            apply(&state, &application, &main, &initial_login, available);
                        }
                    });
                }
            }
            ticks = ticks.wrapping_add(1);
            for event in TrayIconEvent::receiver().try_iter() {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    }
                ) {
                    main.present();
                }
            }
            for event in MenuEvent::receiver().try_iter() {
                match event.id.as_ref() {
                    "akhsia-main" => main.present(),
                    "akhsia-scheduler" => input.emit(crate::app::AppInput::Command(
                        crate::ui::ShellCommand::ManageSchedules,
                    )),
                    // Choosing Exit here is choosing to stop the schedules, so nothing asks about them.
                    "akhsia-exit" => input.emit(crate::app::AppInput::ExitFromTray),
                    _ => (),
                }
            }
            glib::ControlFlow::Continue
        });
        Self {
            state,
            timer: Some(timer),
        }
    }
    /// Returns whether a working icon currently gives the user a way back into the app.
    pub(crate) fn available(&self) -> bool {
        self.state.borrow().is_some()
    }
}
impl Drop for TrayController {
    /// Removes only resources created by this controller.
    fn drop(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
        self.state.borrow_mut().take();
    }
}

/// Shows the icon when there is a tray for it, or takes it away when there is not. A window hidden in a tray that has
/// gone is shown again, so that the app can still be reached.
fn apply(
    state: &TrayState,
    application: &gtk::Application,
    main: &gtk::ApplicationWindow,
    initial_login: &std::cell::Cell<bool>,
    available: bool,
) {
    if available && state.borrow().is_none() {
        match create_icon() {
            Ok(icon) => *state.borrow_mut() = Some((icon, application.hold())),
            Err(error) => log::warn!("Tray icon: {error}"),
        }
    } else if !available && state.borrow_mut().take().is_some() {
        log::info!("The desktop's system tray has gone; the tray icon is removed");
        if !main.is_visible() {
            main.present();
        }
    }
    if initial_login.replace(false) && state.borrow().is_none() {
        main.present();
        main.minimize();
    }
}

/// What the desktop said when asked whether it has a system tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HostAnswer {
    /// It has one.
    Present,
    /// It said it has none, or nothing on the session bus provides one.
    Absent,
    /// No answer in time, or an error that says nothing about the tray. A desktop that is busy, as GNOME Shell is for
    /// a few seconds while it changes between light and dark, does not answer.
    NoAnswer,
}

/// How many checks in a row may go unanswered before the tray is taken to have gone.
const UNANSWERED_CHECKS_BEFORE_GONE: u32 = 3;

/// Turns the answers to the tray checks into decisions: the tray is gone when the desktop says so, or when it has not
/// answered several checks in a row, but not after one unanswered check.
#[derive(Debug, Default)]
struct HostTracker {
    unanswered: u32,
}
impl HostTracker {
    /// Records one answer. Returns whether there is a tray, or `None` when it is too soon to tell.
    fn record(&mut self, answer: HostAnswer) -> Option<bool> {
        match answer {
            HostAnswer::Present => {
                self.unanswered = 0;
                Some(true)
            }
            HostAnswer::Absent => {
                self.unanswered = 0;
                Some(false)
            }
            HostAnswer::NoAnswer => {
                self.unanswered = self.unanswered.saturating_add(1);
                (self.unanswered >= UNANSWERED_CHECKS_BEFORE_GONE).then_some(false)
            }
        }
    }

    /// Forgets unanswered checks, when the tray is turned off.
    fn reset(&mut self) {
        self.unanswered = 0;
    }
}

/// Uses the existing raster application artwork for the native tray representation.
fn create_icon() -> Result<TrayIcon, String> {
    let menu = Menu::new();
    let restore = MenuItem::with_id("akhsia-main", "Open Akhsia", true, None);
    let scheduler = MenuItem::with_id("akhsia-scheduler", "Scheduled Jobs", true, None);
    let exit = MenuItem::with_id("akhsia-exit", "Exit", true, None);
    menu.append_items(&[&restore, &scheduler, &exit])
        .map_err(|e| e.to_string())?;
    let image = image::load_from_memory(include_bytes!("../assets/app_new.png"))
        .map_err(|e| e.to_string())?
        .resize(32, 32, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let (width, height) = image.dimensions();
    let icon =
        tray_icon::Icon::from_rgba(image.into_raw(), width, height).map_err(|e| e.to_string())?;
    TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("Akhsia")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|e| e.to_string())
}

/// How long a tray check waits for the desktop's answer. The check does not hold up the window while it waits.
#[cfg(target_os = "linux")]
const ANSWER_TIMEOUT_MS: i32 = 1000;

/// Asks the session bus whether a StatusNotifier host is registered: an available bus alone is not enough.
#[cfg(target_os = "linux")]
async fn ask_host() -> HostAnswer {
    use glib::variant::ToVariant;
    let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else {
        return HostAnswer::NoAnswer;
    };
    let reply = bus
        .call_future(
            Some("org.kde.StatusNotifierWatcher"),
            "/StatusNotifierWatcher",
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&("org.kde.StatusNotifierWatcher", "IsStatusNotifierHostRegistered").to_variant()),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            ANSWER_TIMEOUT_MS,
        )
        .await;
    host_answer(reply)
}

/// Reads the answer to a tray check.
#[cfg(target_os = "linux")]
fn host_answer(reply: Result<glib::Variant, glib::Error>) -> HostAnswer {
    match reply {
        Ok(reply) => match reply.get::<(glib::Variant,)>().and_then(|(value,)| value.get::<bool>()) {
            Some(true) => HostAnswer::Present,
            Some(false) => HostAnswer::Absent,
            None => HostAnswer::NoAnswer,
        },
        // Nothing on the bus provides a tray: the bus itself answers that the name has no owner.
        Err(error) if is_no_tray_service(&error) => HostAnswer::Absent,
        Err(_) => HostAnswer::NoAnswer,
    }
}

/// Whether a failed tray check failed because nothing on the session bus provides a tray.
#[cfg(target_os = "linux")]
fn is_no_tray_service(error: &glib::Error) -> bool {
    matches!(
        gio::DBusError::encode_gerror(error).as_str(),
        "org.freedesktop.DBus.Error.ServiceUnknown" | "org.freedesktop.DBus.Error.NameHasNoOwner"
    )
}

/// Windows/macOS native tray construction reports its own availability failure.
#[cfg(not(target_os = "linux"))]
async fn ask_host() -> HostAnswer {
    HostAnswer::Present
}

/// Asks once and waits, for the Preferences window's warning.
#[cfg(target_os = "linux")]
fn host_available() -> bool {
    use glib::variant::ToVariant;
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return false;
    };
    let reply = bus.call_sync(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        "org.freedesktop.DBus.Properties",
        "Get",
        Some(&("org.kde.StatusNotifierWatcher", "IsStatusNotifierHostRegistered").to_variant()),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        300,
        None::<&gio::Cancellable>,
    );
    // Only a desktop that says it has no tray is warned about; one too busy to answer is not.
    host_answer(reply) != HostAnswer::Absent
}
/// Windows/macOS native tray construction reports its own availability failure.
#[cfg(not(target_os = "linux"))]
fn host_available() -> bool {
    true
}

/// Explains missing desktop tray support without exposing D-Bus/protocol implementation details.
pub(crate) fn support_error() -> Option<String> {
    if host_available() {
        None
    } else {
        Some("This desktop does not currently provide a system tray. Enable tray support in your desktop environment to use this option.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::{HostAnswer, HostTracker};

    /// The decisions after each answer in turn.
    fn decisions(answers: &[HostAnswer]) -> Vec<Option<bool>> {
        let mut tracker = HostTracker::default();
        answers.iter().map(|answer| tracker.record(*answer)).collect()
    }

    #[test]
    fn a_desktop_that_says_it_has_no_tray_is_believed_at_once() {
        assert_eq!(decisions(&[HostAnswer::Present, HostAnswer::Absent]), [Some(true), Some(false)]);
    }

    #[test]
    fn a_busy_desktop_is_given_three_checks_before_its_tray_counts_as_gone() {
        use HostAnswer::{NoAnswer, Present};
        // A theme change keeps GNOME Shell from answering for a few seconds: one or two checks go unanswered.
        assert_eq!(decisions(&[Present, NoAnswer, NoAnswer, Present]), [Some(true), None, None, Some(true)]);
        assert_eq!(decisions(&[Present, NoAnswer, NoAnswer, NoAnswer]), [Some(true), None, None, Some(false)]);
    }

    #[test]
    fn an_answer_starts_the_count_of_unanswered_checks_again() {
        use HostAnswer::{NoAnswer, Present};
        assert_eq!(
            decisions(&[NoAnswer, NoAnswer, Present, NoAnswer, NoAnswer, Present]),
            [None, None, Some(true), None, None, Some(true)]
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_missing_tray_service_counts_as_no_tray() {
        use super::host_answer;
        use relm4::gtk::{gio, glib, glib::variant::ToVariant};
        let reply = |value: bool| Ok((value.to_variant(),).to_variant());
        assert_eq!(host_answer(reply(true)), HostAnswer::Present);
        assert_eq!(host_answer(reply(false)), HostAnswer::Absent);
        let remote = |name: &str| gio::DBusError::new_for_dbus_error(name, "test");
        assert_eq!(host_answer(Err(remote("org.freedesktop.DBus.Error.ServiceUnknown"))), HostAnswer::Absent);
        assert_eq!(host_answer(Err(remote("org.freedesktop.DBus.Error.NoReply"))), HostAnswer::NoAnswer);
        let timeout = glib::Error::new(gio::IOErrorEnum::TimedOut, "Timeout was reached");
        assert_eq!(host_answer(Err(timeout)), HostAnswer::NoAnswer);
    }
}
