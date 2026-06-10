# AppImage Desktop Integration for Akhsia

This document describes a proposed desktop integration strategy for the AppImage version of Akhsia. The goal is to support Linux desktop integration for `.akh` files while preserving the portable nature of AppImage distribution.

The integration should support:

- Registering the `.akh` file extension as a custom MIME type.
- Supplying a file icon for `.akh` files.
- Supplying an application icon for Akhsia.
- Optionally installing a `.desktop` launcher.
- Optionally making Akhsia the default application for `.akh` files.

This document is about desktop integration only. It is not about the Akhsia file format, report execution, printing, or the application UI implementation beyond the necessary integration commands and settings.

---

## High-Level Recommendation

The standard Linux desktop integration mechanism is the freedesktop/XDG set of specifications. AppImage itself does not replace those standards. Instead, AppImage applications should provide the correct metadata and optionally install that metadata into the user's desktop environment.

For Akhsia, desktop integration should be implemented as an **optional per-user install step**.

The build-time release target is exposed through `build_info::RELEASE_TARGET`.
Desktop integration is available only when that value identifies an AppImage
build. Non-AppImage builds must hide the integration UI entirely.

The application should not silently modify the user's desktop environment on first launch. AppImages are often treated as portable executables, and users may run them from temporary locations such as `~/Downloads`. Desktop integration should happen only after the user explicitly requests it.

Recommended modes:

```text
Portable mode:
  User runs Akhsia.AppImage directly.
  No desktop integration files are installed.
  No MIME associations are changed.

Integrated mode:
  A desktop launcher is installed.
  The .akh MIME type is registered.
  Icons are installed.
  Akhsia is registered as an application capable of opening .akh files.
  The user may optionally make Akhsia the default .akh handler.
```

---

## Why Integration Should Be Optional

AppImages are frequently used as portable applications. A user may download an AppImage, run it once, test it, and delete it. If the application silently installs desktop files, MIME handlers, or default file associations, the system can be left with broken launchers and stale file associations.

Akhsia should therefore expose desktop integration through one or more explicit user actions:

```text
First-run dialog:
  Akhsia can integrate with your desktop so .akh files show the Akhsia icon
  and can be opened by double-clicking.

  [Install integration] [Not now]
```

And later through application settings:

```text
Settings → Desktop Integration
  [Install desktop integration]
  [Make Akhsia the default application for .akh files]
```

Setting Akhsia as the default application for `.akh` files should be a separate opt-in action. Installing integration should make Akhsia available as an opener, but should not automatically replace the user's default file association.

---

## Files Installed During Integration

A complete per-user installation should write files under the user's XDG data directory, normally:

```text
~/.local/share
```

The integration should install the following categories of files:

```text
~/.local/share/applications/
  io.phobotic.akhsia.desktop

~/.local/share/mime/packages/
  application-vnd.akhsia.akh.xml

~/.local/share/icons/hicolor/<size>/apps/
  io.phobotic.akhsia.png

~/.local/share/icons/hicolor/<size>/mimetypes/
  io.phobotic.akhsia-report.png
```

The AppImage itself should also embed the corresponding desktop metadata under
its AppDir so external desktop integration tools can extract and install it.
That means the root desktop file, application icons, MIME XML, and MIME icons
should all be present inside the AppImage package as well as being available
to the app's own explicit integration path.

The application id for Akhsia is fixed for this plan:

```text
io.phobotic.akhsia
```

---

## MIME Type for `.akh` Files

Akhsia should define a custom MIME type for `.akh` files.

Recommended MIME type:

```text
application/vnd.akhsia.akh
```

The MIME definition should be installed to:

```text
~/.local/share/mime/packages/application-vnd.akhsia.akh.xml
```

Example MIME XML:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/vnd.akhsia.akh">
    <comment>Akhsia report file</comment>
    <glob pattern="*.akh"/>
  </mime-type>
</mime-info>
```

After writing this file, rebuild the user's MIME database:

```bash
update-mime-database "$HOME/.local/share/mime"
```

The application should treat this command as best-effort. If the command is missing, Akhsia should report a useful message instead of crashing.

---

## MIME Icon for `.akh` Files

The MIME icon should use a stable file-type icon name that is separate from
the application icon. This plan uses a dedicated report icon for `.akh` files.

MIME type:

```text
application/vnd.akhsia.akh
```

Icon name:

```text
io.phobotic.akhsia-report
```

PNG icon filenames:

```text
io.phobotic.akhsia-report.png
```

Recommended install locations:

```text
~/.local/share/icons/hicolor/16x16/mimetypes/io.phobotic.akhsia-report.png
~/.local/share/icons/hicolor/32x32/mimetypes/io.phobotic.akhsia-report.png
~/.local/share/icons/hicolor/48x48/mimetypes/io.phobotic.akhsia-report.png
~/.local/share/icons/hicolor/64x64/mimetypes/io.phobotic.akhsia-report.png
~/.local/share/icons/hicolor/128x128/mimetypes/io.phobotic.akhsia-report.png
~/.local/share/icons/hicolor/256x256/mimetypes/io.phobotic.akhsia-report.png
```

If an SVG icon is available, it may also be installed:

```text
~/.local/share/icons/hicolor/scalable/mimetypes/io.phobotic.akhsia-report.svg
```

After installing icons, the integration command may run:

```bash
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor"
```

This should also be treated as best-effort. Some systems may not have `gtk-update-icon-cache` installed, and some desktop environments will still discover icons without it.

The build process is responsible for generating these scaled icon files from
the high-quality source icon. Desktop integration should only install files
that already exist in the build output.

---

## Application Icon

The application icon should use the same base name as the application id.

Application id:

```text
io.phobotic.akhsia
```

Icon name:

```text
io.phobotic.akhsia
```

Recommended install locations:

```text
~/.local/share/icons/hicolor/16x16/apps/io.phobotic.akhsia.png
~/.local/share/icons/hicolor/32x32/apps/io.phobotic.akhsia.png
~/.local/share/icons/hicolor/48x48/apps/io.phobotic.akhsia.png
~/.local/share/icons/hicolor/64x64/apps/io.phobotic.akhsia.png
~/.local/share/icons/hicolor/128x128/apps/io.phobotic.akhsia.png
~/.local/share/icons/hicolor/256x256/apps/io.phobotic.akhsia.png
```

If an SVG icon is available:

```text
~/.local/share/icons/hicolor/scalable/apps/io.phobotic.akhsia.svg
```

The desktop file should refer to the icon by name, without a file extension:

```ini
Icon=io.phobotic.akhsia
```

---

## Desktop File

The desktop file registers Akhsia as an installed desktop application and declares that it can open Akhsia files.

Recommended path:

```text
~/.local/share/applications/io.phobotic.akhsia.desktop
```

Example desktop file:

```ini
[Desktop Entry]
Type=Application
Name=Akhsia
Comment=Create and run Akhsia report files
Exec=/path/to/current/appimage %f
Icon=io.phobotic.akhsia
Terminal=false
Categories=Office;Development;
MimeType=application/vnd.akhsia.akh;
StartupNotify=true
```

Important fields:

```ini
Exec=/path/to/current/appimage %f
MimeType=application/vnd.akhsia.akh;
Icon=io.phobotic.akhsia
```

The `Exec` field must point to the path of the currently running AppImage.
The implementation should read that path from `APPIMAGE` and should not copy
the AppImage to a second location in this plan.

Use `%f` if Akhsia opens one file at a time:

```ini
Exec=/path/to/current/appimage %f
```

Use `%F` if Akhsia supports opening multiple files at once:

```ini
Exec=/path/to/current/appimage %F
```

After writing the desktop file, rebuild the desktop application database:

```bash
update-desktop-database "$HOME/.local/share/applications"
```

This command should be best-effort. If unavailable, the desktop file can still work on many systems, but MIME application discovery may not update immediately.

---

## Setting Akhsia as the Default `.akh` Application

Installing desktop integration should make Akhsia available as an application that can open `.akh` files. It should not automatically make Akhsia the default application.

To make Akhsia the default application for `.akh` files, run:

```bash
xdg-mime default io.phobotic.akhsia.desktop application/vnd.akhsia.akh
```

This should be triggered only by a separate user action, such as:

```text
Make Akhsia the default application for .akh files?
```

Recommended UI behavior:

```text
Install desktop integration:
  Registers Akhsia with the desktop.
  Registers the .akh file type.
  Installs icons.
  Does not change the default app unless the user asks.

Make default app:
  Runs xdg-mime default for application/vnd.akhsia.akh.
```

---

## AppImage Path Handling

A desktop file needs a stable executable path. This is a major issue for AppImage applications.

Bad desktop file example:

```ini
Exec=/home/jonathan/Downloads/Akhsia.AppImage %f
```

This can break if the user deletes, renames, or moves the AppImage. The
integration command should refuse to run if `APPIMAGE` is unavailable.

---

## Detecting the Current AppImage Path in Rust

When running from an AppImage, the `APPIMAGE` environment variable is usually set to the path of the AppImage file.

Rust example:

```rust
use std::path::PathBuf;

fn current_appimage_path() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
}
```

Other AppImage-related variables that may be useful:

```text
APPIMAGE
APPDIR
ARGV0
```

For desktop integration, prefer `APPIMAGE` when available because it should refer to the actual AppImage file. `current_exe()` may point to the mounted AppImage runtime path instead of the original AppImage file, depending on how the application is launched.

---

## Suggested CLI Commands

Akhsia should expose explicit commands for integration management.

Recommended commands:

```bash
akhsia --install-desktop-integration
akhsia --set-default-for-akh
```

For AppImage distribution, the equivalent would be:

```bash
./Akhsia.AppImage --install-desktop-integration
./Akhsia.AppImage --set-default-for-akh
```

The GUI can call the same internal functions used by these commands.

---

## Install Procedure

The install procedure should be deterministic and idempotent.

Recommended install steps:

```text
1. Verify that `build_info::RELEASE_TARGET` identifies an AppImage build.
2. Read `APPIMAGE` and refuse to run if it is missing.
3. Create `~/.local/share/mime/packages`.
4. Write `application-vnd.akhsia.akh.xml`.
5. Create required icon directories under `~/.local/share/icons/hicolor`.
6. Install application icons.
7. Install MIME icons.
8. Create `~/.local/share/applications`.
9. Write `io.phobotic.akhsia.desktop`.
10. Run `update-mime-database ~/.local/share/mime`.
11. Run `update-desktop-database ~/.local/share/applications`.
12. Run `gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor` if available.
13. Update app settings only after the install completes successfully.
14. Report success or any non-fatal warnings.
```

Example shell outline:

```bash
#!/usr/bin/env bash
set -euo pipefail

APP_ID="io.phobotic.akhsia"
MIME_TYPE="application/vnd.akhsia.akh"
MIME_ICON="io.phobotic.akhsia-report"
APPIMAGE_TARGET="$APPIMAGE"

mkdir -p "$HOME/.local/share/mime/packages"
mkdir -p "$HOME/.local/share/applications"

cat > "$HOME/.local/share/mime/packages/$MIME_ICON.xml" <<EOF_MIME
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="$MIME_TYPE">
    <comment>Akhsia report file</comment>
    <glob pattern="*.akh"/>
  </mime-type>
</mime-info>
EOF_MIME

cat > "$HOME/.local/share/applications/$APP_ID.desktop" <<EOF_DESKTOP
[Desktop Entry]
Type=Application
Name=Akhsia
Comment=Create and run Akhsia report files
Exec=$APPIMAGE_TARGET %f
Icon=$APP_ID
Terminal=false
Categories=Office;Development;
MimeType=$MIME_TYPE;
StartupNotify=true
EOF_DESKTOP

if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database "$HOME/.local/share/mime"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications"
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" || true
fi
```

The actual Rust implementation should not rely on this script directly unless you intentionally ship it as a helper. The shell script is mainly useful as a reference for the sequence of operations.

---

## Uninstall Procedure

Uninstall is out of scope for this plan version.

---

## Files to Include Inside the AppImage

The AppImage should include desktop metadata internally even though the internal files do not automatically register with the host desktop.

Recommended internal structure:

```text
AppRun
io.phobotic.akhsia.desktop
io.phobotic.akhsia.png
usr/share/applications/io.phobotic.akhsia.desktop
usr/share/icons/hicolor/16x16/apps/io.phobotic.akhsia.png
usr/share/icons/hicolor/32x32/apps/io.phobotic.akhsia.png
usr/share/icons/hicolor/48x48/apps/io.phobotic.akhsia.png
usr/share/icons/hicolor/64x64/apps/io.phobotic.akhsia.png
usr/share/icons/hicolor/128x128/apps/io.phobotic.akhsia.png
usr/share/icons/hicolor/256x256/apps/io.phobotic.akhsia.png
usr/share/icons/hicolor/256x256/mimetypes/io.phobotic.akhsia-report.png
usr/share/mime/packages/application-vnd.akhsia.akh.xml
```

Including metadata inside the AppImage helps external tools inspect or integrate the AppImage. However, Akhsia should still provide its own optional integration process so it does not depend on external AppImage integration tools.

---

## Relationship to AppImageLauncher and appimaged

Tools such as AppImageLauncher and appimaged can help users integrate AppImages with their desktop environment.

Akhsia should not require those tools.

Recommended policy:

```text
If an external AppImage integration tool is present:
  Let it help where possible.

If no external integration tool is present:
  Akhsia's own integration command should still work.
```

The safest approach is:

```text
Ship one root `.desktop` file, matching application icon files, and matching
MIME metadata inside the AppImage AppDir.
Also implement Akhsia's own optional per-user desktop integration.
```

AppImageLauncher and related desktop-integration tools are expected to use the
embedded root desktop file, matching icons, and bundled MIME packages when they
integrate the AppImage. This plan still keeps Akhsia's own explicit
integration path, but the AppImage package itself should be self-describing
enough that external tools can install the MIME XML and icons automatically.

---

## Error Handling Requirements

The integration process should be robust and transparent.

Required behavior:

- Do not require root privileges.
- Do not write to `/usr/share` or other system locations.
- Install only into the user's home directory.
- Treat cache update commands as best-effort.
- Give clear messages when required tools are missing.
- Never silently set Akhsia as the default `.akh` application.
- Hide the desktop integration UI in non-AppImage builds.
- Do not show the first-run integration popup unless
  `build_info::RELEASE_TARGET` identifies an AppImage build.
- Do not attempt to run desktop integration if `APPIMAGE` is missing.

Recommended handling for external commands:

```text
update-mime-database:
  Important, but should fail gracefully with a warning.

update-desktop-database:
  Important, but should fail gracefully with a warning.

xdg-mime:
  Required only for setting default application.
  If missing, show instructions to the user.

 gtk-update-icon-cache:
  Optional. Failure should not abort installation.
```

---

## Practical Rust Implementation Shape

A possible Rust structure:

```rust
pub struct DesktopIntegrationConfig {
    pub app_id: &'static str,
    pub app_name: &'static str,
    pub app_comment: &'static str,
    pub mime_type: &'static str,
    pub mime_icon_name: &'static str,
    pub appimage_path: std::path::PathBuf,
}

impl Default for DesktopIntegrationConfig {
    fn default() -> Self {
        Self {
            app_id: "io.phobotic.akhsia",
            app_name: "Akhsia",
            app_comment: "Create and run Akhsia report files",
            mime_type: "application/vnd.akhsia.akh",
            mime_icon_name: "io.phobotic.akhsia-report",
            appimage_path: std::path::PathBuf::new(),
        }
    }
}
```

Suggested function layout:

```rust
pub fn install_desktop_integration(config: &DesktopIntegrationConfig) -> Result<(), IntegrationError> {
    // 1. Verify the build target is AppImage-only.
    // 2. Read the AppImage path from APPIMAGE.
    // 3. Install MIME XML.
    // 4. Install icons.
    // 5. Install desktop file.
    // 6. Run update commands.
    // 7. Update app settings after success.
    todo!()
}

pub fn set_default_for_akh(config: &DesktopIntegrationConfig) -> Result<(), IntegrationError> {
    // Run:
    // xdg-mime default io.phobotic.akhsia.desktop application/vnd.akhsia.akh
    todo!()
}
```

---

## Final Recommended Behavior for Akhsia

Akhsia should support desktop integration, but it should be explicit and
idempotent.

Recommended final design:

```text
1. AppImage remains fully portable by default.
2. First launch may offer optional integration only in AppImage builds.
3. Settings page includes install/default association controls only in AppImage builds.
4. Integration is per-user only.
5. The .akh MIME type is registered as application/vnd.akhsia.akh.
6. Akhsia installs both app icons and MIME icons.
7. Akhsia installs a desktop file with MimeType=application/vnd.akhsia.akh;.
8. Akhsia does not set itself as the default .akh handler unless the user explicitly asks.
9. Uninstall is out of scope for this plan version.
```

This approach follows the normal Linux desktop model, works across major desktop environments, does not require root privileges, and preserves the expected portability of AppImage distribution.
