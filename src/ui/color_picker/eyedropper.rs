//! Picks a color from anywhere on the screen, through the desktop portal's screenshot service
//! (`org.freedesktop.portal.Screenshot.PickColor`). It is only there on Linux; elsewhere the
//! picker has no eyedropper button.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::gio;
use relm4::gtk::glib::{self, prelude::*};

/// Whether this platform can pick a color from the screen.
pub(crate) const AVAILABLE: bool = cfg!(target_os = "linux");

/// Asks the portal for a color from the screen, and calls `on_picked` with it as red, green and
/// blue (0 to 1) if the user picks one. Nothing is called when the user cancels or the portal is
/// not there.
pub(crate) fn pick_screen_color(on_picked: impl FnOnce((f64, f64, f64)) + 'static) {
    let on_picked = Rc::new(RefCell::new(Some(on_picked)));
    gio::bus_get(gio::BusType::Session, gio::Cancellable::NONE, move |connection| {
        let Ok(connection) = connection else {
            log::warn!("the eyedropper needs the session bus, which is not available");
            return;
        };
        let Some(unique_name) = connection.unique_name() else {
            return;
        };

        // The portal answers on a request object whose path is known from the token, so the
        // answer is listened for before the question is asked.
        let token = format!("akhsia_eyedropper_{}", std::process::id());
        let request_path = format!(
            "/org/freedesktop/portal/desktop/request/{}/{token}",
            unique_name.trim_start_matches(':').replace('.', "_"),
        );
        let subscription = Rc::new(Cell::new(None));
        {
            let subscription_for_handler = subscription.clone();
            let id = connection.signal_subscribe(
                Some("org.freedesktop.portal.Desktop"),
                Some("org.freedesktop.portal.Request"),
                Some("Response"),
                Some(&request_path),
                None,
                gio::DBusSignalFlags::NONE,
                move |connection, _, _, _, _, parameters| {
                    if let Some(id) = subscription_for_handler.take() {
                        connection.signal_unsubscribe(id);
                    }
                    // The answer is (response code, results); code 0 means a color was picked.
                    if parameters.child_value(0).get::<u32>() != Some(0) {
                        return;
                    }
                    let results = glib::VariantDict::new(Some(&parameters.child_value(1)));
                    let color = results
                        .lookup_value("color", None)
                        .and_then(|value| value.get::<(f64, f64, f64)>());
                    if let (Some(color), Some(on_picked)) = (color, on_picked.borrow_mut().take()) {
                        on_picked(color);
                    }
                },
            );
            subscription.set(Some(id));
        }

        let options = glib::VariantDict::new(None);
        options.insert_value("handle_token", &token.to_variant());
        let parameters = glib::Variant::tuple_from_iter(["".to_variant(), options.end()]);
        let failed_connection = connection.clone();
        connection.call(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Screenshot",
            "PickColor",
            Some(&parameters),
            None,
            gio::DBusCallFlags::NONE,
            -1,
            gio::Cancellable::NONE,
            move |result| {
                if let Err(error) = result {
                    log::warn!("the eyedropper could not be started: {error}");
                    // No answer will come, so stop listening for one.
                    if let Some(id) = subscription.take() {
                        failed_connection.signal_unsubscribe(id);
                    }
                }
            },
        );
    });
}
