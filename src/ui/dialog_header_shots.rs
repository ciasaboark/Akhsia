//! A visual check of the dialog headers: renders a few dialogs to PNG. It is ignored by default,
//! because it needs a display and a folder to write to. Run it by hand on the virtual display:
//!
//! `DIALOG_SHOTS=<folder> xvfb-run cargo test dialog_header_screenshots -- --ignored`

use relm4::gtk::{self, glib, graphene, prelude::*};

fn pump() {
    let context = glib::MainContext::default();
    let end = std::time::Instant::now() + std::time::Duration::from_millis(500);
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

fn shoot(window: &gtk::Window, directory: &str, name: &str) {
    window.present();
    pump();
    save_png(window, &format!("{directory}/{name}.png"));
    window.close();
}

/// The first button under `widget` with this label, if any.
fn find_button(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
    if let Some(button) = widget.downcast_ref::<gtk::Button>() {
        if button.label().as_deref() == Some(label) {
            return Some(button.clone());
        }
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = find_button(&current, label) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

/// Renders the second step of the Image Source wizard for a JPEG, which starts with lossy on.
#[gtk::test]
#[ignore]
fn image_wizard_screenshots() {
    use std::{cell::RefCell, rc::Rc};

    let directory = std::env::var("DIALOG_SHOTS").expect("DIALOG_SHOTS names a folder");
    let mut picture = image::RgbImage::new(640, 400);
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        *pixel = image::Rgb([(x / 3) as u8, (y / 2) as u8, ((x + y) / 5) as u8]);
    }
    let mut jpeg = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(picture).write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();

    crate::ui::workspace::page_layout::editor::windows::image_source_wizard::prompt_image_source_choice_dialog(
        None,
        std::path::PathBuf::from("/tmp/photo.jpg"),
        jpeg.into_inner(),
        Some(String::from("photo.jpg")),
        String::from("image/jpeg"),
        String::from("hash"),
        Rc::new(RefCell::new(crate::state::ReportAttachmentsV1::default())),
        None,
        crate::state::ImageSourceV1::Embedded { attachment_hash: String::new() },
        Rc::new(|_, _| {}),
    );
    pump();
    let window = gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
        .find(|window| window.title().as_deref() == Some("Image Source"))
        .expect("the wizard window");
    find_button(window.upcast_ref(), "Next").expect("a Next button").emit_clicked();
    pump();
    pump();
    save_png(&window, &format!("{directory}/image-wizard-resize.png"));
    window.close();
}

/// Captures the otherwise hard-to-trigger unsupported-widget warning with one and several
/// widget types, using the production builder without requiring an incompatible report file.
#[gtk::test]
#[ignore]
fn undrawn_widgets_screenshots() {
    let directory = std::env::var("DIALOG_SHOTS").expect("DIALOG_SHOTS names a folder");
    let parent = gtk::Window::new();
    for (name, widgets) in [
        ("undrawn-widgets-one", vec![String::from("bar_chart")]),
        ("undrawn-widgets-several", vec![String::from("bar_chart"), String::from("pie_chart")]),
    ] {
        let dialog = crate::ui::undrawn_widgets_dialog::build_undrawn_widgets_dialog(
            &parent, &widgets, || {},
        );
        shoot(&dialog.window, &directory, name);
    }
}

/// Captures representative standard confirmations after replacing the illustrated prompts.
#[gtk::test]
#[ignore]
fn standard_confirmation_screenshots() {
    adw::init().expect("libadwaita initializes");
    let directory = std::env::var("DIALOG_SHOTS").expect("DIALOG_SHOTS names a folder");
    let deletion = crate::ui::confirmation_dialog::build_delete_dialog("query", "Sales Summary", || {});
    shoot(&deletion.window, &directory, "delete-query-alert");
    let unsaved = crate::ui::unsaved_changes_dialog::build_unsaved_changes_dialog(
        None, "These reports have unsaved changes:", Some("• Sales\n• Inventory"),
        "Discard All", "Save All", || {}, || {}, || {},
    );
    shoot(&unsaved, &directory, "unsaved-reports-alert");
    let parent = gtk::Window::new();
    let unsupported = crate::ui::undrawn_widgets_dialog::build_undrawn_widgets_dialog(
        &parent, &[String::from("bar_chart"), String::from("pie_chart")], || {},
    );
    shoot(&unsupported.window, &directory, "unsupported-widgets-alert");
}

#[gtk::test]
#[ignore]
fn dialog_header_screenshots() {
    let directory = std::env::var("DIALOG_SHOTS").expect("DIALOG_SHOTS names a folder");
    let parent = gtk::Window::new();

    let create = crate::ui::blueprint::manage_connections::create_connection_dialog::AkhCreateConnectionDialog::new(&parent, None);
    shoot(create.window(), &directory, "create-connection");

    let rename = crate::ui::blueprint::rename_item_dialog::AkhRenameItemDialog::new("Quarterly sales", |_| {});
    shoot(rename.window(), &directory, "rename-item");

    let export = crate::ui::blueprint::export_dialog::AkhExportDialog::new();
    shoot(export.window(), &directory, "export");

    let prompts = crate::ui::blueprint::AkhPromptDialogShell::new();
    shoot(prompts.window(), &directory, "report-prompts");

    let align = crate::ui::icon_dialog::build_icon_dialog(
        None,
        "Align Widget",
        crate::ui::icon_dialog::PAGE_ALIGN_ARTWORK,
    );
    let action = gtk::Button::with_label("Align");
    action.add_css_class("suggested-action");
    align.actions.append(&action);
    align.content.append(&gtk::Label::new(Some("Aligns the widget to the page.")));
    shoot(&align.window, &directory, "align-widget");

    let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    let one = crate::ui::missing_connection_dialog::build_missing_connection_dialog(
        None,
        "Open Report",
        &names(&["Snowflake (external)"]),
        "Load Report",
        || {},
    );
    shoot(&one, &directory, "missing-connection-one");
    let several = crate::ui::missing_connection_dialog::build_missing_connection_dialog(
        None,
        "Open Report",
        &names(&["Snowflake (external)", "Sales DB", "Warehouse & Archive"]),
        "Load Report",
        || {},
    );
    shoot(&several, &directory, "missing-connection-several");

    let unsaved = crate::ui::unsaved_changes_dialog::build_unsaved_changes_dialog(
        None,
        "Report 'Ekwa Test Report' has unsaved changes.\n\nSaving will preserve your changes before close the report.",
        None,
        "Discard Changes",
        "Save Changes",
        || {},
        || {},
        || {},
    );
    shoot(&unsaved, &directory, "unsaved-changes");
}
