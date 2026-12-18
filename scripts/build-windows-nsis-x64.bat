@echo off
setlocal enabledelayedexpansion

cd /d "%~dp0\.."

cargo about --version >nul 2>nul
if errorlevel 1 (
    echo Missing required Cargo subcommand: cargo-about
    echo Install it with: cargo install cargo-about --features cli
    exit /b 1
)

cargo packager --version >nul 2>nul
if errorlevel 1 (
    echo Missing required Cargo subcommand: cargo-packager
    echo Install it with: cargo install cargo-packager --version 0.11.8 --locked
    exit /b 1
)

rem Use the .NET UTC clock so Windows PowerShell 5.1 is supported too.
set "AKHSIA_BUILD_TIMESTAMP_UTC="
for /f %%i in ('powershell -NoProfile -Command "[DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')"') do set AKHSIA_BUILD_TIMESTAMP_UTC=%%i
if not defined AKHSIA_BUILD_TIMESTAMP_UTC (
    echo Unable to generate the UTC build timestamp.
    exit /b 1
)
set AKHSIA_RELEASE_TARGET=windows-nsis-x64

rem Stages and checks the application folder that the installer packages.
cargo run --bin package_windows_portable -- --installed
if errorlevel 1 exit /b 1
rem The packager settings get their version from Cargo.toml (scripts\packager-config.ps1).
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\packager-config.ps1 Packager.windows.toml
if errorlevel 1 exit /b 1
rem cargo-packager renders packaging\windows-installer.nsi and runs makensis itself; it fetches NSIS when needed.
cargo packager --release --config Packager.generated.toml
set "PACKAGER_RESULT=!errorlevel!"
del /q Packager.generated.toml 2>nul
if not "!PACKAGER_RESULT!"=="0" exit /b !PACKAGER_RESULT!

endlocal
