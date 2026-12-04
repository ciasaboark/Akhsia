//! Restricted filename interpolation and atomic publication of scheduled exports.

mod native;

use std::path::{Path, PathBuf};

use relm4::gtk::glib;
use serde::{Deserialize, Serialize};

/// Determines how an export treats a filename already present in the destination.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CollisionPolicy {
    Overwrite,
    Skip,
    #[default]
    NumberedSuffix,
}

/// Values available to literal filename tokens; no executable expressions are accepted.
pub(crate) struct FilenameContext<'a> {
    /// The occurrence time, rather than the time a delayed catch-up run starts.
    pub(crate) scheduled_at: i64,
    /// Available only when the run has one unambiguous selected schema.
    pub(crate) schema: Option<&'a str>,
}

/// Expands a fixed allowlist and validates the final single filename on every platform.
pub(crate) fn expand_filename(
    template: &str,
    context: &FilenameContext<'_>,
) -> Result<String, String> {
    let date = glib::DateTime::from_unix_utc(context.scheduled_at)
        .map_err(|e| e.to_string())?
        .to_local()
        .map_err(|e| e.to_string())?;
    let mut remainder = template;
    let mut output = String::new();
    while let Some(start) = remainder.find("${") {
        output.push_str(&remainder[..start]);
        let token_text = &remainder[start + 2..];
        let end = token_text
            .find('}')
            .ok_or("Filename contains an unfinished token.")?;
        let token = &token_text[..end];
        let format = match token {
            "year" => "%Y",
            "month" => "%m",
            "day" => "%d",
            "hour" => "%H",
            "minute" => "%M",
            "second" => "%S",
            "date" => "%Y-%m-%d",
            "time" => "%H-%M-%S",
            "schema" => {
                output.push_str(
                    context
                        .schema
                        .ok_or("This report has no unambiguous selected schema for ${schema}.")?,
                );
                remainder = &token_text[end + 1..];
                continue;
            }
            _ => return Err(format!("Unknown filename token: ${{{token}}}.")),
        };
        output.push_str(&date.format(format).map_err(|e| e.to_string())?);
        remainder = &token_text[end + 1..];
    }
    output.push_str(remainder);
    validate_filename(&output)?;
    Ok(output)
}

/// Rejects paths and portable-platform hazards after interpolation as well as before writes.
pub(crate) fn validate_filename(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.len() > 255 {
        return Err("Enter a filename between 1 and 255 bytes, excluding '.' and '..'.".into());
    }
    if name
        .chars()
        .any(|c| c.is_control() || "/\\:<>\"|?*".contains(c))
        || name.ends_with(['.', ' '])
        || name.starts_with(' ')
    {
        return Err("Filenames cannot contain paths, reserved characters, or leading/trailing spaces or trailing dots.".into());
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        });
    if reserved {
        return Err("This filename is reserved by Windows. Choose another name.".into());
    }
    Ok(())
}

/// Owns a staging path so errors and unwinding never leave a partial final export.
struct StagedOutput(PathBuf);

impl Drop for StagedOutput {
    /// Removes the staging name after publication or any writer failure.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Writes a sibling staging file, then atomically publishes it under the collision policy.
/// Returns None when the selected policy skips an existing destination. Writers must
/// return only after closing their output; final names are never opened for writing.
pub(crate) fn publish_export(
    folder: &Path,
    filename: &str,
    policy: CollisionPolicy,
    writer: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Option<PathBuf>, String> {
    validate_filename(filename)?;
    // Windows makes the path absolute with a `\\?\` in front, which is not how anyone writes it and which is shown
    // to the user and stored with the run. The plain form names the same place.
    let folder = crate::platform::simplify_path(
        &folder
            .canonicalize()
            .map_err(|e| format!("Unable to open export folder: {e}"))?,
    );
    if !folder.is_dir() {
        return Err("Export destination must be a folder.".into());
    }
    let destination = folder.join(filename);
    if matches!(policy, CollisionPolicy::Skip)
        && destination.try_exists().map_err(|e| e.to_string())?
    {
        return Ok(None);
    }
    let staged = StagedOutput(folder.join(format!(".akhsia-export-{}.tmp", uuid::Uuid::new_v4())));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged.0)
        .map_err(|e| format!("Unable to stage export: {e}"))?;
    writer(&staged.0)?;
    std::fs::OpenOptions::new()
        .write(true)
        .open(&staged.0)
        .and_then(|file| file.sync_all())
        .map_err(|e| format!("Unable to flush export: {e}"))?;
    if matches!(policy, CollisionPolicy::Overwrite) {
        std::fs::rename(&staged.0, &destination)
            .map_err(|e| format!("Unable to publish export: {e}"))?;
        return Ok(Some(destination));
    }
    // Exclusive rename refuses a concurrently created destination without
    // requiring hard-link support on common removable filesystems.
    for suffix in 0..=9999 {
        let candidate = if suffix == 0 {
            destination.clone()
        } else {
            numbered(&folder, filename, suffix)?
        };
        match native::rename_exclusive(&staged.0, &candidate) {
            Ok(()) => return Ok(Some(candidate)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if matches!(policy, CollisionPolicy::Skip) {
                    return Ok(None);
                }
            }
            Err(error) => {
                return Err(format!(
                    "Unable to publish export without overwriting another file: {error}"
                ));
            }
        }
    }
    Err("Unable to find an unused numbered export filename.".into())
}

/// Adds a numbered suffix before the extension, validating the expanded length again.
fn numbered(folder: &Path, filename: &str, suffix: usize) -> Result<PathBuf, String> {
    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Invalid filename")?;
    let name = match path.extension().and_then(|s| s.to_str()) {
        Some(extension) => format!("{stem} ({suffix}).{extension}"),
        None => format!("{stem} ({suffix})"),
    };
    validate_filename(&name)?;
    Ok(folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Template data must never turn a filename into a path or executable expression.
    #[test]
    fn rejects_paths_and_expression_injection() {
        let context = FilenameContext {
            scheduled_at: 1_700_000_000,
            schema: Some("sales"),
        };
        assert!(
            expand_filename(
                "Sales-${year}-${month}-${day}-${time}-${schema}.pdf",
                &context
            )
            .unwrap()
            .ends_with("-sales.pdf")
        );
        for template in [
            "../../foo.pdf",
            "..\\foo.pdf",
            "/foo.pdf",
            "C:foo.pdf",
            "${unknown}.pdf",
            "${1+1}.pdf",
            "${year",
            "CON.pdf",
            "lpt1.csv",
            "COM¹.txt",
            "file. ",
            "file\0.csv",
        ] {
            assert!(expand_filename(template, &context).is_err(), "{template:?}");
        }
        // Validate expanded values too: the template itself may be harmless.
        let injected = FilenameContext {
            schema: Some("../../outside"),
            ..context
        };
        assert!(expand_filename("${schema}.csv", &injected).is_err());
        assert!(
            expand_filename(
                "${schema}.csv",
                &FilenameContext {
                    schema: None,
                    ..context
                }
            )
            .is_err()
        );
    }

    /// Existing files must survive failures; skipped exports must not invoke their writer.
    #[test]
    fn collision_policies_and_failed_writes_preserve_complete_outputs() {
        let folder = std::env::temp_dir().join(format!("akhsia-output-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("report.csv"), b"original").unwrap();
        assert!(
            publish_export(&folder, "report.csv", CollisionPolicy::Skip, |_| panic!(
                "Skipped writer must not run"
            ))
            .unwrap()
            .is_none()
        );
        let numbered = publish_export(
            &folder,
            "report.csv",
            CollisionPolicy::NumberedSuffix,
            |path| std::fs::write(path, b"new").map_err(|e| e.to_string()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(numbered.file_name().unwrap(), "report (1).csv");
        assert_eq!(
            std::fs::read(folder.join("report.csv")).unwrap(),
            b"original"
        );
        assert!(
            publish_export(&folder, "report.csv", CollisionPolicy::Overwrite, |path| {
                std::fs::write(path, b"partial").unwrap();
                Err("Simulated writer failure".into())
            })
            .is_err()
        );
        assert_eq!(
            std::fs::read(folder.join("report.csv")).unwrap(),
            b"original"
        );
        publish_export(&folder, "report.csv", CollisionPolicy::Overwrite, |path| {
            std::fs::write(path, b"complete").map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(
            std::fs::read(folder.join("report.csv")).unwrap(),
            b"complete"
        );
        assert_eq!(
            std::fs::read_dir(&folder).unwrap().count(),
            2,
            "No staging names may remain"
        );
        std::fs::remove_dir_all(folder).unwrap();
    }
}
