//! A visual check of the dialog: renders each tab to a PNG. It is ignored by default, because it
//! needs a display and a folder to write to. Run it by hand on the virtual display:
//!
//! `COLOR_PICKER_SHOTS=<folder> xvfb-run cargo test color_picker_screenshots -- --ignored`

use relm4::gtk::{self, glib, graphene, prelude::*};

use super::model::Hsva;
use super::store;
use super::{ColorSettings, Picker};

fn pump() {
    let context = glib::MainContext::default();
    let end = std::time::Instant::now() + std::time::Duration::from_millis(400);
    while std::time::Instant::now() < end {
        while context.iteration(false) {}
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn save_png(window: &gtk::Window, path: &str) {
    let paintable = gtk::WidgetPaintable::new(Some(window));
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(&snapshot, f64::from(window.width()), f64::from(window.height()));
    let node = snapshot.to_node().expect("a render node");
    let renderer = window.native().and_then(|native| native.renderer()).expect("a renderer");
    let texture = renderer.render_texture(&node, None::<&graphene::Rect>);
    texture.save_to_png(path).expect("the PNG is written");
}

#[gtk::test]
#[ignore]
fn color_picker_screenshots() {
    let directory = std::env::var("COLOR_PICKER_SHOTS").expect("COLOR_PICKER_SHOTS names a folder");
    let mut seeded = ColorSettings::default();
    for hex in ["#4f81bdff", "#c0392bff", "#27ae60ff", "#f1c40fff", "#8e44adff", "#4f81bd80"] {
        seeded.save_color(hex);
    }
    for hex in ["#222222ff", "#e67e22ff"] {
        seeded.use_color(hex);
    }
    store::install(seeded, |_| {});
    let start = Hsva::from_rgba(0.17, 0.36, 0.59, 1.0);
    let picker = Picker::build(None, "Background color", Some(start), true, Box::new(|_| {}));
    picker.window.present();
    for (index, name) in ["saved", "standard", "custom"].into_iter().enumerate() {
        picker.tabs[index].set_active(true);
        pump();
        save_png(&picker.window, &format!("{directory}/{name}.png"));
    }
    picker.space_dropdown.set_selected(1);
    pump();
    save_png(&picker.window, &format!("{directory}/custom-hsla.png"));
    picker.window.close();
}
