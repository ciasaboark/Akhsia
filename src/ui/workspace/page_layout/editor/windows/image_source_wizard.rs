use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use image::{DynamicImage, RgbaImage, imageops::FilterType};
use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::image_support::{
    decode_image_bytes, decoded_image_to_cairo_surface, get_available_standard_sizes,
    get_default_resize_preset, get_image_display_path, get_preset_dimensions,
};
use crate::state::{
    ImageLinkPathKindV1, ImageLinkPathV1, ImageSourceV1, ReportAttachmentKindV1, ReportAttachmentV1,
    ReportAttachmentsV1,
};
use crate::ui::workspace::page_layout::common::image::image_attachment_display_name;

/// Identifies which image-source card is active in the wizard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImageSourceWizardChoice {
    /// Store only a file path for the image.
    Link,
    /// Copy the image bytes into the report.
    Embed,
}

/// Presents the split wizard after the user has already selected a file.
pub(crate) fn prompt_image_source_choice_dialog(
    transient_parent: Option<gtk::Window>,
    selected_path: PathBuf,
    bytes: Vec<u8>,
    original_filename: Option<String>,
    mime_type: String,
    source_hash: String,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    current_source: ImageSourceV1,
    apply_selection: Rc<dyn Fn(ImageSourceV1, String)>,
) {
    prompt_image_source_choice_dialog_at(
        transient_parent,
        selected_path,
        bytes,
        original_filename,
        mime_type,
        source_hash,
        attachments,
        report_file_path,
        current_source,
        apply_selection,
        false,
    );
}

/// Like [`prompt_image_source_choice_dialog`], with the wizard already on the step that sets up
/// embedding the image, for a user who has just chosen to embed it.
pub(crate) fn prompt_embed_image_dialog(
    transient_parent: Option<gtk::Window>,
    selected_path: PathBuf,
    bytes: Vec<u8>,
    original_filename: Option<String>,
    mime_type: String,
    source_hash: String,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    apply_selection: Rc<dyn Fn(ImageSourceV1, String)>,
) {
    prompt_image_source_choice_dialog_at(
        transient_parent,
        selected_path,
        bytes,
        original_filename,
        mime_type,
        source_hash,
        attachments,
        None,
        ImageSourceV1::Embedded { attachment_hash: String::new() },
        apply_selection,
        true,
    );
}

/// Tells the user, once they have linked an image in a template, that the people the template is
/// shared with may not have the file where it is. `on_keep` keeps the path, `on_embed` goes on to
/// embedding the image. Closing the dialog keeps the path, which is what was chosen.
pub(crate) fn warn_about_linked_image(
    parent: Option<&gtk::Window>,
    on_keep: impl Fn() + 'static,
    on_embed: impl Fn() + 'static,
) {
    use adw::prelude::*;
    let dialog = adw::AlertDialog::new(
        Some("Warning"),
        Some(
            "If this template will be used by other users, consider embedding the image in the \
             template. A link to a path only works where the file is at that path.",
        ),
    );
    dialog.add_response("keep", "Keep Absolute Path");
    dialog.add_response("embed", "Embed Image");
    dialog.set_response_appearance("embed", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("embed"));
    dialog.set_close_response("keep");
    dialog.connect_response(None, move |_, response| match response {
        "embed" => on_embed(),
        _ => on_keep(),
    });
    dialog.present(parent);
}

fn prompt_image_source_choice_dialog_at(
    transient_parent: Option<gtk::Window>,
    selected_path: PathBuf,
    bytes: Vec<u8>,
    original_filename: Option<String>,
    mime_type: String,
    source_hash: String,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    current_source: ImageSourceV1,
    apply_selection: Rc<dyn Fn(ImageSourceV1, String)>,
    start_on_embed: bool,
) {
    install_image_source_wizard_css();

    let application = relm4::main_application();
    let window = if let Some(parent) = transient_parent.as_ref() {
        gtk::Window::builder()
            .application(&application)
            .title("Image Source")
            .default_width(960)
            .default_height(468)
            .transient_for(parent)
            .modal(true)
            .build()
    } else {
        gtk::Window::builder()
            .application(&application)
            .title("Image Source")
            .default_width(960)
            .default_height(468)
            .modal(true)
            .build()
    };
    window.add_css_class("image-source-wizard-window");
    install_escape_to_close(&window);

    let decoded = match decode_image_bytes(&bytes, &mime_type, original_filename.as_deref()) {
        Ok(decoded) => decoded,
        Err(_) => {
            window.close();
            return;
        }
    };
    let selected_choice = Rc::new(Cell::new(match current_source {
        ImageSourceV1::Linked { .. } => ImageSourceWizardChoice::Link,
        ImageSourceV1::Embedded { .. } => ImageSourceWizardChoice::Embed,
    }));
    let selected_path_kind = Rc::new(Cell::new(match current_source {
        ImageSourceV1::Linked { path, .. } => path.kind(),
        _ => ImageLinkPathKindV1::Absolute,
    }));
    let selected_link_source_path =
        Rc::new(RefCell::new(selected_path.to_string_lossy().to_string()));
    let selected_resize_preset = Rc::new(RefCell::new(
        get_default_resize_preset(bytes.len(), decoded.width, decoded.height)
            .unwrap_or("Use original size")
            .to_string(),
    ));
    let parent_dir_available = report_file_path
        .as_ref()
        .and_then(|path| path.parent())
        .is_some_and(|directory| paths_share_root(directory, &selected_path));
    if !parent_dir_available && matches!(selected_path_kind.get(), ImageLinkPathKindV1::Relative) {
        selected_path_kind.set(ImageLinkPathKindV1::Absolute);
    }
    let selected_custom_dimensions = Rc::new(Cell::new({
        let preset = selected_resize_preset.borrow().clone();
        resize_target_dimensions(
            &preset,
            decoded.width,
            decoded.height,
            (decoded.width, decoded.height),
        )
    }));

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    stack.set_transition_duration(180);
    root.append(&stack);
    window.set_child(Some(&root));

    let apply_link_selection: Rc<dyn Fn()> = {
        let selected_path = selected_path.clone();
        let report_file_path = report_file_path.clone();
        let selected_path_kind = selected_path_kind.clone();
        let apply_selection = apply_selection.clone();
        Rc::new(move || {
            let path_kind = selected_path_kind.get();
            let path = match linked_image_selection_path(
                &selected_path,
                report_file_path.as_deref(),
                path_kind,
            ) {
                Ok(path) => path,
                Err(error) => {
                    eprintln!("Unable to store linked image path: {error}");
                    return;
                }
            };
            let label = get_image_display_path(&path, report_file_path.as_deref());
            apply_selection(
                ImageSourceV1::Linked { path },
                label,
            );
        })
    };

    let encoding = Rc::new(EmbedEncoding::for_source(&mime_type, &bytes));
    // Whether the copy the choices would store is already in the report, which adding it would replace.
    let replaces: Rc<dyn Fn() -> bool> = {
        let attachments = attachments.clone();
        let selected_resize_preset = selected_resize_preset.clone();
        let selected_custom_dimensions = selected_custom_dimensions.clone();
        let source_hash = source_hash.clone();
        let mime_type = mime_type.clone();
        let original_filename = original_filename.clone();
        let decoded = decoded.clone();
        Rc::new(move || {
            let (width, height) = embedded_size(
                &mime_type,
                original_filename.as_deref(),
                &decoded,
                &selected_resize_preset.borrow(),
                selected_custom_dimensions.get(),
            );
            let key = crate::image_support::embedded_copy_key(&source_hash, width, height);
            attachments.borrow().attachments.contains_key(&key)
        })
    };

    let finalize_embedded_selection: Rc<dyn Fn()> = {
        let encoding = encoding.clone();
        let attachments = attachments.clone();
        let apply_selection = apply_selection.clone();
        let selected_resize_preset = selected_resize_preset.clone();
        let selected_custom_dimensions = selected_custom_dimensions.clone();
        let source_hash = source_hash.clone();
        let mime_type = mime_type.clone();
        let original_filename = original_filename.clone();
        let bytes = bytes.clone();
        let decoded = decoded.clone();
        Rc::new(move || {
            let preset = selected_resize_preset.borrow().clone();
            // A vector image is kept as it is. Everything else is re-encoded as WebP, lossless
            // unless the lossy option is on, at the chosen size.
            let is_svg = is_svg_source(&mime_type, original_filename.as_deref());
            let (attachment_bytes, attachment_mime_type, width, height) = if is_svg {
                (bytes.clone(), mime_type.clone(), decoded.width, decoded.height)
            } else {
                let (target_width, target_height) = if preset == "Use original size" {
                    (decoded.width, decoded.height)
                } else {
                    resize_target_dimensions(
                        &preset,
                        decoded.width,
                        decoded.height,
                        selected_custom_dimensions.get(),
                    )
                };
                let Ok(encoded) = embedded_image_bytes(
                    &decoded,
                    target_width,
                    target_height,
                    encoding.lossy_quality(),
                ) else {
                    return;
                };
                (
                    encoded,
                    String::from(crate::image_support::WEBP_MIME_TYPE),
                    target_width,
                    target_height,
                )
            };

            // The copy is kept under the original file and its size, so one at the same size replaces the copy there.
            let key = crate::image_support::embedded_copy_key(&source_hash, width, height);
            let attachment = ReportAttachmentV1 {
                source_hash: key.clone(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: attachment_mime_type,
                width: Some(width),
                height: Some(height),
                data_base64: gtk::glib::base64_encode(&attachment_bytes).to_string(),
                original_filename: original_filename.clone(),
                source_file_hash: Some(source_hash.clone()),
                added_ms: Some(crate::assistant::service::now_millis()),
            };
            attachments.borrow_mut().attachments.insert(key.clone(), attachment.clone());
            let label = image_attachment_display_name(&attachment);
            apply_selection(
                ImageSourceV1::Embedded {
                    attachment_hash: key,
                },
                label,
            );
        })
    };

    let step_stack = stack.clone();
    let (source_page, source_cancel, source_primary) = build_image_source_choice_page(
        &selected_choice,
        &selected_path_kind,
        &selected_link_source_path,
        report_file_path.as_deref(),
        &step_stack,
        apply_link_selection.clone(),
    );
    let (resize_page, resize_back, resize_cancel, resize_add) = build_image_resize_page(
        &decoded,
        bytes.len(),
        selected_path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .or_else(|| original_filename.clone()),
        &selected_resize_preset,
        &selected_custom_dimensions,
        &encoding,
        &step_stack,
        finalize_embedded_selection.clone(),
        replaces.clone(),
    );
    stack.add_named(&source_page, Some("source"));
    stack.add_named(&resize_page, Some("resize"));
    stack.set_visible_child_name(if start_on_embed { "resize" } else { "source" });

    // The buttons are in the header: `[Cancel] Image Source [Next]` on the first step, and
    // `[Cancel] [Back] Image Source [Add Image]` on the second. Each step's buttons show with it.
    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(false);
    header.pack_start(&source_cancel);
    header.pack_start(&resize_cancel);
    header.pack_start(&resize_back);
    header.pack_end(&source_primary);
    header.pack_end(&resize_add);
    window.set_titlebar(Some(&header));
    let show_step = {
        let stack = stack.clone();
        move || {
            let on_resize = stack.visible_child_name().as_deref() == Some("resize");
            source_cancel.set_visible(!on_resize);
            source_primary.set_visible(!on_resize);
            resize_cancel.set_visible(on_resize);
            resize_back.set_visible(on_resize);
            resize_add.set_visible(on_resize);
        }
    };
    show_step();
    stack.connect_visible_child_name_notify(move |_| show_step());

    window.present();
}

/// Builds the source-selection page of the image source wizard.
fn build_image_source_choice_page(
    selected_choice: &Rc<Cell<ImageSourceWizardChoice>>,
    selected_path_kind: &Rc<Cell<ImageLinkPathKindV1>>,
    selected_link_source_path: &Rc<RefCell<String>>,
    report_file_path: Option<&Path>,
    stack: &gtk::Stack,
    apply_link_selection: Rc<dyn Fn()>,
) -> (gtk::Box, gtk::Button, gtk::Button) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 14);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(18);
    page.set_margin_end(18);
    page.set_hexpand(true);
    page.set_vexpand(true);
    page.add_css_class("image-source-wizard-page");

    let title = gtk::Label::new(Some("Choose how the image should be stored"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    page.append(&title);

    let description = gtk::Label::new(Some(
        "Link if the report will stay on the same machine. Embed if the report will be shared, moved, or archived.",
    ));
    description.set_wrap(true);
    description.set_xalign(0.0);
    description.add_css_class("dim-label");
    page.append(&description);

    let options_grid = gtk::Grid::new();
    options_grid.set_hexpand(true);
    options_grid.set_vexpand(true);
    options_grid.set_column_homogeneous(true);
    options_grid.set_row_homogeneous(true);

    let link_card = gtk::Box::new(gtk::Orientation::Vertical, 12);
    link_card.set_hexpand(true);
    link_card.set_vexpand(true);
    link_card.set_margin_top(6);
    link_card.set_margin_bottom(6);
    link_card.set_margin_start(6);
    link_card.set_margin_end(6);
    link_card.add_css_class("image-source-card");
    let link_title = gtk::Label::new(Some("Link"));
    link_title.add_css_class("image-source-option-title");
    link_title.set_xalign(0.0);
    let link_description = gtk::Label::new(Some(
        "Store a path to the image on disk. Use this when the report will stay on the same machine or when you want the image to update automatically if the file changes.",
    ));
    link_description.add_css_class("image-source-option-description");
    link_description.set_wrap(true);
    link_description.set_xalign(0.0);
    link_card.append(&link_title);
    link_card.append(&link_description);

    let path_kind_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    path_kind_box.set_margin_top(4);
    path_kind_box.set_margin_start(8);
    let absolute_button = gtk::CheckButton::with_label("Absolute Path");
    let relative_button = gtk::CheckButton::with_label("Relative Path");
    relative_button.set_group(Some(&absolute_button));
    let parent_dir_available = report_file_path.and_then(|path| path.parent())
        .is_some_and(|directory| paths_share_root(directory, Path::new(&*selected_link_source_path.borrow())));
    relative_button.set_sensitive(parent_dir_available);
    if !parent_dir_available {
        relative_button.set_tooltip_text(Some(
            "Save the report on the same drive or network share to use a relative link. Otherwise use an absolute link or embed the image.",
        ));
    }
    let warning_label = gtk::Label::new(Some(
        "Relative links require a saved report on the same drive or network share. Use an absolute link or embed this image instead.",
    ));
    warning_label.add_css_class("warning");
    warning_label.set_wrap(true);
    warning_label.set_xalign(0.0);
    warning_label.set_visible(!parent_dir_available);
    absolute_button.set_active(matches!(
        selected_path_kind.get(),
        ImageLinkPathKindV1::Absolute
    ));
    relative_button.set_active(matches!(
        selected_path_kind.get(),
        ImageLinkPathKindV1::Relative
    ));
    path_kind_box.append(&absolute_button);
    path_kind_box.append(&relative_button);
    link_card.append(&path_kind_box);
    link_card.append(&warning_label);

    let link_path_preview = gtk::Label::new(None);
    link_path_preview.add_css_class("dim-label");
    link_path_preview.set_wrap(true);
    link_path_preview.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    link_path_preview.set_xalign(0.0);
    link_card.append(&link_path_preview);

    let embed_card = gtk::Box::new(gtk::Orientation::Vertical, 12);
    embed_card.set_hexpand(true);
    embed_card.set_vexpand(true);
    embed_card.set_margin_top(6);
    embed_card.set_margin_bottom(6);
    embed_card.set_margin_start(6);
    embed_card.set_margin_end(6);
    embed_card.add_css_class("image-source-card");
    let embed_title = gtk::Label::new(Some("Embed"));
    embed_title.add_css_class("image-source-option-title");
    embed_title.set_xalign(0.0);
    let embed_description = gtk::Label::new(Some(
        "Copy the image into the report file. Use this when the report will be shared, moved, or archived and needs to stay self-contained.",
    ));
    embed_description.add_css_class("image-source-option-description");
    embed_description.set_wrap(true);
    embed_description.set_xalign(0.0);
    embed_card.append(&embed_title);
    embed_card.append(&embed_description);
    let embed_spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    embed_spacer.set_vexpand(true);
    embed_card.append(&embed_spacer);

    let link_card_for_click = link_card.clone();
    let embed_card_for_click = embed_card.clone();
    let primary_button = gtk::Button::with_label("Add Image");
    primary_button.add_css_class("suggested-action");
    let link_path_preview_for_update = link_path_preview.clone();
    let selected_link_source_path_for_update = selected_link_source_path.clone();
    let report_file_path_for_preview = report_file_path.map(PathBuf::from);
    let update_link_preview: Rc<dyn Fn()> = {
        let selected_path_kind = selected_path_kind.clone();
        Rc::new(move || {
            let preview_text = selected_link_source_path_for_update.borrow().clone();
            if preview_text.is_empty() {
                link_path_preview_for_update
                    .set_label("The image will be linked as: (no file path selected)");
                return;
            }
            let path = match linked_image_selection_path(
                Path::new(&preview_text),
                report_file_path_for_preview.as_deref(),
                selected_path_kind.get(),
            ) {
                Ok(path) => path,
                Err(_) => return,
            };
            let display = get_image_display_path(&path, report_file_path_for_preview.as_deref());
            link_path_preview_for_update
                .set_label(&format!("The image will be linked as: {display}"));
        })
    };
    let apply_choice_ui: Rc<dyn Fn(ImageSourceWizardChoice)> = {
        let selected_choice = selected_choice.clone();
        let absolute_button = absolute_button.clone();
        let relative_button = relative_button.clone();
        let primary_button = primary_button.clone();
        let stack = stack.clone();
        let update_link_preview = update_link_preview.clone();
        Rc::new(move |choice| {
            selected_choice.set(choice);
            link_card_for_click.remove_css_class("image-source-card-selected");
            embed_card_for_click.remove_css_class("image-source-card-selected");
            let footer_label = match choice {
                ImageSourceWizardChoice::Link => "Add Image",
                ImageSourceWizardChoice::Embed => "Next",
            };
            primary_button.set_label(footer_label);
            if matches!(choice, ImageSourceWizardChoice::Link) {
                link_card_for_click.add_css_class("image-source-card-selected");
                absolute_button.set_sensitive(true);
                relative_button.set_sensitive(parent_dir_available);
                warning_label.set_visible(!parent_dir_available);
                update_link_preview();
            } else {
                embed_card_for_click.add_css_class("image-source-card-selected");
                absolute_button.set_sensitive(false);
                relative_button.set_sensitive(false);
                warning_label.set_visible(false);
                link_path_preview.set_label("The image will be linked as: ");
            }
            stack.queue_draw();
        })
    };

    {
        let apply_choice_ui = apply_choice_ui.clone();
        let selected_path_kind = selected_path_kind.clone();
        let update_link_preview = update_link_preview.clone();
        absolute_button.connect_toggled(move |button| {
            if button.is_active() {
                selected_path_kind.set(ImageLinkPathKindV1::Absolute);
                update_link_preview();
                apply_choice_ui(ImageSourceWizardChoice::Link);
            }
        });
    }
    {
        let apply_choice_ui = apply_choice_ui.clone();
        let selected_path_kind = selected_path_kind.clone();
        let update_link_preview = update_link_preview.clone();
        relative_button.connect_toggled(move |button| {
            if button.is_active() {
                selected_path_kind.set(ImageLinkPathKindV1::Relative);
                update_link_preview();
                apply_choice_ui(ImageSourceWizardChoice::Link);
            }
        });
    }

    {
        let apply_choice_ui = apply_choice_ui.clone();
        let gesture = gtk::GestureClick::new();
        gesture.connect_released(move |_, _, _, _| {
            apply_choice_ui(ImageSourceWizardChoice::Link);
        });
        link_card.add_controller(gesture);
    }
    {
        let apply_choice_ui = apply_choice_ui.clone();
        let gesture = gtk::GestureClick::new();
        gesture.connect_released(move |_, _, _, _| {
            apply_choice_ui(ImageSourceWizardChoice::Embed);
        });
        embed_card.add_controller(gesture);
    }

    options_grid.attach(&link_card, 0, 0, 1, 1);
    options_grid.attach(&embed_card, 1, 0, 1, 1);

    let options = gtk::Overlay::new();
    options.set_hexpand(true);
    options.set_vexpand(true);
    options.set_child(Some(&options_grid));

    let divider = gtk::Separator::new(gtk::Orientation::Vertical);
    divider.set_halign(gtk::Align::Center);
    divider.set_valign(gtk::Align::Fill);
    divider.set_margin_top(8);
    divider.set_margin_bottom(8);
    options.add_overlay(&divider);

    page.append(&options);

    // Cancel and the primary action go in the window's header, which the caller builds.
    let cancel_button = gtk::Button::with_label("Cancel");

    {
        let stack = stack.clone();
        cancel_button.connect_clicked(move |_| {
            if let Some(root) = stack
                .root()
                .and_then(|root| root.downcast::<gtk::Window>().ok())
            {
                root.close();
            }
        });
    }

    {
        let stack = stack.clone();
        let selected_choice = selected_choice.clone();
        let apply_link_selection = apply_link_selection.clone();
        primary_button.connect_clicked(move |_| match selected_choice.get() {
            ImageSourceWizardChoice::Link => {
                apply_link_selection();
                if let Some(root) = stack
                    .root()
                    .and_then(|root| root.downcast::<gtk::Window>().ok())
                {
                    root.close();
                }
            }
            ImageSourceWizardChoice::Embed => {
                stack.set_visible_child_name("resize");
            }
        });
    }

    let initial_choice = selected_choice.get();
    apply_choice_ui(initial_choice);
    update_link_preview();

    (page, cancel_button, primary_button)
}

/// Builds the resize-and-preview page of the image source wizard.
fn build_image_resize_page(
    decoded: &crate::image_support::DecodedImageV1,
    file_size: usize,
    source_file_name: Option<String>,
    selected_resize_preset: &Rc<RefCell<String>>,
    selected_custom_dimensions: &Rc<Cell<(u32, u32)>>,
    encoding: &Rc<EmbedEncoding>,
    stack: &gtk::Stack,
    finalize_embedded_selection: Rc<dyn Fn()>,
    replaces: Rc<dyn Fn() -> bool>,
) -> (gtk::Box, gtk::Button, gtk::Button, gtk::Button) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 14);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(18);
    page.set_margin_end(18);
    page.set_hexpand(true);
    page.set_vexpand(true);
    page.add_css_class("image-source-wizard-page");

    let title = gtk::Label::new(Some("Resize embedded copy"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    page.append(&title);

    let description = gtk::Label::new(Some(
        "Preview the selected image on the left and choose the embedded size on the right.",
    ));
    description.set_wrap(true);
    description.set_xalign(0.0);
    description.add_css_class("dim-label");
    page.append(&description);

    let content = gtk::Grid::new();
    content.set_hexpand(true);
    content.set_vexpand(true);
    content.set_column_homogeneous(true);
    content.set_row_homogeneous(true);

    let preview_surface = decoded_image_to_cairo_surface(decoded).ok();
    let preview_panel = gtk::Overlay::new();
    preview_panel.set_hexpand(true);
    preview_panel.set_vexpand(true);
    preview_panel.add_css_class("image-source-preview-pane");

    let preview_frame = gtk::Frame::new(None);
    preview_frame.set_hexpand(true);
    preview_frame.set_vexpand(true);
    preview_frame.add_css_class("image-source-preview-frame");

    let preview_area = gtk::DrawingArea::new();
    preview_area.set_hexpand(true);
    preview_area.set_vexpand(true);
    preview_area.set_content_width(360);
    preview_area.set_content_height(360);
    if let Some(surface) = preview_surface {
        let surface_width = decoded.width as f64;
        let surface_height = decoded.height as f64;
        preview_area.set_draw_func(move |_, context, width, height| {
            draw_resize_preview(
                context,
                width,
                height,
                &surface,
                surface_width,
                surface_height,
            );
        });
    }
    preview_frame.set_child(Some(&preview_area));
    preview_panel.set_child(Some(&preview_frame));

    let preview_info_card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    preview_info_card.add_css_class("image-source-preview-info-card");
    preview_info_card.set_halign(gtk::Align::Center);
    preview_info_card.set_valign(gtk::Align::End);
    preview_info_card.set_margin_bottom(14);
    preview_info_card.set_margin_start(14);
    preview_info_card.set_margin_end(14);
    let preview_info_label = gtk::Label::new(Some(&format!(
        "File name: {}\nFile size: {}\nImage dimensions: {}x{}",
        source_file_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("(unnamed image)"),
        format_decimal_bytes(file_size),
        decoded.width,
        decoded.height
    )));
    preview_info_label.set_wrap(true);
    preview_info_label.set_xalign(0.0);
    preview_info_card.append(&preview_info_label);
    preview_panel.add_overlay(&preview_info_card);

    content.attach(&preview_panel, 0, 0, 1, 1);

    let control_panel = gtk::Box::new(gtk::Orientation::Vertical, 12);
    control_panel.set_hexpand(true);
    control_panel.set_vexpand(true);
    control_panel.set_margin_start(12);
    control_panel.add_css_class("image-source-resize-pane");

    let controls_title = gtk::Label::new(Some("Resize controls"));
    controls_title.add_css_class("heading");
    controls_title.set_xalign(0.0);
    control_panel.append(&controls_title);

    let preset_label = gtk::Label::new(Some("Size preset"));
    preset_label.set_xalign(0.0);
    control_panel.append(&preset_label);

    let preset_combo = gtk::ComboBoxText::new();
    let mut preset_ids = vec![String::from("Use original size")];
    for preset in get_available_standard_sizes(decoded.width, decoded.height) {
        preset_ids.push(preset.to_string());
    }
    preset_ids.push(String::from("Custom"));
    for preset in &preset_ids {
        preset_combo.append(Some(preset), preset);
    }
    let default_preset = selected_resize_preset.borrow().clone();
    preset_combo.set_active_id(Some(&default_preset));
    control_panel.append(&preset_combo);

    let summary_label = gtk::Label::new(None);
    summary_label.add_css_class("dim-label");
    summary_label.set_xalign(0.0);
    summary_label.set_wrap(true);
    control_panel.append(&summary_label);

    let custom_dimensions = selected_custom_dimensions.clone();
    let aspect_ratio_locked = Rc::new(Cell::new(true));
    let suppress_resize_updates = Rc::new(Cell::new(false));
    let decoded_width = decoded.width;
    let decoded_height = decoded.height;

    let dimensions_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let width_label = gtk::Label::new(Some("Width:"));
    width_label.set_xalign(0.0);
    let width_spin = gtk::SpinButton::with_range(1.0, 100_000.0, 1.0);
    width_spin.set_range(1.0, decoded_width as f64);
    width_spin.set_digits(0);
    width_spin.set_numeric(true);
    width_spin.set_hexpand(true);
    let aspect_lock_button = gtk::ToggleButton::new();
    aspect_lock_button.add_css_class("flat");
    aspect_lock_button.set_tooltip_text(Some("Lock aspect ratio"));
    let height_label = gtk::Label::new(Some("Height:"));
    height_label.set_xalign(0.0);
    let height_spin = gtk::SpinButton::with_range(1.0, 100_000.0, 1.0);
    height_spin.set_range(1.0, decoded_height as f64);
    height_spin.set_digits(0);
    height_spin.set_numeric(true);
    height_spin.set_hexpand(true);
    dimensions_row.append(&width_label);
    dimensions_row.append(&width_spin);
    dimensions_row.append(&aspect_lock_button);
    dimensions_row.append(&height_label);
    dimensions_row.append(&height_spin);
    control_panel.append(&dimensions_row);

    // Embedded copies are WebP. Lossless is the default; lossy is smaller, with some loss of
    // quality, and starts on for a source that was lossy already. Transparency is kept either way.
    let lossy_check = gtk::CheckButton::with_label("Use lossy compression");
    lossy_check.set_active(encoding.lossy.get());
    lossy_check.set_tooltip_text(Some(
        "Makes the embedded copy smaller, with some loss of image quality. Transparency is kept.",
    ));
    control_panel.append(&lossy_check);
    let quality_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let quality_label = gtk::Label::new(Some("Quality"));
    quality_label.set_xalign(0.0);
    let quality_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 1.0, 100.0, 1.0);
    quality_scale.set_digits(0);
    quality_scale.set_draw_value(true);
    quality_scale.set_hexpand(true);
    quality_scale.set_value(f64::from(encoding.quality.get()));
    quality_row.append(&quality_label);
    quality_row.append(&quality_scale);
    quality_row.set_visible(encoding.lossy.get());
    control_panel.append(&quality_row);

    let size_change_label = gtk::Label::new(None);
    size_change_label.set_xalign(0.0);
    size_change_label.set_wrap(true);
    size_change_label.add_css_class("image-source-size-note");
    size_change_label.set_margin_top(8);
    control_panel.append(&size_change_label);

    // The embedded size is found by encoding the image, which can take a moment, so it is done
    // off the main thread, a little after the last change. A newer change makes an older answer
    // stale, and stale answers are dropped.
    let size_estimate_generation = Rc::new(Cell::new(0u64));
    let decoded_for_estimate = Arc::new(decoded.clone());
    let is_vector_source = source_file_name
        .as_deref()
        .is_some_and(|name| name.to_ascii_lowercase().ends_with(".svg"));
    let update_size_text: Rc<dyn Fn()> = {
        let selected_resize_preset = selected_resize_preset.clone();
        let custom_dimensions = custom_dimensions.clone();
        let summary_label = summary_label.clone();
        let size_change_label = size_change_label.clone();
        let decoded_for_size = decoded.clone();
        let encoding = encoding.clone();
        let generation = size_estimate_generation.clone();
        Rc::new(move || {
            let preset = selected_resize_preset.borrow().clone();
            let (target_width, target_height) = resize_target_dimensions(
                &preset,
                decoded_for_size.width,
                decoded_for_size.height,
                custom_dimensions.get(),
            );
            summary_label.set_label(&resize_preset_summary_text(&preset));
            if is_vector_source {
                size_change_label.set_label(&format!(
                    "A vector image is embedded as it is. Embedding this image will increase the file size by approximately {}.",
                    format_decimal_bytes(file_size)
                ));
                return;
            }
            let quality = encoding.lossy_quality();
            size_change_label.set_label("Estimating the size of the embedded image\u{2026}");
            let current = generation.get() + 1;
            generation.set(current);
            let (generation, label, image) =
                (generation.clone(), size_change_label.clone(), decoded_for_estimate.clone());
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
                if generation.get() != current {
                    return;
                }
                gtk::glib::spawn_future_local(async move {
                    let encoded_size = gtk::gio::spawn_blocking(move || {
                        embedded_image_bytes(&image, target_width, target_height, quality).map(|bytes| bytes.len())
                    })
                    .await;
                    if generation.get() != current {
                        return;
                    }
                    let kind = match quality {
                        Some(quality) => format!("lossy WebP at quality {quality}"),
                        None => String::from("lossless WebP"),
                    };
                    match encoded_size {
                        Ok(Ok(size)) => label.set_label(&format!(
                            "Embedded images are stored as {kind}. Embedding this image will increase the file size by approximately {}.",
                            format_decimal_bytes(size)
                        )),
                        _ => label.set_label("The size of the embedded image could not be worked out."),
                    }
                });
            });
        })
    };

    {
        let (encoding, update_size_text, quality_row) =
            (encoding.clone(), update_size_text.clone(), quality_row.clone());
        lossy_check.connect_toggled(move |check| {
            encoding.lossy.set(check.is_active());
            quality_row.set_visible(check.is_active());
            update_size_text();
        });
    }
    {
        let (encoding, update_size_text) = (encoding.clone(), update_size_text.clone());
        quality_scale.connect_value_changed(move |scale| {
            encoding.quality.set(scale.value().round().clamp(1.0, 100.0) as u8);
            update_size_text();
        });
    }

    let sync_resize_controls: Rc<dyn Fn()> = {
        let selected_resize_preset = selected_resize_preset.clone();
        let custom_dimensions = custom_dimensions.clone();
        let aspect_ratio_locked = aspect_ratio_locked.clone();
        let width_spin = width_spin.clone();
        let height_spin = height_spin.clone();
        let aspect_lock_button = aspect_lock_button.clone();
        let suppress_resize_updates = suppress_resize_updates.clone();
        let update_size_text = update_size_text.clone();
        Rc::new(move || {
            let preset = selected_resize_preset.borrow().clone();
            let is_custom = preset == "Custom";
            let current_dimensions = if is_custom {
                clamp_dimensions_to_source(
                    custom_dimensions.get().0,
                    custom_dimensions.get().1,
                    decoded_width,
                    decoded_height,
                )
            } else {
                resize_target_dimensions(
                    &preset,
                    decoded_width,
                    decoded_height,
                    custom_dimensions.get(),
                )
            };

            suppress_resize_updates.set(true);
            width_spin.set_value(current_dimensions.0 as f64);
            height_spin.set_value(current_dimensions.1 as f64);
            width_spin.set_sensitive(is_custom);
            height_spin.set_sensitive(is_custom);
            aspect_lock_button.set_sensitive(is_custom);
            aspect_lock_button.set_active(aspect_ratio_locked.get());
            set_aspect_lock_button_icon(&aspect_lock_button, aspect_ratio_locked.get());
            suppress_resize_updates.set(false);
            update_size_text();
        })
    };

    {
        let selected_resize_preset = selected_resize_preset.clone();
        let sync_resize_controls = sync_resize_controls.clone();
        preset_combo.connect_changed(move |combo| {
            if let Some(id) = combo.active_id() {
                *selected_resize_preset.borrow_mut() = id.to_string();
                sync_resize_controls();
            }
        });
    }
    {
        let selected_resize_preset = selected_resize_preset.clone();
        let custom_dimensions = custom_dimensions.clone();
        let aspect_ratio_locked = aspect_ratio_locked.clone();
        let suppress_resize_updates = suppress_resize_updates.clone();
        let height_spin = height_spin.clone();
        let update_size_text = update_size_text.clone();
        width_spin.connect_value_changed(move |spin| {
            if suppress_resize_updates.get() || selected_resize_preset.borrow().as_str() != "Custom"
            {
                return;
            }
            let width = spin.value().round().max(1.0) as u32;
            let mut height = height_spin.value().round().max(1.0) as u32;
            if aspect_ratio_locked.get() {
                height = resize_height_from_width(width, decoded_width, decoded_height);
                suppress_resize_updates.set(true);
                height_spin.set_value(height as f64);
                suppress_resize_updates.set(false);
            }
            let clamped = clamp_dimensions_to_source(width, height, decoded_width, decoded_height);
            if clamped != (width, height) {
                suppress_resize_updates.set(true);
                spin.set_value(clamped.0 as f64);
                height_spin.set_value(clamped.1 as f64);
                suppress_resize_updates.set(false);
            }
            custom_dimensions.set(clamped);
            update_size_text();
        });
    }
    {
        let selected_resize_preset = selected_resize_preset.clone();
        let custom_dimensions = custom_dimensions.clone();
        let aspect_ratio_locked = aspect_ratio_locked.clone();
        let suppress_resize_updates = suppress_resize_updates.clone();
        let width_spin = width_spin.clone();
        let update_size_text = update_size_text.clone();
        height_spin.connect_value_changed(move |spin| {
            if suppress_resize_updates.get() || selected_resize_preset.borrow().as_str() != "Custom"
            {
                return;
            }
            let height = spin.value().round().max(1.0) as u32;
            let mut width = width_spin.value().round().max(1.0) as u32;
            if aspect_ratio_locked.get() {
                width = resize_width_from_height(height, decoded_width, decoded_height);
                suppress_resize_updates.set(true);
                width_spin.set_value(width as f64);
                suppress_resize_updates.set(false);
            }
            let clamped = clamp_dimensions_to_source(width, height, decoded_width, decoded_height);
            if clamped != (width, height) {
                suppress_resize_updates.set(true);
                width_spin.set_value(clamped.0 as f64);
                spin.set_value(clamped.1 as f64);
                suppress_resize_updates.set(false);
            }
            custom_dimensions.set(clamped);
            update_size_text();
        });
    }
    {
        let selected_resize_preset = selected_resize_preset.clone();
        let aspect_ratio_locked = aspect_ratio_locked.clone();
        let suppress_resize_updates = suppress_resize_updates.clone();
        let update_size_text = update_size_text.clone();
        aspect_lock_button.connect_toggled(move |button| {
            if suppress_resize_updates.get() || selected_resize_preset.borrow().as_str() != "Custom"
            {
                return;
            }
            aspect_ratio_locked.set(button.is_active());
            set_aspect_lock_button_icon(button, button.is_active());
            update_size_text();
        });
    }
    sync_resize_controls();

    let content_overlay = gtk::Overlay::new();
    content_overlay.set_hexpand(true);
    content_overlay.set_vexpand(true);
    content_overlay.set_child(Some(&content));
    let divider = gtk::Separator::new(gtk::Orientation::Vertical);
    divider.set_halign(gtk::Align::Center);
    divider.set_valign(gtk::Align::Fill);
    divider.set_margin_top(8);
    divider.set_margin_bottom(8);
    content_overlay.add_overlay(&divider);
    content.attach(&preview_panel, 0, 0, 1, 1);
    content.attach(&control_panel, 1, 0, 1, 1);
    page.append(&content_overlay);

    // Back, Cancel and the action go in the window's header, which the caller builds.
    let back_button = gtk::Button::with_label("Back");
    let cancel_button = gtk::Button::with_label("Cancel");
    let add_button = gtk::Button::with_label("Add Image");
    add_button.add_css_class("suggested-action");

    {
        let stack = stack.clone();
        back_button.connect_clicked(move |_| {
            stack.set_visible_child_name("source");
        });
    }
    {
        let stack = stack.clone();
        cancel_button.connect_clicked(move |_| {
            if let Some(root) = stack
                .root()
                .and_then(|root| root.downcast::<gtk::Window>().ok())
            {
                root.close();
            }
        });
    }
    {
        let stack = stack.clone();
        let replaces = replaces.clone();
        add_button.connect_clicked(move |_| {
            let finish: Rc<dyn Fn()> = {
                let stack = stack.clone();
                let finalize_embedded_selection = finalize_embedded_selection.clone();
                Rc::new(move || {
                    finalize_embedded_selection();
                    if let Some(root) = stack.root().and_then(|root| root.downcast::<gtk::Window>().ok()) {
                        root.close();
                    }
                })
            };
            if replaces() {
                let parent = stack.root().and_then(|root| root.downcast::<gtk::Window>().ok());
                confirm_replacement(parent.as_ref(), finish);
            } else {
                finish();
            }
        });
    }

    // The button says what it will do: a copy that would replace one in the report is labelled as a replacement.
    let refresh_add_label: Rc<dyn Fn()> = {
        let add_button = add_button.clone();
        let replaces = replaces.clone();
        Rc::new(move || {
            if replaces() {
                add_button.set_label("Replace Image");
                add_button.remove_css_class("suggested-action");
                add_button.add_css_class("destructive-action");
            } else {
                add_button.set_label("Add Image");
                add_button.remove_css_class("destructive-action");
                add_button.add_css_class("suggested-action");
            }
        })
    };
    refresh_add_label();
    // Connected after the controls' own handlers, so that they have already changed the size when this runs.
    {
        let refresh = refresh_add_label.clone();
        preset_combo.connect_changed(move |_| refresh());
    }
    {
        let refresh = refresh_add_label.clone();
        width_spin.connect_value_changed(move |_| refresh());
    }
    {
        let refresh = refresh_add_label.clone();
        height_spin.connect_value_changed(move |_| refresh());
    }

    (page, back_button, cancel_button, add_button)
}

/// Draws the preview image inside the embed resize wizard.
fn draw_resize_preview(
    context: &gtk::cairo::Context,
    width: i32,
    height: i32,
    surface: &gtk::cairo::ImageSurface,
    surface_width: f64,
    surface_height: f64,
) {
    context.set_source_rgb(0.97, 0.97, 0.98);
    let _ = context.paint();

    if width <= 0 || height <= 0 || surface_width <= 0.0 || surface_height <= 0.0 {
        return;
    }

    let scale = (f64::from(width) / surface_width)
        .min(f64::from(height) / surface_height)
        .min(1.0)
        .max(0.0);
    let draw_width = surface_width * scale;
    let draw_height = surface_height * scale;
    let x = (f64::from(width) - draw_width) / 2.0;
    let y = (f64::from(height) - draw_height) / 2.0;
    let _ = context.save();
    context.translate(x, y);
    context.scale(scale, scale);
    let _ = context.set_source_surface(surface, 0.0, 0.0);
    let _ = context.paint();
    let _ = context.restore();
}

/// Returns a human-readable decimal byte size using KB, MB, and GB units.
fn format_decimal_bytes(size: usize) -> String {
    let size = size as f64;
    if size >= 1_000_000_000.0 {
        format!("{:.1} GB", size / 1_000_000_000.0)
    } else if size >= 1_000_000.0 {
        format!("{:.1} MB", size / 1_000_000.0)
    } else if size >= 1_000.0 {
        format!("{:.1} KB", size / 1_000.0)
    } else {
        format!("{} bytes", size as usize)
    }
}

/// Returns the explanatory text shown under the resize preset selector.
fn resize_preset_summary_text(preset: &str) -> String {
    match preset {
        "Use original size" => String::from("The original image dimensions will be retained."),
        "Small" => String::from(
            "The aspect ratio will be retained and the image will be scaled down. Use this option if the image will occupy approximately 1/4 the width of the page.",
        ),
        "Medium" => String::from(
            "The aspect ratio will be retained and the image will be scaled down. Use this option if the image will occupy approximately 1/2 the width of the page.",
        ),
        "Large" => String::from(
            "The aspect ratio will be retained and the image will be scaled down. Use this option if the image will occupy approximately 3/4 the width of the page.",
        ),
        "X-Large" => String::from(
            "The aspect ratio will be retained and the image will be scaled down. Use this option if the image will occupy approximately the full page width.",
        ),
        "Custom" => String::from("The image will be resized using custom dimensions."),
        _ => String::from("The image will be resized using the selected preset."),
    }
}

/// Returns the effective dimensions for the active resize preset.
fn resize_target_dimensions(
    preset: &str,
    original_width: u32,
    original_height: u32,
    custom_dimensions: (u32, u32),
) -> (u32, u32) {
    match preset {
        "Custom" => custom_dimensions,
        "Use original size" => (original_width, original_height),
        _ => get_preset_dimensions(preset, original_width, original_height)
            .unwrap_or((original_width, original_height)),
    }
}

/// Clamps a custom image size so it never exceeds the source image dimensions.
pub(crate) fn clamp_dimensions_to_source(
    width: u32,
    height: u32,
    source_width: u32,
    source_height: u32,
) -> (u32, u32) {
    (
        width.min(source_width.max(1)),
        height.min(source_height.max(1)),
    )
}

/// Updates the icon shown on the aspect-ratio lock toggle.
fn set_aspect_lock_button_icon(button: &gtk::ToggleButton, locked: bool) {
    if locked {
        button.set_icon_name("changes-prevent-symbolic");
        button.set_tooltip_text(Some("Unlock aspect ratio"));
    } else {
        button.set_icon_name("changes-allow-symbolic");
        button.set_tooltip_text(Some("Lock aspect ratio"));
    }
}

/// Returns the locked height for a custom width change using the original ratio.
fn resize_height_from_width(width: u32, original_width: u32, original_height: u32) -> u32 {
    if original_width == 0 {
        return width.max(1);
    }
    ((width as f64) * (original_height as f64) / (original_width as f64))
        .round()
        .max(1.0) as u32
}

/// Returns the locked width for a custom height change using the original ratio.
fn resize_width_from_height(height: u32, original_width: u32, original_height: u32) -> u32 {
    if original_height == 0 {
        return height.max(1);
    }
    ((height as f64) * (original_width as f64) / (original_height as f64))
        .round()
        .max(1.0) as u32
}

/// Estimates the size of a 32-bit PNG using only its dimensions.
pub(crate) fn estimate_embedded_png_bytes_from_dimensions(width: u32, height: u32) -> usize {
    let pixel_count = u128::from(width.max(1)) * u128::from(height.max(1));
    let rgba_bytes = pixel_count.saturating_mul(4);

    /*
     * PNG compression varies a lot by content, so this is intentionally a
     * cheap heuristic rather than an attempt at exact encoding.
     */
    let estimated = ((rgba_bytes as f64) * 0.16).round() as usize + 1_024;
    estimated.max(8 * 1024)
}

/// Encodes one decoded image into resized PNG bytes.
/// Whether the picture is a vector image, which is kept as it is rather than re-encoded.
fn is_svg_source(mime_type: &str, original_filename: Option<&str>) -> bool {
    mime_type.to_ascii_lowercase().contains("svg") || original_filename.is_some_and(|name| name.to_ascii_lowercase().ends_with(".svg"))
}

/// The size an embedded copy has for the resize choices made: a vector image keeps its size, and anything else takes
/// the size chosen.
fn embedded_size(
    mime_type: &str,
    original_filename: Option<&str>,
    decoded: &crate::image_support::DecodedImageV1,
    preset: &str,
    custom_dimensions: (u32, u32),
) -> (u32, u32) {
    if is_svg_source(mime_type, original_filename) {
        return (decoded.width, decoded.height);
    }
    resize_target_dimensions(preset, decoded.width, decoded.height, custom_dimensions)
}

/// Asks before a copy replaces one the report already holds at the same size. Cancel leaves everything as it was.
fn confirm_replacement(parent: Option<&gtk::Window>, confirmed: Rc<dyn Fn()>) {
    use relm4::adw::prelude::*;
    let dialog = relm4::adw::AlertDialog::new(
        Some("Replace Image?"),
        Some("The report already has this picture at this size. Replacing it changes every picture frame that shows it. Other sizes of the picture are not affected."),
    );
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("replace", "Replace Image");
    dialog.set_response_appearance("replace", relm4::adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog.connect_response(None, move |_, response| {
        if response == "replace" {
            confirmed();
        }
    });
    dialog.present(parent);
}

fn embedded_image_bytes(
    decoded: &crate::image_support::DecodedImageV1,
    target_width: u32,
    target_height: u32,
    lossy_quality: Option<u8>,
) -> Result<Vec<u8>, String> {
    if (target_width, target_height) == (decoded.width, decoded.height) {
        return crate::image_support::encode_webp(&decoded.rgba, target_width, target_height, lossy_quality);
    }
    let rgba = RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba.clone())
        .ok_or_else(|| String::from("Failed to create RGBA image for resizing."))?;
    let resized = DynamicImage::ImageRgba8(rgba)
        .resize_exact(target_width, target_height, FilterType::Lanczos3)
        .to_rgba8();
    crate::image_support::encode_webp(resized.as_raw(), target_width, target_height, lossy_quality)
}

/// How the embedded copy of an image is encoded: lossless WebP, or lossy WebP at a quality.
struct EmbedEncoding {
    lossy: Cell<bool>,
    /// 1 to 100, used while `lossy` is on.
    quality: Cell<u8>,
}

impl EmbedEncoding {
    /// Lossy starts on when the source was lossy already (a JPEG, or lossy WebP), because encoding
    /// such an image losslessly would make it much larger.
    fn for_source(mime_type: &str, bytes: &[u8]) -> Self {
        Self {
            lossy: Cell::new(crate::image_support::source_is_lossy(mime_type, bytes)),
            quality: Cell::new(crate::image_support::DEFAULT_LOSSY_QUALITY),
        }
    }

    /// The quality to encode at, or `None` for lossless.
    fn lossy_quality(&self) -> Option<u8> {
        self.lossy.get().then(|| self.quality.get())
    }
}

/// Returns the path to store for a linked image selection.
pub(crate) fn linked_image_selection_path(
    selected_path: &Path,
    report_file_path: Option<&Path>,
    path_kind: ImageLinkPathKindV1,
) -> Result<ImageLinkPathV1, String> {
    let (selected, stored_kind) = match path_kind {
        ImageLinkPathKindV1::Absolute => (selected_path.to_path_buf(), ImageLinkPathKindV1::Absolute),
        ImageLinkPathKindV1::Relative => match report_file_path.and_then(Path::parent) {
            Some(report_dir) => {
                let relative = relative_path_from(report_dir, selected_path);
                if relative.is_absolute() {
                    (relative, ImageLinkPathKindV1::Absolute)
                } else {
                    (relative, ImageLinkPathKindV1::Relative)
                }
            }
            None => (selected_path.to_path_buf(), ImageLinkPathKindV1::Absolute),
        },
    };
    ImageLinkPathV1::from_path(&selected, stored_kind)
}

/// Returns a relative path from one directory to a target path.
pub(crate) fn relative_path_from(report_dir: &Path, target_path: &Path) -> PathBuf {
    if !paths_share_root(report_dir, target_path) {
        return target_path.to_path_buf();
    }
    let report_components = report_dir.components().collect::<Vec<_>>();
    let target_components = target_path.components().collect::<Vec<_>>();
    let mut common_prefix_len = 0usize;

    while common_prefix_len < report_components.len()
        && common_prefix_len < target_components.len()
        && (report_components[common_prefix_len] == target_components[common_prefix_len]
            || (cfg!(windows) && report_components[common_prefix_len].as_os_str().to_string_lossy()
                .eq_ignore_ascii_case(&target_components[common_prefix_len].as_os_str().to_string_lossy())))
    {
        common_prefix_len += 1;
    }

    let mut relative = PathBuf::new();
    for _ in common_prefix_len..report_components.len() {
        relative.push("..");
    }
    for component in target_components.into_iter().skip(common_prefix_len) {
        relative.push(component.as_os_str());
    }

    if relative.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        relative
    }
}

/// Relative links cannot traverse drive or UNC share boundaries. Prefix
/// comparison ignores case on Windows, where drive/share names are insensitive.
fn paths_share_root(left: &Path, right: &Path) -> bool {
    use std::path::Component;
    if left.is_absolute() != right.is_absolute() {
        return false;
    }
    match (left.components().next(), right.components().next()) {
        (Some(Component::Prefix(left)), Some(Component::Prefix(right))) =>
            left.as_os_str().to_string_lossy().eq_ignore_ascii_case(&right.as_os_str().to_string_lossy()),
        (Some(Component::Prefix(_)), _) | (_, Some(Component::Prefix(_))) => false,
        _ => true,
    }
}

#[cfg(all(test, windows))]
mod windows_path_tests {
    use super::*;

    /// A relative link must never silently become an absolute link when the
    /// report is on another drive or UNC share. The UI uses this predicate to
    /// disable that choice and explicitly offer absolute links or embedding.
    #[test]
    fn drive_and_share_boundaries_are_explicit() {
        assert!(!paths_share_root(Path::new(r"C:\reports"), Path::new(r"D:\images\logo.png")));
        assert!(!paths_share_root(Path::new(r"\\server\one\reports"), Path::new(r"\\server\two\images\logo.png")));
        assert!(paths_share_root(Path::new(r"C:\Reports"), Path::new(r"c:\Reports\images\logo.png")));
        assert_eq!(relative_path_from(Path::new(r"C:\Reports"), Path::new(r"c:\reports\images\logo.png")), PathBuf::from(r"images\logo.png"));
        assert_eq!(
            linked_image_selection_path(
                Path::new(r"D:\images\logo.png"),
                Some(Path::new(r"C:\reports\report.akh")),
                ImageLinkPathKindV1::Relative,
            )
            .unwrap(),
            ImageLinkPathV1::Absolute {
                root: crate::state::ImagePathRootV1::Drive { letter: 'D' },
                components: vec!["images".into(), "logo.png".into()],
            }
        );
    }
}

/// Installs CSS for the image source wizard cards and panes.
fn install_image_source_wizard_css() {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        let Some(display) = gtk::gdk::Display::default() else {
            return;
        };
        let provider = gtk::CssProvider::new();
        provider.load_from_data(
            "
            window.image-source-wizard-window {
                background-image: none;
            }

            box.image-source-wizard-page {
                background-image: none;
            }

            box.image-source-card {
                min-height: 240px;
                padding: 20px 22px;
                border-radius: 18px;
                border: 1px solid alpha(@theme_fg_color, 0.16);
                background-image: none;
                background-color: @theme_bg_color;
                box-shadow: 0 1px 2px alpha(black, 0.04);
            }

            box.image-source-card:hover {
                background-color: alpha(@accent_color, 0.05);
            }

            box.image-source-card.image-source-card-selected {
                border-color: alpha(@accent_color, 0.58);
                background-color: alpha(@accent_color, 0.11);
                box-shadow: inset 0 0 0 1px alpha(@accent_color, 0.15);
            }

            box.image-source-preview-info-card {
                padding: 10px 14px;
                border-radius: 14px;
                border: 1px solid alpha(@theme_fg_color, 0.14);
                background-color: alpha(@theme_bg_color, 0.80);
                box-shadow: 0 1px 2px alpha(black, 0.12);
            }

            label.image-source-option-title {
                font-size: 18px;
                font-weight: 700;
            }

            label.image-source-option-description {
                color: alpha(@theme_fg_color, 0.86);
            }

            label.image-source-size-note {
                color: alpha(@theme_fg_color, 0.80);
                font-style: italic;
            }

            frame.image-source-preview-frame {
                border-radius: 14px;
                border: 1px solid alpha(@theme_fg_color, 0.16);
                background-color: alpha(@theme_fg_color, 0.04);
            }

            box.image-source-preview-pane,
            box.image-source-resize-pane {
                padding: 0;
            }
            ",
        );
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
}

/// Installs Escape-to-close behavior on one modal window.
fn install_escape_to_close(window: &gtk::Window) {
    let key_controller = gtk::EventControllerKey::new();
    let window_for_escape = window.clone();
    key_controller.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            window_for_escape.close();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    window.add_controller(key_controller);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32) -> crate::image_support::DecodedImageV1 {
        crate::image_support::DecodedImageV1 { width, height, rgba: vec![0; (width * height * 4) as usize] }
    }

    #[test]
    fn a_vector_picture_keeps_its_size_and_a_raster_takes_the_size_chosen() {
        let decoded = picture(800, 600);
        assert_eq!(embedded_size("image/svg+xml", None, &decoded, "Custom", (100, 100)), (800, 600));
        assert_eq!(embedded_size("image/png", Some("logo.SVG"), &decoded, "Custom", (100, 100)), (800, 600));
        assert_eq!(embedded_size("image/png", Some("logo.png"), &decoded, "Custom", (400, 300)), (400, 300));
        assert_eq!(embedded_size("image/png", Some("logo.png"), &decoded, "Use original size", (1, 1)), (800, 600));
    }

    #[test]
    fn only_svg_files_are_recognised_as_vector_pictures() {
        assert!(is_svg_source("image/svg+xml", None));
        assert!(is_svg_source("application/octet-stream", Some("drawing.svg")));
        assert!(!is_svg_source("image/png", Some("svgs-are-not-this.png")));
    }
}
