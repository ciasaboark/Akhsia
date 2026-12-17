//! How this copy of the program was installed, and the part of an update that depends on it.
//!
//! Everything up to a verified download is the same for every package (see the module above). What follows is the
//! package's own: [`Package::prepare`] gets the update ready without changing the install, and the step it returns
//! puts it in place and restarts. The loop guard records the attempt between the two.
//!
//! To support another package, such as a macOS app bundle:
//!
//! 1. add a variant, and detect it in [`Package::detect`],
//! 2. give it a manifest kind (the key is `<os>-<arch>-<kind>`, so a macOS bundle could be `app`),
//! 3. give it its step count, and a module with its `prepare`.

/// What is left of an install once it is prepared: it puts the update in place and starts the restart.
pub(crate) type InstallStep = Box<dyn FnOnce() -> Result<(), String> + Send>;

/// How this copy of the program was installed. It decides which file of a release this copy uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Package {
    /// A Linux AppImage. `APPIMAGE` is set by the AppImage runtime to the file that is running.
    AppImage,
    /// A Windows install made by the NSIS setup program.
    NsisSetup,
    /// A Windows portable folder (the `portable_config` feature).
    Portable,
}

impl Package {
    /// This copy's package, or None when it cannot update itself (a build run from the source tree, or a platform that
    /// has no package yet).
    pub(crate) fn detect() -> Option<Self> {
        if std::env::var_os("APPIMAGE").is_some() {
            Some(Self::AppImage)
        } else if cfg!(all(windows, feature = "portable_config")) {
            Some(Self::Portable)
        } else if cfg!(windows) {
            Some(Self::NsisSetup)
        } else {
            None
        }
    }

    /// The last part of the package's manifest key.
    fn kind(self) -> &'static str {
        match self {
            Self::AppImage => "appimage",
            Self::NsisSetup => "nsis",
            Self::Portable => "portable",
        }
    }

    /// The package's key in the release manifest, for the platform this copy was built for.
    pub(crate) fn manifest_key(self) -> String {
        super::manifest::package_key(std::env::consts::OS, std::env::consts::ARCH, self.kind())
    }

    /// How many steps the install shows, from the download (step 1) and the signature check (step 2) to the last.
    pub(crate) fn steps(self) -> usize {
        match self {
            // Download, verify, install, restart.
            Self::AppImage => 4,
            // Download, verify, run the installer.
            Self::NsisSetup => 3,
            // Download, verify, extract, install, restart.
            Self::Portable => 5,
        }
    }

    /// Whether this release may be installed. A portable copy does not try a release again that the updater rolled
    /// back, or the same failure would repeat at every start.
    pub(crate) fn accepts(self, version: &str) -> bool {
        match self {
            Self::Portable => super::portable::accepts(version),
            Self::AppImage | Self::NsisSetup => true,
        }
    }

    /// Gets the verified download ready to install, without changing the install. Returns the step that installs it,
    /// or None when the user cancelled.
    pub(crate) fn prepare(self, version: &str, bytes: Vec<u8>) -> Result<Option<InstallStep>, String> {
        let steps = self.steps();
        match self {
            Self::AppImage => super::appimage::prepare(version, bytes, steps),
            Self::NsisSetup => super::nsis::prepare(version, bytes, steps),
            Self::Portable => super::portable::prepare(version, bytes, steps),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_name_the_platform_and_the_package() {
        let os = std::env::consts::OS;
        let arch = std::env::consts::ARCH;
        assert_eq!(Package::AppImage.manifest_key(), format!("{os}-{arch}-appimage"));
        assert_eq!(Package::NsisSetup.manifest_key(), format!("{os}-{arch}-nsis"));
        assert_eq!(Package::Portable.manifest_key(), format!("{os}-{arch}-portable"));
    }

    #[test]
    fn every_package_counts_at_least_the_download_and_the_check() {
        for package in [Package::AppImage, Package::NsisSetup, Package::Portable] {
            assert!(package.steps() >= 3, "{package:?}");
        }
    }
}
