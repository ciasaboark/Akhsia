#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

if ! cargo about --version >/dev/null 2>&1; then
    echo "Missing required Cargo subcommand: cargo-about"
    echo "Install it with: cargo install cargo-about --features cli"
    exit 1
fi

if ! cargo packager --version >/dev/null 2>&1; then
    echo "Missing required Cargo subcommand: cargo-packager"
    echo "Install it with: cargo install cargo-packager --version 0.11.8 --locked"
    exit 1
fi

export AKHSIA_BUILD_TIMESTAMP_UTC="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
export AKHSIA_RELEASE_TARGET="windows-nsis-x64"

# Stages and checks the application folder that the installer packages.
cargo run --bin package_windows_portable -- --installed
# The packager settings get their version from Cargo.toml (scripts/packager-config.sh).
scripts/packager-config.sh Packager.windows.toml
trap 'rm -f Packager.generated.toml' EXIT
# cargo-packager renders packaging/windows-installer.nsi and runs makensis itself; on Windows it fetches NSIS when needed.
cargo packager --release --config Packager.generated.toml
