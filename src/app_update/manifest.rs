//! The release manifest: one file, `latest.json`, that describes the newest release for every package.
//!
//! ```json
//! {
//!   "version": "0.1.2",
//!   "notes": "What changed, in a sentence or two.",
//!   "pub_date": "2026-12-15T00:00:00Z",
//!   "packages": {
//!     "linux-x86_64-appimage":   { "url": "https://…/akhsia_0.1.2_x86_64.AppImage", "signature": "…" },
//!     "windows-x86_64-nsis":     { "url": "https://…/Akhsia_0.1.2_x64-setup.exe",   "signature": "…" },
//!     "windows-x86_64-portable": { "url": "https://…/Akhsia-0.1.2-portable-x64.zip", "signature": "…" }
//!   }
//! }
//! ```
//!
//! Each package is keyed `<os>-<arch>-<kind>`, where `<os>` and `<arch>` are Rust's names for the platform
//! (`std::env::consts::OS` and `ARCH`: `linux`, `windows`, `macos`; `x86_64`, `aarch64`) and `<kind>` is how the copy was
//! installed. A copy only ever reads its own key, so a release can leave out any package, and new kinds (a macOS app
//! bundle, say `macos-aarch64-app`) are added without changing the format. `signature` is the base64 of the minisign
//! signature file that `cargo packager` writes beside each release file (`.sig`).

use std::collections::BTreeMap;

use semver::Version;
use serde::{Deserialize, Serialize};

/// The newest release, as the release server describes it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Manifest {
    /// The release's version, as semver.
    pub(crate) version: String,
    /// A short description of the release. Not shown yet.
    #[serde(default)]
    pub(crate) notes: String,
    /// When the release was published, as RFC 3339. Not used yet.
    #[serde(default)]
    pub(crate) pub_date: String,
    /// The release file of each package, by key.
    pub(crate) packages: BTreeMap<String, PackageFile>,
}

/// One package's release file.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct PackageFile {
    /// Where to download the file.
    pub(crate) url: String,
    /// The minisign signature of the file, as base64 of the `.sig` file.
    pub(crate) signature: String,
}

/// What the manifest offers to a copy of the program.
#[derive(Debug)]
pub(crate) enum Offer {
    /// The manifest's release is not newer than the running version.
    UpToDate,
    /// The release is newer, but has no file for this package.
    NotForThisPackage(Version),
    /// The release is newer and has a file for this package.
    Newer(Version, PackageFile),
}

/// The key of a package in the manifest.
pub(crate) fn package_key(os: &str, arch: &str, kind: &str) -> String {
    format!("{os}-{arch}-{kind}")
}

impl Manifest {
    /// Reads a manifest from its JSON text.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| format!("the release manifest could not be read: {error}"))
    }

    /// What this manifest offers to a copy that runs `running` and was installed as the package `key`.
    pub(crate) fn offer(&self, key: &str, running: &Version) -> Result<Offer, String> {
        let offered = Version::parse(&self.version)
            .map_err(|error| format!("the release manifest's version {:?} cannot be read: {error}", self.version))?;
        if offered <= *running {
            return Ok(Offer::UpToDate);
        }
        Ok(match self.packages.get(key) {
            Some(file) => Offer::Newer(offered, file.clone()),
            None => Offer::NotForThisPackage(offered),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "version": "0.2.0",
        "notes": "Sample",
        "packages": {
            "linux-x86_64-appimage": { "url": "https://example.invalid/a.AppImage", "signature": "c2ln" },
            "windows-x86_64-portable": { "url": "https://example.invalid/p.zip", "signature": "c2ln" }
        }
    }"#;

    fn running(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn keys_join_platform_and_kind() {
        assert_eq!(package_key("linux", "x86_64", "appimage"), "linux-x86_64-appimage");
        assert_eq!(package_key("macos", "aarch64", "app"), "macos-aarch64-app");
    }

    #[test]
    fn a_newer_release_is_offered_to_a_package_it_has_a_file_for() {
        let manifest = Manifest::parse(SAMPLE).unwrap();
        match manifest.offer("linux-x86_64-appimage", &running("0.1.9")).unwrap() {
            Offer::Newer(version, file) => {
                assert_eq!(version, running("0.2.0"));
                assert_eq!(file.url, "https://example.invalid/a.AppImage");
            }
            other => panic!("expected a newer release, got {other:?}"),
        }
    }

    #[test]
    fn a_package_without_a_file_is_told_so() {
        let manifest = Manifest::parse(SAMPLE).unwrap();
        assert!(matches!(
            manifest.offer("windows-x86_64-nsis", &running("0.1.0")).unwrap(),
            Offer::NotForThisPackage(_)
        ));
    }

    #[test]
    fn the_same_or_an_older_release_is_up_to_date() {
        let manifest = Manifest::parse(SAMPLE).unwrap();
        assert!(matches!(manifest.offer("linux-x86_64-appimage", &running("0.2.0")).unwrap(), Offer::UpToDate));
        assert!(matches!(manifest.offer("linux-x86_64-appimage", &running("0.3.0")).unwrap(), Offer::UpToDate));
    }

    #[test]
    fn a_manifest_without_packages_or_with_a_bad_version_is_refused() {
        assert!(Manifest::parse(r#"{ "version": "0.2.0" }"#).is_err());
        let manifest = Manifest::parse(r#"{ "version": "two", "packages": {} }"#).unwrap();
        assert!(manifest.offer("linux-x86_64-appimage", &running("0.1.0")).is_err());
    }
}
