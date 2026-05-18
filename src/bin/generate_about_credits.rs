use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde_json::{Value, json};

const OUTPUT_PATH: &str = "src/generated/about_credits.json";

/// Builds the compact About-window credits file used by packaged artifacts.
///
/// This binary is intentionally separate from `build.rs` so normal development
/// builds do not pay the cost of scanning dependency licenses. The packager
/// runs this helper before `cargo build --release`.
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Unable to generate about credits: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Generates credits and optionally runs the release build for packaging.
fn run() -> Result<(), String> {
    let build_release = env::args().skip(1).any(|arg| arg == "--build-release");

    generate_about_credits()?;

    if build_release {
        run_release_build()?;
    }

    Ok(())
}

/// Runs `cargo-about`, converts its JSON output, and writes the generated file.
fn generate_about_credits() -> Result<(), String> {
    let raw_path = raw_output_path();
    run_cargo_about(&raw_path)?;

    let raw_json = fs::read_to_string(&raw_path)
        .map_err(|error| format!("unable to read {}: {error}", raw_path.display()))?;
    let cargo_about_json: Value = serde_json::from_str(&raw_json)
        .map_err(|error| format!("invalid cargo-about JSON: {error}"))?;
    let credits = convert_cargo_about_json(&cargo_about_json)?;
    let output_json = serde_json::to_string_pretty(&credits)
        .map_err(|error| format!("unable to serialize credits JSON: {error}"))?;

    fs::write(OUTPUT_PATH, format!("{output_json}\n"))
        .map_err(|error| format!("unable to write {OUTPUT_PATH}: {error}"))?;

    Ok(())
}

/// Runs the release build after generated credits have been refreshed.
fn run_release_build() -> Result<(), String> {
    let status = Command::new("cargo")
        .args(["build", "--release"])
        .status()
        .map_err(|error| format!("unable to run `cargo build --release`: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "`cargo build --release` failed with status {status}"
        ))
    }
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
            ]),
            "Generated credits should match the compact model consumed by the About window."
        );
    }
}
