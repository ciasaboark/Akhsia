//! The window that shows the pictures a report holds, from the Report menu.
//!
//! Embedded copies are the report's own pictures and can be added and deleted here. Linked pictures are files the report
//! points to; they are shown with a link icon and are removed by changing the widgets that use them, not here. A
//! picture that a widget uses is marked "In use" and is never deleted.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use relm4::gtk::prelude::*;
use relm4::gtk::{gdk, gio, glib};
use relm4::adw::prelude::AdwWindowExt;
use relm4::{adw, gtk};

use crate::image_support::{DecodedImageV1, decode_image_attachment, guess_image_mime_type, resolve_image_source};
use crate::ui::file_folders::{self, FileKind};
use crate::state::{ImageSourceV1, ReportAttachmentV1, ReportAttachmentsV1};
use crate::ui::workspace::page_layout::editor::windows::image_source_wizard::prompt_embed_image_dialog;

/// A linked picture that a report's image widget points to.
#[derive(Clone)]
pub(crate) struct LinkedPicture {
    pub(crate) source: ImageSourceV1,
    /// The path as it is shown to the user.
    pub(crate) label: String,
    /// The widgets that use it, as the user sees them.
    pub(crate) used_by: Vec<String>,
}

/// What the window shows: a snapshot of the report's pictures and how the widgets use them.
pub(crate) struct AttachmentsView {
    pub(crate) attachments: ReportAttachmentsV1,
    /// For each embedded copy, the widgets that use it.
    pub(crate) embedded_uses: BTreeMap<String, Vec<String>>,
    pub(crate) linked: Vec<LinkedPicture>,
    /// The report's file, which a relative link is resolved against.
    pub(crate) report_file_path: Option<PathBuf>,
}

/// One card in the window. Cards are kept in the order they are shown, so a selected card's position finds it.
#[derive(Clone)]
enum Entry {
    Embedded { hash: String },
    Linked { index: usize },
}

struct Window {
    /// Held weakly: the window keeps this state alive, so the state does not keep the window alive.
    window: glib::WeakRef<adw::Window>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    embedded_uses: BTreeMap<String, Vec<String>>,
    linked: Vec<LinkedPicture>,
    report_file_path: Option<PathBuf>,
    /// Decoded thumbnails of the embedded copies, so a rebuild does not decode them again.
    thumbnails: RefCell<HashMap<String, gdk::Texture>>,
    entries: RefCell<Vec<Entry>>,
    flow: gtk::FlowBox,
    pages: gtk::Stack,
    delete_button: gtk::Button,
    on_change: Rc<dyn Fn(ReportAttachmentsV1)>,
}

/// Opens the window for a report's pictures. `on_change` receives the whole set of embedded copies after each change.
pub(crate) fn present(parent: Option<&gtk::Window>, view: AttachmentsView, on_change: Rc<dyn Fn(ReportAttachmentsV1)>) {
    let window = adw::Window::builder()
        .title("Report Attachments")
        .modal(true)
        .default_width(960)
        .default_height(640)
        .build();
    if let Some(parent) = parent {
        window.set_transient_for(Some(parent));
    }

    let header = adw::HeaderBar::new();
    let add_button = gtk::Button::with_label("Add Picture…");
    let delete_button = gtk::Button::builder().label("Delete Selected").sensitive(false).build();
    delete_button.add_css_class("destructive-action");
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    toolbar.set_margin_start(12);
    toolbar.set_margin_end(12);
    toolbar.set_margin_top(8);
    toolbar.set_margin_bottom(8);
    toolbar.append(&add_button);
    toolbar.append(&delete_button);

    let flow = gtk::FlowBox::new();
    flow.set_selection_mode(gtk::SelectionMode::Multiple);
    flow.set_homogeneous(true);
    flow.set_column_spacing(12);
    flow.set_row_spacing(12);
    flow.set_margin_start(12);
    flow.set_margin_end(12);
    flow.set_margin_top(12);
    flow.set_margin_bottom(12);
    flow.set_valign(gtk::Align::Start);
    // A double-click views a picture; a single click only selects it.
    flow.set_activate_on_single_click(false);
    let scrolled = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&flow).vexpand(true).build();

    let empty = adw::StatusPage::builder()
        .icon_name("image-x-generic-symbolic")
        .title("No pictures in this report")
        .description("Add a picture, or link one from an image widget on a page set.")
        .build();
    let pages = gtk::Stack::new();
    pages.add_named(&empty, Some("empty"));
    pages.add_named(&scrolled, Some("pictures"));

    let view_frame = adw::ToolbarView::new();
    view_frame.add_top_bar(&header);
    view_frame.add_top_bar(&toolbar);
    view_frame.set_content(Some(&pages));
    window.set_content(Some(&view_frame));

    let state = Rc::new(Window {
        window: window.downgrade(),
        attachments: Rc::new(RefCell::new(view.attachments)),
        embedded_uses: view.embedded_uses,
        linked: view.linked,
        report_file_path: view.report_file_path,
        thumbnails: RefCell::new(HashMap::new()),
        entries: RefCell::new(Vec::new()),
        flow: flow.clone(),
        pages,
        delete_button: delete_button.clone(),
        on_change,
    });

    install_css();
    rebuild(&state);
    // The window owns the state: the handlers below refer to it weakly, so it lives as long as the window does.
    let keep = state.clone();
    window.connect_destroy(move |_| {
        let _ = &keep;
    });

    {
        let state = Rc::downgrade(&state);
        add_button.connect_clicked(move |_| {
            if let Some(state) = state.upgrade() {
                add_picture(&state);
            }
        });
    }
    {
        let state = Rc::downgrade(&state);
        delete_button.connect_clicked(move |_| {
            let Some(state) = state.upgrade() else { return };
            let hashes = selected_embedded(&state);
            delete_pictures(&state, hashes);
        });
    }
    {
        let state = Rc::downgrade(&state);
        flow.connect_selected_children_changed(move |_| {
            if let Some(state) = state.upgrade() {
                state.delete_button.set_sensitive(!selected_entries(&state).is_empty());
            }
        });
    }
    {
        let state = Rc::downgrade(&state);
        flow.connect_child_activated(move |_, child| {
            if let Some(state) = state.upgrade() {
                let entry = state.entries.borrow().get(child.index() as usize).cloned();
                if let Some(entry) = entry {
                    view_picture(&state, &entry);
                }
            }
        });
    }
    {
        let keys = gtk::EventControllerKey::new();
        let closing = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                if let Some(window) = closing.upgrade() {
                    window.close();
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
    }

    window.present();
    // Nothing is selected when the window opens, though the first card can be given the focus as it appears.
    flow.unselect_all();
}

/// Lets the user choose one picture the report already holds, for an image widget. The cards look as they do in the
/// attachments window, without the "In use" pill. A double-click or "Use Picture" calls `on_pick` with the hash.
pub(crate) fn pick_picture(parent: Option<&gtk::Window>, attachments: ReportAttachmentsV1, on_pick: Rc<dyn Fn(String)>) {
    install_css();
    let window = adw::Window::builder().title("Choose a Picture").modal(true).default_width(720).default_height(520).build();
    if let Some(parent) = parent {
        window.set_transient_for(Some(parent));
    }
    let header = adw::HeaderBar::new();
    let use_button = gtk::Button::with_label("Use Picture");
    use_button.add_css_class("suggested-action");
    use_button.set_sensitive(false);
    header.pack_end(&use_button);

    let flow = gtk::FlowBox::new();
    flow.set_selection_mode(gtk::SelectionMode::Single);
    flow.set_homogeneous(true);
    flow.set_column_spacing(12);
    flow.set_row_spacing(12);
    flow.set_margin_start(12);
    flow.set_margin_end(12);
    flow.set_margin_top(12);
    flow.set_margin_bottom(12);
    flow.set_valign(gtk::Align::Start);
    flow.set_activate_on_single_click(false);
    let scrolled = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&flow).vexpand(true).build();
    let empty = adw::StatusPage::builder()
        .icon_name("image-x-generic-symbolic")
        .title("No pictures in this report")
        .description("Choose a file from disk instead, or add a picture from Report Attachments.")
        .build();
    let pages = gtk::Stack::new();
    pages.add_named(&empty, Some("empty"));
    pages.add_named(&scrolled, Some("pictures"));
    let frame = adw::ToolbarView::new();
    frame.add_top_bar(&header);
    frame.set_content(Some(&pages));
    window.set_content(Some(&frame));

    let mut hashes: Vec<String> = attachments.attachments.keys().cloned().collect();
    hashes.sort();
    for hash in &hashes {
        let Some(attachment) = attachments.attachments.get(hash) else { continue };
        let thumbnail = decode_image_attachment(attachment).ok().and_then(|decoded| texture_of(&decoded));
        let card = card_frame(&[]);
        card.append(&card_picture(thumbnail.as_ref()));
        let name = crate::ui::workspace::page_layout::common::image::image_attachment_display_name(attachment);
        let resolution = match (attachment.width, attachment.height) {
            (Some(width), Some(height)) => format!("{width} × {height}"),
            _ => String::from("Size not known"),
        };
        card.append(&footer(&name, &attachment.mime_type, attachment.added_ms, &resolution));
        flow.append(&card);
    }
    pages.set_visible_child_name(if hashes.is_empty() { "empty" } else { "pictures" });
    let hashes = Rc::new(hashes);

    let choose = {
        let hashes = hashes.clone();
        let on_pick = on_pick.clone();
        let window = window.downgrade();
        move |index: usize| {
            if let Some(hash) = hashes.get(index) {
                on_pick(hash.clone());
                if let Some(window) = window.upgrade() {
                    window.close();
                }
            }
        }
    };
    let choose = Rc::new(choose);
    {
        let use_button = use_button.clone();
        flow.connect_selected_children_changed(move |flow| {
            use_button.set_sensitive(!flow.selected_children().is_empty());
        });
    }
    {
        let choose = choose.clone();
        let flow = flow.clone();
        use_button.connect_clicked(move |_| {
            if let Some(child) = flow.selected_children().first() {
                choose(child.index() as usize);
            }
        });
    }
    {
        let choose = choose.clone();
        flow.connect_child_activated(move |_, child| choose(child.index() as usize));
    }
    {
        let keys = gtk::EventControllerKey::new();
        let closing = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                if let Some(window) = closing.upgrade() {
                    window.close();
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
    }
    window.present();
    // Nothing is selected when the window opens, though the first card can be given the focus as it appears.
    flow.unselect_all();
}

/// The embedded copies selected in the window, by hash.
fn selected_embedded(state: &Rc<Window>) -> Vec<String> {
    selected_entries(state)
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Embedded { hash } => Some(hash),
            Entry::Linked { .. } => None,
        })
        .collect()
}

fn selected_entries(state: &Rc<Window>) -> Vec<Entry> {
    let entries = state.entries.borrow();
    state
        .flow
        .selected_children()
        .iter()
        .filter_map(|child| entries.get(child.index() as usize).cloned())
        .collect()
}

/// Shows every picture the window holds, or the empty page when there are none.
fn rebuild(state: &Rc<Window>) {
    while let Some(child) = state.flow.first_child() {
        state.flow.remove(&child);
    }
    let mut entries = Vec::new();
    let attachments = state.attachments.borrow().clone();
    let mut hashes: Vec<&String> = attachments.attachments.keys().collect();
    hashes.sort();
    for hash in hashes {
        if let Some(attachment) = attachments.attachments.get(hash) {
            entries.push(Entry::Embedded { hash: hash.clone() });
            let card = embedded_card(state, attachment, hash);
            state.flow.append(&card);
        }
    }
    for (index, linked) in state.linked.iter().enumerate() {
        entries.push(Entry::Linked { index });
        let card = linked_card(state, index, linked);
        state.flow.append(&card);
    }
    let has_pictures = !entries.is_empty();
    *state.entries.borrow_mut() = entries;
    state.pages.set_visible_child_name(if has_pictures { "pictures" } else { "empty" });
    state.delete_button.set_sensitive(false);
}

fn embedded_card(state: &Rc<Window>, attachment: &ReportAttachmentV1, hash: &str) -> gtk::Box {
    let used_by = state.embedded_uses.get(hash).cloned().unwrap_or_default();
    let thumbnail = thumbnail_for(state, attachment, hash);
    let card = card_frame(&used_by);
    let picture = card_picture(thumbnail.as_ref());
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&picture));
    add_pill(&overlay, &used_by);
    card.append(&overlay);
    let name = crate::ui::workspace::page_layout::common::image::image_attachment_display_name(attachment);
    let resolution = match (attachment.width, attachment.height) {
        (Some(width), Some(height)) => format!("{width} × {height}"),
        _ => String::from("Size not known"),
    };
    card.append(&footer(&name, &attachment.mime_type, attachment.added_ms, &resolution));
    attach_card_gestures(state, &card, Entry::Embedded { hash: hash.to_owned() });
    card
}

fn linked_card(state: &Rc<Window>, index: usize, linked: &LinkedPicture) -> gtk::Box {
    let card = card_frame(&linked.used_by);
    let picture = card_picture(None);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&picture));
    let spinner = gtk::Spinner::new();
    spinner.set_halign(gtk::Align::Center);
    spinner.set_valign(gtk::Align::Center);
    spinner.start();
    overlay.add_overlay(&spinner);
    let link = gtk::Image::from_icon_name("insert-link-symbolic");
    link.set_tooltip_text(Some("Linked file"));
    link.set_halign(gtk::Align::Start);
    link.set_valign(gtk::Align::Start);
    link.set_margin_start(6);
    link.set_margin_top(6);
    overlay.add_overlay(&link);
    add_pill(&overlay, &linked.used_by);
    card.append(&overlay);
    let name = linked.label.rsplit(['/', '\\']).next().unwrap_or(&linked.label).to_owned();
    let resolution = gtk::Label::builder().label("Loading…").xalign(0.0).css_classes(vec!["dim-label".to_owned()]).build();
    card.append(&footer_with(&name, "Linked", None, &resolution));
    card.set_tooltip_text(Some(&linked.label));
    attach_card_gestures(state, &card, Entry::Linked { index });

    // The file is read on a worker thread so the window does not wait for a large or slow file.
    let source = linked.source.clone();
    let base = state.report_file_path.clone();
    let task = gio::spawn_blocking(move || resolve_image_source(&source, &ReportAttachmentsV1::default(), base.as_deref()));
    let picture = picture.clone();
    let spinner = spinner.clone();
    let resolution = resolution.clone();
    glib::spawn_future_local(async move {
        spinner.stop();
        spinner.set_visible(false);
        match task.await {
            Ok(Ok(decoded)) => {
                if let Some(texture) = texture_of(&decoded) {
                    picture.set_paintable(Some(&texture));
                }
                resolution.set_label(&format!("{} × {}", decoded.width, decoded.height));
                resolution.remove_css_class("dim-label");
            }
            _ => {
                resolution.set_label("Could not be read");
            }
        }
    });
    card
}

fn thumbnail_for(state: &Rc<Window>, attachment: &ReportAttachmentV1, hash: &str) -> Option<gdk::Texture> {
    if let Some(texture) = state.thumbnails.borrow().get(hash) {
        return Some(texture.clone());
    }
    let texture = decode_image_attachment(attachment).ok().and_then(|decoded| texture_of(&decoded))?;
    state.thumbnails.borrow_mut().insert(hash.to_owned(), texture.clone());
    Some(texture)
}

/// A picture as GTK can draw it, from decoded RGBA pixels.
fn texture_of(decoded: &DecodedImageV1) -> Option<gdk::Texture> {
    if decoded.width == 0 || decoded.height == 0 {
        return None;
    }
    let bytes = glib::Bytes::from(decoded.rgba.as_slice());
    let stride = decoded.width as usize * 4;
    Some(gdk::MemoryTexture::new(decoded.width as i32, decoded.height as i32, gdk::MemoryFormat::R8g8b8a8, &bytes, stride).upcast())
}

fn card_frame(used_by: &[String]) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
    card.add_css_class("card");
    card.add_css_class("report-attachment-card");
    card.set_width_request(200);
    let tooltip = used_by.join("\n");
    card.set_tooltip_text(if used_by.is_empty() { None } else { Some(tooltip.as_str()) });
    card
}

fn card_picture(texture: Option<&gdk::Texture>) -> gtk::Picture {
    let picture = gtk::Picture::new();
    picture.set_content_fit(gtk::ContentFit::Contain);
    picture.set_size_request(184, 120);
    picture.set_can_shrink(true);
    if let Some(texture) = texture {
        picture.set_paintable(Some(texture));
    }
    picture
}

/// The "In use" pill, shown on a picture a widget uses.
fn add_pill(overlay: &gtk::Overlay, used_by: &[String]) {
    if used_by.is_empty() {
        return;
    }
    let pill = gtk::Label::new(Some("In use"));
    pill.add_css_class("report-attachment-pill");
    pill.set_halign(gtk::Align::End);
    pill.set_valign(gtk::Align::Start);
    pill.set_margin_end(6);
    pill.set_margin_top(6);
    pill.set_tooltip_text(Some(&used_by.join("\n")));
    overlay.add_overlay(&pill);
}

fn footer(name: &str, mime_type: &str, added_ms: Option<i64>, resolution: &str) -> gtk::Box {
    let resolution = gtk::Label::builder().label(resolution).xalign(0.0).css_classes(vec!["dim-label".to_owned()]).build();
    footer_with(name, &type_label(mime_type), added_ms, &resolution)
}

/// The name, type, date added and resolution under a picture.
fn footer_with(name: &str, type_name: &str, added_ms: Option<i64>, resolution: &gtk::Label) -> gtk::Box {
    let footer = gtk::Box::new(gtk::Orientation::Vertical, 2);
    footer.set_margin_start(8);
    footer.set_margin_end(8);
    footer.set_margin_bottom(8);
    let name_label = gtk::Label::builder().label(name).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(26).build();
    name_label.add_css_class("heading");
    let caption = |text: &str| gtk::Label::builder().label(text).xalign(0.0).css_classes(vec!["caption".to_owned(), "dim-label".to_owned()]).build();
    footer.append(&name_label);
    footer.append(&caption(&format!("{type_name} · {}", added_text(added_ms))));
    footer.append(resolution);
    footer
}

/// The date a picture was added, or that it was not recorded.
fn added_text(added_ms: Option<i64>) -> String {
    let Some(ms) = added_ms else {
        return String::from("Date not recorded");
    };
    glib::DateTime::from_unix_local(ms / 1000)
        .ok()
        .and_then(|date| date.format("%Y-%m-%d").ok())
        .map(|text| format!("Added {text}"))
        .unwrap_or_else(|| String::from("Date not recorded"))
}

fn type_label(mime_type: &str) -> String {
    match mime_type {
        "image/png" => String::from("PNG"),
        "image/webp" => String::from("WebP"),
        "image/jpeg" => String::from("JPEG"),
        "image/svg+xml" => String::from("SVG"),
        "image/gif" => String::from("GIF"),
        other => other.to_owned(),
    }
}

/// Selection, the double-click view and the right-click menu for one card.
fn attach_card_gestures(state: &Rc<Window>, card: &gtk::Box, entry: Entry) {
    let menu = gtk::GestureClick::new();
    menu.set_button(3);
    let weak = Rc::downgrade(state);
    let card_for_menu = card.clone();
    menu.connect_pressed(move |_, _, _, _| {
        let Some(state) = weak.upgrade() else { return };
        let popover = gtk::Popover::new();
        popover.set_parent(&card_for_menu);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let view = gtk::Button::with_label("View");
        view.add_css_class("flat");
        let weak_view = Rc::downgrade(&state);
        let view_entry = entry.clone();
        let view_popover = popover.clone();
        view.connect_clicked(move |_| {
            view_popover.popdown();
            if let Some(state) = weak_view.upgrade() {
                view_picture(&state, &view_entry);
            }
        });
        column.append(&view);
        if let Entry::Embedded { hash } = &entry {
            let delete = gtk::Button::with_label("Delete");
            delete.add_css_class("flat");
            delete.add_css_class("destructive-action");
            let weak_delete = Rc::downgrade(&state);
            let hash = hash.clone();
            let delete_popover = popover.clone();
            delete.connect_clicked(move |_| {
                delete_popover.popdown();
                if let Some(state) = weak_delete.upgrade() {
                    delete_pictures(&state, vec![hash.clone()]);
                }
            });
            column.append(&delete);
        } else {
            let note = gtk::Label::new(Some("Change the widgets that use this file to remove it."));
            note.set_wrap(true);
            note.set_max_width_chars(28);
            note.add_css_class("caption");
            column.append(&note);
        }
        popover.set_child(Some(&column));
        popover.connect_closed(|popover| popover.unparent());
        popover.popup();
    });
    card.add_controller(menu);
}

/// Shows one picture at full size, in its own window.
fn view_picture(state: &Rc<Window>, entry: &Entry) {
    let viewer = adw::Window::builder().modal(false).default_width(800).default_height(600).build();
    if let Some(window) = state.window.upgrade() {
        viewer.set_transient_for(Some(&window));
    }
    let picture = gtk::Picture::new();
    picture.set_content_fit(gtk::ContentFit::Contain);
    picture.set_can_shrink(true);
    viewer.set_content(Some(&picture));
    match entry {
        Entry::Embedded { hash } => {
            viewer.set_title(Some(&hash[..hash.len().min(12)]));
            let attachments = state.attachments.borrow();
            if let Some(attachment) = attachments.attachments.get(hash) {
                viewer.set_title(Some(&crate::ui::workspace::page_layout::common::image::image_attachment_display_name(attachment)));
                if let Some(texture) = decode_image_attachment(attachment).ok().and_then(|decoded| texture_of(&decoded)) {
                    picture.set_paintable(Some(&texture));
                }
            }
        }
        Entry::Linked { index } => {
            let Some(linked) = state.linked.get(*index) else { return };
            viewer.set_title(Some(&linked.label));
            let source = linked.source.clone();
            let base = state.report_file_path.clone();
            let task = gio::spawn_blocking(move || resolve_image_source(&source, &ReportAttachmentsV1::default(), base.as_deref()));
            let picture = picture.clone();
            glib::spawn_future_local(async move {
                if let Ok(Ok(decoded)) = task.await {
                    if let Some(texture) = texture_of(&decoded) {
                        picture.set_paintable(Some(&texture));
                    }
                }
            });
        }
    }
    viewer.present();
}

/// Deletes the embedded copies that no widget uses. A picture in use is kept, and the user is told which ones.
fn delete_pictures(state: &Rc<Window>, hashes: Vec<String>) {
    if hashes.is_empty() {
        return;
    }
    let (in_use, free) = split_for_delete(hashes, &state.embedded_uses);
    if free.is_empty() {
        let body = format!(
            "{} {} in use and cannot be deleted. Change the widgets that use {} first.",
            in_use.len(),
            if in_use.len() == 1 { "picture is" } else { "pictures are" },
            if in_use.len() == 1 { "it" } else { "them" }
        );
        if let Some(window) = state.window.upgrade() {
            show_alert(&window, "Picture In Use", &body);
        }
        return;
    }
    let count = free.len();
    let mut body = format!("{} will be removed from the report. This cannot be undone.", if count == 1 { "This picture" } else { "These pictures" });
    if !in_use.is_empty() {
        body.push_str(&format!(" {} in use will be kept.", in_use.len()));
    }
    let heading = if count == 1 { "Delete Picture?" } else { "Delete Pictures?" };
    let Some(window) = state.window.upgrade() else { return };
    confirm(&window, heading, &body, "Delete", {
        let state = Rc::downgrade(state);
        move || {
            let Some(state) = state.upgrade() else { return };
            {
                let mut attachments = state.attachments.borrow_mut();
                for hash in &free {
                    attachments.attachments.remove(hash);
                }
            }
            for hash in &free {
                state.thumbnails.borrow_mut().remove(hash);
            }
            rebuild(&state);
            (state.on_change)(state.attachments.borrow().clone());
        }
    });
}

/// Splits the pictures asked to be deleted into those a widget uses, which are kept, and those that can go.
fn split_for_delete(hashes: Vec<String>, uses: &BTreeMap<String, Vec<String>>) -> (Vec<String>, Vec<String>) {
    hashes.into_iter().partition(|hash| uses.get(hash).is_some_and(|users| !users.is_empty()))
}

/// Asks the user to add a picture from a file, through the same wizard the image widget uses.
fn add_picture(state: &Rc<Window>) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Images"));
    filter.add_pixbuf_formats();
    for pattern in ["*.png", "*.jpg", "*.jpeg", "*.gif", "*.webp", "*.tif", "*.tiff", "*.svg"] {
        filter.add_pattern(pattern);
    }
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder().title("Add Picture").modal(true).build();
    dialog.set_filters(Some(&filters));
    if let Some(folder) = file_folders::start_folder(FileKind::Picture) {
        dialog.set_initial_folder(Some(&gio::File::for_path(folder)));
    }
    let weak: Weak<Window> = Rc::downgrade(state);
    let Some(window) = state.window.upgrade() else { return };
    let alert_parent = window.clone();
    let picker_parent = window.clone();
    dialog.open(Some(&picker_parent), gio::Cancellable::NONE, move |chosen| {
        let Ok(file) = chosen else { return };
        let Some(state) = weak.upgrade() else { return };
        let Some(path) = file.path() else { return };
        let name = file.basename().map(|name| name.display().to_string());
        let bytes = match file.load_bytes(gio::Cancellable::NONE) {
            Ok((bytes, _)) => bytes.to_vec(),
            Err(_) => return show_alert(&alert_parent, "Picture Not Read", "The picture could not be read."),
        };
        file_folders::remember(FileKind::Picture, &path);
        let mime_type = guess_image_mime_type(&bytes, name.as_deref()).unwrap_or_default();
        let source_hash = crate::image_support::image_source_hash(&bytes);
        let apply = {
            let weak = Rc::downgrade(&state);
            Rc::new(move |_source: ImageSourceV1, _label: String| {
                let Some(state) = weak.upgrade() else { return };
                rebuild(&state);
                (state.on_change)(state.attachments.borrow().clone());
            })
        };
        prompt_embed_image_dialog(
            Some(window.clone().upcast()),
            path,
            bytes,
            name,
            mime_type,
            source_hash,
            state.attachments.clone(),
            apply,
        );
    });
}

fn show_alert(parent: &adw::Window, heading: &str, body: &str) {
    use relm4::adw::prelude::*;
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("ok", "OK");
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("ok");
    dialog.present(Some(parent));
}

/// Asks before doing something that cannot be undone. The action runs only on the destructive response.
fn confirm(parent: &adw::Window, heading: &str, body: &str, action_label: &str, on_confirm: impl Fn() + 'static) {
    use relm4::adw::prelude::*;
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("confirm", action_label);
    dialog.set_response_appearance("confirm", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog.connect_response(None, move |_, response| {
        if response == "confirm" {
            on_confirm();
        }
    });
    dialog.present(Some(parent));
}

fn install_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        ".report-attachment-pill {\
            padding: 1px 8px;\
            border-radius: 999px;\
            background-color: alpha(@accent_bg_color, 0.9);\
            color: @accent_fg_color;\
            font-size: smaller;\
            font-weight: 600;\
        }\
        .report-attachment-card { padding: 6px; border-radius: 12px; outline: 2px solid transparent; outline-offset: -2px; }\
        flowboxchild:selected .report-attachment-card {\
            outline-color: @accent_color;\
            background-color: alpha(@accent_bg_color, 0.14);\
        }",
    );
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_a_widget_uses_is_kept_when_others_are_deleted() {
        let mut uses = BTreeMap::new();
        uses.insert(String::from("used"), vec![String::from("widget 4 on page set Sales")]);
        uses.insert(String::from("empty"), Vec::new());
        let (in_use, free) = split_for_delete(vec![String::from("used"), String::from("free"), String::from("empty")], &uses);
        assert_eq!(in_use, vec![String::from("used")]);
        assert_eq!(free, vec![String::from("free"), String::from("empty")]);
    }

    #[test]
    fn the_date_added_is_shown_or_says_it_was_not_recorded() {
        // The date is in local time, so the expected day is worked out the same way.
        let day = glib::DateTime::from_unix_local(1_786_060_800).unwrap().format("%Y-%m-%d").unwrap();
        assert_eq!(added_text(Some(1_786_060_800_000)), format!("Added {day}"));
        assert_eq!(added_text(None), "Date not recorded");
    }

    #[test]
    fn a_picture_type_is_named_for_the_user() {
        assert_eq!(type_label("image/webp"), "WebP");
        assert_eq!(type_label("image/png"), "PNG");
        assert_eq!(type_label("image/x-odd"), "image/x-odd");
    }

    /// Opens the window with a picture in use and a linked file that does not exist, to check both cards are built and
    /// a missing file is reported rather than failing. GTK must run on one thread.
    #[test]
    #[ignore = "GTK must run on one thread: cargo test report_attachments_window -- --ignored --test-threads=1"]
    fn the_window_shows_embedded_and_linked_pictures_and_a_missing_file_is_reported() {
        let _ = gtk::init();
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255])))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(
            String::from("used"),
            ReportAttachmentV1 {
                source_hash: String::from("used"),
                kind: crate::state::ReportAttachmentKindV1::Image,
                mime_type: String::from("image/png"),
                width: Some(3),
                height: Some(2),
                data_base64: glib::base64_encode(&png.into_inner()).to_string(),
                original_filename: Some(String::from("logo.png")),
                source_file_hash: None,
                added_ms: None,
            },
        );
        let view = AttachmentsView {
            attachments,
            embedded_uses: BTreeMap::from([(String::from("used"), vec![String::from("widget 1 on page set Main")])]),
            linked: vec![LinkedPicture {
                source: ImageSourceV1::Linked { path: crate::state::ImageLinkPathV1::Relative { components: vec![String::from("missing.png")] } },
                label: String::from("missing.png"),
                used_by: Vec::new(),
            }],
            report_file_path: None,
        };
        present(None, view, Rc::new(|_| {}));
        // Give the background read of the missing file time to finish and report it, on the main context.
        let context = glib::MainContext::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < deadline {
            while context.pending() {
                context.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        // The attachments window: a card is selected through the list, and Delete Selected follows the selection.
        let attachments_window = window_titled("Report Attachments").expect("the attachments window is open");
        let cards = first_descendant::<gtk::FlowBox>(attachments_window.upcast_ref()).expect("the cards are in a list");
        let delete = button_labelled(attachments_window.upcast_ref(), "Delete Selected").expect("there is a delete button");
        pump();
        assert!(!delete.is_sensitive(), "nothing is selected, so nothing can be deleted");
        cards.select_child(&cards.child_at_index(0).expect("a card"));
        pump();
        assert!(delete.is_sensitive(), "a selected card lets its picture be deleted");

        // The chooser for an image widget opens on the same thread: GTK starts once per test run.
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 9, 9, 255])))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let mut pictures = ReportAttachmentsV1::default();
        pictures.attachments.insert(
            String::from("logo"),
            ReportAttachmentV1 {
                source_hash: String::from("logo"),
                kind: crate::state::ReportAttachmentKindV1::Image,
                mime_type: String::from("image/png"),
                width: Some(2),
                height: Some(2),
                data_base64: glib::base64_encode(&png.into_inner()).to_string(),
                original_filename: Some(String::from("logo.png")),
                source_file_hash: None,
                added_ms: None,
            },
        );
        let chosen = Rc::new(RefCell::new(Vec::new()));
        let record = chosen.clone();
        pick_picture(None, pictures, Rc::new(move |hash| record.borrow_mut().push(hash)));
        pump();
        let chooser = window_titled("Choose a Picture").expect("the chooser is open");
        let use_button = button_labelled(chooser.upcast_ref(), "Use Picture").expect("there is a use button");
        let cards = first_descendant::<gtk::FlowBox>(chooser.upcast_ref()).expect("the pictures are in a list");
        assert!(chosen.borrow().is_empty(), "nothing is chosen until the user acts");
        assert!(!use_button.is_sensitive(), "Use Picture is off until a picture is selected");
        cards.select_child(&cards.child_at_index(0).expect("a picture"));
        pump();
        assert!(use_button.is_sensitive(), "Use Picture is on once a picture is selected");
        use_button.emit_clicked();
        pump();
        assert_eq!(*chosen.borrow(), vec![String::from("logo")], "the selected picture is the one chosen");
    }
}

/// Runs what is waiting on the main context, so that signals and background loads have happened.
fn pump() {
    let context = glib::MainContext::default();
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(200);
    while std::time::Instant::now() < deadline {
        while context.pending() {
            context.iteration(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The first window with this title that is open.
fn window_titled(title: &str) -> Option<gtk::Window> {
    gtk::Window::toplevels()
        .iter::<glib::Object>()
        .filter_map(Result::ok)
        .filter_map(|object| object.downcast::<gtk::Window>().ok())
        .find(|window| window.title().as_deref() == Some(title))
}

/// The first widget of this type under `root`, in the order they are laid out.
fn first_descendant<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> Option<T> {
    if let Some(found) = root.downcast_ref::<T>() {
        return Some(found.clone());
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = first_descendant::<T>(&widget) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// The button under `root` that shows this label.
fn button_labelled(root: &gtk::Widget, label: &str) -> Option<gtk::Button> {
    let mut found = None;
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(button) = widget.downcast_ref::<gtk::Button>() {
            if button.label().as_deref() == Some(label) {
                return Some(button.clone());
            }
        }
        found = button_labelled(&widget, label);
        if found.is_some() {
            return found;
        }
        child = widget.next_sibling();
    }
    found
}
