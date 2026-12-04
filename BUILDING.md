# Windows Build

## Install requirements

Open a new Powershell window as an **administrator**.

### Install Git
To set up a development environment in Windows install Git by executing as an administrator:

`winget install --id Git.Git -e --source winget`

### Install MSYS

Both of the development environments in the next steps need MSYS2 installed.

Install MSYS2:

Keep PowerShell open as an administrator and execute:

`winget install --id MSYS2.MSYS2 -e --source winget`

### Install Visual Studio

With your admin PowerShell terminal:

`winget install Microsoft.VisualStudio.2022.BuildTools -e --source winget --silent --override "--wait --quiet --add ProductLang En-us --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"`

Restart your computer following this installation.

Note: Visual Studio versions 2013 (not for all projects), 2015, 2017, 2019, 2022, and 2026 are currently supported.

### Install LLVM

Akhsia's locale support (the `num-format` crate) generates Windows bindings at build time, which needs
`libclang`. With your admin PowerShell terminal:

`winget install --id LLVM.LLVM -e --source winget`

LLVM installs to `C:\Program Files\LLVM`. The build helper script (`scripts\windows-env.ps1`) sets
`LIBCLANG_PATH` for you.

### Install uv

With your admin PowerShell terminal:

`winget install --id=astral-sh.uv  -e`

## Install gvsbuild

The recommended way to install gvsbuild is with uv. Open a new **regular user PowerShell terminal** and execute:

`uv tool install gvsbuild`

Alternatively, you can also use git to clone the repository and install it. Open a new regular user PowerShell terminal and execute:

```powershell
mkdir C:\gtk-build\github
cd C:\gtk-build\github
git clone https://github.com/wingtk/gvsbuild.git
cd C:\gtk-build\github\gvsbuild
uv sync --no-dev
```

## Build GTK4

In the same PowerShell terminal, execute:

`uv run gvsbuild build gtk4`

Akhsia also needs libadwaita, GtkSourceView, icons, SVG support, and (to compile the `.blp` UI files)
GObject introspection with PyGObject. Build everything in one go instead of only `gtk4`. This takes
roughly 25 minutes and needs MSYS2 installed at `C:\msys64`:

```powershell
gvsbuild build --msys-dir C:\msys64 --enable-gi gtk4 libadwaita gtksourceview5 adwaita-icon-theme librsvg pkgconf gettext pygobject
```

The result is in `C:\gtk-build\gtk\x64\release`.

## Install blueprint-compiler

`gvsbuild` has no blueprint-compiler package, so install it into a Python virtual environment that
uses the PyGObject built above. The folder names below are only suggestions; use paths without spaces.

```powershell
git clone https://gitlab.gnome.org/GNOME/blueprint-compiler.git C:\gvs\blueprint-compiler
git -C C:\gvs\blueprint-compiler checkout v0.22.2
uv venv C:\gvs\blueprint-venv --python 3.12
$env:PYTHONUTF8 = "1"
uv pip install --python C:\gvs\blueprint-venv\Scripts\python.exe --no-deps C:\gvs\blueprint-compiler
```

`--no-deps` stops uv from trying to build PyGObject from PyPI, and `PYTHONUTF8` avoids a charmap
error while installing. Use the same Python minor version that gvsbuild built PyGObject for (3.12 at
the time of writing).

## Install cargo-about

Every build (debug included) runs `cargo about` to generate the credits list:

`cargo install cargo-about --features cli`

## Build and run Akhsia

PowerShell blocks scripts by default. For the current terminal only, allow them:

`Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass`

Then, from the Akhsia checkout, load the build environment and build. The script imports the Visual
Studio environment, puts the GTK stack first on `PATH`, and points `pkg-config`, gettext, libclang and
blueprint-compiler at the right places (override locations with `AKHSIA_GTK_ROOT` and
`AKHSIA_BLUEPRINT_VENV`):

```powershell
. .\scripts\windows-env.ps1
cargo run --bin akhsia
```

Run the dot-sourcing step in every new terminal. If the build cannot find `pkg-config`, the script was
not loaded in that terminal.

On Windows, Akhsia currently loads only two report fonts at startup because registering all of them
takes minutes and several GB of memory with Pango's DirectWrite backend. Set `AKHSIA_LOAD_ALL_FONTS=1`
to load them all.

Windows offers a visual theme chooser (Windows 11, 10, 95/98) under Edit → Preferences → Appearance.
See `docs/windows-themes.md`.

## Package a release (optional)

Only needed to produce the portable folder or the installer. Both use the release build, so they take
a while the first time.

### Install NSIS (installer only)

The installer is compiled with NSIS 3.x. The portable folder does not need it.

1. Install NSIS from <https://nsis.sourceforge.io/Download>, or with
   `winget install NSIS.NSIS`.
2. Add NSIS's folder (by default `C:\Program Files (x86)\NSIS`) to your user `PATH`. The NSIS installer
   does not do this, and the build script stops with "Missing NSIS compiler" without it:

   ```powershell
   $nsis = "C:\Program Files (x86)\NSIS"
   $path = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($path -notlike "*$nsis*") {
       [Environment]::SetEnvironmentVariable("Path", "$path;$nsis", "User")
   }
   ```

3. Open a new terminal (the change does not reach terminals that are already open) and check:

   `makensis /VERSION`

### Prepare the GTK runtime

The packager expects a folder with the GTK DLLs at its root, but gvsbuild keeps them under `bin\`.
Flatten the layout (the default is `%TEMP%\akhsia-runtime`; pass `-GtkPrefix` or `-Destination` to
change either) and point the packager at it:

```powershell
.\scripts\prepare-windows-runtime.ps1
$env:AKHSIA_WINDOWS_RUNTIME_DIR = "$env:TEMP\akhsia-runtime"
```

The script copies the Visual C++ runtime DLLs from `System32`, which is fine for testing. For a
release you distribute, copy them from Visual Studio's redistributable folder instead.

### Build

The packager always builds into `target\release`, so clear `CARGO_TARGET_DIR` first if you set it.

```powershell
. .\scripts\windows-env.ps1
Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
scripts\build-windows-portable-x64.bat   # folder: dist\windows-portable\Akhsia
scripts\build-windows-nsis-x64.bat       # installer, needs makensis on PATH
```

Both scripts also need `cargo-about` (installed above). Installed builds keep settings in the user
profile; portable builds keep them beside the executable.

