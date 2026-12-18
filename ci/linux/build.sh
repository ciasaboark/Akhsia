#!/usr/bin/env bash
# Builds the Linux x64 AppImage inside the container from ci/linux/Dockerfile. Run from anywhere in the checkout, on a
# machine with Docker. The AppImage ends up in dist/, as it does for scripts/build-linux-appimage-x64.sh.
#
# The image is tagged with a hash of the Dockerfile, so it is built once and reused until the Dockerfile changes.
# The build runs as the calling user, so the files it writes belong to that user. Proxy settings in the environment, if
# any, are passed through.
#
# Cargo's downloads, the build output (target/) and tool caches go to the build cache when there is one: a Docker
# volume named buildcache, kept between builds (see ci/linux/in-container.sh). Without it they go into .ci-home and
# target/ in the checkout.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

image="akhsia-build-linux-x64:$(sha256sum ci/linux/Dockerfile | cut -c1-12)"
if ! docker image inspect "$image" >/dev/null 2>&1; then
    docker build --pull -t "$image" ci/linux
fi

cache=()
if docker volume inspect buildcache >/dev/null 2>&1; then
    cache=(--volume buildcache:/cache --env AKHSIA_CI_CACHE=/cache/akhsia --env AKHSIA_CI_IMAGE="$image")
fi

mkdir -p .ci-home
docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/src" --workdir /src \
    "${cache[@]}" \
    --env HOME=/src/.ci-home \
    --env CARGO_HOME=/src/.ci-home/cargo \
    --env CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-6}" \
    --env HTTP_PROXY --env HTTPS_PROXY --env NO_PROXY \
    --env http_proxy="${HTTP_PROXY:-}" --env https_proxy="${HTTPS_PROXY:-}" --env no_proxy="${NO_PROXY:-}" \
    "$image" \
    ci/linux/in-container.sh
