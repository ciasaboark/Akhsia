//! Writes the release manifest (`latest.json`) that the program reads to find updates.
//!
//! ```text
//! cargo run --bin update_manifest -- --version 0.1.2 [--notes "What changed"] [--out latest.json] \
//!     --package linux-x86_64-appimage dist/akhsia_0.1.2_x86_64.AppImage https://…/akhsia_0.1.2_x86_64.AppImage \
//!     --package windows-x86_64-nsis   dist/Akhsia_0.1.2_x64-setup.exe    https://…/Akhsia_0.1.2_x64-setup.exe
//! ```
//!
//! Each `--package` names the package key (`<os>-<arch>-<kind>`, see src/app_update/manifest.rs), the release file, and
//! the address it will be served from. The file's signature is read from the `.sig` file beside it, which
//! `cargo packager` writes when signing is set up (or `cargo packager signer sign <file>`). The manifest is written to
//! standard output unless `--out` is given.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

const KINDS: [&str; 3] = ["appimage", "nsis", "portable"];

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("update_manifest: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: Vec<String>) -> Result<(), String> {
    let mut version = None;
    let mut notes = String::new();
    let mut out = None;
    let mut packages = BTreeMap::new();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let mut value = |name: &str| arguments.next().ok_or_else(|| format!("{name} needs a value"));
        match argument.as_str() {
            "--version" => version = Some(value("--version")?),
            "--notes" => notes = value("--notes")?,
            "--out" => out = Some(PathBuf::from(value("--out")?)),
            "--package" => {
                let key = value("--package")?;
                let file = PathBuf::from(value("--package")?);
                let url = value("--package")?;
                if !KINDS.iter().any(|kind| key.ends_with(&format!("-{kind}"))) || key.split('-').count() < 3 {
                    eprintln!("update_manifest: warning: {key} is not a known package kind ({})", KINDS.join(", "));
                }
                if !file.is_file() {
                    return Err(format!("{} is not a file", file.display()));
                }
                let signature_path = PathBuf::from(format!("{}.sig", file.display()));
                let signature = std::fs::read_to_string(&signature_path)
                    .map_err(|error| format!("cannot read the signature {}: {error}", signature_path.display()))?;
                packages.insert(key, serde_json::json!({ "url": url, "signature": signature.trim() }));
            }
            "--help" | "-h" => {
                println!("{}", include_str!("update_manifest.rs").lines().take(13).collect::<Vec<_>>().join("\n"));
                return Ok(());
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let version = version.ok_or("--version is required")?;
    if packages.is_empty() {
        return Err("at least one --package is required".to_owned());
    }
    let manifest = serde_json::json!({
        "version": version,
        "notes": notes,
        "pub_date": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "packages": packages,
    });
    let text = serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())? + "\n";
    match out {
        Some(path) => std::fs::write(&path, text).map_err(|error| format!("cannot write {}: {error}", path.display())),
        None => {
            print!("{text}");
            Ok(())
        }
    }
}
