#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

if ! cargo about --version >/dev/null 2>&1; then
    echo "Missing required Cargo subcommand: cargo-about"
    echo "Install it with: cargo install cargo-about --features cli"
    exit 1
fi

if ! command -v makensis >/dev/null 2>&1; then
    echo "Missing NSIS compiler: install NSIS and add makensis to PATH." >&2
    exit 1
fi

export AKHSIA_BUILD_TIMESTAMP_UTC="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
export AKHSIA_RELEASE_TARGET="windows-nsis-x64"

cargo run --bin package_windows_portable -- --installed
makensis packaging/windows.nsi
