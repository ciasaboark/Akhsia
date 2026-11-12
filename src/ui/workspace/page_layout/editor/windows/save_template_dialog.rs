//! The Save as Template window: a good-quality picture of the page on the left, and on the right
//! the title, description, author and what to do with linked images.
//!
//! Saving always writes a copy into the user's templates folder. The header is
//! `[Cancel]  Save as Template  [x] Reveal  [Save]`; the button reads Overwrite when a template
//! with the same title is already there. Enter does not save.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use relm4::gtk::{self, gdk, glib, prelude::*};

use crate::state::template::{
    MAX_DESCRIPTION_CHARS, MAX_TITLE_CHARS, TemplateExportOptions, TemplateExportSummary, build_template,
    clean_description, clean_title,
};
use crate::template_storage::{resolve_target, templates_dir, write_template};
use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::editor::page_sets::page_layout_from_page_sets;
use crate::ui::workspace::page_layout::renderer::cairo_draw::PageBitmapV1;
use crate::ui::workspace::page_layout::template_preview::{make_thumbnail, render_template_page};

/// How wide the picture is drawn, in pixels. It is shown smaller, so it stays sharp on a
/// high-resolution screen.
const PREVIEW_RENDER_WIDTH_PX: f64 = 800.0;
/// How wide the picture is shown, in pixels.
const PREVIEW_DISPLAY_WIDTH_PX: i32 = 380;

/// What the summary under the options says: one line for each thing that changes.
pub(crate) fn summary_lines(summary: &TemplateExportSummary) -> Vec<String> {
    let mut lines = Vec::new();
    if summary.tables_reset > 0 {
        lines.push(format!(
            "Query tables: {}. They keep their look and lose their query and columns.",
            summary.tables_reset
        ));
    }
    if summary.database_names_reset > 0 {
        lines.push(format!("Database names: {}. They lose their query.", summary.database_names_reset));
    }
    if summary.linked_images_kept > 0 {
        lines.push(format!("Linked images kept: {}.", summary.linked_images_kept));
    }
    if summary.linked_images_converted > 0 {
        lines.push(format!("Relative links made absolute: {}.", summary.linked_images_converted));
    }
    if summary.images_removed > 0 {
        lines.push(format!("Images removed: {}.", summary.images_removed));
    }
    if summary.embedded_images_kept > 0 {
        lines.push(format!("Embedded images kept: {}.", summary.embedded_images_kept));
    }
    if lines.is_empty() {
        lines.push(String::from("This page set has nothing that is tied to the report."));
    }
    lines
}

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
    convert_relative: gtk::CheckButton,
    reveal: gtk::CheckButton,
    save: gtk::Button,
    picture: gtk::Picture,
    summary: gtk::Label,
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
            convert_relative_paths: self.convert_relative.is_active(),
            report_file_path: self.source.report_file_path.clone(),
        }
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
                self.summary.set_text(&summary_lines(&summary).join("\n"));
            }
            Err(message) => {
                self.summary.set_text("");
                self.error.set_text(&message);
                self.error.set_visible(true);
            }
        }
    }

    /// Brings the Save button and the overwrite note in line with the title.
    fn update_save(&self) {
        let title = clean_title(self.title.text().as_str());
        self.error.set_visible(false);
        self.save.set_sensitive(!title.is_empty());
        let target = (!title.is_empty())
            .then(|| templates_dir().ok().map(|dir| resolve_target(&dir, &title)))
            .flatten();
        match target.as_ref().filter(|target| target.overwrites()) {
            Some(target) => {
                self.save.set_label("Overwrite");
                let existing = target.existing_title.clone().unwrap_or_default();
                self.overwrite_note
                    .set_text(&format!("A template titled \u{201c}{existing}\u{201d} already exists and will be replaced."));
                self.overwrite_note.set_visible(true);
            }
            None => {
                self.save.set_label("Save");
                self.overwrite_note.set_visible(false);
            }
        }
    }

    /// Builds the template, makes its thumbnail and writes it into the templates folder.
    fn write(&self) -> Result<PathBuf, String> {
        let source = &self.source;
        let (mut file, _) = build_template(
            &source.layout,
            &source.attachments,
            &source.page_id,
            self.title.text().as_str(),
            &clean_description(&self.description_text()),
            self.author_text().as_deref(),
            &self.options(),
            now_ms(),
            None,
        )?;
        file.thumbnail = Some(make_thumbnail(&file)?);
        write_template(&templates_dir()?, &file)
    }
}

/// Shows the Save as Template window for one page set, as the editor has it in memory (unsaved
/// edits included). `on_saved` runs with the path of the new template and whether Reveal was
/// checked, after the window has closed.
pub(crate) fn show_save_as_template_dialog(
    parent: Option<&gtk::Window>,
    page_set: PageSetSummary,
    on_saved: impl Fn(PathBuf, bool) + 'static,
) {
    let source = SourcePageSet {
        layout: page_layout_from_page_sets(std::slice::from_ref(&page_set)),
        attachments: page_set.attachments.borrow().clone(),
        page_id: page_set.page_id.clone(),
        report_file_path: page_set.report_file_path.clone(),
    };

    let window = gtk::Window::new();
    window.set_title(Some("Save as Template"));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_default_size(900, 620);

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
    let convert_relative = gtk::CheckButton::with_label("Convert relative paths to absolute");
    convert_relative.set_active(true);
    convert_relative.set_margin_start(24);
    convert_relative.set_tooltip_text(Some(
        "A link written relative to the report's folder would not work elsewhere. Off removes those images.",
    ));

    let summary = gtk::Label::new(None);
    summary.set_xalign(0.0);
    summary.set_wrap(true);
    summary.add_css_class("dim-label");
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

    let field = |text: &str| {
        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.add_css_class("heading");
        label
    };
    let options = gtk::Box::new(gtk::Orientation::Vertical, 8);
    options.set_size_request(380, -1);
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
    options.append(&summary);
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
        reveal,
        save,
        picture,
        summary,
        overwrite_note,
        error,
        source,
    });

    // --- Behaviour ---
    {
        let form_for_title = form.clone();
        form.title.connect_changed(move |_| form_for_title.update_save());
    }
    {
        let form_for_author = form.clone();
        form.include_author.connect_toggled(move |check| form_for_author.author.set_sensitive(check.is_active()));
    }
    {
        let form_for_links = form.clone();
        form.retain_links.connect_toggled(move |check| {
            form_for_links.convert_relative.set_sensitive(check.is_active());
            form_for_links.refresh_preview();
        });
    }
    {
        let form_for_convert = form.clone();
        form.convert_relative.connect_toggled(move |_| form_for_convert.refresh_preview());
    }
    {
        let (form_for_save, on_saved) = (form.clone(), Rc::new(on_saved));
        form.save.connect_clicked(move |_| match form_for_save.write() {
            Ok(path) => {
                let reveal = form_for_save.reveal.is_active();
                form_for_save.window.close();
                on_saved(path, reveal);
            }
            Err(message) => {
                form_for_save.error.set_text(&message);
                form_for_save.error.set_visible(true);
            }
        });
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

    form.refresh_preview();
    form.update_save();
    window.present();
    form.title.grab_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_says_what_changes_and_that_nothing_does() {
        let none = summary_lines(&TemplateExportSummary::default());
        assert_eq!(none, ["This page set has nothing that is tied to the report."]);

        let summary = TemplateExportSummary {
            tables_reset: 2,
            database_names_reset: 1,
            linked_images_kept: 1,
            linked_images_converted: 3,
            images_removed: 1,
            embedded_images_kept: 1,
            attachments_left_out: 4,
        };
        let text = summary_lines(&summary).join("\n");
        assert!(text.contains("Query tables: 2."));
        assert!(text.contains("Database names: 1."));
        assert!(text.contains("Relative links made absolute: 3."));
        assert!(text.contains("Images removed: 1."));
        assert!(text.contains("Embedded images kept: 1."));
    }
}
