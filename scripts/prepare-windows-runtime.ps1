<#
.SYNOPSIS
    Builds the runtime folder that package_windows_portable expects
    (AKHSIA_WINDOWS_RUNTIME_DIR) from a gvsbuild GTK prefix.

.DESCRIPTION
    The packager wants DLLs at the root of the runtime folder, with GTK's data
    directories beside them. A gvsbuild prefix keeps the DLLs under bin\, so this
    script flattens them and copies only the data the application needs at run
    time (no headers, import libraries, debug symbols or developer tools).

.PARAMETER GtkPrefix
    The gvsbuild output directory. Defaults to C:\gtk-build\gtk\x64\release.

.PARAMETER Destination
    Where to create the runtime folder. Defaults to %TEMP%\akhsia-runtime.

.EXAMPLE
    .\scripts\prepare-windows-runtime.ps1
    $env:AKHSIA_WINDOWS_RUNTIME_DIR = "$env:TEMP\akhsia-runtime"
#>
param(
    [string]$GtkPrefix = "C:\gtk-build\gtk\x64\release",
    [string]$Destination = (Join-Path $env:TEMP "akhsia-runtime")
)

$ErrorActionPreference = "Stop"
if (-not (Test-Path "$GtkPrefix\bin\gtk-4-1.dll")) {
    throw "GTK prefix not found or incomplete: $GtkPrefix"
}

if (Test-Path $Destination) { Remove-Item -Recurse -Force $Destination }
New-Item -ItemType Directory -Force $Destination | Out-Null

# DLLs go at the root, where Akhsia.exe finds them without PATH help.
Copy-Item "$GtkPrefix\bin\*.dll" $Destination

# Data directories GTK, GLib and GtkSourceView read at run time. Anything not
# listed here (gir, man, doc, aclocal, pkgconfig, xml...) is development-only.
$shareDirs = "glib-2.0", "gtk-4.0", "gtksourceview-5", "icons", "locale", "fontconfig", "licenses"
foreach ($name in $shareDirs) {
    $source = "$GtkPrefix\share\$name"
    if (Test-Path $source) {
        robocopy $source "$Destination\share\$name" /E /NFL /NDL /NJH /NJS /NP | Out-Null
    }
}

# Loaders and modules that are loaded dynamically (images, GIO modules).
foreach ($name in "gdk-pixbuf-2.0", "gio") {
    $source = "$GtkPrefix\lib\$name"
    if (Test-Path $source) {
        robocopy $source "$Destination\lib\$name" /E /NFL /NDL /NJH /NJS /NP | Out-Null
    }
}
if (Test-Path "$GtkPrefix\etc") {
    robocopy "$GtkPrefix\etc" "$Destination\etc" /E /NFL /NDL /NJH /NJS /NP | Out-Null
}

# The MSVC redistributable DLLs must travel with the app; a developer machine's
# copies must not hide a missing runtime on the recipient's computer.
$system = Join-Path $env:SystemRoot "System32"
foreach ($dll in "vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll") {
    if (-not (Test-Path "$Destination\$dll")) {
        Copy-Item "$system\$dll" $Destination
    }
}

$count = (Get-ChildItem $Destination -Recurse -File).Count
$size = [math]::Round(((Get-ChildItem $Destination -Recurse -File | Measure-Object Length -Sum).Sum) / 1MB)
Write-Host "Runtime prepared at $Destination ($count files, $size MB)"
