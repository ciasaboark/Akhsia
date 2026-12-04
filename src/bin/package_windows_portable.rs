use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[path = "../windows_runtime.rs"]
mod windows_runtime;

const RELEASE_BINARY: &str = "target/release/akhsia.exe";
const THUMBNAIL_HANDLER: &str = "target/release/akhsia_thumbnail.dll";
const STAGE_DIR: &str = "dist/windows-portable/Akhsia";
const UNINSTALL_INCLUDE: &str = "dist/windows-portable/uninstall-files.nsh";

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

    // build.rs regenerates the credits and translation catalogs for this build.
    // Build the app explicitly so portable_config reaches the packaged binary,
    // rather than only a helper launched by Cargo.
    let mut build = Command::new("cargo");
    build.args(["build", "--release", "--bin", "akhsia"]);
    // Installed applications keep preferences in the user profile, since their
    // program directory may be read-only. Both distributions share resource staging.
    if !env::args().any(|argument| argument == "--installed") {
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

    reset_stage_dir(Path::new(STAGE_DIR))?;
    copy_file(RELEASE_BINARY, Path::new(STAGE_DIR).join("Akhsia.exe"))?;
    // The installer registers the handler itself. A portable copy offers it as a switch in Preferences.
    copy_file(THUMBNAIL_HANDLER, Path::new(STAGE_DIR).join("akhsia_thumbnail.dll"))?;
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
    write_uninstall_file_list(Path::new(STAGE_DIR), Path::new(UNINSTALL_INCLUDE))?;

    println!("Windows portable release staged at {STAGE_DIR}");
    Ok(())
}

/// Generates NSIS commands for removing only files that were part of the package.
fn write_uninstall_file_list(stage_dir: &Path, include_path: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    let mut directories = Vec::new();
    collect_stage_paths(stage_dir, stage_dir, &mut files, &mut directories)?;
    files.sort();
    // Deepest directories first so each empty directory can be removed safely.
    directories.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    // The version of the program, for the installer to show in Settings and on the setup file.
    let mut contents = format!(
        "!define AKHSIA_VERSION \"{}\"\n!define AKHSIA_VERSION_NUMERIC \"{}\"\n",
        env!("CARGO_PKG_VERSION"),
        numeric_version(env!("CARGO_PKG_VERSION"))
    );
    contents.push_str("!macro AkhsiaDeleteInstalledFiles\n");
    for path in files {
        contents.push_str(&format!("  Delete \"$INSTDIR\\{}\"\n", nsis_relative(&path)));
    }
    for path in directories {
        contents.push_str(&format!("  RMDir \"$INSTDIR\\{}\"\n", nsis_relative(&path)));
    }
    contents.push_str("!macroend\n");
    if let Some(parent) = include_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("unable to create {}: {error}", parent.display()))?;
    }
    fs::write(include_path, contents)
        .map_err(|error| format!("unable to write {}: {error}", include_path.display()))
}

/// A version as four numbers, the form that a Windows file version must have: `0.1.0` is `0.1.0.0`, and
/// `1.2.3-beta.1` is `1.2.3.0`. A part that is not a number counts as 0, and parts past the fourth are left out.
fn numeric_version(version: &str) -> String {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut parts: Vec<u32> = core.split('.').map(|part| part.parse().unwrap_or(0)).collect();
    parts.resize(4, 0);
    parts.iter().take(4).map(u32::to_string).collect::<Vec<_>>().join(".")
}

/// Collects files and directories relative to the package root for the NSIS include.
fn collect_stage_paths(
    root: &Path,
    current: &Path,
    files: &mut Vec<PathBuf>,
    directories: &mut Vec<PathBuf>,
) -> Result<(), String> {
    for entry in fs::read_dir(current)
        .map_err(|error| format!("unable to read {}: {error}", current.display()))?
    {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .map_err(|error| format!("package entry is outside its root: {error}"))?
            .to_path_buf();
        if entry.file_type().map_err(|error| error.to_string())?.is_dir() {
            collect_stage_paths(root, &path, files, directories)?;
            directories.push(relative);
        } else if path.is_file() {
            files.push(relative);
        }
    }
    Ok(())
}

/// Escapes NSIS variable markers in a quoted relative package path.
fn nsis_relative(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").replace('$', "$$")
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

    /// A Windows file version has exactly four numbers, whatever the package version looks like.
    #[test]
    fn versions_become_four_numbers() {
        assert_eq!(numeric_version("0.1.0"), "0.1.0.0");
        assert_eq!(numeric_version("1.2.3-beta.1"), "1.2.3.0");
        assert_eq!(numeric_version("2.0"), "2.0.0.0");
        assert_eq!(numeric_version("1.2.3.4.5"), "1.2.3.4");
        assert_eq!(numeric_version("1.x.3"), "1.0.3.0");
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
}
