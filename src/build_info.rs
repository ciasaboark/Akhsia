/// Metadata embedded by the target-specific release build scripts.
///
/// Development builds use placeholder values. Release artifacts should be built
/// through `scripts/build-<target os>-<target package>-<target arch>.*`, which
/// sets these values before compiling the application binary.
#[allow(dead_code)]
pub(crate) const BUILD_TIMESTAMP_UTC: &str = env!("AKHSIA_BUILD_TIMESTAMP_UTC");

/// Release target name used by the script that compiled this binary.
#[allow(dead_code)]
pub(crate) const RELEASE_TARGET: &str = env!("AKHSIA_RELEASE_TARGET");

/// Returns true when the current build target is the AppImage release target.
pub(crate) fn is_appimage_release_target() -> bool {
    RELEASE_TARGET.contains("appimage")
}
