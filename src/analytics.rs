//! Usage analytics sent to PostHog, when the user has allowed it.
//!
//! Nothing is sent unless the user turned on "Send analytics" in the preferences. Events say only that something
//! happened (for now, that the program started) with the version and operating system. They carry the analytics ID,
//! a random number that says nothing about the user and that the user can replace. The address of the computer is
//! neither kept nor used to guess a location. Builds made for development send nothing, like crash reports.

use std::sync::Mutex;

use posthog::{ClientOptionsBuilder, Event};

use crate::app_settings::AnalyticsSettings;

/// Identifies the project. It only lets a program send to the project, not read from it, so it is not a secret.
const PROJECT_KEY: &str = "phc_ojXRQvqE7sBi67Vz5MmrkRnT2vFAeyhCgBRwVFqYoN4k";

/// Sent as the address of every event, in place of the real one.
const NO_ADDRESS: &str = "0.0.0.0";

/// Analytics while it is on: the client, and the analytics ID its events carry.
struct Running {
    client: posthog::Client,
    tracking_id: String,
}

static CLIENT: Mutex<Option<Running>> = Mutex::new(None);

/// Turns analytics on or off, or changes its ID, to match what the user allows. Calling it again with the same
/// settings does nothing. Turning it on says that the program started.
pub(crate) fn apply(settings: &AnalyticsSettings) {
    let Ok(mut running) = CLIENT.lock() else { return };
    let allowed = settings.enabled && crate::crash_reporting::sends_from_this_build();
    let unchanged = match running.as_ref() {
        Some(current) => allowed && current.tracking_id == settings.tracking_id,
        None => !allowed,
    };
    if unchanged {
        return;
    }
    if let Some(old) = running.take() {
        old.client.shutdown();
    }
    if !allowed {
        return;
    }
    let Some(client) = new_client() else { return };
    client.capture(event("app_started", &settings.tracking_id));
    *running = Some(Running { client, tracking_id: settings.tracking_id.clone() });
}

/// Makes an event that carries the analytics ID, the version and the operating system, and no address.
fn event(name: &str, tracking_id: &str) -> Event {
    let mut event = Event::new(name, tracking_id);
    // PostHog takes the address of the sender for the event unless the event brings one, so it brings one that
    // names no one. Turning off the GeoIP lookup alone would still keep the real address.
    let _ = event.insert_prop("$ip", NO_ADDRESS);
    let _ = event.insert_prop("version", env!("CARGO_PKG_VERSION"));
    let _ = event.insert_prop("os", std::env::consts::OS);
    event
}

/// Sends what is still waiting. Called when the program ends, so the last events are not lost.
pub(crate) fn finish() {
    if let Ok(mut running) = CLIENT.lock()
        && let Some(running) = running.take()
    {
        running.client.shutdown();
    }
}

/// Makes the connection to PostHog, or `None` if it cannot be made.
fn new_client() -> Option<posthog::Client> {
    // The connection library leaves the choice of encryption provider to the program.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let options = ClientOptionsBuilder::default()
        .api_key(PROJECT_KEY.to_string())
        .disable_geoip(true)
        .build()
        .ok()?;
    Some(posthog::client(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_replace_the_address_of_the_sender() {
        let event = event("app_started", "7b0f4a56-1f0a-4a47-9d52-2a3f6f5c8b11");
        assert_eq!(event.properties().get("$ip"), Some(&serde_json::json!(NO_ADDRESS)));
    }

    #[test]
    fn tests_never_send_analytics() {
        apply(&AnalyticsSettings { enabled: true, tracking_id: "7b0f4a56-1f0a-4a47-9d52-2a3f6f5c8b11".to_string() });
        assert!(CLIENT.lock().unwrap().is_none());
    }
}
