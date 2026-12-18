#!/usr/bin/env bash
# Runs the AppImage build (dist/Akhsia-<version>-linux-amd64.AppImage) inside the build container (started by ci/linux/build.sh), using the build cache when
# AKHSIA_CI_CACHE names one.
#
# The cache keeps Cargo's downloads (cargo/), the build output (target/, linked into the checkout, because the
# packaging expects ./target) and tool caches such as cargo-packager's AppImage tools (home/). Cargo rebuilds only what
# changed, so one cache serves every branch. The build output is thrown away when it can no longer be reused (another
# Rust toolchain or build image) or grows past AKHSIA_CI_CACHE_MAX_GB.
set -euo pipefail

if [ -n "${AKHSIA_CI_CACHE:-}" ]; then
    cache=$AKHSIA_CI_CACHE
    max_gb=${AKHSIA_CI_CACHE_MAX_GB:-40}
    mkdir -p "$cache/target" "$cache/cargo" "$cache/home"

    key="$(rustc -vV | tr '\n' ' ') image=${AKHSIA_CI_IMAGE:-unknown}"
    if [ "$(cat "$cache/key" 2>/dev/null)" != "$key" ]; then
        echo "Build cache: toolchain or image changed, starting a new one"
        rm -rf "$cache/target" && mkdir -p "$cache/target"
        printf '%s' "$key" > "$cache/key"
    fi
    used_gb=$(( $(du -sk "$cache/target" | cut -f1) / 1024 / 1024 ))
    if [ "$used_gb" -ge "$max_gb" ]; then
        echo "Build cache: build output is ${used_gb} GB (limit ${max_gb} GB), starting a new one"
        rm -rf "$cache/target" && mkdir -p "$cache/target"
    fi
    echo "Build cache: $(du -sh "$cache" | cut -f1) in $cache"

    rm -rf target && ln -s "$cache/target" target
    trap 'rm -f target' EXIT
    export CARGO_HOME="$cache/cargo" HOME="$cache/home"
fi

scripts/build-linux-appimage-x64.sh

# Name the AppImage like the Windows packages: Akhsia-<version>-linux-amd64.AppImage.
version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n 1)
built=(dist/*.AppImage)
if [ "${#built[@]}" -ne 1 ] || [ ! -f "${built[0]}" ]; then
    echo "Expected one AppImage in dist, found: ${built[*]}" >&2
    exit 1
fi
mv "${built[0]}" "dist/Akhsia-$version-linux-amd64.AppImage"
ls -l dist/*.AppImage
