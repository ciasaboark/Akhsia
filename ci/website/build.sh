#!/usr/bin/env bash
# Builds the website (the home page, the features page and the documentation) inside the container from
# ci/website/Dockerfile. Run from anywhere in the checkout, on a machine with Docker. The result is
# website/Akhsia-<version>-website.tar.gz, which holds the contents of docs/site/.
#
# It is not in dist/, which holds only the packages of a release.
#
# The image is tagged with a hash of the files it is made from, so it is built once and reused until they change. The
# build itself runs without a network, as the calling user.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

image="akhsia-build-website:$(cat ci/website/Dockerfile ci/website/requirements.txt | sha256sum | cut -c1-12)"
if ! docker image inspect "$image" >/dev/null 2>&1; then
    docker build --pull -t "$image" \
        --build-arg HTTP_PROXY --build-arg HTTPS_PROXY --build-arg NO_PROXY \
        ci/website
fi

docker run --rm --network none \
    --user "$(id -u):$(id -g)" \
    --volume "$PWD:/src" --workdir /src \
    --env HOME=/tmp \
    "$image" \
    ci/website/in-container.sh
