@echo off
setlocal enabledelayedexpansion

cd /d "%~dp0\.."

cargo about --version >nul 2>nul
if errorlevel 1 (
    echo Missing required Cargo subcommand: cargo-about
    echo Install it with: cargo install cargo-about --features cli
    exit /b 1
)

where makensis >nul 2>nul
if errorlevel 1 (
    echo Missing NSIS compiler: install NSIS and add makensis to PATH.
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

cargo run --bin package_windows_portable -- --installed
if errorlevel 1 exit /b 1
makensis packaging\windows.nsi
if errorlevel 1 exit /b 1

endlocal
