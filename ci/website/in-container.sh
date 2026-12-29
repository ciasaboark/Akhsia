#!/usr/bin/env bash
# Checks and builds the website inside the build container (started by ci/website/build.sh).
set -euo pipefail

# The manual lists the same keyboard shortcuts as the application.
python3 -m unittest discover -s docs/tools -p "test_*.py"

rm -rf docs/site website
docs/build.sh

for page in index.html features/index.html docs/index.html docs/changelog.html; do
    [ -s "docs/site/$page" ] || { echo "The website has no $page" >&2; exit 1; }
done
version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n 1)
grep -qF ">$version<" docs/site/docs/changelog.html || { echo "The changelog page has no entry for $version" >&2; exit 1; }

mkdir website
tar --create --gzip --sort=name --owner=0 --group=0 --numeric-owner --mode=u=rwX,go=rX \
    --file "website/Akhsia-$version-website.tar.gz" --directory docs/site .
ls -l website
