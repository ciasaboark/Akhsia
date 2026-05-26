#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

export AKHSIA_BUILD_TIMESTAMP_UTC="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
export AKHSIA_RELEASE_TARGET="linux-appimage-x64"

cargo packager --formats appimage
