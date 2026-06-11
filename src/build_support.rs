#![allow(dead_code)]

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

/// Bundled font family metadata written for the About window.
#[derive(Clone, Debug)]
pub(crate) struct BundledFontCredit {
    /// Font family folder name written by the build step.
    pub(crate) name: String,
    /// Font filenames collected from that family folder.
    pub(crate) files: Vec<String>,
    /// License file name discovered for that family folder.
    pub(crate) license_name: String,
    /// Full license text copied from the family folder.
    pub(crate) license_text: String,
}

const ABOUT_CREDITS_PATH: &str = "src/generated/about_credits.json";
const FONT_LICENSE_NAMES: &[&str] = &[
    "LICENSE",
    "LICENSE.md",
    "LICENSE.txt",
    "OFL.md",
    "OFL.txt",
    "OLF.md",
    "OLF.txt",
];

/// Generates the compact About-window credits file used by packaged artifacts.
pub(crate) fn generate_about_credits_json() -> Result<(), String> {
    let raw_path = raw_output_path();
    run_cargo_about(&raw_path)?;

    let raw_json = fs::read_to_string(&raw_path)
        .map_err(|error| format!("unable to read {}: {error}", raw_path.display()))?;
    let cargo_about_json: Value = serde_json::from_str(&raw_json)
        .map_err(|error| format!("invalid cargo-about JSON: {error}"))?;
    let credits = convert_cargo_about_json(&cargo_about_json)?;
    let output_json = serde_json::to_string_pretty(&credits)
        .map_err(|error| format!("unable to serialize credits JSON: {error}"))?;

    fs::write(ABOUT_CREDITS_PATH, format!("{output_json}\n"))
        .map_err(|error| format!("unable to write {ABOUT_CREDITS_PATH}: {error}"))?;

    Ok(())
}

/// Scans bundled font families, stages their files, and writes About metadata.
pub(crate) fn stage_bundled_fonts(
    manifest_dir: &Path,
    font_output_dir: &Path,
    font_credits_path: &Path,
) -> Result<(), String> {
    let fonts_source_dir = manifest_dir.join("assets").join("fonts");
    if !fonts_source_dir.is_dir() {
        write_font_credits_file(font_credits_path, &[])?;
        return Ok(());
    }

    fs::create_dir_all(font_output_dir).map_err(|error| {
        format!(
            "unable to create bundled font output directory {}: {error}",
            font_output_dir.display()
        )
    })?;
    if let Some(parent) = font_credits_path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "unable to create bundled font credits directory {}: {error}",
                parent.display()
            )
        })?;
    }

    let mut bundles = Vec::new();
    let entries = read_dir_paths(&fonts_source_dir)?;
    for family_source_dir in entries {
        if !family_source_dir.is_dir() {
            continue;
        }

        println!("cargo:rerun-if-changed={}", family_source_dir.display());
        if let Some(bundle) = stage_bundled_font_family(&family_source_dir, font_output_dir)? {
            bundles.push(bundle);
        }
    }

    bundles.sort_by(|left, right| left.name.cmp(&right.name));
    write_font_credits_file(font_credits_path, &bundles)
}

/// Describes one bundled font family directory for About-window generation.
fn stage_bundled_font_family(
    family_source_dir: &Path,
    font_output_dir: &Path,
) -> Result<Option<BundledFontCredit>, String> {
    let family_name = family_source_dir
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("Unknown")
        .to_string();
    let mut font_files = collect_font_files(family_source_dir)?;
    if font_files.is_empty() {
        return Ok(None);
    }

    let Some((license_path, license_name)) = find_license_file(family_source_dir)? else {
        return Err(format!(
            "bundled font family {} contains font files but no license file. Expected one of: {}",
            family_source_dir.display(),
            FONT_LICENSE_NAMES.join(", ")
        ));
    };
    println!("cargo:rerun-if-changed={}", license_path.display());
    let license_text = fs::read_to_string(&license_path).map_err(|error| {
        format!(
            "unable to read bundled font license {}: {error}",
            license_path.display()
        )
    })?;

    let family_target_dir = font_output_dir.join(&family_name);
    fs::create_dir_all(&family_target_dir).map_err(|error| {
        format!(
            "unable to create bundled font family output directory {}: {error}",
            family_target_dir.display()
        )
    })?;

    copy_font_family_files(family_source_dir, &family_target_dir)?;
    copy_license_file(&license_path, &family_target_dir.join(&license_name))?;

    font_files.sort();
    Ok(Some(BundledFontCredit {
        name: family_name,
        files: font_files,
        license_name,
        license_text,
    }))
}

/// Recursively collects all `.ttf` files within a bundled font family root.
fn collect_font_files(family_dir: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    collect_font_files_recursive(family_dir, family_dir, &mut files)?;
    Ok(files)
}

/// Recursively walks a font family tree and records each `.ttf` filename.
fn collect_font_files_recursive(
    root_dir: &Path,
    current_dir: &Path,
    files: &mut Vec<String>,
) -> Result<(), String> {
    let entries = read_dir_paths(current_dir)?;
    for path in entries {
        let Ok(file_type) = fs::metadata(&path).map(|metadata| metadata.file_type()) else {
            return Err(format!(
                "unable to inspect bundled font entry {}",
                path.display()
            ));
        };
        if file_type.is_dir() {
            collect_font_files_recursive(root_dir, &path, files)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }

        if path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ttf"))
        {
            let relative_name = path
                .strip_prefix(root_dir)
                .unwrap_or(&path)
                .file_name()
                .and_then(OsStr::to_str)
                .unwrap_or("Unknown")
                .to_string();
            files.push(relative_name);
        }
    }
    Ok(())
}

/// Finds the first accepted license file in a bundled font family root.
fn find_license_file(family_dir: &Path) -> Result<Option<(PathBuf, String)>, String> {
    let entries = read_dir_paths(family_dir)?;
    for candidate in FONT_LICENSE_NAMES {
        for path in &entries {
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(OsStr::to_str) else {
                continue;
            };
            if name.eq_ignore_ascii_case(candidate) {
                return Ok(Some((path.to_path_buf(), name.to_string())));
            }
        }
    }

    Ok(None)
}

/// Reads a directory into a list of paths with consistent error messages.
fn read_dir_paths(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("unable to read directory {}: {error}", dir.display()))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry
            .map_err(|error| format!("unable to read entry under {}: {error}", dir.display()))?;
        paths.push(entry.path());
    }
    Ok(paths)
}

/// Copies all font files from a family root while preserving subdirectory names.
fn copy_font_family_files(source_dir: &Path, target_dir: &Path) -> Result<(), String> {
    copy_font_family_files_recursive(source_dir, source_dir, target_dir)
}

/// Recursively copies `.ttf` files into the generated bundled font tree.
fn copy_font_family_files_recursive(
    root_dir: &Path,
    current_dir: &Path,
    target_dir: &Path,
) -> Result<(), String> {
    let entries = read_dir_paths(current_dir)?;

    for path in entries {
        let file_type = fs::metadata(&path)
            .map_err(|error| {
                format!(
                    "unable to inspect bundled font entry {}: {error}",
                    path.display()
                )
            })?
            .file_type();

        if file_type.is_dir() {
            copy_font_family_files_recursive(root_dir, &path, target_dir)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ttf"))
        {
            let relative_path = path.strip_prefix(root_dir).unwrap_or(&path);
            let target_path = target_dir.join(relative_path);
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    format!(
                        "unable to create bundled font output directory {}: {error}",
                        parent.display()
                    )
                })?;
            }
            fs::copy(&path, &target_path).map_err(|error| {
                format!(
                    "unable to copy bundled font {} to {}: {error}",
                    path.display(),
                    target_path.display()
                )
            })?;
        }
    }

    Ok(())
}

/// Copies the discovered license file into the staged bundled font tree.
fn copy_license_file(source: &Path, target: &Path) -> Result<(), String> {
    fs::copy(source, target).map_err(|error| {
        format!(
            "unable to copy bundled font license {} to {}: {error}",
            source.display(),
            target.display()
        )
    })?;
    Ok(())
}

/// Writes the generated Rust source file used by the About window.
fn write_font_credits_file(path: &Path, bundles: &[BundledFontCredit]) -> Result<(), String> {
    let mut output = String::new();
    output.push_str("// This file is generated by build.rs. Do not edit by hand.\n");
    output.push_str("const BUNDLED_FONT_CREDITS: &[BundledFontCredit] = &[\n");
    for bundle in bundles {
        output.push_str("    BundledFontCredit {\n");
        output.push_str(&format!("        name: {:?},\n", bundle.name));
        output.push_str("        files: &[\n");
        for file_name in &bundle.files {
            output.push_str(&format!("            {:?},\n", file_name));
        }
        output.push_str("        ],\n");
        output.push_str(&format!(
            "        license_name: {:?},\n",
            bundle.license_name
        ));
        output.push_str(&format!(
            "        license_text: {:?},\n",
            bundle.license_text
        ));
        output.push_str("    },\n");
    }
    output.push_str("];\n");

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "unable to create bundled font credits directory {}: {error}",
                parent.display()
            )
        })?;
    }

    fs::write(path, output).map_err(|error| {
        format!(
            "unable to write bundled font credits file {}: {error}",
            path.display()
        )
    })?;
    Ok(())
}

/// Chooses a temporary output path that works on Linux, Windows, and macOS.
fn raw_output_path() -> PathBuf {
    env::temp_dir().join("akhsia-about-raw.json")
}

/// Invokes `cargo about` using Cargo's cross-platform subcommand dispatch.
fn run_cargo_about(raw_path: &Path) -> Result<(), String> {
    let status = Command::new("cargo")
        .args([
            "about",
            "generate",
            "--format",
            "json",
            "--locked",
            "--output-file",
        ])
        .arg(raw_path)
        .status()
        .map_err(|error| {
            format!(
                "unable to run `cargo about`. Install it with `cargo install cargo-about --features cli`: {error}"
            )
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "`cargo about generate` failed with status {status}"
        ))
    }
}

/// Converts cargo-about's verbose model into the About window's compact model.
fn convert_cargo_about_json(cargo_about_json: &Value) -> Result<Value, String> {
    let crates = cargo_about_json
        .get("crates")
        .and_then(Value::as_array)
        .ok_or("cargo-about JSON did not contain a `crates` array")?;
    let licenses = cargo_about_json
        .get("licenses")
        .and_then(Value::as_array)
        .ok_or("cargo-about JSON did not contain a `licenses` array")?;

    let mut credits = Vec::new();
    for crate_value in crates {
        let package = crate_value
            .get("package")
            .ok_or("cargo-about crate entry did not contain `package`")?;
        let name = string_field(package, "name")?;
        let version = string_field(package, "version")?;

        if name == "akhsia" {
            continue;
        }

        let license = crate_value
            .get("license")
            .or_else(|| package.get("license"))
            .and_then(Value::as_str)
            .unwrap_or("Unknown");
        let license_texts = matching_license_texts(licenses, name, version);

        credits.push(json!({
            "name": name,
            "version": version,
            "license": license,
            "license_texts": license_texts,
        }));
    }

    // Keep output stable so regenerated files only change when dependencies do.
    credits.sort_by(|left, right| {
        let left_name = left.get("name").and_then(Value::as_str).unwrap_or_default();
        let right_name = right
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        left_name.cmp(right_name).then_with(|| {
            let left_version = left
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let right_version = right
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or_default();
            left_version.cmp(right_version)
        })
    });

    Ok(Value::Array(credits))
}

/// Reads a required string field from a JSON object.
fn string_field<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("cargo-about JSON field `{field}` was missing or not a string"))
}

/// Finds all license texts cargo-about says are used by the selected crate.
fn matching_license_texts(licenses: &[Value], crate_name: &str, crate_version: &str) -> Vec<Value> {
    licenses
        .iter()
        .filter(|license| license_applies_to_crate(license, crate_name, crate_version))
        .map(|license| {
            json!({
                "name": license.get("name").and_then(Value::as_str).unwrap_or("Unknown"),
                "text": license.get("text").and_then(Value::as_str).unwrap_or(""),
            })
        })
        .collect()
}

/// Checks cargo-about's `used_by` list for a matching crate name and version.
fn license_applies_to_crate(license: &Value, crate_name: &str, crate_version: &str) -> bool {
    license
        .get("used_by")
        .and_then(Value::as_array)
        .is_some_and(|used_by| {
            used_by.iter().any(|entry| {
                let Some(entry_crate) = entry.get("crate") else {
                    return false;
                };

                entry_crate.get("name").and_then(Value::as_str) == Some(crate_name)
                    && entry_crate.get("version").and_then(Value::as_str) == Some(crate_version)
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_cargo_about_json_into_about_window_credits() {
        let cargo_about_json = json!({
            "crates": [
                {
                    "package": {
                        "name": "akhsia",
                        "version": "0.1.0",
                        "license": "MIT"
                    },
                    "license": "MIT"
                },
                {
                    "package": {
                        "name": "serde",
                        "version": "1.0.0",
                        "license": "MIT OR Apache-2.0"
                    },
                    "license": "MIT OR Apache-2.0"
                }
            ],
            "licenses": [
                {
                    "name": "MIT",
                    "text": "MIT text",
                    "used_by": [
                        {
                            "crate": {
                                "name": "serde",
                                "version": "1.0.0"
                            }
                        }
                    ]
                }
            ]
        });

        /*
         * The About window should never list Akhsia as its own third-party
         * dependency. This also checks that license text is attached using the
         * cargo-about `used_by` relationship instead of guessing by license
         * name alone.
         */
        let credits = convert_cargo_about_json(&cargo_about_json)
            .expect("The sample cargo-about JSON should convert into credits.");

        assert_eq!(
            credits,
            json!([
                {
                    "name": "serde",
                    "version": "1.0.0",
                    "license": "MIT OR Apache-2.0",
                    "license_texts": [
                        {
                            "name": "MIT",
                            "text": "MIT text"
                        }
                    ]
                }
            ])
        );
    }
}
