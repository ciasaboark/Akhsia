//! Template files: where they are kept, how one is written and read, and the names and small
//! pictures that go into the catalog.
//!
//! A template is the file `<id>.akt` in the `templates/` folder of the application data, where `id`
//! is the template's UUID (see `application_database::templates` for the catalog of them). The
//! name of a file never depends on the title, so a title can change, and two templates can never
//! compete for a file.

use std::path::{Path, PathBuf};

use unicode_normalization::UnicodeNormalization;

use crate::akh_wrapper::{AKH_FLAG_TEMPLATE, RecoveryConfigV1, read_unversioned_akh, write_v1_akh_with_flags};
use crate::application_database::templates::TemplateRecord;
use crate::state::PaperSizeV1;
use crate::state::template::{
    AktFileV1, TemplateThumbnailV1, template_from_json, template_to_json, validate_template,
};

/// The extension of a template file.
pub(crate) const TEMPLATE_EXTENSION: &str = "akt";

/// The size of the picture kept in the catalog: it fits in a square of this many pixels.
const CATALOG_THUMBNAIL_PX: u32 = 96;
/// The quality of that picture, 1 to 100. It is small and only there to show something at once.
const CATALOG_THUMBNAIL_QUALITY: u8 = 45;

/// The folder the template files are kept in: `templates/` in the application data.
pub(crate) fn templates_dir() -> Result<PathBuf, String> {
    crate::application_database::ApplicationDatabase::data_directory().map(|folder| folder.join("templates"))
}

/// The key a title is compared by in the catalog: the BLAKE3 hash of its text. Titles are the same
/// only when they are the same text, so "template 1", "Template 1" and "TemPlate 1" are three
/// templates. The text is composed first (see `clean_title`, which titles have been through), so
/// "é" written as "e" with a combining accent has the key of the one character "é".
pub(crate) fn title_key(title: &str) -> String {
    let composed: String = title.nfc().collect();
    blake3::hash(composed.as_bytes()).to_hex().to_string()
}

/// The file of the template `id` in `dir`.
pub(crate) fn template_file_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.{TEMPLATE_EXTENSION}"))
}

/// The id a template file is named for: the UUID before `.akt`. Other names are not templates of
/// the catalog.
pub(crate) fn template_id_of(path: &Path) -> Option<String> {
    if !path.extension().is_some_and(|extension| extension == TEMPLATE_EXTENSION) {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    let uuid = uuid::Uuid::parse_str(stem).ok()?;
    // Only the canonical spelling names a file of ours.
    (uuid.to_string() == stem).then(|| stem.to_owned())
}

/// A template file written beside its place and not yet put there.
///
/// Saving writes the file first, records it in the catalog, and only then puts it in place, so a
/// save the catalog refuses changes nothing.
#[derive(Debug)]
pub(crate) struct StagedTemplate {
    temporary: PathBuf,
    target: PathBuf,
    /// `BLAKE3:<hex>` of the file.
    pub(crate) hash: String,
}

impl StagedTemplate {
    /// Puts the file in its place, over the one that was there.
    pub(crate) fn commit(self) -> Result<(), String> {
        std::fs::rename(&self.temporary, &self.target).map_err(|error| {
            let _ = std::fs::remove_file(&self.temporary);
            format!("The template could not be saved ({}): {error}", self.target.display())
        })
    }

    /// Throws the written file away.
    pub(crate) fn discard(self) {
        let _ = std::fs::remove_file(&self.temporary);
    }
}

/// Writes a template beside `target`, to be put in place with [`StagedTemplate::commit`].
pub(crate) fn stage_template(target: &Path, file: &AktFileV1) -> Result<StagedTemplate, String> {
    validate_template(file)?;
    let dir = target.parent().ok_or_else(|| String::from("The template has no folder."))?;
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("The templates folder could not be created ({}): {error}", dir.display()))?;
    let json = template_to_json(file)?;
    let name = target.file_name().and_then(|name| name.to_str()).unwrap_or("template.akt");
    let temporary = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let written = write_v1_akh_with_flags(&temporary, json.as_bytes(), RecoveryConfigV1::default(), AKH_FLAG_TEMPLATE)
        .map_err(|error| match error {
            crate::akh_wrapper::WrapperError::Io => format!(
                "The template could not be saved. Check that the folder ({}) is writable and the disk has free space.",
                dir.display()
            ),
            other => format!("The template could not be written ({}): {other:?}", dir.display()),
        })
        .and_then(|()| file_hash(&temporary));
    match written {
        Ok(hash) => Ok(StagedTemplate { temporary, target: target.to_path_buf(), hash }),
        Err(error) => {
            let _ = std::fs::remove_file(&temporary);
            Err(error)
        }
    }
}

/// `BLAKE3:<hex>` of the bytes of a file.
pub(crate) fn file_hash(path: &Path) -> Result<String, String> {
    let mut hasher = blake3::Hasher::new();
    let mut file = std::fs::File::open(path).map_err(|error| format!("The template could not be read: {error}"))?;
    hasher.update_reader(&mut file).map_err(|error| format!("The template could not be read: {error}"))?;
    Ok(format!("BLAKE3:{}", hasher.finalize().to_hex()))
}

/// Reads a template file. The header flag must say it is a template; a report is refused. The
/// error text is for the person using the app and does not repeat the path.
pub(crate) fn read_template(path: &Path) -> Result<AktFileV1, String> {
    use crate::akh_wrapper::WrapperError;
    let wrapped = read_unversioned_akh(path).map_err(|error| match error {
        WrapperError::NotWrapped => String::from("This is not an Akhsia file."),
        WrapperError::Io => String::from("The file could not be opened."),
        other => format!("The file is damaged ({other:?})."),
    })?;
    if wrapped.flags & AKH_FLAG_TEMPLATE == 0 {
        return Err(String::from("This is a report, not a template."));
    }
    let json = std::str::from_utf8(&wrapped.payload)
        .map_err(|_| String::from("The template's contents are not valid text."))?;
    template_from_json(json)
}

/// The page size of a template for the catalog: the name of the paper size ("Letter", "A4", ...
/// or "Custom") and the orientation, which a custom size does not have.
pub(crate) fn page_description(file: &AktFileV1) -> (String, Option<String>) {
    let layout = &file.page_layout;
    let setup = layout
        .page_definitions
        .first()
        .and_then(|definition| definition.setup.as_ref())
        .unwrap_or(&layout.page_setup);
    match &setup.paper_size {
        PaperSizeV1::Custom { .. } => (String::from("Custom"), None),
        size => {
            let orientation = match setup.orientation {
                crate::state::PageOrientationV1::Portrait => "portrait",
                crate::state::PageOrientationV1::Landscape => "landscape",
            };
            (size.label(), Some(orientation.to_owned()))
        }
    }
}

/// The small lossy picture the catalog keeps, made from the thumbnail in the file.
pub(crate) fn catalog_thumbnail(file: &AktFileV1) -> Option<Vec<u8>> {
    let thumbnail = file.thumbnail.as_ref()?;
    let bytes = relm4::gtk::glib::base64_decode(&thumbnail.data_base64);
    let decoded = crate::image_support::decode_image_bytes(&bytes, &thumbnail.mime_type, None).ok()?;
    let image = image::RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba)?;
    let small = image::DynamicImage::ImageRgba8(image)
        .resize(CATALOG_THUMBNAIL_PX, CATALOG_THUMBNAIL_PX, image::imageops::FilterType::Triangle)
        .to_rgba8();
    crate::image_support::encode_webp(small.as_raw(), small.width(), small.height(), Some(CATALOG_THUMBNAIL_QUALITY)).ok()
}

/// What the list of templates shows about one template.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TemplateSummary {
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) author: Option<String>,
    pub(crate) created_ms: u64,
    pub(crate) updated_ms: u64,
    /// The name of the page size: "Letter", "A4", ... or "Custom".
    pub(crate) page_size: String,
    /// `portrait` or `landscape`; none for a custom size.
    pub(crate) orientation: Option<String>,
    /// The small picture of the catalog, until the larger one is read from the file.
    pub(crate) thumbnail: Option<TemplateThumbnailV1>,
}

impl TemplateSummary {
    /// What the catalog says about a template.
    pub(crate) fn of(record: &TemplateRecord) -> Self {
        Self {
            title: record.title.clone(),
            description: record.description.clone(),
            author: record.author.clone(),
            created_ms: u64::try_from(record.created_at).unwrap_or(0).saturating_mul(1000),
            updated_ms: u64::try_from(record.updated_at).unwrap_or(0).saturating_mul(1000),
            page_size: record.page_size.clone(),
            orientation: record.orientation.clone(),
            thumbnail: record.thumbnail.as_deref().map(|bytes| TemplateThumbnailV1 {
                mime_type: String::from(crate::image_support::WEBP_MIME_TYPE),
                width: CATALOG_THUMBNAIL_PX,
                height: CATALOG_THUMBNAIL_PX,
                data_base64: relm4::gtk::glib::base64_encode(bytes).to_string(),
            }),
        }
    }

    /// The paper size and orientation as one line: "Letter, portrait", or just "Custom".
    pub(crate) fn paper_line(&self) -> String {
        match &self.orientation {
            Some(orientation) => format!("{}, {orientation}", self.page_size),
            None => self.page_size.clone(),
        }
    }
}

/// One template of the list: where its file is, and what the catalog says about it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TemplateEntry {
    pub(crate) id: String,
    pub(crate) path: PathBuf,
    pub(crate) summary: Result<TemplateSummary, String>,
}

/// The title of a copy of a template titled `title`, which is not exactly the title of any of
/// `taken`: the title with " (Copy 1)", or the lowest number that is free. Copying a copy counts from the
/// original's title, so copies do not pile up suffixes. The result fits the longest title.
pub(crate) fn copy_title(title: &str, taken: &[String]) -> String {
    use crate::state::template::MAX_TITLE_CHARS;
    let title = title.trim();
    // "X (Copy 3)" is a copy of "X".
    let base = title
        .strip_suffix(')')
        .and_then(|without| without.rsplit_once(" (Copy "))
        .filter(|(_, number)| !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit()))
        .map_or(title, |(base, _)| base);
    (1..)
        .map(|number| {
            let suffix = format!(" (Copy {number})");
            let room = MAX_TITLE_CHARS.saturating_sub(suffix.chars().count());
            let shortened: String = base.chars().take(room).collect();
            format!("{}{suffix}", shortened.trim_end())
        })
        .find(|candidate| !taken.contains(candidate))
        .expect("an unused number exists")
}

/// The name of a page size given in points, for the cards of the standard templates: a standard
/// paper size ("Letter", "A4") when it matches one, whichever way round the page is, otherwise the
/// size in inches.
pub(crate) fn page_size_name(points: (f64, f64)) -> String {
    let (short, long) = if points.0 <= points.1 { points } else { (points.1, points.0) };
    let standard = [
        PaperSizeV1::Letter,
        PaperSizeV1::Legal,
        PaperSizeV1::Tabloid,
        PaperSizeV1::Executive,
        PaperSizeV1::Statement,
        PaperSizeV1::A3,
        PaperSizeV1::A4,
        PaperSizeV1::A5,
        PaperSizeV1::A6,
        PaperSizeV1::B4,
        PaperSizeV1::B5,
    ];
    for size in standard {
        if let Some((width, height)) = size.points() {
            if (short - width).abs() < 1.0 && (long - height).abs() < 1.0 {
                return size.label();
            }
        }
    }
    let inches = |value: f64| {
        let text = format!("{:.2}", value / 72.0);
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    format!("{} \u{d7} {} in", inches(short), inches(long))
}

/// What a template is called until its maker names it.
pub(crate) const UNTITLED_TITLE: &str = "Untitled Template";

/// The title for a template that was just created: "Untitled Template", or with " (1)", " (2)" and
/// so on, the lowest number that is not exactly the title of any of `taken`.
pub(crate) fn untitled_title(taken: &[String]) -> String {
    std::iter::once(UNTITLED_TITLE.to_owned())
        .chain((1..).map(|number| format!("{UNTITLED_TITLE} ({number})")))
        .find(|candidate| !taken.contains(candidate))
        .expect("an unused number exists")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::state::template::{TEMPLATE_FORMAT_VERSION, TEMPLATE_KIND, TemplateCreatedWith, TemplateInfoV1};
    use crate::state::{LengthV1, PageDefinitionV1, PageLayoutV1};

    pub(crate) fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("akhsia-templates-{name}-{}", uuid::Uuid::new_v4()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    pub(crate) fn template(title: &str, created_ms: u64, updated_ms: u64) -> AktFileV1 {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(String::from("set"), String::from("Set"))];
        AktFileV1 {
            format_version: TEMPLATE_FORMAT_VERSION,
            kind: String::from(TEMPLATE_KIND),
            created_with: TemplateCreatedWith { app_name: String::from("Akhsia"), app_version: String::from("test") },
            template: TemplateInfoV1 {
                title: title.to_string(),
                description: String::from("A description"),
                author: None,
                created_ms,
                updated_ms,
            },
            page_layout: layout,
            attachments: Default::default(),
            thumbnail: None,
        }
    }

    #[test]
    fn a_new_template_is_untitled_with_the_lowest_free_number() {
        assert_eq!(untitled_title(&[]), "Untitled Template");
        let taken = vec!["Untitled Template".to_string(), "invoice".to_string()];
        assert_eq!(untitled_title(&taken), "Untitled Template (1)");
        let taken = vec!["Untitled Template".to_string(), "Untitled Template (1)".to_string(), "Untitled Template (3)".to_string()];
        assert_eq!(untitled_title(&taken), "Untitled Template (2)");
        // A name that differs in case is another name.
        assert_eq!(untitled_title(&["untitled template".to_string()]), "Untitled Template");
    }

    #[test]
    fn a_copy_is_titled_with_the_lowest_free_copy_number() {
        assert_eq!(copy_title("Invoice", &[]), "Invoice (Copy 1)");
        let taken = vec![String::from("Invoice"), String::from("Invoice (Copy 1)"), String::from("Invoice (Copy 3)")];
        assert_eq!(copy_title("Invoice", &taken), "Invoice (Copy 2)");
        // A copy whose name differs in case is not that copy.
        assert_eq!(copy_title("Invoice", &[String::from("INVOICE (COPY 1)")]), "Invoice (Copy 1)");
        // A copy of a copy is a copy of the original.
        assert_eq!(copy_title("Invoice (Copy 1)", &taken), "Invoice (Copy 2)");
        // Other brackets are part of the title.
        assert_eq!(copy_title("Invoice (draft)", &[]), "Invoice (draft) (Copy 1)");
    }

    #[test]
    fn a_copy_of_a_long_title_still_fits() {
        let long = "x".repeat(crate::state::template::MAX_TITLE_CHARS);
        let copy = copy_title(&long, &[]);
        assert_eq!(copy.chars().count(), crate::state::template::MAX_TITLE_CHARS);
        assert!(copy.ends_with(" (Copy 1)"));
    }

    #[test]
    fn a_title_is_its_exact_text() {
        assert_eq!(title_key("Template 1"), title_key("Template 1"));
        assert_eq!(title_key("Template 1").len(), 64, "a BLAKE3 hash in hex");
        for other in ["template 1", "TemPlate 1", "TEMPLATE 1", "Template  1", "Template 1 ", "Template 2"] {
            assert_ne!(title_key("Template 1"), title_key(other), "{other:?}");
        }
        // The same character written two ways is one title.
        assert_eq!(title_key("Caf\u{e9}"), title_key("Cafe\u{301}"));
        assert_ne!(title_key("Caf\u{e9}"), title_key("CAF\u{c9}"));
    }

    #[test]
    fn page_sizes_are_named_whichever_way_round_they_are() {
        assert_eq!(page_size_name((612.0, 792.0)), "Letter");
        assert_eq!(page_size_name((792.0, 612.0)), "Letter", "landscape is the same size");
        assert_eq!(page_size_name((595.28, 841.89)), "A4");
        assert_eq!(page_size_name((1224.0, 792.0)), "Tabloid");
        assert_eq!(page_size_name((720.0, 1080.0)), "10 \u{d7} 15 in");
    }

    #[test]
    fn only_a_canonical_uuid_names_a_template_file() {
        let id = uuid::Uuid::new_v4().to_string();
        let dir = Path::new("/templates");
        assert_eq!(template_id_of(&template_file_path(dir, &id)), Some(id.clone()));
        assert_eq!(template_id_of(Path::new("/templates/invoice-3f9a1c2b.akt")), None, "an old title-named file");
        assert_eq!(template_id_of(&dir.join(format!("{}.akt", id.to_uppercase()))), None);
        assert_eq!(template_id_of(&dir.join(format!("{id}.txt"))), None);
        assert_eq!(template_id_of(&dir.join(format!(".{id}.akt.1.tmp"))), None);
    }

    #[test]
    fn a_staged_template_is_only_in_place_once_committed() {
        let dir = temp_dir("stage");
        let target = template_file_path(&dir, &uuid::Uuid::new_v4().to_string());
        let staged = stage_template(&target, &template("Quarterly Sales", 1_000, 1_000)).expect("staged");
        assert!(!target.exists(), "not in place yet");
        assert!(staged.hash.starts_with("BLAKE3:"));
        let hash = staged.hash.clone();
        staged.commit().expect("committed");
        assert_eq!(read_template(&target).expect("read"), template("Quarterly Sales", 1_000, 1_000));
        assert_eq!(file_hash(&target).unwrap(), hash, "the hash is of the file that is there");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file left behind");

        // A discarded one changes nothing.
        let staged = stage_template(&target, &template("Other", 1, 1)).expect("staged");
        staged.discard();
        assert_eq!(read_template(&target).unwrap().template.title, "Quarterly Sales");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// POSIX mode bits are specific to Unix; Windows requires a separate ACL
    /// fixture rather than importing Unix APIs or assuming chmod semantics.
    #[test]
    #[cfg(unix)]
    fn a_failed_write_leaves_the_existing_template_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("atomic");
        let target = template_file_path(&dir, &uuid::Uuid::new_v4().to_string());
        stage_template(&target, &template("Keep me", 1_000, 1_000)).unwrap().commit().unwrap();
        let before = std::fs::read(&target).unwrap();

        // A folder that cannot be written to makes the save fail before anything is replaced.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let result = stage_template(&target, &template("Keep me", 1_000, 2_000));
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();

        assert!(result.is_err());
        assert_eq!(std::fs::read(&target).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_invalid_template_is_not_written() {
        let dir = temp_dir("invalid");
        let mut file = template("Bad", 1, 1);
        file.kind = String::from("report");
        assert!(stage_template(&template_file_path(&dir, "x"), &file).is_err());
        assert!(!dir.exists() || std::fs::read_dir(&dir).unwrap().next().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_report_is_not_read_as_a_template() {
        let dir = temp_dir("report");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("report.akt");
        crate::akh_wrapper::write_v1_akh(&path, b"{\"format_version\": 7}", RecoveryConfigV1::default()).unwrap();
        assert!(read_template(&path).is_err(), "no template flag in the header");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_page_is_described_by_its_size_name_and_orientation() {
        let mut file = template("A", 1, 1);
        assert_eq!(page_description(&file), ("Letter".to_string(), Some("portrait".to_string())));
        let base = file.page_layout.page_setup.clone();
        let setup = file.page_layout.page_definitions[0].setup.get_or_insert(base);
        setup.paper_size = PaperSizeV1::Tabloid;
        setup.orientation = crate::state::PageOrientationV1::Landscape;
        assert_eq!(page_description(&file), ("Tabloid".to_string(), Some("landscape".to_string())));
        let setup = file.page_layout.page_definitions[0].setup.as_mut().unwrap();
        setup.paper_size = PaperSizeV1::Custom { width: LengthV1::inches(20.1), height: LengthV1::inches(8.5) };
        assert_eq!(page_description(&file), ("Custom".to_string(), None), "a custom size is just Custom, with no orientation");
    }

    #[test]
    fn the_summary_comes_from_the_catalog_row() {
        let record = TemplateRecord {
            id: "a".into(),
            revision: 3,
            format_version: 1,
            title: "Invoice".into(),
            title_key: title_key("Invoice"),
            description: "About".into(),
            author: Some("Jane".into()),
            page_size: "A4".into(),
            orientation: Some("landscape".into()),
            file_hash: "h".into(),
            thumbnail: None,
            created_at: 10,
            updated_at: 20,
            deleted_at: None,
        };
        let summary = TemplateSummary::of(&record);
        assert_eq!((summary.created_ms, summary.updated_ms), (10_000, 20_000));
        assert_eq!(summary.paper_line(), "A4, landscape");
        let custom = TemplateSummary { page_size: "Custom".into(), orientation: None, ..summary };
        assert_eq!(custom.paper_line(), "Custom");
    }
}
