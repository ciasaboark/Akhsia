"""Writes the changelog page from CHANGELOG.md at the top of the repository.

The page is built with the rest of the website, at changelog.html. The application's "View changelog" button opens it.
Edit CHANGELOG.md to change the page; nothing else needs to change.
"""

from pathlib import Path

from mkdocs.structure.files import File

SOURCE = Path(__file__).resolve().parent.parent.parent / "CHANGELOG.md"
PAGE = "changelog.md"


def on_files(files, config):
    text = SOURCE.read_text(encoding="utf-8")
    files.append(File.generated(config, PAGE, content_string=text))
    return files
