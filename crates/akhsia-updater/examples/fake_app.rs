//! A stand-in for Akhsia.exe, used to test the updater end to end. It writes the start marker it is given, then keeps
//! running until it is stopped. It is an example, so it is not shipped.

use std::time::Duration;

fn main() {
    if std::env::var_os("AKHSIA_FAKE_NO_MARKER").is_none() {
        if let Some(marker) = std::env::var_os("AKHSIA_UPDATE_MARKER") {
            std::fs::write(marker, "started").expect("write the start marker");
        }
    }
    std::thread::sleep(Duration::from_secs(300));
}
