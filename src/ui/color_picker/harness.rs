//! A window with one color row, for driving the dialog with real input from outside (for example
//! with `xdotool` on the virtual display). It is ignored by default. It writes each change of the
//! row to `$UAT_OUT/changes.txt` and ends by itself after `$UAT_SECONDS`:
//!
//! `UAT_OUT=<folder> xvfb-run cargo test color_row_harness -- --ignored --nocapture`

use relm4::gtk::{self, prelude::*};

use super::store;
use super::ColorSettings;
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;

#[gtk::test]
#[ignore]
fn color_row_harness() {
    let out = std::env::var("UAT_OUT").expect("UAT_OUT names a folder");
    let seconds: u64 = std::env::var("UAT_SECONDS").ok().and_then(|value| value.parse().ok()).unwrap_or(60);
    let initial = std::env::var("UAT_INITIAL").ok();
    let mut seeded = ColorSettings::default();
    for hex in ["#4f81bdff", "#c0392bff", "#27ae60ff"] {
        seeded.save_color(hex);
    }
    store::install(seeded, |_| {});

    let window = gtk::Window::new();
    window.set_title(Some("Row harness"));
    window.set_default_size(420, 120);
    let row = AkhColorSettingRow::configured("Background color", true, true, initial.as_deref());
    row.set_margin_top(20);
    row.set_margin_start(20);
    row.set_margin_end(20);
    window.set_child(Some(&row));
    let log = format!("{out}/changes.txt");
    row.connect_hex_changed(move |hex| {
        use std::io::Write;
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .and_then(|mut file| writeln!(file, "{hex:?}"));
    });
    window.present();

    let context = gtk::glib::MainContext::default();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    while std::time::Instant::now() < end {
        while context.iteration(false) {}
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let _ = std::fs::write(format!("{out}/final.txt"), format!("{:?}", row.hex()));
}
