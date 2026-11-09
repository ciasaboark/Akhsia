use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::image_support::{
    file_name_for_path, get_image_display_path, guess_image_mime_type, image_source_hash,
};
use crate::state::{
    EditHistory, ImageFitModeV1, ImageFrameObjectV1, ImageSourceV1, PageFrameV1, PageObjectKindV1,
    PageObjectV1, ReportAssetsV1, ReportAttachmentsV1,
};
use crate::ui::workspace::page_layout::common::color::{hex_from_rgba, rgba_from_hex};
use crate::ui::workspace::page_layout::common::image::image_attachment_display_name;
use crate::state::length_to_points;
use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{
    build_delete_object_button, pinned_footer, field_label,
};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::{
    EditorViewportState, MIN_OBJECT_SIZE_PT, PageEditorEdit, record_page_editor_edit,
};

/// Builds the inspector controls for an image page object.
pub(crate) fn build_image_frame_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<
        RefCell<crate::ui::workspace::page_layout::editor::selection::SelectionState>,
    >,
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<&Path>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    image_frame: ImageFrameObjectV1,
    canvas: gtk::DrawingArea,
) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(14);
    root.set_margin_end(14);
    scroller.set_child(Some(&root));

    let title = gtk::Label::new(Some("Image"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    root.append(&title);

    let geometry_object_id = object_id.clone();
    let geometry_objects = objects.clone();
    let geometry_history = history.clone();
    let geometry_history_changed = history_changed.clone();
    let geometry_objects_changed = objects_changed.clone();
    let geometry_canvas = canvas.clone();
    let alignment = geometry_controls::build(
        &object_frame,
        MIN_OBJECT_SIZE_PT,
        move |frame| {
            update_object_frame_from_inspector(
                &geometry_objects,
                &geometry_history,
                &geometry_history_changed,
                &geometry_objects_changed,
                &geometry_object_id,
                frame,
            );
            geometry_canvas.queue_draw();
        },
    );

    root.append(&field_label("File"));
    let file_text = gtk::Label::new(None);
    file_text.set_xalign(0.0);
    file_text.set_hexpand(true);
    file_text.set_margin_top(6);
    file_text.set_margin_bottom(6);
    file_text.set_margin_start(8);
    file_text.set_margin_end(8);
    file_text.set_ellipsize(relm4::gtk::pango::EllipsizeMode::Middle);
    let file_frame = gtk::Frame::new(None);
    file_frame.set_child(Some(&file_text));
    root.append(&file_frame);

    // Shown to the right of the buttons when a linked image's file is gone.
    install_broken_link_css();
    let broken_link = gtk::Button::with_label("Broken link");
    broken_link.add_css_class("link");
    broken_link.add_css_class("akhsia-broken-link");
    broken_link.set_visible(false);
    let check_link = link_checker(
        objects.clone(),
        object_id.clone(),
        report_file_path.map(PathBuf::from),
        broken_link.clone(),
    );
    let file_label = FileDisplay { label: file_text, recheck: check_link.clone() };
    file_label.set_label(&image_frame_display_name(
        &image_frame,
        &assets.borrow(),
        &attachments.borrow(),
        report_file_path,
    ));
    let clear_button = gtk::Button::with_label("Clear");
    let browse: Rc<RefCell<Option<Rc<dyn Fn(Option<gtk::Window>)>>>> = Rc::new(RefCell::new(None));
    let browse_button = gtk::Button::with_label("Browse");
    {
        let objects = objects.clone();
        let file_label = file_label.clone();
        let assets = assets.clone();
        let assets_changed = assets_changed.clone();
        let attachments_changed = attachments_changed.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        clear_button.connect_clicked(move |_| {
            update_image_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.source = ImageSourceV1::Embedded {
                        attachment_hash: String::new(),
                    };
                    frame.asset_id = None;
                },
            );
            let legacy_asset_id = image_asset_id_for_object(&object_id);
            assets.borrow_mut().images.remove(&legacy_asset_id);
            file_label.set_label("");
            assets_changed();
            attachments_changed();
            canvas.queue_draw();
        });
    }
    {
        let objects = objects.clone();
        let file_label = file_label.clone();
        let attachments = attachments.clone();
        let assets_changed = assets_changed.clone();
        let attachments_changed = attachments_changed.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        let report_file_path = report_file_path.map(PathBuf::from);
        let current_source = image_frame.source.clone();
        browse.replace(Some(Rc::new(move |transient_parent: Option<gtk::Window>| {
            let dialog = if let Some(parent) = transient_parent.as_ref() {
                gtk::FileChooserDialog::builder()
                    .title("Select Image")
                    .transient_for(parent)
                    .modal(true)
                    .action(gtk::FileChooserAction::Open)
                    .build()
            } else {
                gtk::FileChooserDialog::builder()
                    .title("Select Image")
                    .modal(true)
                    .action(gtk::FileChooserAction::Open)
                    .build()
            };
            dialog.add_button("Cancel", gtk::ResponseType::Cancel);
            dialog.add_button("Open", gtk::ResponseType::Accept);
            dialog.set_default_response(gtk::ResponseType::Accept);
            let filter = gtk::FileFilter::new();
            filter.add_pattern("*.png");
            filter.add_pattern("*.jpg");
            filter.add_pattern("*.jpeg");
            filter.add_pattern("*.gif");
            filter.add_pattern("*.webp");
            filter.add_pattern("*.tif");
            filter.add_pattern("*.tiff");
            filter.add_pattern("*.svg");
            filter.set_name(Some("Images"));
            dialog.add_filter(&filter);
            let file_label = file_label.clone();
            let attachments = attachments.clone();
            let assets_changed = assets_changed.clone();
            let history = history.clone();
            let history_changed = history_changed.clone();
            let objects_changed = objects_changed.clone();
            let object_id = object_id.clone();
            let canvas = canvas.clone();
            let objects_for_response = objects.clone();
            let report_file_path = report_file_path.clone();
            let current_source = current_source.clone();
            let attachments_changed = attachments_changed.clone();
            dialog.connect_response(move |dialog, response| {
                if response != gtk::ResponseType::Accept {
                    dialog.destroy();
                    return;
                }
                let Some(file) = dialog.file() else {
                    dialog.destroy();
                    return;
                };
                let Some(path) = file.path() else {
                    dialog.destroy();
                    return;
                };
                let Ok(bytes) = std::fs::read(&path) else {
                    dialog.destroy();
                    return;
                };
                let source_hash = image_source_hash(&bytes);
                if let Some(attachment) = attachments
                    .borrow()
                    .attachments
                    .get(&source_hash)
                    .cloned()
                {
                    let label = image_attachment_display_name(&attachment);
                    update_image_frame(
                        &objects_for_response,
                        &history,
                        &history_changed,
                        &objects_changed,
                        &object_id,
                        |frame| {
                            frame.source = ImageSourceV1::Embedded {
                                attachment_hash: source_hash.clone(),
                            };
                            frame.asset_id = None;
                        },
                    );
                    file_label.set_label(&label);
                    attachments_changed();
                    canvas.queue_draw();
                    dialog.close();
                    return;
                }

                let Some(mime_type) =
                    guess_image_mime_type(&bytes, file_name_for_path(&path).as_deref())
                else {
                    dialog.destroy();
                    return;
                };

                let apply_selection: Rc<dyn Fn(ImageSourceV1, String)> = {
                    let objects = objects_for_response.clone();
                    let history = history.clone();
                    let history_changed = history_changed.clone();
                    let objects_changed = objects_changed.clone();
                    let object_id = object_id.clone();
                    let file_label = file_label.clone();
                    let assets_changed = assets_changed.clone();
                    let attachments_changed = attachments_changed.clone();
                    let canvas = canvas.clone();
                    Rc::new(move |source, label| {
                        update_image_frame(
                            &objects,
                            &history,
                            &history_changed,
                            &objects_changed,
                            &object_id,
                            |frame| {
                                frame.source = source.clone();
                                frame.asset_id = None;
                            },
                        );
                        file_label.set_label(&label);
                        attachments_changed();
                        canvas.queue_draw();
                    })
                };

                crate::ui::workspace::page_layout::editor::windows::image_source_wizard::prompt_image_source_choice_dialog(
                    transient_parent.clone(),
                    path.clone(),
                    bytes,
                    file_name_for_path(&path),
                    mime_type,
                    source_hash,
                    attachments.clone(),
                    report_file_path.clone(),
                    current_source.clone(),
                    apply_selection,
                );
                dialog.close();
            });
            dialog.present();
        })));
    }
    let open_browser: Rc<dyn Fn(Option<gtk::Window>)> = {
        let browse = browse.clone();
        Rc::new(move |parent| {
            let action = browse.borrow().clone();
            if let Some(action) = action {
                action(parent);
            }
        })
    };
    {
        let open_browser = open_browser.clone();
        browse_button.connect_clicked(move |button| {
            open_browser(button.root().and_then(|root| root.downcast::<gtk::Window>().ok()));
        });
    }
    {
        let objects = objects.clone();
        let object_id = object_id.clone();
        let clear_button = clear_button.clone();
        let open_browser = open_browser.clone();
        broken_link.connect_clicked(move |button| {
            let parent = button.root().and_then(|root| root.downcast::<gtk::Window>().ok());
            let missing = linked_path_text(&objects, &object_id);
            let clear_button = clear_button.clone();
            let open_browser = open_browser.clone();
            let picker_parent = parent.clone();
            super::image_broken_link_dialog::show_broken_link_dialog(
                parent.as_ref(),
                &missing,
                Rc::new(move || clear_button.emit_clicked()),
                Rc::new(move || open_browser(picker_parent.clone())),
            );
        });
    }
    let file_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    file_row.append(&broken_link);
    file_row.append(&spacer);
    file_row.append(&clear_button);
    file_row.append(&browse_button);
    root.append(&file_row);

    root.append(&field_label("Fit"));
    let fit_mode = gtk::ComboBoxText::new();
    for (id, label) in [
        ("none", "None"),
        ("fill", "Fill"),
        ("contain", "Contain"),
        ("cover", "Cover"),
    ] {
        fit_mode.append(Some(id), label);
    }
    fit_mode.set_active_id(Some(image_fit_mode_id(image_frame.fit_mode)));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        fit_mode.connect_changed(move |combo| {
            if let Some(id) = combo.active_id() {
                let fit_mode = match id.as_str() {
                    "none" => ImageFitModeV1::None,
                    "fill" => ImageFitModeV1::Fill,
                    "cover" => ImageFitModeV1::Cover,
                    _ => ImageFitModeV1::Contain,
                };
                update_image_frame(
                    &objects,
                    &history,
                    &history_changed,
                    &objects_changed,
                    &object_id,
                    |frame| {
                        frame.fit_mode = fit_mode;
                    },
                );
                canvas.queue_draw();
            }
        });
    }
    root.append(&fit_mode);

    let opacity_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let opacity_title = gtk::Label::new(Some("Opacity"));
    opacity_title.set_xalign(0.0);
    opacity_row.append(&opacity_title);
    let opacity = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    opacity.set_draw_value(false);
    opacity.set_hexpand(true);
    let opacity_value = gtk::Label::new(None);
    opacity_value.set_width_chars(4);
    opacity_value.set_xalign(1.0);
    opacity.set_value(f64::from(image_frame.opacity_percent.min(100)));
    opacity_value.set_text(&format!("{}%", image_frame.opacity_percent.min(100)));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        let opacity_value = opacity_value.clone();
        opacity.connect_value_changed(move |scale| {
            opacity_value.set_text(&format!("{}%", scale.value().round() as i64));
            update_image_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.opacity_percent = scale.value().round().clamp(0.0, 100.0) as u8;
                },
            );
            canvas.queue_draw();
        });
    }
    opacity_row.append(&opacity);
    opacity_row.append(&opacity_value);
    root.append(&opacity_row);

    root.append(&field_label("Rendering Method"));
    let render_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let render_label = gtk::Label::new(Some(image_frame.render.method.label()));
    render_label.set_hexpand(true);
    render_label.set_xalign(0.0);
    let render_gear = gtk::Button::from_icon_name("emblem-system-symbolic");
    render_gear.set_tooltip_text(Some("Rendering method options"));
    {
        let render = Rc::new(RefCell::new(image_frame.render.clone()));
        let attachments = attachments.clone();
        let report_file_path = report_file_path.map(Path::to_path_buf);
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        let render_label = render_label.clone();
        render_gear.connect_clicked(move |button| {
            let parent = button.root().and_then(|root| root.downcast::<gtk::Window>().ok());
            let objects = objects.clone();
            let history = history.clone();
            let history_changed = history_changed.clone();
            let objects_changed = objects_changed.clone();
            let object_id = object_id.clone();
            let canvas = canvas.clone();
            let render_label = render_label.clone();
            let remembered = render.clone();
            let preview = preview_source(&objects, &object_id, &attachments, report_file_path.as_deref());
            super::image_render_dialog::show_image_render_dialog(
                parent.as_ref(),
                &render.borrow(),
                preview,
                Rc::new(move |chosen| {
                    render_label.set_text(chosen.method.label());
                    *remembered.borrow_mut() = chosen.clone();
                    update_image_frame(
                        &objects,
                        &history,
                        &history_changed,
                        &objects_changed,
                        &object_id,
                        |frame| frame.render = chosen.clone(),
                    );
                    canvas.queue_draw();
                }),
            );
        });
    }
    render_row.append(&render_label);
    render_row.append(&render_gear);
    root.append(&render_row);

    content.append(&scroller);
    root.append(&alignment);

    let background_row = inspector_setting_row("Background");
    let background_button = crate::ui::workspace::page_layout::common::color::new_color_button(false);
    if let Some(color) = image_frame.background_color.as_deref() {
        background_button.set_rgba(&rgba_from_hex(color));
    }
    let background_clear = gtk::Button::with_label("Clear");
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        background_button.connect_rgba_notify(move |button| {
            let value = hex_from_rgba(&button.rgba());
            update_image_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.background_color = Some(value.clone());
                },
            );
            canvas.queue_draw();
        });
    }
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        background_clear.connect_clicked(move |_| {
            update_image_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.background_color = None;
                },
            );
            canvas.queue_draw();
        });
    }
    background_row.append(&background_button);
    background_row.append(&background_clear);
    root.append(&background_row);

    let footer = pinned_footer();
    footer.append(&build_delete_object_button(
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        host.clone(),
        canvas,
    ));
    content.append(&footer);
    host.append(&content);
}

/// Builds one labeled row in the image inspector.
fn inspector_setting_row(label: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    label.set_width_request(90);
    row.append(&label);
    row
}

/// Returns a display label for one image frame using the active source model.
pub(super) fn image_frame_display_name(
    image_frame: &ImageFrameObjectV1,
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> String {
    match &image_frame.source {
        ImageSourceV1::Embedded { attachment_hash } => attachments
            .attachments
            .get(attachment_hash)
            .map(image_attachment_display_name)
            .or_else(|| {
                image_frame
                    .asset_id
                    .as_deref()
                    .map(|asset_id| image_asset_display_name(assets, asset_id))
            })
            .unwrap_or_else(|| String::from("No file selected")),
        ImageSourceV1::Linked { path, path_kind } => {
            get_image_display_path(path, *path_kind, report_file_path)
        }
    }
}

/// Returns a display label for one legacy image asset stored in the report.
fn image_asset_display_name(assets: &ReportAssetsV1, asset_id: &str) -> String {
    let Some(asset) = assets.find_image(asset_id) else {
        return String::from("No file selected");
    };
    asset
        .original_filename
        .as_deref()
        .or(if asset.mime_type.trim().is_empty() {
            None
        } else {
            Some(asset.mime_type.as_str())
        })
        .unwrap_or(asset.id.as_str())
        .to_string()
}

/// Returns the stable asset ID used for one image widget.
fn image_asset_id_for_object(object_id: &str) -> String {
    format!("{object_id}-asset")
}

/// Returns the combo-box identifier for one saved image fit mode.
pub(super) fn image_fit_mode_id(fit_mode: ImageFitModeV1) -> &'static str {
    match fit_mode {
        ImageFitModeV1::None => "none",
        ImageFitModeV1::Fill => "fill",
        ImageFitModeV1::Contain => "contain",
        ImageFitModeV1::Cover => "cover",
    }
}

/// Updates one selected image frame and records a reversible image-frame edit.
pub(super) fn update_image_frame<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut ImageFrameObjectV1),
{
    let edit = update_image_frame_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateImageFrame {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Updates one selected image frame and returns the before/after snapshots if it changed.
fn update_image_frame_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, ImageFrameObjectV1, ImageFrameObjectV1)>
where
    F: FnOnce(&mut ImageFrameObjectV1),
{
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::ImageFrame(image_frame) = &mut object.kind {
        let before = image_frame.clone();
        update(image_frame);
        if before != *image_frame {
            return Some((page_id, before, image_frame.clone()));
        }
    }
    None
}

/// Replaces the image-frame payload while leaving the shared object frame unchanged.
pub(crate) fn set_image_frame_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    image_frame: ImageFrameObjectV1,
) {
    let mut objects = objects.borrow_mut();
    if let Some(object) = objects.iter_mut().find(|object| object.id == object_id) {
        if matches!(object.kind, PageObjectKindV1::ImageFrame(_)) {
            object.kind = PageObjectKindV1::ImageFrame(image_frame);
        }
    }
}

/// Finds the image of a frame and its size, for the before and after view of the rendering dialog.
fn preview_source(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    attachments: &Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<&Path>,
) -> Option<crate::ui::workspace::page_layout::renderer::image_processing::PreviewSource> {
    let (frame, width, height) = {
        let objects = objects.borrow();
        let object = objects.iter().find(|object| object.id == object_id)?;
        let PageObjectKindV1::ImageFrame(frame) = &object.kind else { return None };
        (
            frame.clone(),
            length_to_points(object.frame.width),
            length_to_points(object.frame.height),
        )
    };
    if frame.source.is_unset() {
        return None;
    }
    let cached = crate::image_support::cached_image(&frame.source, &attachments.borrow(), report_file_path).ok()?;
    Some(crate::ui::workspace::page_layout::renderer::image_processing::PreviewSource {
        cached,
        frame_width: width,
        frame_height: height,
        fit: frame.fit_mode,
    })
}

/// The file name box of the image panel; setting its text also checks a linked file again.
#[derive(Clone)]
struct FileDisplay {
    label: gtk::Label,
    recheck: Rc<dyn Fn()>,
}

impl FileDisplay {
    fn set_label(&self, text: &str) {
        let empty = text.trim().is_empty() || text == "No file selected";
        self.label.set_text(if empty { "No Image Selected" } else { text });
        self.label.set_tooltip_text(if empty { None } else { Some(text) });
        if empty {
            self.label.add_css_class("dim-label");
        } else {
            self.label.remove_css_class("dim-label");
        }
        (self.recheck)();
    }
}

/// Installs the red look of the broken link text.
fn install_broken_link_css() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        let Some(display) = gtk::gdk::Display::default() else { return };
        let provider = gtk::CssProvider::new();
        provider.load_from_data("button.akhsia-broken-link, button.akhsia-broken-link label { color: #e5484d; }");
        gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    });
}

/// Returns the path a linked image points at, resolved against the report's folder.
fn resolve_linked_path(path: &str, report_file_path: Option<&Path>) -> PathBuf {
    let candidate = Path::new(path);
    if candidate.is_absolute() {
        return candidate.to_path_buf();
    }
    match report_file_path.and_then(Path::parent) {
        Some(folder) => folder.join(path),
        None => candidate.to_path_buf(),
    }
}

/// Builds the check that shows the broken link text when a linked image's file is missing.
///
/// Only the file's existence is tested, on a worker thread, so nothing is loaded.
fn link_checker(
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: String,
    report_file_path: Option<PathBuf>,
    broken_link: gtk::Button,
) -> Rc<dyn Fn()> {
    let generation = Rc::new(std::cell::Cell::new(0u64));
    Rc::new(move || {
        broken_link.set_visible(false);
        let source = objects
            .borrow()
            .iter()
            .find(|object| object.id == object_id)
            .and_then(|object| match &object.kind {
                PageObjectKindV1::ImageFrame(frame) => Some(frame.source.clone()),
                _ => None,
            });
        let Some(ImageSourceV1::Linked { path, .. }) = source else { return };
        if path.trim().is_empty() {
            return;
        }
        let resolved = resolve_linked_path(&path, report_file_path.as_deref());
        generation.set(generation.get() + 1);
        let current = generation.get();
        let generation = generation.clone();
        let broken_link = broken_link.clone();
        let handle = gtk::gio::spawn_blocking(move || resolved.exists());
        gtk::glib::spawn_future_local(async move {
            if let Ok(exists) = handle.await {
                if generation.get() == current {
                    broken_link.set_visible(!exists);
                }
            }
        });
    })
}

/// Returns the path text of the linked image of one frame, for the broken link message.
fn linked_path_text(objects: &Rc<RefCell<Vec<PageObjectV1>>>, object_id: &str) -> String {
    objects
        .borrow()
        .iter()
        .find(|object| object.id == object_id)
        .and_then(|object| match &object.kind {
            PageObjectKindV1::ImageFrame(frame) => match &frame.source {
                ImageSourceV1::Linked { path, .. } => Some(path.clone()),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or_default()
}
