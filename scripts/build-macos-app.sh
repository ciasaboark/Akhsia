#!/usr/bin/env bash
# Build a relocatable application from a prepared GTK runtime bundle.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
if [[ "$(uname -s)" != Darwin ]]; then
    echo "Run this script natively on macOS." >&2
    exit 1
fi
for tool in python3 pkg-config otool install_name_tool codesign glib-compile-schemas gdk-pixbuf-query-loaders; do
    command -v "$tool" >/dev/null || { echo "Missing build tool: $tool" >&2; exit 1; }
done
export AKHSIA_BUILD_TIMESTAMP_UTC="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
export AKHSIA_RELEASE_TARGET="macos-$(uname -m)"
cargo build --release --bin akhsia
app_dir="dist/macos/Akhsia.app"
# Recreate only this generated artifact so removed dependencies cannot persist.
rm -rf "$app_dir"
mkdir -p "$app_dir/Contents/MacOS" "$app_dir/Contents/Resources"
python3 scripts/collect-macos-runtime.py "$app_dir/Contents" target/release/akhsia
cp -R target/fonts target/locale "$app_dir/Contents/Resources/"
cp LICENSE.md "$app_dir/Contents/Resources/"
cat > "$app_dir/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.phobotic.akhsia</string>
<key>CFBundleName</key><string>Akhsia</string>
<key>CFBundleExecutable</key><string>akhsia</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleDocumentTypes</key><array><dict>
<key>CFBundleTypeName</key><string>Akhsia Report</string>
<key>CFBundleTypeExtensions</key><array><string>akh</string></array>
<key>CFBundleTypeRole</key><string>Editor</string>
</dict></array></dict></plist>
PLIST
# Refuse to label a bundle relocatable when it still imports developer libraries.
while IFS= read -r -d '' binary; do
    if file "$binary" | grep -q 'Mach-O'; then
        if otool -L "$binary" | tail -n +2 | awk '{print $1}' | grep -E '^/(opt|usr/local|Users)/'; then
            echo "Unrelocated dependency in $binary; prepare @rpath/@loader_path runtime libraries before distribution." >&2
            exit 1
        fi
    fi
done < <(find "$app_dir" -type f -print0)
codesign --force --deep --sign - "$app_dir"
echo "Staged $app_dir. Validate on a clean Mac, then sign and notarize for distribution."
