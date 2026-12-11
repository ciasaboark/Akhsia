//! Sends notifications to the operating system's notification service, through GIO.
//!
//! The service is used only where one is known to be running: on Linux, a desktop notification service on the
//! session bus. Elsewhere, and on Linux without such a service, notifications are shown in the main window. Windows
//! has no tested path through GIO yet, so it always uses the window.
//!
//! A notification's actions become its buttons. Each button calls one application action with the notification's id
//! and the action's place, and the action runs the matching callback.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use relm4::gtk::{gio, glib, prelude::*};

use super::{Notice, NoticeKind};

/// The application action that the buttons of a notification call.
const ACTION_NAME: &str = "notice-action";

/// The callbacks of a notification that the service shows, and a count that tells a later notification with the
/// same id from this one.
struct Sent {
    generation: u64,
    callbacks: Vec<Rc<dyn Fn()>>,
}

thread_local! {
    static AVAILABLE: OnceCell<bool> = const { OnceCell::new() };
    static SENT: RefCell<HashMap<String, Sent>> = RefCell::default();
    static GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Chooses where notifications go, for testing: `window` or `system`.
const ROUTE_VARIABLE: &str = "AKHSIA_NOTIFICATIONS";

/// Whether notifications go to the operating system. It is found out once.
pub(super) fn available() -> bool {
    AVAILABLE.with(|available| {
        *available.get_or_init(|| match std::env::var(ROUTE_VARIABLE).as_deref() {
            Ok("window") => false,
            Ok("system") => true,
            _ => find_service(),
        })
    })
}

#[cfg(target_os = "linux")]
fn find_service() -> bool {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    // GNOME Shell offers the first, other desktops the second. Either may also start on demand.
    let names = ["org.gtk.Notifications", "org.freedesktop.Notifications"];
    let call = |method: &str, arguments: Option<glib::Variant>| {
        bus.call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            method,
            arguments.as_ref(),
            None,
            gio::DBusCallFlags::NONE,
            1_000,
            gio::Cancellable::NONE,
        )
    };
    let owned = names.iter().any(|name| {
        call("NameHasOwner", Some((*name,).to_variant()))
            .ok()
            .and_then(|reply| reply.get::<(bool,)>())
            .is_some_and(|(owned,)| owned)
    });
    let found = owned
        || call("ListActivatableNames", None)
            .ok()
            .and_then(|reply| reply.get::<(Vec<String>,)>())
            .is_some_and(|(activatable,)| activatable.iter().any(|name| names.contains(&name.as_str())));
    log::info!(
        "Notifications are shown {}",
        if found { "by the desktop's notification service" } else { "in the main window" }
    );
    found
}

#[cfg(not(target_os = "linux"))]
fn find_service() -> bool {
    false
}

/// Shows `notice` through the operating system, replacing any notification it shows with the same id.
pub(super) fn send(id: &str, notice: &Notice) {
    let application = relm4::main_application();
    ensure_action(application.upcast_ref());
    let notification = gio::Notification::new(&notice.title);
    if let Some(body) = &notice.body {
        notification.set_body(Some(body));
    }
    notification.set_priority(match notice.kind {
        NoticeKind::Error => gio::NotificationPriority::High,
        NoticeKind::Warning | NoticeKind::Info | NoticeKind::Success => gio::NotificationPriority::Normal,
    });
    for (index, action) in notice.actions.iter().enumerate() {
        notification.add_button_with_target_value(
            &action.label,
            &format!("app.{ACTION_NAME}"),
            Some(&format!("{index}:{id}").to_variant()),
        );
    }
    let generation = GENERATION.with(|count| {
        count.set(count.get() + 1);
        count.get()
    });
    SENT.with_borrow_mut(|sent| {
        let callbacks = notice.actions.iter().map(|action| action.on_activate.clone()).collect();
        sent.insert(id.to_owned(), Sent { generation, callbacks });
    });
    application.send_notification(Some(id), &notification);
    if let Some(duration) = notice.duration {
        let id = id.to_owned();
        glib::timeout_add_local_once(duration, move || {
            // A later notification with the same id has its own time.
            let current = SENT.with_borrow(|sent| sent.get(&id).is_some_and(|sent| sent.generation == generation));
            if current {
                withdraw(&id);
            }
        });
    }
}

/// Takes a notification back from the operating system. Does nothing if it was not sent there.
pub(super) fn withdraw(id: &str) {
    if SENT.with_borrow_mut(|sent| sent.remove(id)).is_some() {
        relm4::main_application().withdraw_notification(id);
    }
}

/// Adds the action that the buttons of notifications call, once.
fn ensure_action(application: &gio::Application) {
    if application.lookup_action(ACTION_NAME).is_some() {
        return;
    }
    let action = gio::SimpleAction::new(ACTION_NAME, Some(glib::VariantTy::STRING));
    action.connect_activate(|_, target| {
        let Some(target) = target.and_then(|target| target.get::<String>()) else {
            return;
        };
        let Some((index, id)) = target.split_once(':') else {
            return;
        };
        let Ok(index) = index.parse::<usize>() else {
            return;
        };
        let callback = SENT.with_borrow(|sent| sent.get(id).and_then(|sent| sent.callbacks.get(index).cloned()));
        if let Some(callback) = callback {
            callback();
        }
    });
    application.add_action(&action);
}
