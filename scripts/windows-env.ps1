# Sets up the current PowerShell session to build and run Akhsia against a
# gvsbuild-built GTK4 stack. Dot-source it:
#
#   . .\scripts\windows-env.ps1
#   cargo build --bin akhsia
#
# Nothing is changed outside the current session. Override the GTK location
# with -GtkRoot or by setting $env:AKHSIA_GTK_ROOT.
param(
    [string]$GtkRoot = $(if ($env:AKHSIA_GTK_ROOT) { $env:AKHSIA_GTK_ROOT } else { 'C:\gtk-build\gtk\x64\release' })
)

if (-not (Test-Path (Join-Path $GtkRoot 'bin\gtk-4-1.dll'))) {
    Write-Error "GTK4 was not found in '$GtkRoot'. Build it with gvsbuild first (see BUILDING.md)."
    return
}

# Some hosts set this, which stops cmd from running .bat files in the current
# directory (breaks gettext/nmake builds). Normal users never have it set.
Remove-Item Env:NoDefaultCurrentDirectoryInExePath -ErrorAction SilentlyContinue

# Load the Visual Studio (MSVC + Windows SDK) developer environment. clang, used
# by bindgen, finds windows.h through the INCLUDE variable this sets.
if (-not $env:VSCMD_VER) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vsPath = if (Test-Path $vswhere) {
        & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    }
    $vcvars = if ($vsPath) { Join-Path $vsPath 'VC\Auxiliary\Build\vcvars64.bat' }
    if ($vcvars -and (Test-Path $vcvars)) {
        cmd /c "`"$vcvars`" >nul && set" | ForEach-Object {
            if ($_ -match '^([^=]+)=(.*)$') { Set-Item -Path "Env:$($Matches[1])" -Value $Matches[2] }
        }
    } else {
        Write-Warning "Visual Studio C++ build tools not found. See BUILDING.md."
    }
}

# GTK first so its DLLs win over same-named DLLs from Git, Gpg4win, etc.
$env:PATH = "$GtkRoot\bin;$env:PATH"
# blueprint-compiler: installed into a venv (blueprint-compiler.exe), using the
# PyGObject and typelibs built by `gvsbuild build --enable-gi ... pygobject`.
$bpVenv = if ($env:AKHSIA_BLUEPRINT_VENV) { $env:AKHSIA_BLUEPRINT_VENV } else { 'C:\gvs\blueprint-venv' }
if (Test-Path (Join-Path $bpVenv 'Scripts\blueprint-compiler.exe')) {
    $env:PATH = "$bpVenv\Scripts;$env:PATH"
    $env:PYTHONPATH = "$GtkRoot\lib\site-packages"
    $env:GI_TYPELIB_PATH = "$GtkRoot\lib\girepository-1.0"
    $env:PYTHONUTF8 = '1'
} else {
    Write-Warning "blueprint-compiler not found in '$bpVenv'. See BUILDING.md."
}
$env:PKG_CONFIG = Join-Path $GtkRoot 'bin\pkgconf.exe'
$env:PKG_CONFIG_PATH = Join-Path $GtkRoot 'lib\pkgconfig'
# gettext-sys has no pkg-config path on MSVC; point it at the gvsbuild prefix
# (bin\intl.dll, lib\intl.lib, include\libintl.h, bin\msgfmt.exe).
$env:GETTEXT_DIR = $GtkRoot
# bindgen (used by num-format-windows) needs libclang from LLVM.
if (-not $env:LIBCLANG_PATH) {
    $llvm = Join-Path $env:ProgramFiles 'LLVM\bin'
    if (Test-Path (Join-Path $llvm 'libclang.dll')) { $env:LIBCLANG_PATH = $llvm }
    else { Write-Warning "libclang.dll not found. Install LLVM: winget install --id LLVM.LLVM -e --source winget" }
}
$env:LIB ="$GtkRoot\lib;$env:LIB"
$env:INCLUDE = "$GtkRoot\include;$env:INCLUDE"

Write-Host "Akhsia build environment ready (GTK: $GtkRoot)"
Write-Host ("  gtk4 " + (& $env:PKG_CONFIG --modversion gtk4) +
            ", libadwaita " + (& $env:PKG_CONFIG --modversion libadwaita-1) +
            ", pango " + (& $env:PKG_CONFIG --modversion pango))
