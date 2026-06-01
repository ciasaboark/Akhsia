@echo off
setlocal enabledelayedexpansion

cd /d "%~dp0\.."

cargo about --version >nul 2>nul
if errorlevel 1 (
    echo Missing required Cargo subcommand: cargo-about
    echo Install it with: cargo install cargo-about --features cli
    exit /b 1
)

for /f %%i in ('powershell -NoProfile -Command "Get-Date -AsUTC -Format yyyy-MM-ddTHH:mm:ssZ"') do set AKHSIA_BUILD_TIMESTAMP_UTC=%%i
set AKHSIA_RELEASE_TARGET=windows-portable-x64

cargo run --bin package_windows_portable
if errorlevel 1 exit /b 1

endlocal
