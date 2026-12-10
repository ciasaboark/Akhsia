//! Page set templates (`.akt` files): what a template holds, how one page set of a report becomes a
//! template, and the checks a template must pass before it is trusted.
//!
//! A template has the same wrapper as a report, with the template flag set in its header. Its
//! payload is JSON: the template's own title, description and author, a page layout holding a single
//! page set, the images that page set uses, and a thumbnail. It holds nothing that belongs to the
//! report it came from: no report title, queries, prompts or connection. A widget that pointed at a
//! query stays, pointing at nothing.
//!
//! Nothing here needs GTK, so it can be tested on its own.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use super::report_layout::{
    ImageLinkPathKindV1, ImageLinkPathV1, ImageSourceV1, PageDefinitionV1, PageLayoutV1, PageObjectKindV1, PageObjectV1,
    ReportAttachmentKindV1, ReportAttachmentsV1, TextRunV1,
};

/// The version of the template payload.
pub(crate) const TEMPLATE_FORMAT_VERSION: u32 = 2;
/// The `kind` every template payload carries, as a second check beside the header flag.
pub(crate) const TEMPLATE_KIND: &str = "template";
/// The longest title, in characters.
pub(crate) const MAX_TITLE_CHARS: usize = 100;
/// The longest description, in characters.
pub(crate) const MAX_DESCRIPTION_CHARS: usize = 500;
/// The most widgets a template may hold. A real page set has a handful.
const MAX_OBJECTS: usize = 2_000;
/// The most image data a template may carry, as base64 text.
const MAX_ATTACHMENT_BASE64_BYTES: usize = 32 * 1024 * 1024;

/// The application that wrote a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct TemplateCreatedWith {
    pub(crate) app_name: String,
    pub(crate) app_version: String,
}

/// What a template says about itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct TemplateInfoV1 {
    /// The template's title, up to `MAX_TITLE_CHARS`. It decides which file is overwritten.
    pub(crate) title: String,
    /// A description, up to `MAX_DESCRIPTION_CHARS`. It may have several lines.
    #[serde(default)]
    pub(crate) description: String,
    /// Who made the template, when the author chose to include it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) author: Option<String>,
    /// When the template was first saved, in milliseconds since the Unix epoch.
    #[serde(default)]
    pub(crate) created_ms: u64,
    /// When the template was last saved, in milliseconds since the Unix epoch.
    #[serde(default)]
    pub(crate) updated_ms: u64,
}

/// A picture of the template, shown in the list of templates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct TemplateThumbnailV1 {
    pub(crate) mime_type: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) data_base64: String,
}

/// The payload of an `.akt` file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct AktFileV1 {
    pub(crate) format_version: u32,
    /// Always `"template"`. A report payload has no such field.
    pub(crate) kind: String,
    pub(crate) created_with: TemplateCreatedWith,
    pub(crate) template: TemplateInfoV1,
    /// A layout with exactly one page set.
    pub(crate) page_layout: PageLayoutV1,
    /// The images the page set's widgets use.
    #[serde(default, skip_serializing_if = "ReportAttachmentsV1::is_empty")]
    pub(crate) attachments: ReportAttachmentsV1,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) thumbnail: Option<TemplateThumbnailV1>,
}

/// The choices made when a page set is saved as a template.
#[derive(Clone, Debug)]
pub(crate) struct TemplateExportOptions {
    /// Whether the author is stored in the template.
    pub(crate) include_author: bool,
    /// Whether widgets that link to an image file keep the link.
    pub(crate) keep_linked_images: bool,
    /// For links kept: whether a link relative to the report's folder is made absolute (true) or
    /// removed (false). A link that cannot be made absolute is removed.
    pub(crate) convert_relative_paths: bool,
    /// Where the report is saved, which relative links are resolved against. None when the report
    /// has not been saved.
    pub(crate) report_file_path: Option<PathBuf>,
    /// Query UUID text and name pairs, so the list of changes can say which query was unlinked.
    pub(crate) query_names: Vec<(String, String)>,
}

impl Default for TemplateExportOptions {
    fn default() -> Self {
        Self {
            include_author: true,
            keep_linked_images: true,
            convert_relative_paths: true,
            report_file_path: None,
            query_names: Vec::new(),
        }
    }
}

/// One line of the list of what an export changes: the object, and what happened to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TemplateChange {
    pub(crate) object: String,
    pub(crate) change: String,
}

impl TemplateChange {
    fn new(object: impl Into<String>, change: impl Into<String>) -> Self {
        Self { object: object.into(), change: change.into() }
    }
}

/// The file name of a link or file path, or the whole text when it has no file name.
fn display_linked_file_name(path: &ImageLinkPathV1) -> String {
    let path = path.display_string();
    path.rsplit('/').find(|part| !part.is_empty()).unwrap_or(&path).to_owned()
}

/// Returns the final filename from an attachment's original filename string.
fn display_file_name(path: &str) -> String {
    path.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or(path).to_owned()
}

/// What turning a page set into a template did, for the export dialog to tell the user.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TemplateExportSummary {
    /// Query tables that lost their query and columns.
    pub(crate) tables_reset: usize,
    /// Database name widgets that lost their query.
    pub(crate) database_names_reset: usize,
    /// Linked images whose link was kept as it was.
    pub(crate) linked_images_kept: usize,
    /// Linked images whose relative link was made absolute.
    pub(crate) linked_images_converted: usize,
    /// Images that were removed from their widgets: links not kept, relative links not converted
    /// or not convertible, and embedded images whose data is missing.
    pub(crate) images_removed: usize,
    /// Embedded images that are kept.
    pub(crate) embedded_images_kept: usize,
    /// Attachments of the report that no widget in the page set uses, so they are left out.
    pub(crate) attachments_left_out: usize,
    /// Each thing the export changes in the page set, except what changes in every template (the
    /// report's title, description and so on). Objects in page order, then unused attachments.
    pub(crate) changes: Vec<TemplateChange>,
}

/// Removes control characters, which are never wanted in a title or description. Line breaks are
/// kept when `keep_lines` is set and turned into spaces otherwise.
fn without_control_characters(text: &str, keep_lines: bool) -> String {
    // A Windows line break is one break, not two.
    text.replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\n' | '\r' if keep_lines => Some('\n'),
            '\n' | '\r' | '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

/// Characters that take no room and cannot be seen, so a title with one looks like the title
/// without it: the zero-width space, the word joiner, the byte order mark, the soft hyphen, and the
/// marks that set the direction of text. The zero-width joiner and non-joiner are kept, because
/// they change how some scripts and emoji sequences are drawn.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}'
    )
}

/// A title as it is stored: control and invisible characters removed, every kind of space made a
/// plain space, composed (so "e" with a combining accent is the one character "é"), trimmed, at
/// most `MAX_TITLE_CHARS`. Case and the number of spaces are kept as typed: two titles are the same
/// only when they are the same text, and this makes the text of two titles that look the same
/// the same.
pub(crate) fn clean_title(title: &str) -> String {
    let plain: String = without_control_characters(title, false)
        .chars()
        .filter(|c| !is_invisible(*c))
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .nfc()
        .collect();
    plain.trim().chars().take(MAX_TITLE_CHARS).collect::<String>().trim_end().to_owned()
}

/// A description as it is stored: control characters removed, trimmed, at most
/// `MAX_DESCRIPTION_CHARS`. Line breaks are kept.
pub(crate) fn clean_description(description: &str) -> String {
    let cleaned = without_control_characters(description, true);
    cleaned.trim().chars().take(MAX_DESCRIPTION_CHARS).collect::<String>().trim_end().to_owned()
}

/// The path with `.` and `..` worked out by looking at the text alone, so it need not exist.
fn lexically_normalised(path: &Path) -> PathBuf {
    let mut normalised = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalised.pop() {
                    normalised.push(component.as_os_str());
                }
            }
            other => normalised.push(other.as_os_str()),
        }
    }
    normalised
}

/// The absolute path of a link written relative to the folder of the report, or None when it
/// cannot be worked out (the report has not been saved, or the result would not be absolute).
fn absolute_link_path(report_file_path: Option<&Path>, relative: &ImageLinkPathV1) -> Option<ImageLinkPathV1> {
    let folder = report_file_path?.parent()?;
    let relative = relative.to_path_buf().ok()?;
    let absolute = lexically_normalised(&folder.join(relative));
    absolute.is_absolute().then(|| ImageLinkPathV1::from_path(&absolute, ImageLinkPathKindV1::Absolute).ok()).flatten()
}

/// An image source with no image chosen, which draws as an empty frame.
fn unset_image_source() -> ImageSourceV1 {
    ImageSourceV1::Embedded { attachment_hash: String::new() }
}

/// Turns one page set of a report into a template.
///
/// `layout` and `attachments` are the report's, as the editor has them (unsaved edits included).
/// Everything of the report that is not part of the page set is left behind. Widgets that pointed
/// at a query lose the reference; query tables keep their look but lose their columns.
///
/// `created_ms` is the time of the first save when a template is being overwritten, otherwise None.
pub(crate) fn build_template(
    layout: &PageLayoutV1,
    attachments: &ReportAttachmentsV1,
    page_set_id: &str,
    title: &str,
    description: &str,
    author: Option<&str>,
    options: &TemplateExportOptions,
    now_ms: u64,
    created_ms: Option<u64>,
) -> Result<(AktFileV1, TemplateExportSummary), String> {
    let page_set = layout
        .page_definitions
        .iter()
        .find(|page| page.id == page_set_id)
        .ok_or_else(|| String::from("The page set to save as a template was not found."))?;
    let title = clean_title(title);
    if title.is_empty() {
        return Err(String::from("A template needs a title."));
    }

    let unlinked_from = |query_id: &str| {
        match options.query_names.iter().find(|(id, _)| id == query_id).map(|(_, name)| name.as_str()) {
            Some(name) if !name.is_empty() => format!("Unlinked from {name}"),
            _ => String::from("Unlinked from its query"),
        }
    };

    let mut summary = TemplateExportSummary::default();
    if let Some(query_id) = &page_set.query_id {
        summary.changes.push(TemplateChange::new("Page set", unlinked_from(query_id)));
    }
    let mut kept_hashes: Vec<String> = Vec::new();
    let mut objects: Vec<PageObjectV1> = Vec::new();

    for object in layout.objects.iter().filter(|object| object.page_id == page_set_id) {
        let mut object = object.clone();
        match &mut object.kind {
            PageObjectKindV1::QueryTable(frame) => {
                // A table that is already unlinked and has no columns has nothing taken from it.
                if !frame.query_id.is_empty() || !frame.table.columns.is_empty() {
                    summary
                        .changes
                        .push(TemplateChange::new("Query table", format!("{}, columns removed", unlinked_from(&frame.query_id))));
                    summary.tables_reset += 1;
                }
                frame.query_id = String::new();
                frame.table.columns = Vec::new();
            }
            PageObjectKindV1::Chart(chart) => {
                // A chart that is already unlinked and has no columns has nothing taken from it.
                if !chart.series.is_empty() {
                    summary.changes.push(TemplateChange::new("Chart", format!("{} series removed", chart.series.len())));
                }
                chart.series = Vec::new();
            }
            PageObjectKindV1::TextFrame(frame) => {
                for run in &mut frame.runs {
                    if let TextRunV1::DatabaseName { query_id, label } = run {
                        if !query_id.is_empty() || label.is_some() {
                            summary.changes.push(TemplateChange::new("Database name", unlinked_from(query_id)));
                            summary.database_names_reset += 1;
                        }
                        query_id.clear();
                        *label = None;
                    }
                }
            }
            PageObjectKindV1::ImageFrame(frame) => {
                // The deprecated asset id points into the report's own list of assets.
                frame.asset_id = None;
                match frame.source.clone() {
                    ImageSourceV1::Linked { path } => {
                        if path.is_empty() {
                            // No image was chosen; nothing to keep or remove.
                        } else if !options.keep_linked_images {
                            summary.changes.push(TemplateChange::new(display_linked_file_name(&path), "Removed"));
                            frame.source = unset_image_source();
                            summary.images_removed += 1;
                        } else if matches!(path, ImageLinkPathV1::Relative { .. }) {
                            match options
                                .convert_relative_paths
                                .then(|| absolute_link_path(options.report_file_path.as_deref(), &path))
                                .flatten()
                            {
                                Some(absolute) => {
                                    summary.changes.push(TemplateChange::new(
                                        display_linked_file_name(&path),
                                        format!("Changed to absolute path {}", absolute.display_string()),
                                    ));
                                    frame.source = ImageSourceV1::Linked { path: absolute };
                                    summary.linked_images_converted += 1;
                                }
                                None => {
                                    let reason = if options.convert_relative_paths {
                                        "Removed (the path could not be made absolute)"
                                    } else {
                                        "Removed"
                                    };
                                    summary.changes.push(TemplateChange::new(display_linked_file_name(&path), reason));
                                    frame.source = unset_image_source();
                                    summary.images_removed += 1;
                                }
                            }
                        } else {
                            summary.linked_images_kept += 1;
                        }
                    }
                    ImageSourceV1::Embedded { attachment_hash } => {
                        if attachment_hash.is_empty() {
                            // No image was chosen.
                        } else if attachments.attachments.contains_key(&attachment_hash) {
                            if !kept_hashes.contains(&attachment_hash) {
                                kept_hashes.push(attachment_hash);
                            }
                            summary.embedded_images_kept += 1;
                        } else {
                            summary
                                .changes
                                .push(TemplateChange::new("Embedded image", "Removed (the image data is missing)"));
                            frame.source = unset_image_source();
                            summary.images_removed += 1;
                        }
                    }
                }
            }
            PageObjectKindV1::CurrentDate(_) | PageObjectKindV1::Watermark(_) | PageObjectKindV1::Line(_) => {}
            // A widget this build does not understand cannot be checked or stripped, so it is left
            // out of the template; the validation below refuses any that remain.
            PageObjectKindV1::Unknown(unknown) => {
                let name = if unknown.type_name.is_empty() { "Unknown widget" } else { unknown.type_name.as_str() };
                summary.changes.push(TemplateChange::new(name, "Removed (not supported by this version)"));
                continue;
            }
        }
        objects.push(object);
    }

    // Only the images the page set's widgets use come along, and not the names of their files.
    let mut kept_attachments = ReportAttachmentsV1::default();
    for hash in &kept_hashes {
        if let Some(attachment) = attachments.attachments.get(hash) {
            let mut attachment = attachment.clone();
            attachment.original_filename = None;
            kept_attachments.attachments.insert(hash.clone(), attachment);
        }
    }
    let mut unused: Vec<TemplateChange> = attachments
        .attachments
        .iter()
        .filter(|(hash, _)| !kept_hashes.contains(hash))
        .map(|(_, attachment)| {
            let name = attachment.original_filename.as_deref().map(display_file_name).unwrap_or_else(|| {
                String::from(match attachment.kind {
                    ReportAttachmentKindV1::Image => "Embedded image",
                    ReportAttachmentKindV1::Font => "Embedded font",
                })
            });
            TemplateChange::new(name, "Removed (unused)")
        })
        .collect();
    unused.sort_by(|a, b| a.object.cmp(&b.object));
    summary.changes.extend(unused);
    summary.attachments_left_out = attachments.attachments.len().saturating_sub(kept_attachments.attachments.len());

    let mut definition: PageDefinitionV1 = page_set.clone();
    definition.query_id = None;
    // A template has a picture of its own; the report's picture of the page set is not part of it.
    definition.thumbnail = Default::default();
    let page_layout = PageLayoutV1 {
        layout_version: layout.layout_version,
        page_setup: layout.page_setup.clone(),
        page_definitions: vec![definition],
        objects,
        last_page_set_id: None,
    };

    let author = author
        .map(|name| clean_title(name))
        .filter(|name| options.include_author && !name.is_empty());
    let file = AktFileV1 {
        format_version: TEMPLATE_FORMAT_VERSION,
        kind: String::from(TEMPLATE_KIND),
        created_with: TemplateCreatedWith {
            app_name: String::from("Akhsia"),
            app_version: String::from(env!("CARGO_PKG_VERSION")),
        },
        template: TemplateInfoV1 {
            title,
            description: clean_description(description),
            author,
            created_ms: created_ms.unwrap_or(now_ms),
            updated_ms: now_ms,
        },
        page_layout,
        attachments: kept_attachments,
        thumbnail: None,
    };
    validate_template(&file)?;
    Ok((file, summary))
}

/// Checks a template before it is written or trusted. A template that comes from somewhere else
/// is untrusted input, so this does not rely on the exporter having stripped it properly: it
/// refuses anything that would tie the template to data or run a query.
pub(crate) fn validate_template(file: &AktFileV1) -> Result<(), String> {
    if file.kind != TEMPLATE_KIND {
        return Err(String::from("The file is not a template."));
    }
    if file.format_version == 0 || file.format_version > TEMPLATE_FORMAT_VERSION {
        return Err(format!(
            "The template was made with a newer version of Akhsia (template format {}).",
            file.format_version
        ));
    }
    let info = &file.template;
    if info.title.trim().is_empty() || info.title.chars().count() > MAX_TITLE_CHARS {
        return Err(format!("A template needs a title of 1 to {MAX_TITLE_CHARS} characters."));
    }
    if info.description.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(format!("The description is longer than {MAX_DESCRIPTION_CHARS} characters."));
    }
    if info.author.as_deref().is_some_and(|author| author.chars().count() > MAX_TITLE_CHARS) {
        return Err(String::from("The author name is too long."));
    }

    let layout = &file.page_layout;
    let [page_set] = layout.page_definitions.as_slice() else {
        return Err(String::from("A template holds exactly one page set."));
    };
    if page_set.query_id.is_some() {
        return Err(String::from("A template's page set must not be bound to a query."));
    }
    if layout.objects.len() > MAX_OBJECTS {
        return Err(String::from("The template has too many widgets."));
    }

    let mut referenced: Vec<&str> = Vec::new();
    for object in &layout.objects {
        if object.page_id != page_set.id {
            return Err(String::from("A widget in the template belongs to another page set."));
        }
        match &object.kind {
            PageObjectKindV1::QueryTable(frame) => {
                if !frame.query_id.is_empty() || !frame.table.columns.is_empty() {
                    return Err(String::from("A query table in a template must have no query and no columns."));
                }
            }
            PageObjectKindV1::Chart(chart) => {
                if !chart.series.is_empty() {
                    return Err(String::from("A chart in a template must have no series."));
                }
            }
            PageObjectKindV1::TextFrame(frame) => {
                let bound = frame.runs.iter().any(
                    |run| matches!(run, TextRunV1::DatabaseName { query_id, .. } if !query_id.is_empty()),
                );
                if bound {
                    return Err(String::from("A database name in a template must have no query."));
                }
            }
            PageObjectKindV1::ImageFrame(frame) => {
                if let ImageSourceV1::Embedded { attachment_hash } = &frame.source {
                    if !attachment_hash.is_empty() {
                        if !file.attachments.attachments.contains_key(attachment_hash) {
                            return Err(String::from("A widget uses an image that the template does not hold."));
                        }
                        referenced.push(attachment_hash);
                    }
                }
            }
            PageObjectKindV1::CurrentDate(_) | PageObjectKindV1::Watermark(_) | PageObjectKindV1::Line(_) => {}
            PageObjectKindV1::Unknown(_) => {
                return Err(String::from("The template holds a widget this version does not understand."));
            }
        }
    }
    let attachment_bytes: usize =
        file.attachments.attachments.values().map(|attachment| attachment.data_base64.len()).sum();
    if attachment_bytes > MAX_ATTACHMENT_BASE64_BYTES {
        return Err(String::from("The template's images are too large."));
    }
    if file.attachments.attachments.keys().any(|hash| !referenced.contains(&hash.as_str())) {
        return Err(String::from("The template holds an image that no widget uses."));
    }
    Ok(())
}

/// Writes the payload JSON of a template.
pub(crate) fn template_to_json(file: &AktFileV1) -> Result<String, String> {
    serde_json::to_string_pretty(file).map_err(|error| format!("Unable to write the template: {error}"))
}

/// Reads and checks the payload JSON of a template.
pub(crate) fn template_from_json(json: &str) -> Result<AktFileV1, String> {
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|error| format!("The template could not be read: {error}"))?;
    if value.get("kind").and_then(serde_json::Value::as_str) != Some(TEMPLATE_KIND) {
        return Err(String::from("The file is not a template."));
    }
    let file: AktFileV1 =
        serde_json::from_value(value).map_err(|error| format!("The template could not be read: {error}"))?;
    validate_template(&file)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::report_layout::{
        ImageFrameObjectV1, LengthV1, QueryTableColumnV1, QueryTableFrameObjectV1, QueryTableObjectV1,
        RectV1, ReportAttachmentKindV1, ReportAttachmentV1, TextFrameObjectV1,
    };

    fn bounds() -> RectV1 {
        RectV1::new(LengthV1::points(10.0), LengthV1::points(10.0), LengthV1::points(200.0), LengthV1::points(40.0))
    }

    fn object(id: &str, page: &str, kind: PageObjectKindV1) -> PageObjectV1 {
        PageObjectV1::new(id.to_string(), page.to_string(), bounds(), kind)
    }

    fn image(source: ImageSourceV1) -> PageObjectKindV1 {
        PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
            asset_id: Some(String::from("legacy")),
            source,
            background_color: None,
            opacity_percent: 100,
            fit_mode: Default::default(),
            render: Default::default(),
        })
    }

    fn attachment(hash: &str) -> ReportAttachmentV1 {
        ReportAttachmentV1 {
            source_hash: hash.to_string(),
            kind: ReportAttachmentKindV1::Image,
            mime_type: String::from("image/webp"),
            width: Some(4),
            height: Some(4),
            data_base64: String::from("AAAA"),
            original_filename: Some(String::from("C:/Users/jane/logo.png")),
            source_file_hash: None,
            added_ms: None,
        }
    }

    fn query_table() -> PageObjectKindV1 {
        let mut table = QueryTableObjectV1::new();
        table.columns.push(QueryTableColumnV1::field(
            String::from("c1"),
            String::from("customer_name"),
            String::from("Customer"),
        ));
        PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 { query_id: String::from("q-1"), table })
    }

    fn bound_database_name() -> PageObjectKindV1 {
        let mut frame = TextFrameObjectV1::database_name_widget();
        for run in &mut frame.runs {
            if let TextRunV1::DatabaseName { query_id, label } = run {
                *query_id = String::from("q-1");
                *label = Some(String::from("Warehouse [dbo]"));
            }
        }
        frame.runs.push(TextRunV1::Literal { value: String::from("Quarterly sales") });
        PageObjectKindV1::TextFrame(frame)
    }

    /// Two page sets; the first holds every kind of widget the stripping looks at.
    fn sample_layout() -> PageLayoutV1 {
        let mut layout = PageLayoutV1::default();
        let mut first = PageDefinitionV1::new_default(String::from("set-a"), String::from("Sales"));
        first.query_id = Some(String::from("q-1"));
        let second = PageDefinitionV1::new_default(String::from("set-b"), String::from("Other"));
        layout.page_definitions = vec![first, second];
        layout.last_page_set_id = Some(String::from("set-b"));
        layout.objects = vec![
            object("table", "set-a", query_table()),
            object("db", "set-a", bound_database_name()),
            object("other", "set-b", query_table()),
        ];
        layout
    }

    fn build(layout: &PageLayoutV1, attachments: &ReportAttachmentsV1, options: &TemplateExportOptions) -> (AktFileV1, TemplateExportSummary) {
        build_template(layout, attachments, "set-a", "Sales", "A description", Some("Jane Doe"), options, 2_000, None)
            .expect("the template is built")
    }

    #[test]
    fn a_template_holds_only_the_chosen_page_set() {
        let (file, _) = build(&sample_layout(), &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        assert_eq!(file.page_layout.page_definitions.len(), 1);
        assert_eq!(file.page_layout.page_definitions[0].id, "set-a");
        assert!(file.page_layout.objects.iter().all(|object| object.page_id == "set-a"));
        assert_eq!(file.page_layout.objects.len(), 2);
        assert_eq!(file.page_layout.last_page_set_id, None);
    }

    #[test]
    fn widgets_lose_their_queries_and_the_page_set_its_binding() {
        let (file, summary) = build(&sample_layout(), &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        assert_eq!(file.page_layout.page_definitions[0].query_id, None);
        for object in &file.page_layout.objects {
            match &object.kind {
                PageObjectKindV1::QueryTable(frame) => {
                    assert!(frame.query_id.is_empty() && frame.table.columns.is_empty());
                }
                PageObjectKindV1::TextFrame(frame) => {
                    assert!(frame.runs.iter().any(|run| matches!(
                        run,
                        TextRunV1::DatabaseName { query_id, label } if query_id.is_empty() && label.is_none()
                    )));
                    // The typed text stays.
                    assert!(frame.runs.iter().any(
                        |run| matches!(run, TextRunV1::Literal { value } if value == "Quarterly sales")
                    ));
                }
                _ => unreachable!(),
            }
        }
        assert_eq!((summary.tables_reset, summary.database_names_reset), (1, 1));
        // The JSON holds no trace of the query's columns either.
        let json = template_to_json(&file).unwrap();
        assert!(!json.contains("customer_name") && !json.contains("Warehouse"));
    }

    /// A template that already has no queries has nothing taken from it when it is saved again,
    /// so the list of changes stays empty.
    #[test]
    fn saving_a_template_that_has_no_queries_lists_no_unlinking() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(String::from("set-a"), String::from("Sales"))];
        let unbound_table = PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
            query_id: String::new(),
            table: QueryTableObjectV1::new(),
        });
        layout.objects = vec![
            object("table", "set-a", unbound_table),
            object("db", "set-a", PageObjectKindV1::TextFrame(TextFrameObjectV1::database_name_widget())),
        ];
        let (_, summary) = build(&layout, &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        assert!(summary.changes.is_empty(), "{:?}", summary.changes);
        assert_eq!((summary.tables_reset, summary.database_names_reset), (0, 0));
    }

    #[test]
    fn a_chart_in_a_template_keeps_its_type_and_look_but_not_its_series() {
        use crate::state::{ChartObjectV1, ChartSeriesV1, ChartTypeV1, QueryColumnSourceV1, ROLE_CATEGORIES};
        let mut layout = PageLayoutV1 { page_definitions: vec![PageDefinitionV1::new_default(String::from("set-a"), String::from("Sales"))], ..PageLayoutV1::default() };
        let mut series = ChartSeriesV1 {
            id: "series-1".to_string(),
            query_id: "6f9619ff-8b86-d011-b42d-00cf4fc964ff".to_string(),
            ..Default::default()
        };
        series.set_column(ROLE_CATEGORIES, Some(QueryColumnSourceV1::Field { source_id: None, name: "Month".to_string() }));
        let chart = ChartObjectV1 {
            chart_type: Some(ChartTypeV1::Line),
            series: vec![series],
            style: std::collections::BTreeMap::from([("series.smooth".to_string(), serde_json::json!(true))]),
            ..Default::default()
        };
        layout.objects = vec![object("chart", "set-a", PageObjectKindV1::Chart(chart))];
        let (file, summary) = build(&layout, &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        let PageObjectKindV1::Chart(saved) = &file.page_layout.objects[0].kind else { panic!("the chart stays") };
        assert_eq!(saved.chart_type, Some(ChartTypeV1::Line), "the type stays");
        assert!(saved.series.is_empty(), "the series go");
        assert_eq!(saved.style["series.smooth"], serde_json::json!(true), "the look stays");
        assert!(summary.changes.iter().any(|change| change.object == "Chart"), "{:?}", summary.changes);
        let json = template_to_json(&file).unwrap();
        assert!(!json.contains("Month") && !json.contains("6f9619ff"));
    }

    #[test]
    fn the_author_is_only_included_when_asked() {
        let layout = sample_layout();
        let attachments = ReportAttachmentsV1::default();
        let (with_author, _) = build(&layout, &attachments, &TemplateExportOptions::default());
        assert_eq!(with_author.template.author.as_deref(), Some("Jane Doe"));
        let options = TemplateExportOptions { include_author: false, ..Default::default() };
        let (without, _) = build(&layout, &attachments, &options);
        assert_eq!(without.template.author, None);
        assert!(!template_to_json(&without).unwrap().contains("Jane"));
    }

    #[test]
    #[cfg(unix)]
    fn the_list_of_changes_names_each_object_and_skips_what_every_template_changes() {
        let mut layout = layout_with_image(ImageSourceV1::Linked {
            path: ImageLinkPathV1::Relative { components: vec!["..".into(), "images".into(), "logo.png".into()] },
        });
        layout.objects.push(object("kept", "set-a", image(ImageSourceV1::Linked {
            path: ImageLinkPathV1::Absolute {
                root: super::super::report_layout::ImagePathRootV1::Posix,
                components: vec!["shared".into(), "brand.png".into()],
            },
        })));
        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(String::from("spare"), attachment("spare"));
        let options = TemplateExportOptions {
            report_file_path: Some(PathBuf::from("/reports/q/sales.akh")),
            query_names: vec![(String::from("q-1"), String::from("Orders"))],
            ..Default::default()
        };
        let (_, summary) = build(&layout, &attachments, &options);
        let rows: Vec<(&str, &str)> =
            summary.changes.iter().map(|c| (c.object.as_str(), c.change.as_str())).collect();
        assert_eq!(
            rows,
            [
                ("Page set", "Unlinked from Orders"),
                ("Query table", "Unlinked from Orders, columns removed"),
                ("Database name", "Unlinked from Orders"),
                ("logo.png", "Changed to absolute path /reports/images/logo.png"),
                ("logo.png", "Removed (unused)"),
            ]
        );

        let strip = TemplateExportOptions { convert_relative_paths: false, ..options };
        let (_, summary) = build(&layout, &attachments, &strip);
        assert!(summary.changes.iter().any(|c| c.object == "logo.png" && c.change == "Removed"));
    }

    fn layout_with_image(source: ImageSourceV1) -> PageLayoutV1 {
        let mut layout = sample_layout();
        layout.objects.push(object("img", "set-a", image(source)));
        layout
    }

    fn image_source(file: &AktFileV1) -> ImageSourceV1 {
        file.page_layout
            .objects
            .iter()
            .find_map(|object| match &object.kind {
                PageObjectKindV1::ImageFrame(frame) => Some(frame.source.clone()),
                _ => None,
            })
            .expect("an image widget")
    }

    fn linked(path: &str, path_kind: ImageLinkPathKindV1) -> ImageSourceV1 {
        ImageSourceV1::Linked {
            path: ImageLinkPathV1::from_path(Path::new(path), path_kind)
                .expect("fixture path should match the requested root type"),
        }
    }

    #[test]
    #[cfg(unix)]
    fn linked_images_follow_the_options() {
        let attachments = ReportAttachmentsV1::default();
        let absolute = layout_with_image(linked("/shared/logo.png", ImageLinkPathKindV1::Absolute));
        let (file, summary) = build(&absolute, &attachments, &TemplateExportOptions::default());
        assert_eq!(image_source(&file), linked("/shared/logo.png", ImageLinkPathKindV1::Absolute));
        assert_eq!(summary.linked_images_kept, 1);

        // Not keeping links removes them, relative or not.
        let options = TemplateExportOptions { keep_linked_images: false, ..Default::default() };
        let (file, summary) = build(&absolute, &attachments, &options);
        assert!(image_source(&file).is_unset());
        assert_eq!(summary.images_removed, 1);
    }

    #[test]
    #[cfg(unix)]
    fn relative_links_are_made_absolute_or_removed() {
        let attachments = ReportAttachmentsV1::default();
        let relative = layout_with_image(linked("../images/./logo.png", ImageLinkPathKindV1::Relative));
        let saved = Some(PathBuf::from("/home/jane/reports/quarterly.akh"));

        let options = TemplateExportOptions { report_file_path: saved.clone(), ..Default::default() };
        let (file, summary) = build(&relative, &attachments, &options);
        assert_eq!(image_source(&file), linked("/home/jane/images/logo.png", ImageLinkPathKindV1::Absolute));
        assert_eq!(summary.linked_images_converted, 1);

        let options = TemplateExportOptions {
            report_file_path: saved,
            convert_relative_paths: false,
            ..Default::default()
        };
        let (file, summary) = build(&relative, &attachments, &options);
        assert!(image_source(&file).is_unset(), "a relative link that is not converted is removed");
        assert_eq!(summary.images_removed, 1);

        // A report that was never saved has no folder to resolve against.
        let (file, _) = build(&relative, &attachments, &TemplateExportOptions::default());
        assert!(image_source(&file).is_unset());
    }

    #[test]
    fn only_embedded_images_that_a_widget_uses_come_along() {
        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(String::from("used"), attachment("used"));
        attachments.attachments.insert(String::from("unused"), attachment("unused"));
        let layout = layout_with_image(ImageSourceV1::Embedded { attachment_hash: String::from("used") });
        let (file, summary) = build(&layout, &attachments, &TemplateExportOptions::default());
        assert_eq!(file.attachments.attachments.len(), 1);
        let kept = &file.attachments.attachments["used"];
        assert_eq!(kept.original_filename, None, "the name of the file on disk is left behind");
        assert_eq!((summary.embedded_images_kept, summary.attachments_left_out), (1, 1));
        assert!(!template_to_json(&file).unwrap().contains("jane"));

        // An image whose data is missing is removed from its widget.
        let missing = layout_with_image(ImageSourceV1::Embedded { attachment_hash: String::from("gone") });
        let (file, summary) = build(&missing, &attachments, &TemplateExportOptions::default());
        assert!(image_source(&file).is_unset());
        assert_eq!(summary.images_removed, 1);
    }

    #[test]
    fn titles_and_descriptions_are_cleaned_and_capped() {
        assert_eq!(clean_title("  Sales\u{7}\treport \n"), "Sales report");
        assert_eq!(clean_title(&"x".repeat(150)).chars().count(), MAX_TITLE_CHARS);
    }

    /// Titles that look the same are the same text; titles that look different stay different.
    #[test]
    fn a_title_that_looks_like_another_is_the_same_text() {
        // "e" with a combining accent is the one character "é".
        assert_eq!(clean_title("Cafe\u{301}"), "Caf\u{e9}");
        // Every kind of space is a plain space, and the number of them is kept.
        assert_eq!(clean_title("Sales\u{a0}report"), "Sales report");
        assert_eq!(clean_title("Sales\u{2003}\u{3000}report"), "Sales  report");
        assert_eq!(clean_title("\u{a0}Sales report\u{2009}"), "Sales report", "and the ends are trimmed");
        // Invisible characters are gone.
        assert_eq!(clean_title("Sa\u{200b}les\u{feff} rep\u{ad}ort\u{202e}"), "Sales report");
        // Case is kept, so these stay three titles.
        assert_eq!(clean_title("template 1"), "template 1");
        assert_ne!(clean_title("Template 1"), clean_title("TemPlate 1"));
        // The joiners that change how emoji and some scripts are drawn are kept.
        assert_eq!(clean_title("\u{1f468}\u{200d}\u{1f469}"), "\u{1f468}\u{200d}\u{1f469}");
        // The limit counts the composed text.
        assert_eq!(clean_title(&"e\u{301}".repeat(MAX_TITLE_CHARS + 5)).chars().count(), MAX_TITLE_CHARS);
        assert_eq!(clean_description("Line one\r\nLine two\u{0}"), "Line one\nLine two");
        assert_eq!(clean_description(&"y".repeat(900)).chars().count(), MAX_DESCRIPTION_CHARS);
        let result = build_template(
            &sample_layout(),
            &ReportAttachmentsV1::default(),
            "set-a",
            "   \u{7} ",
            "",
            None,
            &TemplateExportOptions::default(),
            1,
            None,
        );
        assert!(result.is_err(), "a template needs a title");
    }

    #[test]
    fn dates_are_kept_when_a_template_is_overwritten() {
        let (file, _) = build_template(
            &sample_layout(),
            &ReportAttachmentsV1::default(),
            "set-a",
            "Sales",
            "",
            None,
            &TemplateExportOptions::default(),
            9_000,
            Some(1_000),
        )
        .unwrap();
        assert_eq!((file.template.created_ms, file.template.updated_ms), (1_000, 9_000));
    }

    #[test]
    fn a_template_that_still_holds_report_data_is_refused() {
        let (good, _) = build(&sample_layout(), &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        assert!(validate_template(&good).is_ok());

        let mut bound_table = good.clone();
        bound_table.page_layout.objects[0].kind = query_table();
        assert!(validate_template(&bound_table).is_err(), "a table with a query and columns");

        let mut bound_name = good.clone();
        bound_name.page_layout.objects[1].kind = bound_database_name();
        assert!(validate_template(&bound_name).is_err(), "a database name with a query");

        let mut bound_set = good.clone();
        bound_set.page_layout.page_definitions[0].query_id = Some(String::from("q-1"));
        assert!(validate_template(&bound_set).is_err(), "a page set bound to a query");

        let mut two_sets = good.clone();
        two_sets.page_layout.page_definitions.push(PageDefinitionV1::new_default(String::from("x"), String::from("X")));
        assert!(validate_template(&two_sets).is_err(), "more than one page set");

        let mut stray = good.clone();
        stray.page_layout.objects[0].page_id = String::from("elsewhere");
        assert!(validate_template(&stray).is_err(), "a widget of another page set");

        let mut orphan = good.clone();
        orphan.attachments.attachments.insert(String::from("a"), attachment("a"));
        assert!(validate_template(&orphan).is_err(), "an image no widget uses");

        let mut missing = good.clone();
        missing.page_layout.objects.push(object("i", "set-a", image(ImageSourceV1::Embedded {
            attachment_hash: String::from("nope"),
        })));
        assert!(validate_template(&missing).is_err(), "an image that is not there");

        let mut wrong_kind = good.clone();
        wrong_kind.kind = String::from("report");
        assert!(validate_template(&wrong_kind).is_err());

        let mut newer = good.clone();
        newer.format_version = TEMPLATE_FORMAT_VERSION + 1;
        assert!(validate_template(&newer).is_err(), "a newer format");

        let mut long_title = good;
        long_title.template.title = "t".repeat(MAX_TITLE_CHARS + 1);
        assert!(validate_template(&long_title).is_err());
    }

    #[test]
    fn a_template_round_trips_through_json_and_a_report_is_not_a_template() {
        let (file, _) = build(&sample_layout(), &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        let json = template_to_json(&file).unwrap();
        assert_eq!(template_from_json(&json).unwrap(), file);
        assert!(json.contains("\"kind\": \"template\""));

        let report = r#"{"format_version": 7, "report": {"title": "Sales"}}"#;
        assert!(template_from_json(report).is_err());
        assert!(template_from_json("not json").is_err());
    }

    #[test]
    fn a_widget_this_build_does_not_know_is_left_out_of_a_template_and_listed_as_removed() {
        let mut layout = sample_layout();
        layout.objects.push(object(
            "chart",
            "set-a",
            PageObjectKindV1::Unknown(crate::state::UnknownWidgetV1 {
                type_name: "bar_chart".to_string(),
                config: Some(serde_json::json!({ "version": 1, "query": "secret" })),
            }),
        ));
        let (file, summary) = build(&layout, &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        assert!(file.page_layout.objects.iter().all(|object| !object.kind.is_unknown()));
        assert!(!template_to_json(&file).unwrap().contains("secret"));
        assert!(summary
            .changes
            .iter()
            .any(|change| change.object == "bar_chart" && change.change.starts_with("Removed")));
    }

    #[test]
    fn a_template_that_holds_an_unknown_widget_is_refused_on_load() {
        let (mut file, _) = build(&sample_layout(), &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        file.page_layout.objects.push(object(
            "chart",
            "set-a",
            PageObjectKindV1::Unknown(crate::state::UnknownWidgetV1 { type_name: "bar_chart".to_string(), config: None }),
        ));
        assert!(validate_template(&file).unwrap_err().contains("does not understand"));
    }

    #[test]
    fn widgets_in_a_template_are_saved_as_a_type_and_a_config() {
        let (file, _) = build(&sample_layout(), &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        let json: serde_json::Value = serde_json::from_str(&template_to_json(&file).unwrap()).unwrap();
        assert_eq!(json["format_version"], 2);
        let objects = json["page_layout"]["objects"].as_array().unwrap();
        assert!(objects.iter().all(|o| o["type"].is_string() && o["config"]["version"] == 1 && o.get("kind").is_none()));
        let again = template_from_json(&template_to_json(&file).unwrap()).unwrap();
        assert_eq!(again.page_layout.objects, file.page_layout.objects);
    }

    #[test]
    fn a_first_format_template_still_loads_with_its_widgets_reset() {
        let (file, _) = build(&sample_layout(), &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        let mut json: serde_json::Value = serde_json::from_str(&template_to_json(&file).unwrap()).unwrap();
        json["format_version"] = serde_json::json!(1);
        for object in json["page_layout"]["objects"].as_array_mut().unwrap() {
            let kind = object["type"].clone();
            let map = object.as_object_mut().unwrap();
            map.remove("type");
            map.remove("config");
            map.insert("kind".to_string(), kind);
            map.insert("table".to_string(), serde_json::json!({ "columns": ["legacy_column_name"] }));
        }
        let loaded = template_from_json(&json.to_string()).expect("a version 1 template loads");
        assert_eq!(loaded.page_layout.objects.len(), 2);
        assert!(loaded.page_layout.objects.iter().all(|o| !o.load_info.has_warnings()), "the reset is silent");
        assert!(!template_to_json(&loaded).unwrap().contains("legacy_column_name"));
    }

    #[test]
    fn a_template_from_a_newer_format_is_refused_with_a_message() {
        let (file, _) = build(&sample_layout(), &ReportAttachmentsV1::default(), &TemplateExportOptions::default());
        let mut json: serde_json::Value = serde_json::from_str(&template_to_json(&file).unwrap()).unwrap();
        json["format_version"] = serde_json::json!(TEMPLATE_FORMAT_VERSION + 1);
        let error = template_from_json(&json.to_string()).unwrap_err();
        assert!(error.contains("newer version"), "{error}");
    }
}
