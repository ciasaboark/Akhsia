@echo off
setlocal enabledelayedexpansion

cd /d "%~dp0\.."

for /f %%i in ('powershell -NoProfile -Command "Get-Date -AsUTC -Format yyyy-MM-ddTHH:mm:ssZ"') do set AKHSIA_BUILD_TIMESTAMP_UTC=%%i
set AKHSIA_RELEASE_TARGET=windows-portable-x64

cargo run --bin package_windows_portable
if errorlevel 1 exit /b 1

endlocal
