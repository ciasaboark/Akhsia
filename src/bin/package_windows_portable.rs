use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[path = "../windows_runtime.rs"]
mod windows_runtime;

const RELEASE_BINARY: &str = "target/release/akhsia.exe";
const THUMBNAIL_HANDLER: &str = "target/release/akhsia_thumbnail.dll";
const UPDATER_BINARY: &str = "target/release/akhsia-updater.exe";
const STAGE_DIR: &str = "dist/windows-portable/Akhsia";
/// The folder the program files sit in, inside the portable zip.
const ZIP_FOLDER: &str = "Akhsia";

/// Builds and stages a Windows portable release directory, then writes it as a zip.
///
/// The portable release is the zip (`dist/windows-portable/Akhsia-<version>-portable-x64.zip`). Its files sit in one
/// `Akhsia/` folder, so a person can drag that folder out whole; when Akhsia updates itself, it leaves that folder out
/// as it unpacks the zip (src/app_update/portable.rs). The folder stays in place beside it, because the
/// cargo-packager installer (Packager.windows.toml) is built from that folder.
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

    // build.rs regenerates the credits and translation catalogs for this build.
    // Build the app explicitly so portable_config reaches the packaged binary,
    // rather than only a helper launched by Cargo.
    let mut build = Command::new("cargo");
    build.args(["build", "--release", "--bin", "akhsia"]);
    // Installed applications keep preferences in the user profile, since their
    // program directory may be read-only. Both distributions share resource staging.
    let portable = !env::args().any(|argument| argument == "--installed");
    if portable {
        build.args(["--features", "portable_config"]);
    }
    run_command(
        &mut build,
        "generate credits and build the Windows release binary",
    )?;

    // The Explorer thumbnail handler is a separate DLL with no GTK, so it is built on its own.
    run_command(
        Command::new("cargo").args(["build", "--release", "-p", "akhsia-thumbnail-windows"]),
        "build the Windows thumbnail handler",
    )?;

    if portable {
        // The helper that swaps the program files during an update. Only the portable release uses it.
        run_command(
            Command::new("cargo").args(["build", "--release", "-p", "akhsia-updater", "--bin", "akhsia-updater"]),
            "build the portable updater",
        )?;
    }

    reset_stage_dir(Path::new(STAGE_DIR))?;
    copy_file(RELEASE_BINARY, Path::new(STAGE_DIR).join("Akhsia.exe"))?;
    // The installer registers the handler itself. A portable copy offers it as a switch in Preferences.
    copy_file(THUMBNAIL_HANDLER, Path::new(STAGE_DIR).join("akhsia_thumbnail.dll"))?;
    if portable {
        copy_file(UPDATER_BINARY, Path::new(STAGE_DIR).join("akhsia-updater.exe"))?;
    }
    copy_file("LICENSE.md", Path::new(STAGE_DIR).join("LICENSE.md"))?;
    copy_optional_runtime_files(Path::new(STAGE_DIR))?;
    stage_locale_catalogs(Path::new("target/locale"), Path::new(STAGE_DIR))?;
    let fonts = Path::new(STAGE_DIR).join("fonts");
    fs::create_dir_all(&fonts).map_err(|error| format!("Cannot create font directory: {error}"))?;
    copy_dir_contents(Path::new("target/fonts"), &fonts)?;
    let system_root = env::var_os("SystemRoot").ok_or("SystemRoot is not defined")?;
    windows_runtime::validate(
        Path::new(STAGE_DIR),
        &PathBuf::from(system_root).join("System32"),
    )?;

    println!("Windows portable release staged at {STAGE_DIR}");
    if portable {
        let zip_path = PathBuf::from(format!(
            "dist/windows-portable/Akhsia-{}-portable-x64.zip",
            env!("CARGO_PKG_VERSION")
        ));
        write_portable_zip(Path::new(STAGE_DIR), &zip_path)?;
        println!("Windows portable release written to {}", zip_path.display());
    }
    Ok(())
}

/// Writes the staged files as a zip, in an `Akhsia/` folder, with paths relative to the stage folder and forward
/// slashes. The zip is written to a
/// temporary name first, so an interrupted run never leaves a finished-looking but partial release.
fn write_portable_zip(stage_dir: &Path, zip_path: &Path) -> Result<(), String> {
    let temporary = zip_path.with_extension("zip.partial");
    let file = fs::File::create(&temporary)
        .map_err(|error| format!("unable to create {}: {error}", temporary.display()))?;
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut files = Vec::new();
    collect_files(stage_dir, Path::new(""), &mut files)?;
    files.sort();
    for relative in &files {
        let name = std::iter::once(ZIP_FOLDER.to_owned())
            .chain(relative.components().map(|part| part.as_os_str().to_string_lossy().into_owned()))
            .collect::<Vec<_>>()
            .join("/");
        writer
            .start_file(name.as_str(), options)
            .map_err(|error| format!("unable to add {name} to the zip: {error}"))?;
        let mut source = fs::File::open(stage_dir.join(relative))
            .map_err(|error| format!("unable to read {name}: {error}"))?;
        std::io::copy(&mut source, &mut writer).map_err(|error| format!("unable to write {name}: {error}"))?;
    }
    let file = writer.finish().map_err(|error| format!("unable to finish the zip: {error}"))?;
    file.sync_all().map_err(|error| format!("unable to save the zip: {error}"))?;
    drop(file);
    fs::rename(&temporary, zip_path)
        .map_err(|error| format!("unable to move the zip into place: {error}"))
}

/// Every file under `root`, relative to `root`.
fn collect_files(root: &Path, relative: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(root.join(relative))
        .map_err(|error| format!("unable to read {}: {error}", root.display()))?
    {
        let entry = entry.map_err(|error| format!("unable to read an entry under {}: {error}", root.display()))?;
        let child = relative.join(entry.file_name());
        let file_type = entry.file_type().map_err(|error| format!("unable to inspect {}: {error}", child.display()))?;
        if file_type.is_dir() {
            collect_files(root, &child, files)?;
        } else if file_type.is_file() {
            files.push(child);
        }
    }
    Ok(())
}

/// Stages Akhsia's generated catalogs where runtime locale discovery expects them.
/// Missing catalogs must fail packaging rather than silently falling back to a
/// build-machine path that will not exist on the recipient's computer.
fn stage_locale_catalogs(source_dir: &Path, stage_dir: &Path) -> Result<(), String> {
    let locale_dir = stage_dir.join("locale");
    fs::create_dir_all(&locale_dir)
        .map_err(|error| format!("unable to create {}: {error}", locale_dir.display()))?;
    copy_dir_contents(source_dir, &locale_dir)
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
        return Err(String::from(
            "AKHSIA_WINDOWS_RUNTIME_DIR must name a prepared runtime with DLLs at its root and GTK data directories alongside them.",
        ));
    };

    let runtime_dir = PathBuf::from(runtime_dir);
    if !runtime_dir.is_dir() {
        return Err(format!(
            "AKHSIA_WINDOWS_RUNTIME_DIR does not point to a directory: {}",
            runtime_dir.display()
        ));
    }

    for required in [
        "gtk-4-1.dll",
        "adwaita-1-0.dll",
        "gtksourceview-5-0.dll",
        "intl.dll",
        "share/glib-2.0/schemas/gschemas.compiled",
    ] {
        if !runtime_dir.join(required).is_file() {
            return Err(format!(
                "Runtime is missing {required}. Prepare DLLs at the runtime root, not under bin/."
            ));
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Check the complete nested catalog layout, including a non-ASCII output
    /// path, so a portable package does not depend on the build machine's locale
    /// directory or lose the LC_MESSAGES directory during copying.
    #[test]
    fn portable_catalogs_preserve_the_runtime_directory_layout() {
        let root = env::temp_dir().join(format!("akhsia-catalogs-{}", uuid::Uuid::new_v4()));
        let source = root.join("build/locale");
        let stage = root.join("portable-é");
        for locale in ["en_US", "es", "fr", "de"] {
            let catalog = source.join(locale).join("LC_MESSAGES/akhsia.mo");
            fs::create_dir_all(catalog.parent().unwrap()).unwrap();
            fs::write(catalog, locale.as_bytes()).unwrap();
        }

        stage_locale_catalogs(&source, &stage)
            .expect("Generated catalogs should stage successfully.");
        // Remove the source before checking the package. A developer's machine
        // must not hide missing resources by supplying the original build files.
        fs::remove_dir_all(&source).unwrap();
        for locale in ["en_US", "es", "fr", "de"] {
            let catalog = stage
                .join("locale")
                .join(locale)
                .join("LC_MESSAGES/akhsia.mo");
            assert_eq!(fs::read(catalog).unwrap(), locale.as_bytes());
        }
        fs::remove_dir_all(root).unwrap();
    }

    /// A successful packaging message is misleading when no generated catalog
    /// directory exists. Preserve the error so callers cannot ship that output.
    #[test]
    fn missing_generated_catalogs_fail_staging() {
        let root =
            env::temp_dir().join(format!("akhsia-missing-catalogs-{}", uuid::Uuid::new_v4()));
        assert!(stage_locale_catalogs(&root.join("missing"), &root.join("stage")).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    /// The zip holds the staged files in one Akhsia folder, with forward slashes between folders, and the same bytes
    /// as the staged files.
    #[test]
    fn the_portable_zip_holds_the_stage_files_in_an_akhsia_folder() {
        let root = env::temp_dir().join(format!("akhsia-portable-zip-{}", uuid::Uuid::new_v4()));
        let stage = root.join("stage");
        fs::create_dir_all(stage.join("locale/en_US/LC_MESSAGES")).unwrap();
        fs::write(stage.join("Akhsia.exe"), b"program").unwrap();
        fs::write(stage.join("locale/en_US/LC_MESSAGES/akhsia.mo"), b"catalog").unwrap();
        let zip_path = root.join("release.zip");

        write_portable_zip(&stage, &zip_path).expect("the zip should be written");

        let mut archive = zip::ZipArchive::new(fs::File::open(&zip_path).unwrap()).unwrap();
        let mut names: Vec<String> = archive.file_names().map(str::to_owned).collect();
        names.sort();
        assert_eq!(names, vec!["Akhsia/Akhsia.exe", "Akhsia/locale/en_US/LC_MESSAGES/akhsia.mo"]);
        let mut contents = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("Akhsia/Akhsia.exe").unwrap(), &mut contents).unwrap();
        assert_eq!(contents, "program");
        assert!(!zip_path.with_extension("zip.partial").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
