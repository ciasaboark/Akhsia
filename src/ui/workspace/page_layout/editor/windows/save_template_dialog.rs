//! The Save as Template window: a good-quality picture of the page on the left, and on the right
//! the title, description, author and what to do with linked images.
//!
//! Saving always writes a copy into the user's templates folder. The header is
//! `[Cancel]  Save as Template  [x] Reveal  [Save]`; the button reads Overwrite when a template
//! with the same title is already there. Enter does not save.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adw::prelude::*;
use relm4::gtk::{self, gdk, glib};

use crate::application_database::templates::TemplateSaveError;
use crate::state::template::{
    AktFileV1, MAX_DESCRIPTION_CHARS, MAX_TITLE_CHARS, TemplateChange, TemplateExportOptions, build_template, clean_description,
    clean_title,
};
use crate::template_catalog::{TYPING_PAUSE, TitleCheck};
use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::editor::page_sets::page_layout_from_page_sets;
use crate::ui::workspace::page_layout::renderer::cairo_draw::PageBitmapV1;
use crate::ui::workspace::page_layout::template_preview::{make_thumbnail, render_template_page};

/// How wide the picture is drawn, in pixels. It is shown smaller, so it stays sharp on a
/// high-resolution screen.
const PREVIEW_RENDER_WIDTH_PX: f64 = 800.0;
/// How wide the picture is shown, in pixels.
const PREVIEW_DISPLAY_WIDTH_PX: i32 = 380;

/// A texture of a rendered page, for a picture widget.
fn texture_of(bitmap: &PageBitmapV1) -> gdk::MemoryTexture {
    let format = if cfg!(target_endian = "little") {
        gdk::MemoryFormat::B8g8r8a8Premultiplied
    } else {
        gdk::MemoryFormat::A8r8g8b8Premultiplied
    };
    gdk::MemoryTexture::new(bitmap.width, bitmap.height, format, &glib::Bytes::from(&bitmap.pixels[..]), bitmap.stride)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_millis() as u64)
}

/// The widgets of the window, and the page set being saved.
struct Form {
    window: gtk::Window,
    title: gtk::Entry,
    description: gtk::TextBuffer,
    author: gtk::Entry,
    include_author: gtk::CheckButton,
    retain_links: gtk::CheckButton,
    /// Strip or convert relative links: "strip" or "convert" is the active toggle.
    convert_relative: adw::ToggleGroup,
    /// Whether the page set has linked images, and relative ones among them.
    has_linked_images: bool,
    has_relative_images: bool,
    reveal: gtk::CheckButton,
    save: gtk::Button,
    /// Whether a template with this title is known to exist. Saving finds out for itself.
    replaces: Cell<bool>,
    title_check: TitleCheck,
    /// Set while the template is being written. The options are off until that is done.
    saving: Cell<bool>,
    /// The picture and the options.
    body: gtk::Box,
    picture: gtk::Picture,
    changes: gtk::Box,
    overwrite_note: gtk::Label,
    error: gtk::Label,
    /// The page set as a single-page-set layout, the report's images, the page set's id and the
    /// report's file.
    source: SourcePageSet,
}

struct SourcePageSet {
    layout: crate::state::PageLayoutV1,
    attachments: crate::state::ReportAttachmentsV1,
    page_id: String,
    report_file_path: Option<PathBuf>,
    query_names: Vec<(String, String)>,
}

/// One row of the list of changes: object on the left, change on the right.
fn change_row(object: &str, change: &str, header: bool) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_margin_start(8);
    row.set_margin_end(8);
    row.set_margin_top(3);
    row.set_margin_bottom(3);
    let make = |text: &str, width: i32| {
        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.set_single_line_mode(true);
        label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        label.set_tooltip_text(Some(text));
        if width > 0 {
            label.set_width_chars(width);
            label.set_max_width_chars(width);
        } else {
            label.set_hexpand(true);
        }
        if header {
            label.add_css_class("heading");
        }
        label
    };
    row.append(&make(object, 16));
    row.append(&make(change, 0));
    row
}

impl Form {
    fn description_text(&self) -> String {
        let (start, end) = self.description.bounds();
        self.description.text(&start, &end, false).to_string()
    }

    fn options(&self) -> TemplateExportOptions {
        TemplateExportOptions {
            include_author: self.include_author.is_active(),
            keep_linked_images: self.retain_links.is_active(),
            convert_relative_paths: self.convert_relative.active_name().as_deref() != Some("strip"),
            report_file_path: self.source.report_file_path.clone(),
            query_names: self.source.query_names.clone(),
        }
    }

    /// Fills the list of changes. It shows six rows and scrolls beyond that.
    fn show_changes(&self, changes: &[TemplateChange]) {
        while let Some(row) = self.changes.first_child() {
            self.changes.remove(&row);
        }
        if changes.is_empty() {
            let none = gtk::Label::new(Some("Nothing in this page set needs to change."));
            none.set_xalign(0.0);
            none.add_css_class("dim-label");
            none.set_margin_top(6);
            none.set_margin_bottom(6);
            none.set_margin_start(8);
            self.changes.append(&none);
            return;
        }
        for change in changes {
            self.changes.append(&change_row(&change.object, &change.change, false));
        }
    }

    /// Enables the link options only when the page set has links they apply to.
    fn update_link_options(&self) {
        self.retain_links.set_sensitive(self.has_linked_images);
        self.convert_relative.set_sensitive(
            self.has_relative_images && self.has_linked_images && self.retain_links.is_active(),
        );
    }

    fn author_text(&self) -> Option<String> {
        let author = clean_title(self.author.text().as_str());
        (self.include_author.is_active() && !author.is_empty()).then_some(author)
    }

    /// Draws the picture and the summary for the options as they are now.
    fn refresh_preview(&self) {
        let source = &self.source;
        let built = build_template(
            &source.layout,
            &source.attachments,
            &source.page_id,
            "Preview",
            "",
            None,
            &self.options(),
            0,
            None,
        );
        match built.and_then(|(file, summary)| {
            render_template_page(&file, PREVIEW_RENDER_WIDTH_PX).map(|bitmap| (bitmap, summary))
        }) {
            Ok((bitmap, summary)) => {
                self.picture.set_paintable(Some(&texture_of(&bitmap)));
                self.show_changes(&summary.changes);
            }
            Err(message) => {
                self.show_changes(&[]);
                self.error.set_text(&message);
                self.error.set_visible(true);
            }
        }
    }

    /// Brings the Save button and the overwrite note in line with the title. Whether the title is
    /// taken is looked up once the typing pauses.
    fn update_save(self: &Rc<Self>, pause: Duration) {
        let title = clean_title(self.title.text().as_str());
        self.error.set_visible(false);
        self.replaces.set(false);
        self.show_save(&title);
        if title.is_empty() {
            self.title_check.cancel();
            return;
        }
        let weak = Rc::downgrade(self);
        self.title_check.look_up(title.clone(), None, pause, move |taken| {
            if let Some(form) = weak.upgrade() {
                form.replaces.set(taken);
                form.show_save(&title);
            }
        });
    }

    /// Makes the Save button say what it does now.
    fn show_save(&self, title: &str) {
        let replaces = self.replaces.get();
        self.save.set_sensitive(!title.is_empty() && !self.saving.get());
        self.save.set_label(if replaces { "Overwrite" } else { "Save" });
        self.save.remove_css_class(if replaces { "suggested-action" } else { "destructive-action" });
        self.save.add_css_class(if replaces { "destructive-action" } else { "suggested-action" });
        self.overwrite_note
            .set_text(&format!("A template titled \u{201c}{title}\u{201d} already exists and will be replaced."));
        self.overwrite_note.set_visible(replaces);
    }

    fn set_saving(&self, saving: bool) {
        self.saving.set(saving);
        self.body.set_sensitive(!saving);
        self.show_save(&clean_title(self.title.text().as_str()));
    }

    /// Builds the template from the page set and the options, without a thumbnail.
    fn build(&self) -> Result<AktFileV1, String> {
        let source = &self.source;
        build_template(
            &source.layout,
            &source.attachments,
            &source.page_id,
            self.title.text().as_str(),
            &clean_description(&self.description_text()),
            self.author_text().as_deref(),
            &self.options(),
            now_ms(),
            None,
        )
        .map(|(file, _)| file)
    }

    fn show_error(&self, message: &str) {
        self.error.set_text(message);
        self.error.set_visible(true);
        if !self.window.is_visible() {
            // The window was closed before the save was done.
            let parent = self.window.transient_for();
            crate::ui::template_editor_window::show_message(parent.as_ref(), "The template could not be saved", message);
        }
    }

    /// Saves the template in the catalog with a thumbnail of it, then runs `saved` with its path.
    /// A template that has the title is only replaced with `overwrite`; without it the user is asked.
    fn write(self: &Rc<Self>, overwrite: bool, saved: Rc<dyn Fn(PathBuf)>) {
        if self.saving.get() {
            return;
        }
        let mut file = match self.build() {
            Ok(file) => file,
            Err(message) => {
                self.show_error(&message);
                return;
            }
        };
        self.error.set_visible(false);
        let title = file.template.title.clone();
        self.set_saving(true);
        let form = self.clone();
        glib::spawn_future_local(async move {
            let result = crate::template_catalog::in_background(move |catalog| {
                file.thumbnail = Some(make_thumbnail(&file)?);
                Ok(catalog.save(None, &file, overwrite))
            })
            .await
            .unwrap_or_else(|message| Err(TemplateSaveError::Failed(message)));
            form.set_saving(false);
            match result {
                Ok(done) => saved(done.path),
                Err(TemplateSaveError::TitleTaken { .. }) if form.window.is_visible() => {
                    let again = Rc::downgrade(&form);
                    crate::ui::template_editor_window::confirm_overwrite(Some(&form.window), &title, false, move || {
                        if let Some(form) = again.upgrade() {
                            form.write(true, saved.clone());
                        }
                    });
                }
                Err(error) => form.show_error(&error.to_string()),
            }
        });
    }
}

/// Shows the Save as Template window for one page set, as the editor has it in memory (unsaved
/// edits included). `on_saved` runs with the path of the new template and whether Reveal was
/// checked, after the window has closed.
pub(crate) fn show_save_as_template_dialog(
    parent: Option<&gtk::Window>,
    page_set: PageSetSummary,
    initial_description: &str,
    on_saved: impl Fn(PathBuf, bool) + 'static,
) {
    let source = SourcePageSet {
        layout: page_layout_from_page_sets(std::slice::from_ref(&page_set)),
        attachments: page_set.attachments.borrow().clone(),
        page_id: page_set.page_id.clone(),
        report_file_path: page_set.report_file_path.clone(),
        query_names: if page_set.query_uuid.is_nil() {
            Vec::new()
        } else {
            vec![(page_set.query_uuid.to_string(), page_set.query_name.clone())]
        },
    };
    let (mut has_linked_images, mut has_relative_images) = (false, false);
    for object in &source.layout.objects {
        if let crate::state::PageObjectKindV1::ImageFrame(frame) = &object.kind {
            if let crate::state::ImageSourceV1::Linked { path } = &frame.source {
                if !path.is_empty() {
                    has_linked_images = true;
                    has_relative_images |= matches!(path, crate::state::ImageLinkPathV1::Relative { .. });
                }
            }
        }
    }

    let window = gtk::Window::new();
    window.set_title(Some("Save as Template"));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_default_size(1020, 660);

    // --- The right side: the options ---
    let title = gtk::Entry::new();
    title.set_max_length(MAX_TITLE_CHARS as i32);
    title.set_text(&clean_title(&page_set.name));
    title.set_placeholder_text(Some("Template title"));

    let description = gtk::TextBuffer::new(None);
    let description_view = gtk::TextView::with_buffer(&description);
    description_view.set_wrap_mode(gtk::WrapMode::WordChar);
    description_view.set_accepts_tab(false);
    description_view.set_top_margin(6);
    description_view.set_bottom_margin(6);
    description_view.set_left_margin(8);
    description_view.set_right_margin(8);
    let description_scroller = gtk::ScrolledWindow::new();
    description_scroller.set_child(Some(&description_view));
    description_scroller.set_min_content_height(110);
    description_scroller.set_has_frame(true);
    let description_count = gtk::Label::new(Some(&format!("0/{MAX_DESCRIPTION_CHARS}")));
    description_count.add_css_class("dim-label");
    description_count.add_css_class("caption");
    description_count.set_xalign(1.0);
    {
        // The description stops at its limit, whether typed or pasted.
        let inserting = Cell::new(false);
        description.connect_insert_text(move |buffer, iter, text| {
            if inserting.get() {
                return;
            }
            let room = MAX_DESCRIPTION_CHARS.saturating_sub(buffer.char_count() as usize);
            if text.chars().count() <= room {
                return;
            }
            buffer.stop_signal_emission_by_name("insert-text");
            inserting.set(true);
            let fitting: String = text.chars().take(room).collect();
            if !fitting.is_empty() {
                buffer.insert(iter, &fitting);
            }
            inserting.set(false);
        });
        let count = description_count.clone();
        description.connect_changed(move |buffer| {
            count.set_text(&format!("{}/{MAX_DESCRIPTION_CHARS}", buffer.char_count()));
        });
    }

    description.set_text(initial_description);

    let default_author = crate::app_settings::PreferenceStore::open_or_default()
        .settings()
        .reports
        .default_author
        .name
        .clone();
    let author = gtk::Entry::new();
    author.set_text(&default_author);
    author.set_placeholder_text(Some("Author"));
    author.set_hexpand(true);
    let include_author = gtk::CheckButton::with_label("Include author");
    include_author.set_active(true);

    let retain_links = gtk::CheckButton::with_label("Retain linked images");
    retain_links.set_active(true);
    retain_links.set_tooltip_text(Some(
        "Widgets that link to an image file keep the link, so images on a shared folder stay current.",
    ));
    let convert_relative = adw::ToggleGroup::new();
    convert_relative.add_css_class("round");
    convert_relative.add(adw::Toggle::builder().name("strip").label("Strip relative path images").build());
    convert_relative.add(adw::Toggle::builder().name("convert").label("Convert to absolute paths").build());
    convert_relative.set_active_name(Some("convert"));
    convert_relative.set_halign(gtk::Align::Start);
    convert_relative.set_margin_start(24);
    convert_relative.set_tooltip_text(Some(
        "A link written relative to the report's folder would not work elsewhere.",
    ));

    let overwrite_note = gtk::Label::new(None);
    overwrite_note.set_xalign(0.0);
    overwrite_note.set_wrap(true);
    overwrite_note.add_css_class("caption");
    overwrite_note.set_visible(false);
    let error = gtk::Label::new(None);
    error.set_xalign(0.0);
    error.set_wrap(true);
    error.add_css_class("error");
    error.set_visible(false);

    let changes = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let changes_scroller = gtk::ScrolledWindow::new();
    changes_scroller.set_child(Some(&changes));
    changes_scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    changes_scroller.set_propagate_natural_height(true);
    // Six rows of about 28 pixels; more rows scroll.
    changes_scroller.set_max_content_height(6 * 28);
    let changes_frame = gtk::Frame::new(None);
    let changes_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    changes_box.append(&change_row("Object", "Changes", true));
    changes_box.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    changes_box.append(&changes_scroller);
    changes_frame.set_child(Some(&changes_box));

    let field = |text: &str| {
        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.add_css_class("heading");
        label
    };
    let options = gtk::Box::new(gtk::Orientation::Vertical, 8);
    options.set_size_request(480, -1);
    options.append(&field("Title"));
    options.append(&title);
    options.append(&overwrite_note);
    options.append(&field("Description"));
    options.append(&description_scroller);
    options.append(&description_count);
    let author_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    author_row.append(&include_author);
    author_row.append(&author);
    options.append(&author_row);
    options.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    options.append(&retain_links);
    options.append(&convert_relative);
    options.append(&field("Changes"));
    options.append(&changes_frame);
    options.append(&error);

    // --- The left side: the picture ---
    let picture = gtk::Picture::new();
    picture.set_content_fit(gtk::ContentFit::Contain);
    picture.set_can_shrink(true);
    picture.set_size_request(PREVIEW_DISPLAY_WIDTH_PX, -1);
    picture.set_vexpand(true);
    let frame = gtk::Frame::new(None);
    frame.set_child(Some(&picture));

    let body = gtk::Box::new(gtk::Orientation::Horizontal, 20);
    body.set_margin_top(16);
    body.set_margin_bottom(16);
    body.set_margin_start(16);
    body.set_margin_end(16);
    body.append(&frame);
    body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    body.append(&options);
    window.set_child(Some(&body));

    // --- The header: Cancel, title, Reveal and Save ---
    let header = gtk::HeaderBar::new();
    crate::ui::dialog_header::add_cancel_closing(&header, &window);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    actions.set_valign(gtk::Align::Center);
    let reveal = gtk::CheckButton::with_label("Reveal");
    reveal.set_active(true);
    reveal.set_tooltip_text(Some("Show the new template in the template manager"));
    let save = gtk::Button::with_label("Save");
    save.add_css_class("suggested-action");
    actions.append(&reveal);
    actions.append(&save);
    header.pack_end(&actions);
    window.set_titlebar(Some(&header));

    let form = Rc::new(Form {
        window: window.clone(),
        title,
        description,
        author,
        include_author,
        retain_links,
        convert_relative,
        has_linked_images,
        has_relative_images,
        reveal,
        save,
        replaces: Cell::new(false),
        title_check: TitleCheck::default(),
        saving: Cell::new(false),
        body,
        picture,
        changes,
        overwrite_note,
        error,
        source,
    });

    // --- Behaviour ---
    {
        let form_for_title = form.clone();
        form.title.connect_changed(move |_| form_for_title.update_save(TYPING_PAUSE));
    }
    {
        let form_for_author = form.clone();
        form.include_author.connect_toggled(move |check| form_for_author.author.set_sensitive(check.is_active()));
    }
    {
        let form_for_links = form.clone();
        form.retain_links.connect_toggled(move |check| {
            let _ = check;
            form_for_links.update_link_options();
            form_for_links.refresh_preview();
        });
    }
    {
        let form_for_convert = form.clone();
        form.convert_relative.connect_active_name_notify(move |_| form_for_convert.refresh_preview());
    }
    {
        let form_for_save = form.clone();
        let saved: Rc<dyn Fn(PathBuf)> = {
            let form = form.clone();
            Rc::new(move |path| {
                // A window that was closed meanwhile does not bring up another.
                let reveal = form.reveal.is_active() && form.window.is_visible();
                form.window.close();
                on_saved(path, reveal);
            })
        };
        form.save.connect_clicked(move |_| form_for_save.write(false, saved.clone()));
    }

    // Escape closes the window. Enter is left alone, so it never saves.
    let keys = gtk::EventControllerKey::new();
    {
        let window = window.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                window.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);

    form.update_link_options();
    form.refresh_preview();
    form.update_save(Duration::ZERO);
    window.present();
    form.title.grab_focus();
}
