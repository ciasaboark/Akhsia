use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const RELEASE_BINARY: &str = "target/release/akhsia.exe";
const STAGE_DIR: &str = "dist/windows-portable/Akhsia";

/// Builds and stages a Windows portable release directory.
///
/// `cargo-packager` 0.11 does not expose a portable zip/archive format for
/// Windows. This helper keeps the first portable pipeline deterministic by
/// producing the folder that will later be zipped or fed into an installer.
fn main() -> ExitCode {
    match package_windows_portable() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Unable to package Windows portable build: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Generates build metadata, builds the release binary, and stages output files.
fn package_windows_portable() -> Result<(), String> {
    if !cfg!(windows) {
        return Err(String::from(
            "Windows portable packaging must be run on Windows so GTK runtime paths and .exe outputs match the target OS.",
        ));
    }

    run_command(
        Command::new("cargo").args([
            "run",
            "--bin",
            "generate_about_credits",
            "--",
            "--build-release",
        ]),
        "generate credits and build the Windows release binary",
    )?;

    reset_stage_dir(Path::new(STAGE_DIR))?;
    copy_file(RELEASE_BINARY, Path::new(STAGE_DIR).join("Akhsia.exe"))?;
    copy_file("LICENSE.md", Path::new(STAGE_DIR).join("LICENSE.md"))?;
    copy_optional_runtime_files(Path::new(STAGE_DIR))?;

    println!("Windows portable release staged at {STAGE_DIR}");
    Ok(())
}

/// Runs a command and converts a failed status into a readable error.
fn run_command(command: &mut Command, description: &str) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("unable to {description}: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "unable to {description}; command exited with {status}"
        ))
    }
}

/// Recreates the stage directory from scratch.
fn reset_stage_dir(stage_dir: &Path) -> Result<(), String> {
    if stage_dir.exists() {
        fs::remove_dir_all(stage_dir)
            .map_err(|error| format!("unable to remove {}: {error}", stage_dir.display()))?;
    }
    fs::create_dir_all(stage_dir)
        .map_err(|error| format!("unable to create {}: {error}", stage_dir.display()))
}

/// Copies one file into the portable stage directory.
fn copy_file(source: impl AsRef<Path>, target: impl AsRef<Path>) -> Result<(), String> {
    let source = source.as_ref();
    let target = target.as_ref();
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("unable to create {}: {error}", parent.display()))?;
    }
    fs::copy(source, target).map(|_| ()).map_err(|error| {
        format!(
            "unable to copy {} to {}: {error}",
            source.display(),
            target.display()
        )
    })
}

/// Copies manually staged GTK runtime files when `AKHSIA_WINDOWS_RUNTIME_DIR` is set.
///
/// The first pass keeps runtime staging explicit because GTK requires data
/// directories that cannot be discovered from DLL imports alone.
fn copy_optional_runtime_files(stage_dir: &Path) -> Result<(), String> {
    let Ok(runtime_dir) = env::var("AKHSIA_WINDOWS_RUNTIME_DIR") else {
        println!(
            "AKHSIA_WINDOWS_RUNTIME_DIR is not set; staged Akhsia.exe without GTK runtime files."
        );
        return Ok(());
    };

    let runtime_dir = PathBuf::from(runtime_dir);
    if !runtime_dir.is_dir() {
        return Err(format!(
            "AKHSIA_WINDOWS_RUNTIME_DIR does not point to a directory: {}",
            runtime_dir.display()
        ));
    }

    copy_dir_contents(&runtime_dir, stage_dir)
}

/// Recursively copies all files from one directory into another directory.
fn copy_dir_contents(source_dir: &Path, target_dir: &Path) -> Result<(), String> {
    for entry in fs::read_dir(source_dir)
        .map_err(|error| format!("unable to read {}: {error}", source_dir.display()))?
    {
        let entry = entry.map_err(|error| {
            format!(
                "unable to read entry under {}: {error}",
                source_dir.display()
            )
        })?;
        let source = entry.path();
        let target = target_dir.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|error| format!("unable to inspect {}: {error}", entry.path().display()))?;

        if file_type.is_dir() {
            fs::create_dir_all(&target)
                .map_err(|error| format!("unable to create {}: {error}", target.display()))?;
            copy_dir_contents(&source, &target)?;
        } else if file_type.is_file() {
            copy_file(&source, &target)?;
        } else if entry.file_name() != OsStr::new(".") {
            println!("Skipping non-file runtime entry {}", source.display());
        }
    }

    Ok(())
}
