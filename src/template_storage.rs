//! The user's templates folder: where templates live, what a template file is called, how a
//! template is written and read, and how the folder is listed.
//!
//! The folder is `templates/` beside the application settings. A template's file name is made from
//! its title: a readable slug, then a short hash of the normalised title, then `.akt`. The same
//! title always gives the same name, so saving a template again under its title overwrites it, and
//! two different titles never share a file even when their slugs match.

use std::path::{Path, PathBuf};

use unicode_normalization::UnicodeNormalization;

use crate::akh_wrapper::{
    AKH_FLAG_TEMPLATE, RecoveryConfigV1, blake3_hash, read_unversioned_akh, write_v1_akh_with_flags,
};
use crate::state::template::{
    AktFileV1, TemplateThumbnailV1, template_from_json, template_to_json, validate_template,
};

/// The extension of a template file.
pub(crate) const TEMPLATE_EXTENSION: &str = "akt";
/// The most characters of the title that appear in the file name.
const SLUG_MAX_CHARS: usize = 40;
/// How many hex digits of the title's hash end the file name.
const HASH_HEX_CHARS: usize = 8;
/// Written into what is hashed, so a later change to the normalisation can be told apart. The
/// normalisation below and this name are frozen together: changing one needs a new name here, and
/// then existing templates would no longer be found by their title.
const TITLE_HASH_VERSION: &str = "akt-title-v1";

/// The folder the user's templates are kept in.
pub(crate) fn templates_dir() -> Result<PathBuf, String> {
    let settings = crate::app_settings::preferences_file_path()?;
    settings
        .parent()
        .map(|folder| folder.join("templates"))
        .ok_or_else(|| String::from("Unable to work out where templates are kept."))
}

/// A title as it is compared: Unicode-normalised (NFC), with runs of white space made into one
/// space, trimmed and lower-cased. Two titles that differ only in these ways are the same title.
pub(crate) fn normalise_title(title: &str) -> String {
    let composed: String = title.nfc().collect();
    composed.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The readable part of a file name: lower-case ASCII letters and digits, with every other run of
/// characters made into one underscore, at most `SLUG_MAX_CHARS` long. A title with nothing usable
/// in it gives `template`.
pub(crate) fn title_slug(title: &str) -> String {
    let mut slug = String::new();
    let mut pending_separator = false;
    for character in normalise_title(title).chars() {
        if character.is_ascii_alphanumeric() {
            if pending_separator && !slug.is_empty() {
                slug.push('_');
            }
            pending_separator = false;
            slug.push(character);
        } else {
            pending_separator = true;
        }
        if slug.len() >= SLUG_MAX_CHARS {
            break;
        }
    }
    // The slug is ASCII, so cutting at a byte is cutting at a character.
    slug.truncate(SLUG_MAX_CHARS);
    let slug = slug.trim_matches('_').to_owned();
    if slug.is_empty() { String::from("template") } else { slug }
}

/// The first hex digits of the hash of the normalised title.
fn title_hash(title: &str) -> String {
    let hash = blake3_hash(format!("{TITLE_HASH_VERSION}\0{}", normalise_title(title)).as_bytes());
    hash.iter().map(|byte| format!("{byte:02x}")).collect::<String>()[..HASH_HEX_CHARS].to_owned()
}

/// The file name for a title, such as `large_format_company_branded-3f9a1c2b.akt`.
pub(crate) fn template_file_name(title: &str) -> String {
    format!("{}-{}.{TEMPLATE_EXTENSION}", title_slug(title), title_hash(title))
}

/// Where a template with this title is saved, and what is already there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TemplateTarget {
    pub(crate) path: PathBuf,
    /// When the template at `path` was first saved, if a template with this title is there.
    pub(crate) existing_created_ms: Option<u64>,
    /// The title of that template as it was written, which may differ from the new title in
    /// case and spacing.
    pub(crate) existing_title: Option<String>,
}

impl TemplateTarget {
    /// Whether saving would replace a template with the same title.
    pub(crate) fn overwrites(&self) -> bool {
        self.existing_created_ms.is_some()
    }
}

/// Works out where to save a template titled `title` in `dir`.
///
/// That is the file named from the title. If a template with the same title is there, it is
/// overwritten. If the file holds a different title (two titles with the same hash, which is not
/// expected), the next free name with a number after the hash is used.
pub(crate) fn resolve_target(dir: &Path, title: &str) -> TemplateTarget {
    let wanted = normalise_title(title);
    let base = template_file_name(title);
    let stem = base.trim_end_matches(&format!(".{TEMPLATE_EXTENSION}")).to_owned();
    for attempt in 1u32.. {
        let name = if attempt == 1 {
            base.clone()
        } else {
            format!("{stem}-{attempt}.{TEMPLATE_EXTENSION}")
        };
        let path = dir.join(name);
        if !path.exists() {
            return TemplateTarget { path, existing_created_ms: None, existing_title: None };
        }
        if let Ok(existing) = read_template(&path) {
            if normalise_title(&existing.template.title) == wanted {
                return TemplateTarget {
                    path,
                    existing_created_ms: Some(existing.template.created_ms),
                    existing_title: Some(existing.template.title),
                };
            }
        }
        // A file that cannot be read as a template is not ours to replace: look further.
    }
    unreachable!("the attempts are unbounded")
}

/// Saves a template in `dir`, creating the folder if needed, and returns where it went.
///
/// The write is atomic: the file is written beside the target and then renamed over it, so a
/// failure leaves an existing template as it was. An overwritten template keeps its creation time.
pub(crate) fn write_template(dir: &Path, file: &AktFileV1) -> Result<PathBuf, String> {
    validate_template(file)?;
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("The templates folder could not be created ({}): {error}", dir.display()))?;
    let target = resolve_target(dir, &file.template.title);
    let mut file = file.clone();
    if let Some(created) = target.existing_created_ms {
        file.template.created_ms = created;
    }
    let json = template_to_json(&file)?;

    let file_name = target.path.file_name().and_then(|name| name.to_str()).unwrap_or("template.akt");
    let temporary = dir.join(format!(".{file_name}.{}.tmp", std::process::id()));
    let written = write_v1_akh_with_flags(&temporary, json.as_bytes(), RecoveryConfigV1::default(), AKH_FLAG_TEMPLATE)
        .map_err(|error| match error {
            crate::akh_wrapper::WrapperError::Io => format!(
                "The template could not be saved. Check that the folder ({}) is writable and the disk has free space.",
                dir.display()
            ),
            other => format!("The template could not be written ({}): {other:?}", dir.display()),
        })
        .and_then(|()| {
            std::fs::rename(&temporary, &target.path)
                .map_err(|error| format!("The template could not be saved ({}): {error}", target.path.display()))
        });
    if let Err(error) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(target.path)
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

/// What the list of templates shows about one template.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TemplateSummary {
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) author: Option<String>,
    pub(crate) created_ms: u64,
    pub(crate) updated_ms: u64,
    /// The size of the page in points, after orientation.
    pub(crate) page_size_points: (f64, f64),
    pub(crate) thumbnail: Option<TemplateThumbnailV1>,
}

impl TemplateSummary {
    /// Summarises a template that has been read.
    pub(crate) fn of(file: &AktFileV1) -> Self {
        let layout = &file.page_layout;
        let page_set = layout.page_definitions.first();
        let page_size_points = page_set.map_or((612.0, 792.0), |definition| {
            let setup = definition.setup.as_ref().unwrap_or(&layout.page_setup);
            crate::ui::workspace::page_layout::common::geometry::page_size_points(setup, definition)
        });
        Self {
            title: file.template.title.clone(),
            description: file.template.description.clone(),
            author: file.template.author.clone(),
            created_ms: file.template.created_ms,
            updated_ms: file.template.updated_ms,
            page_size_points,
            thumbnail: file.thumbnail.clone(),
        }
    }
}

/// The name of a page size given in points, for the list of templates and its filter: a standard
/// paper size ("Letter", "A4") when it matches one, whichever way round the page is, otherwise the
/// size in inches.
pub(crate) fn page_size_name(points: (f64, f64)) -> String {
    use crate::state::PaperSizeV1;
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

/// Whether a page of this size is wider than it is tall.
pub(crate) fn is_landscape(points: (f64, f64)) -> bool {
    points.0 > points.1
}

/// One file of the templates folder: its summary, or why it could not be read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TemplateEntry {
    pub(crate) path: PathBuf,
    pub(crate) summary: Result<TemplateSummary, String>,
}

/// Lists the templates in `dir`, sorted by title (files that cannot be read last, by name). A
/// missing folder is an empty list. Hidden files, such as the temporary files of a save in
/// progress, and files that are not `.akt` are skipped.
pub(crate) fn list_templates(dir: &Path) -> Vec<TemplateEntry> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut templates: Vec<TemplateEntry> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(TEMPLATE_EXTENSION))
                && !path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with('.'))
        })
        .map(|path| {
            let summary = read_template(&path).map(|file| TemplateSummary::of(&file));
            TemplateEntry { path, summary }
        })
        .collect();
    templates.sort_by(|a, b| match (&a.summary, &b.summary) {
        (Ok(a_summary), Ok(b_summary)) => normalise_title(&a_summary.title)
            .cmp(&normalise_title(&b_summary.title))
            .then_with(|| a.path.cmp(&b.path)),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        (Err(_), Err(_)) => a.path.cmp(&b.path),
    });
    templates
}

/// Whether saving a template under `title` would replace another template of `dir`. The template
/// at `own_path` (the one being saved) does not count: it may keep its own title.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn title_in_use(dir: &Path, title: &str, own_path: Option<&Path>) -> bool {
    let target = resolve_target(dir, title);
    target.overwrites() && own_path != Some(target.path.as_path())
}

/// The title of a copy of a template titled `title`, which is not the title of any of `taken`:
/// the title with " (Copy 1)", or the lowest number that is free. Copying a copy counts from the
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
    let taken: Vec<String> = taken.iter().map(|title| normalise_title(title)).collect();
    (1..)
        .map(|number| {
            let suffix = format!(" (Copy {number})");
            let room = MAX_TITLE_CHARS.saturating_sub(suffix.chars().count());
            let shortened: String = base.chars().take(room).collect();
            format!("{}{suffix}", shortened.trim_end())
        })
        .find(|candidate| !taken.contains(&normalise_title(candidate)))
        .expect("an unused number exists")
}

/// What a template is called until its maker names it.
pub(crate) const UNTITLED_TITLE: &str = "Untitled Template";

/// The titles of the templates in `dir` that can be read.
pub(crate) fn titles_in(dir: &Path) -> Vec<String> {
    list_templates(dir).into_iter().filter_map(|entry| entry.summary.ok()).map(|summary| summary.title).collect()
}

/// The title for a template that was just created: "Untitled Template", or with " (1)", " (2)" and
/// so on, the lowest number that is not the title of any of `taken`.
pub(crate) fn untitled_title(taken: &[String]) -> String {
    let taken: Vec<String> = taken.iter().map(|title| normalise_title(title)).collect();
    std::iter::once(UNTITLED_TITLE.to_owned())
        .chain((1..).map(|number| format!("{UNTITLED_TITLE} ({number})")))
        .find(|candidate| !taken.contains(&normalise_title(candidate)))
        .expect("an unused number exists")
}

/// Copies the template at `path` into `dir` under a new title (see [`copy_title`]), as a template
/// made now. The original is left as it is. Returns where the copy was written.
pub(crate) fn clone_template(dir: &Path, path: &Path, now_ms: u64) -> Result<PathBuf, String> {
    let mut file = read_template(path)?;
    file.template.title = copy_title(&file.template.title, &titles_in(dir));
    file.template.created_ms = now_ms;
    file.template.updated_ms = now_ms;
    write_template(dir, &file)
}

/// Deletes a template file.
pub(crate) fn delete_template(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|error| format!("{} could not be deleted: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::template::{TemplateCreatedWith, TemplateInfoV1, TEMPLATE_FORMAT_VERSION, TEMPLATE_KIND};
    use crate::state::{PageDefinitionV1, PageLayoutV1};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("akhsia-templates-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn template(title: &str, created_ms: u64, updated_ms: u64) -> AktFileV1 {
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
    fn a_title_is_in_use_by_another_template_but_not_by_the_one_being_saved() {
        let dir = temp_dir("in-use");
        let invoice = write_template(&dir, &template("Invoice", 10, 20)).expect("written");
        write_template(&dir, &template("Statement", 10, 20)).expect("written");
        assert!(title_in_use(&dir, "Statement", Some(&invoice)), "another template has it");
        assert!(title_in_use(&dir, "  statement ", Some(&invoice)), "whatever its case and spacing");
        assert!(!title_in_use(&dir, "Invoice", Some(&invoice)), "its own title is free to it");
        assert!(!title_in_use(&dir, "INVOICE", Some(&invoice)), "in any case");
        assert!(!title_in_use(&dir, "Receipt", Some(&invoice)));
        assert!(title_in_use(&dir, "Invoice", None), "a new template cannot take it");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_is_titled_with_the_lowest_free_copy_number() {
        assert_eq!(copy_title("Invoice", &[]), "Invoice (Copy 1)");
        let taken = vec![String::from("Invoice"), String::from("INVOICE (copy 1)"), String::from("Invoice (Copy 3)")];
        assert_eq!(copy_title("Invoice", &taken), "Invoice (Copy 2)");
        // A copy of a copy is a copy of the original.
        assert_eq!(copy_title("Invoice (Copy 1)", &taken), "Invoice (Copy 2)");
        // Other brackets are part of the title.
        assert_eq!(copy_title("Invoice (draft)", &[]), "Invoice (draft) (Copy 1)");
    }

    #[test]
    fn a_new_template_is_untitled_with_the_lowest_free_number() {
        assert_eq!(untitled_title(&[]), "Untitled Template");
        let taken = vec!["Untitled Template".to_string(), "invoice".to_string()];
        assert_eq!(untitled_title(&taken), "Untitled Template (1)");
        let taken = vec!["Untitled Template".to_string(), " untitled template (1) ".to_string(), "Untitled Template (3)".to_string()];
        assert_eq!(untitled_title(&taken), "Untitled Template (2)");
    }

    #[test]
    fn a_copy_of_a_long_title_still_fits() {
        let long = "x".repeat(crate::state::template::MAX_TITLE_CHARS);
        let copy = copy_title(&long, &[]);
        assert_eq!(copy.chars().count(), crate::state::template::MAX_TITLE_CHARS);
        assert!(copy.ends_with(" (Copy 1)"));
    }

    #[test]
    fn cloning_writes_a_new_template_and_leaves_the_original_alone() {
        let dir = temp_dir("clone");
        let original = write_template(&dir, &template("Invoice", 10, 20)).expect("written");
        let first = clone_template(&dir, &original, 5_000).expect("cloned");
        let second = clone_template(&dir, &original, 6_000).expect("cloned again");
        let third = clone_template(&dir, &first, 7_000).expect("a copy of a copy");

        assert_eq!(read_template(&first).expect("read").template.title, "Invoice (Copy 1)");
        assert_eq!(read_template(&second).expect("read").template.title, "Invoice (Copy 2)");
        assert_eq!(read_template(&third).expect("read").template.title, "Invoice (Copy 3)");
        let copy = read_template(&first).expect("read").template;
        assert_eq!((copy.created_ms, copy.updated_ms), (5_000, 5_000), "a copy is made now");
        assert_eq!(copy.description, "A description");
        let untouched = read_template(&original).expect("read").template;
        assert_eq!((untouched.title.as_str(), untouched.created_ms, untouched.updated_ms), ("Invoice", 10, 20));
        assert_eq!(list_templates(&dir).len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn titles_are_compared_without_case_spacing_or_composition() {
        assert_eq!(normalise_title("  Sales   Report "), "sales report");
        assert_eq!(normalise_title("SALES\tREPORT"), "sales report");
        // "é" as one character and as "e" plus a combining accent are the same title.
        assert_eq!(normalise_title("Caf\u{e9}"), normalise_title("Cafe\u{301}"));
    }

    #[test]
    fn slugs_are_readable_safe_and_short() {
        assert_eq!(title_slug("Large Format / Company Branded"), "large_format_company_branded");
        assert_eq!(title_slug("  ***  "), "template");
        assert_eq!(title_slug("\u{65e5}\u{672c}\u{8a9e}"), "template");
        assert_eq!(title_slug("Q3 Sales (2024)"), "q3_sales_2024");
        assert_eq!(title_slug("CON"), "con", "a reserved name is safe once the hash is added");
        let long = title_slug(&"word ".repeat(30));
        assert!(long.len() <= SLUG_MAX_CHARS && !long.ends_with('_'), "{long}");
        assert!(title_slug("a/b\\c:d*e?f\"g<h>i|j").chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    }

    #[test]
    fn a_title_always_gives_the_same_file_and_other_titles_a_different_one() {
        let name = template_file_name("Large Format / Company Branded");
        assert!(name.starts_with("large_format_company_branded-") && name.ends_with(".akt"), "{name}");
        assert_eq!(name.len(), "large_format_company_branded-".len() + HASH_HEX_CHARS + ".akt".len());
        assert_eq!(name, template_file_name("  LARGE format /  company BRANDED "));
        // Same slug, different titles: different files.
        assert_ne!(template_file_name("A / B"), template_file_name("A_B"));
        assert_ne!(template_file_name("Sales"), template_file_name("Sales 2"));
    }

    #[test]
    fn page_sizes_are_named_whichever_way_round_they_are() {
        assert_eq!(page_size_name((612.0, 792.0)), "Letter");
        assert_eq!(page_size_name((792.0, 612.0)), "Letter", "landscape is the same size");
        assert_eq!(page_size_name((595.28, 841.89)), "A4");
        assert_eq!(page_size_name((1224.0, 792.0)), "Tabloid");
        assert_eq!(page_size_name((720.0, 1080.0)), "10 \u{d7} 15 in");
        assert_eq!(page_size_name((648.0, 864.0)), "9 \u{d7} 12 in");
        assert!(is_landscape((792.0, 612.0)) && !is_landscape((612.0, 792.0)));
    }

    #[test]
    fn a_template_is_written_and_read_back() {
        let dir = temp_dir("roundtrip");
        let file = template("Quarterly Sales", 1_000, 1_000);
        let path = write_template(&dir, &file).expect("written");
        assert_eq!(path.file_name().unwrap().to_str().unwrap(), template_file_name("Quarterly Sales"));
        assert_eq!(read_template(&path).expect("read"), file);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_same_title_overwrites_and_keeps_the_creation_time() {
        let dir = temp_dir("overwrite");
        write_template(&dir, &template("Sales", 1_000, 1_000)).unwrap();
        let target = resolve_target(&dir, "  sales ");
        assert!(target.overwrites());
        assert_eq!(target.existing_created_ms, Some(1_000));

        let again = write_template(&dir, &template("SALES", 9_000, 9_000)).unwrap();
        assert_eq!(again, target.path);
        let read = read_template(&again).unwrap();
        assert_eq!(read.template.title, "SALES");
        assert_eq!((read.template.created_ms, read.template.updated_ms), (1_000, 9_000));
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(files.len(), 1, "one file, and no temporary file left behind");

        assert!(!resolve_target(&dir, "Something else").overwrites());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// POSIX mode bits are specific to Unix; Windows requires a separate ACL
    /// fixture rather than importing Unix APIs or assuming chmod semantics.
    #[test]
    #[cfg(unix)]
    fn a_failed_write_leaves_the_existing_template_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("atomic");
        let path = write_template(&dir, &template("Keep me", 1_000, 1_000)).unwrap();
        let before = std::fs::read(&path).unwrap();

        // A folder that cannot be written to makes the save fail before anything is replaced.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let result = write_template(&dir, &template("Keep me", 1_000, 2_000));
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();

        assert!(result.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_invalid_template_is_not_written() {
        let dir = temp_dir("invalid");
        let mut file = template("Bad", 1, 1);
        file.kind = String::from("report");
        assert!(write_template(&dir, &file).is_err());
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
    fn the_folder_lists_templates_by_title_and_reports_files_it_cannot_read() {
        let dir = temp_dir("list");
        assert!(list_templates(&dir).is_empty(), "a missing folder is an empty list");
        write_template(&dir, &template("beta", 1, 1)).unwrap();
        write_template(&dir, &template("Alpha", 2, 2)).unwrap();
        std::fs::write(dir.join("broken.akt"), b"this is not a template").unwrap();
        std::fs::write(dir.join("notes.txt"), b"ignored").unwrap();
        std::fs::write(dir.join(".hidden.akt.1.tmp"), b"ignored").unwrap();

        let listed = list_templates(&dir);
        assert_eq!(listed.len(), 3);
        let titles: Vec<_> = listed.iter().filter_map(|entry| entry.summary.as_ref().ok()).map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Alpha", "beta"]);
        assert!(listed[2].summary.is_err(), "the broken file comes last, as an error");
        assert_eq!(listed[0].summary.as_ref().unwrap().page_size_points, (612.0, 792.0));

        delete_template(&listed[0].path).unwrap();
        assert_eq!(list_templates(&dir).len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
