use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[path = "src/build_support.rs"]
mod build_support;

/// Translation catalogs that must be present and compile successfully.
///
/// The first value is the source `.po` file stem under `po/`. The second value
/// is the gettext locale directory name used at runtime.
const EXPECTED_TRANSLATIONS: &[(&str, &str)] = &[
    ("en_US", "en_US"),
    ("akhsia_es", "es"),
    ("akhsia_fr", "fr"),
    ("akhsia_de", "de"),
];

/// gettext domain used by Akhsia runtime localization.
const TEXT_DOMAIN: &str = "akhsia";

/// Placeholder value embedded into normal development builds.
const DEV_BUILD_VALUE: &str = "dev";

/// Embeds the Windows version information, which the shell and the system print dialog
/// read to name the application. Other platforms have nothing to embed.
#[cfg(windows)]
fn embed_windows_version_info() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    // The icon of the program, which Explorer, the taskbar and the Start menu shortcut show. Made from the PNG icons
    // by scripts\make-windows-icon.ps1.
    println!("cargo:rerun-if-changed=packaging/icons/akhsia.ico");
    resource.set_icon("packaging/icons/akhsia.ico");
    // The manifest makes the program draw at each monitor's scale, so the page sets and icons are not stretched and
    // blurred on a scaled display (issue #59).
    println!("cargo:rerun-if-changed=packaging/windows/akhsia.manifest");
    resource.set_manifest_file("packaging/windows/akhsia.manifest");
    resource
        .set("FileDescription", "Akhsia")
        .set("ProductName", "Akhsia")
        .set("InternalName", "akhsia")
        .set("OriginalFilename", "akhsia.exe")
        .set("CompanyName", "Phobotic");
    if let Err(error) = resource.compile() {
        // A missing resource compiler must not stop the build; the exe just lacks the details.
        println!("cargo:warning=Windows version information was not embedded: {error}");
    }
}

#[cfg(not(windows))]
fn embed_windows_version_info() {}

/// Compiles and verifies gettext catalogs as part of the Rust build.
fn main() {
    embed_windows_version_info();
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by Cargo"));
    let target_dir = target_dir(&manifest_dir);
    let locale_dir = generated_locale_dir(&manifest_dir);
    let font_output_dir = target_dir.join("fonts");
    let generated_dir = target_dir.join("generated");
    let font_credits_path = generated_dir.join("font_credits.rs");

    println!("cargo:rerun-if-env-changed=AKHSIA_BUILD_TIMESTAMP_UTC");
    println!("cargo:rerun-if-env-changed=AKHSIA_RELEASE_TARGET");
    println!("cargo:rerun-if-changed=assets/fonts");
    println!("cargo:rerun-if-changed=po");
    println!("cargo:rustc-env=AKHSIA_GETTEXT_DOMAIN={TEXT_DOMAIN}");
    println!("cargo:rustc-env=AKHSIA_LOCALE_DIR={}", locale_dir.display());
    println!(
        "cargo:rustc-env=AKHSIA_BUNDLED_FONT_DIR={}",
        font_output_dir.display()
    );
    println!(
        "cargo:rustc-env=AKHSIA_FONT_CREDITS_RS={}",
        font_credits_path.display()
    );
    println!(
        "cargo:rustc-env=AKHSIA_BUILD_TIMESTAMP_UTC={}",
        release_env_value("AKHSIA_BUILD_TIMESTAMP_UTC")
    );
    println!(
        "cargo:rustc-env=AKHSIA_RELEASE_TARGET={}",
        release_env_value("AKHSIA_RELEASE_TARGET")
    );

    build_support::stage_bundled_fonts(&manifest_dir, &font_output_dir, &font_credits_path)
        .unwrap_or_else(|error| panic!("{error}"));
    build_support::generate_about_credits_json().unwrap_or_else(|error| panic!("{error}"));
    compile_expected_translations(&manifest_dir, &locale_dir);
    compile_icon_resources(&manifest_dir, &generated_dir);
}

/// Bundles the custom icons into a GResource file that the application embeds.
fn compile_icon_resources(manifest_dir: &Path, generated_dir: &Path) {
    let resource_dir = manifest_dir.join("resources");
    let xml_path = resource_dir.join("akhsia.gresource.xml");
    let output_path = generated_dir.join("akhsia.gresource");
    println!("cargo:rerun-if-changed=resources");
    println!("cargo:rustc-env=AKHSIA_GRESOURCE={}", output_path.display());
    fs::create_dir_all(generated_dir).expect("generated resource directory should be creatable");

    /*
     * glib-compile-resources ships with the GLib development files that building
     * the GTK application already needs, so it is available wherever this builds.
     */
    let output = Command::new("glib-compile-resources")
        .arg("--sourcedir")
        .arg(&resource_dir)
        .arg("--target")
        .arg(&output_path)
        .arg(&xml_path)
        .stderr(Stdio::piped())
        .output()
        .unwrap_or_else(|error| {
            panic!("unable to run glib-compile-resources while bundling icons: {error}. Install the GLib development tools.")
        });
    if !output.status.success() {
        panic!(
            "glib-compile-resources failed:\n{}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
}

/// Returns the stable generated target path used by both dev runs and packaging.
fn target_dir(manifest_dir: &Path) -> PathBuf {
    /*
     * OUT_DIR is not stable enough for packagers to collect as a resource.
     * Writing under target keeps generated binary data out of source control
     * while giving packaging steps a predictable directory to include.
     */
    env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("target"))
}

/// Reads release metadata supplied by target build scripts.
fn release_env_value(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| String::from(DEV_BUILD_VALUE))
}

/// Returns the stable generated locale path used by both dev runs and packaging.
fn generated_locale_dir(manifest_dir: &Path) -> PathBuf {
    target_dir(manifest_dir).join("locale")
}

/// Compiles every expected PO file into the runtime gettext directory.
fn compile_expected_translations(manifest_dir: &Path, locale_dir: &Path) {
    for (po_stem, locale_name) in EXPECTED_TRANSLATIONS {
        let po_path = manifest_dir.join("po").join(format!("{po_stem}.po"));
        println!("cargo:rerun-if-changed={}", po_path.display());

        if !po_path.is_file() {
            panic!(
                "missing expected translation catalog: {}",
                po_path.display()
            );
        }

        let output_dir = locale_dir.join(locale_name).join("LC_MESSAGES");
        fs::create_dir_all(&output_dir).unwrap_or_else(|error| {
            panic!(
                "unable to create gettext output directory {}: {error}",
                output_dir.display()
            )
        });

        let mo_path = output_dir.join(format!("{TEXT_DOMAIN}.mo"));
        compile_po_file(&po_path, &mo_path);
        verify_compiled_catalog(&mo_path);
    }
}

/// Runs msgfmt for one PO file and writes the compiled MO file.
fn compile_po_file(po_path: &Path, mo_path: &Path) {
    /*
     * msgfmt is the canonical validator/compiler for PO files. Running it here
     * catches broken placeholders, malformed entries, and encoding issues before
     * the application is packaged.
     */
    let output = Command::new("msgfmt")
        .arg("--check")
        .arg(po_path)
        .arg("-o")
        .arg(mo_path)
        .stderr(Stdio::piped())
        .output()
        .unwrap_or_else(|error| {
            panic!(
                "unable to run msgfmt while compiling {}: {error}. Install gettext/msgfmt.",
                po_path.display()
            )
        });

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!(
            "msgfmt failed for {}:\n{}",
            po_path.display(),
            stderr.trim()
        );
    }
}

/// Verifies that msgfmt produced a non-empty MO file.
fn verify_compiled_catalog(mo_path: &Path) {
    let metadata = fs::metadata(mo_path).unwrap_or_else(|error| {
        panic!(
            "compiled translation was not created at {}: {error}",
            mo_path.display()
        )
    });

    if metadata.len() == 0 {
        panic!("compiled translation is empty: {}", mo_path.display());
    }

    if mo_path.extension() != Some(OsStr::new("mo")) {
        panic!(
            "compiled translation has unexpected extension: {}",
            mo_path.display()
        );
    }
}
