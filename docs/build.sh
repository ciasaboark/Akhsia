#!/usr/bin/env bash
# Builds the whole Akhsia website into docs/site/, ready to upload to the web root:
#   docs/site/index.html   the home page, copied from docs/landing/index.html
#   docs/site/features/    the features page and its screenshots, copied from docs/landing/features/
#   docs/site/docs/        the documentation, built by MkDocs
# Needs mkdocs and mkdocs-material (see docs/requirements.txt). Can be run from any folder.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

mkdocs build --strict -f "$here/mkdocs.yml"
cp "$here/landing/index.html" "$here/site/index.html"
rm -rf "$here/site/features"
cp -r "$here/landing/features" "$here/site/features"

echo "Website written to $here/site: upload its contents to the web root."
