# Builds the Windows x64 portable zip and NSIS installer on a machine set up as BUILDING.md describes (gvsbuild GTK in
# C:\gtk-build, blueprint-compiler in C:\gvs\blueprint-venv, Visual Studio C++ tools, LLVM, NSIS). It works the same in
# CI and from a developer PowerShell. Both packages end up in dist\:
#
#   dist\Akhsia-<version>-windows-amd64-portable.zip
#   dist\Akhsia-<version>-windows-amd64-setup.exe
#
# The portable and installed builds stage into the same folder, so the portable zip is made before the installer build
# restages it.
#
# Cargo's downloads and the build output (target\) go to the build cache when AKHSIA_CI_CACHE names a folder for one,
# kept between builds. target\ is a junction to it, because the packaging expects .\target. Cargo rebuilds only what
# changed, so one cache serves every branch. The build output is thrown away when it can no longer be reused (another
# Rust toolchain or GTK build) or grows past AKHSIA_CI_CACHE_MAX_GB. Without AKHSIA_CI_CACHE, nothing changes.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')

function Invoke-Step([string]$Name, [scriptblock]$Step) {
    Write-Host "== $Name"
    & $Step
    if ($LASTEXITCODE -ne 0) { throw "$Name failed with exit code $LASTEXITCODE" }
}

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $version) { throw 'No version found in Cargo.toml' }
Write-Host "Building Akhsia $version for Windows x64"

& .\scripts\prepare-windows-runtime.ps1
$env:AKHSIA_WINDOWS_RUNTIME_DIR = Join-Path $env:TEMP 'akhsia-runtime'
. .\scripts\windows-env.ps1
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '6' }

if (Test-Path dist) { Remove-Item -Recurse -Force dist }

$cacheRoot = $env:AKHSIA_CI_CACHE
$useCache = [bool]$cacheRoot -and (Test-Path (Split-Path $cacheRoot -Qualifier))
if ($useCache) {
    $cacheTarget = Join-Path $cacheRoot 'target'
    $maxGb = if ($env:AKHSIA_CI_CACHE_MAX_GB) { [int]$env:AKHSIA_CI_CACHE_MAX_GB } else { 50 }
    New-Item -ItemType Directory -Force $cacheTarget, (Join-Path $cacheRoot 'cargo') | Out-Null

    $key = ((& rustc -vV) -join ' ') + ' gtk=' + ((& $env:PKG_CONFIG --modversion gtk4 libadwaita-1) -join ',')
    $keyFile = Join-Path $cacheRoot 'key'
    if (-not (Test-Path $keyFile) -or (Get-Content -Raw $keyFile) -ne $key) {
        Write-Host 'Build cache: toolchain or GTK changed, starting a new one'
        Remove-Item -Recurse -Force $cacheTarget; New-Item -ItemType Directory $cacheTarget | Out-Null
        Set-Content -NoNewline -Path $keyFile -Value $key
    }
    $usedGb = [math]::Floor((Get-ChildItem -Recurse -File -Force $cacheTarget -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum / 1GB)
    if ($usedGb -ge $maxGb) {
        Write-Host "Build cache: build output is $usedGb GB (limit $maxGb GB), starting a new one"
        Remove-Item -Recurse -Force $cacheTarget; New-Item -ItemType Directory $cacheTarget | Out-Null
    }
    Write-Host "Build cache: build output $usedGb GB in $cacheRoot"

    if (Test-Path target) { cmd /c rmdir /s /q target }
    Invoke-Step 'Link target to the build cache' { cmd /c mklink /J target $cacheTarget }
    $env:CARGO_HOME = Join-Path $cacheRoot 'cargo'
}

try {
Invoke-Step 'Portable build' { cmd /c scripts\build-windows-portable-x64.bat }
$zip = "dist\Akhsia-$version-windows-amd64-portable.zip"
# Windows' own tar writes zip files (-a picks the format from the name). Named in full so Git's or MSYS2's tar on PATH
# isn't used instead.
Invoke-Step 'Portable zip' { & "$env:SystemRoot\System32\tar.exe" -a -c -f $zip -C dist\windows-portable Akhsia }

Invoke-Step 'Installer build' { cmd /c scripts\build-windows-nsis-x64.bat }
# cargo-packager names the installer itself (Akhsia_<version>_x64-setup.exe); rename it to match the zip.
$setup = @(Get-ChildItem dist -File -Filter '*-setup.exe')
if ($setup.Count -ne 1) { throw "Expected one installer in dist, found $($setup.Count)" }
Move-Item $setup[0].FullName "dist\Akhsia-$version-windows-amd64-setup.exe"

Get-ChildItem dist -File | Format-Table Name, Length
} finally {
    # Remove only the junction (rmdir on a junction leaves its target alone), so workspace clean-up can't reach the cache.
    if ($useCache -and (Test-Path target)) { cmd /c rmdir target }
}
