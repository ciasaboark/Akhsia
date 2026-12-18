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
    echo "Install it with: cargo install cargo-packager"
    exit 1
fi

export AKHSIA_BUILD_TIMESTAMP_UTC="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
export AKHSIA_RELEASE_TARGET="linux-appimage-x64"

cargo build --release --bin akhsia
# The packager settings get their version from Cargo.toml (scripts/packager-config.sh).
scripts/packager-config.sh Packager.toml
trap 'rm -f Packager.generated.toml' EXIT
cargo packager --release --formats appimage --config Packager.generated.toml
