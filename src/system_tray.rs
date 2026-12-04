//! Optional tray integration with an explicit host check before permitting hidden operation.

use adw::prelude::*;
use relm4::gtk::{self, gio, glib};
use std::{cell::RefCell, rc::Rc};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

/// Owns only this application's icon, hold guard, and event source.
pub(crate) struct TrayController {
    state: Rc<RefCell<Option<(TrayIcon, gio::ApplicationHoldGuard)>>>,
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
        let state = Rc::new(RefCell::new(None));
        let local_state = state.clone();
        let application = application.downgrade();
        let main = main.downgrade();
        let mut ticks = 0u32;
        let mut initial_login = autostart;
        let timer = glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
            let (Some(application), Some(main)) = (application.upgrade(), main.upgrade()) else {
                return glib::ControlFlow::Break;
            };
            if ticks % 25 == 0 {
                let enabled = crate::app_settings::PreferenceStore::open()
                    .is_ok_and(|store| store.settings().scheduler.tray_enabled);
                let available = enabled && host_available();
                if available && local_state.borrow().is_none() {
                    match create_icon() {
                        Ok(icon) => *local_state.borrow_mut() = Some((icon, application.hold())),
                        Err(error) => log::warn!("Tray icon: {error}"),
                    }
                } else if !available
                    && local_state.borrow_mut().take().is_some()
                    && !main.is_visible()
                {
                    main.present();
                }
            }
            ticks = ticks.wrapping_add(1);
            if initial_login {
                initial_login = false;
                if local_state.borrow().is_none() {
                    main.present();
                    main.minimize();
                }
            }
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

/// Requires a registered Linux StatusNotifier host; an available bus alone is insufficient.
#[cfg(target_os = "linux")]
fn host_available() -> bool {
    use glib::variant::ToVariant;
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return false;
    };
    bus.call_sync(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        "org.freedesktop.DBus.Properties",
        "Get",
        Some(
            &(
                "org.kde.StatusNotifierWatcher",
                "IsStatusNotifierHostRegistered",
            )
                .to_variant(),
        ),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        300,
        None::<&gio::Cancellable>,
    )
    .ok()
    .and_then(|reply| reply.get::<(glib::Variant,)>())
    .and_then(|(value,)| value.get::<bool>())
    .unwrap_or(false)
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
