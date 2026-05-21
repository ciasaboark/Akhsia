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

