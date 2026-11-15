#!/usr/bin/env python3
"""Collect and relocate GTK's native dependency graph using Apple build tools.

Requires Python 3 and Xcode command-line tools on the build Mac. No Python
packages are installed. Dependency references become relative to each loader,
so the bundle can move without depending on Homebrew's original location.
"""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess


def run(*arguments):
    """Run a required tool and retain its stderr on failure."""
    return subprocess.check_output(arguments, text=True).strip()


def dependencies(binary):
    """Read install names without splitting filenames containing spaces."""
    return [line.strip().split(" (compatibility version", 1)[0]
            for line in run("otool", "-L", str(binary)).splitlines()[1:]
            if " (compatibility version" in line]


def system_library(name):
    """Leave Apple-provided libraries in the system shared cache."""
    return name.startswith(("/System/Library/", "/usr/lib/"))


def rpaths(binary):
    """Extract this object's LC_RPATH entries for resolving its original imports."""
    lines = run("otool", "-l", str(binary)).splitlines()
    result = []
    for index, line in enumerate(lines):
        if line.strip() == "cmd LC_RPATH":
            result.append(lines[index + 2].strip().split(" (offset", 1)[0][5:])
    return result


def expand(name, loader, executable):
    """Expand Mach-O location tokens against the original build locations."""
    return Path(name.replace("@loader_path", str(loader.parent))
                .replace("@executable_path", str(executable.parent)))


def escape_cache_path(path):
    """Escape a path as a quoted string in the GdkPixbuf loader cache."""
    return (path.replace("\\", "\\\\").replace('"', '\\"')
            .replace("\n", "\\n").replace("\r", "\\r"))


class Collector:
    """Owns a bundle's dependency mapping, including dynamically loaded modules."""

    def __init__(self, contents, executable, library_dirs):
        """Retain original loader locations before modifying any copied object."""
        self.contents = contents.resolve()
        self.executable = executable.resolve()
        self.library_dirs = library_dirs
        self.mapping = {}
        self.contexts = {}
        self.rewrites = {}
        self.queue = []
        self.frameworks = self.contents / "Frameworks"
        self.frameworks.mkdir(parents=True, exist_ok=True)

    def resolve(self, name, loader, inherited_rpaths=()):
        """Fail on unresolved imports rather than shipping a partial dependency graph."""
        candidates = [expand(name, loader, self.executable)]
        if name.startswith("@rpath/"):
            suffix = name[len("@rpath/"):]
            # dyld accumulates LC_RPATH entries along the dependency chain.
            # Expand each entry against the image that declared it before
            # passing it to children; @loader_path changes at each image.
            declared = [expand(path, loader, self.executable)
                        for path in rpaths(loader)]
            candidates = [path / suffix for path in (*declared, *inherited_rpaths)]
            candidates += [directory / suffix for directory in self.library_dirs]
        for candidate in candidates:
            if candidate.is_file():
                return candidate.resolve()
        raise RuntimeError(f"Cannot resolve {name} imported by {loader}")

    def add(self, original, destination=None, inherited_rpaths=()):
        """Copy once and queue before recursion, allowing cyclic dependency graphs."""
        original = original.resolve()
        if original in self.mapping:
            context = tuple(inherited_rpaths)
            if context not in self.contexts[original]:
                self.contexts[original].add(context)
                self.queue.append((original, context))
            return self.mapping[original]
        if destination is None:
            # Distinct prefixes sometimes contain identically named libraries.
            digest = hashlib.sha256(str(original).encode()).hexdigest()[:12]
            destination = self.frameworks / (digest + "-" + original.name)
        destination = destination.resolve()
        destination.parent.mkdir(parents=True, exist_ok=True)
        if destination.resolve() != original:
            shutil.copy2(original, destination)
        destination.chmod(destination.stat().st_mode | 0o200)
        self.mapping[original] = destination
        context = tuple(inherited_rpaths)
        self.contexts[original] = {context}
        self.queue.append((original, context))
        return destination

    def collect(self):
        """Rewrite every non-system dependency to its copied bundle location."""
        while self.queue:
            original, inherited_rpaths = self.queue.pop(0)
            destination = self.mapping[original]
            current_rpaths = tuple(
                expand(path, original, self.executable) for path in rpaths(original)
            )
            dependency_rpaths = list(current_rpaths)
            dependency_rpaths.extend(path for path in inherited_rpaths
                                     if path not in dependency_rpaths)
            identifiers = run("otool", "-D", str(original)).splitlines()[1:]
            for name in dependencies(original):
                if system_library(name) or name in identifiers:
                    continue
                resolved = self.resolve(name, original, inherited_rpaths)
                # otool -L lists a dylib's own install ID before its imports.
                if resolved == original:
                    continue
                copied = self.add(resolved, inherited_rpaths=dependency_rpaths)
                reference = "@loader_path/" + os.path.relpath(copied, destination.parent)
                rewrite_key = (original, name)
                existing = self.rewrites.setdefault(rewrite_key, reference)
                if existing != reference:
                    raise RuntimeError(
                        f"Ambiguous inherited @rpath {name} imported by {original}: "
                        f"{existing} versus {reference}"
                    )
                subprocess.check_call(["install_name_tool", "-change", name,
                                       reference, str(destination)])
            if identifiers:
                subprocess.check_call(["install_name_tool", "-id",
                                       "@loader_path/" + destination.name, str(destination)])
            # Modifying a Mach-O invalidates upstream signatures. Re-sign each
            # object ad hoc for local launch; release signing happens afterwards.
            subprocess.check_call(["codesign", "--force", "--sign", "-", str(destination)])

    def validate(self):
        """Verify rewritten imports and architecture closure in the final bundle."""
        architectures = set(run("lipo", "-archs", str(self.executable)).split())
        for destination in self.mapping.values():
            available = set(run("lipo", "-archs", str(destination)).split())
            if not architectures.issubset(available):
                raise RuntimeError(f"Architecture mismatch in {destination}: need {architectures}, found {available}")
            identifiers = run("otool", "-D", str(destination)).splitlines()[1:]
            for name in dependencies(destination):
                if system_library(name) or name in identifiers:
                    continue
                if not name.startswith("@loader_path/") or not expand(name, destination, self.executable).is_file():
                    raise RuntimeError(f"Unrelocated or missing bundle dependency: {name} in {destination}")


def main():
    """Stage native GTK data and walk the executable and plugin dependency roots."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("contents", type=Path)
    parser.add_argument("executable", type=Path)
    arguments = parser.parse_args()
    packages = ["gtk4", "libadwaita-1", "gtksourceview-5", "gdk-pixbuf-2.0", "gio-2.0", "pango"]
    prefixes = {Path(run("pkg-config", "--variable=prefix", package)) for package in packages}
    library_dirs = [Path(run("pkg-config", "--variable=libdir", package)) for package in packages]
    collector = Collector(arguments.contents, arguments.executable, library_dirs)
    collector.add(arguments.executable, arguments.contents / "MacOS/akhsia")
    resources = arguments.contents / "Resources"
    # Copy GTK-specific data, never the full package-manager share directory.
    for prefix in sorted(prefixes):
        for relative in ["share/glib-2.0/schemas", "share/icons", "share/themes",
                         "share/gtksourceview-5", "share/gtk-4.0", "share/locale"]:
            source = prefix / relative
            if source.is_dir():
                shutil.copytree(source, resources / relative, dirs_exist_ok=True)
    for directory in sorted(set(library_dirs)):
        for relative in ["gio/modules", "gdk-pixbuf-2.0", "gtk-4.0"]:
            modules = directory / relative
            if modules.is_dir():
                for module in sorted(modules.rglob("*")):
                    if module.is_file() and module.suffix in (".so", ".dylib"):
                        executable_rpaths = tuple(
                            expand(path, collector.executable, collector.executable)
                            for path in rpaths(collector.executable)
                        )
                        collector.add(
                            module,
                            resources / "modules" / relative / module.relative_to(modules),
                            executable_rpaths,
                        )
    collector.collect()
    collector.validate()
    schemas = resources / "share/glib-2.0/schemas"
    if not schemas.is_dir():
        raise RuntimeError("GTK runtime contains no GSettings schemas")
    subprocess.check_call(["glib-compile-schemas", str(schemas)])
    # A relocated pixbuf cache must not embed the build Mac's absolute paths.
    loaders = [str(destination) for source, destination in collector.mapping.items()
               if "loaders" in source.parts]
    if loaders:
        cache = run("gdk-pixbuf-query-loaders", *loaders)
        cache = cache.replace(escape_cache_path(str(arguments.contents.resolve())),
                              "@AKHSIA_CONTENTS@")
        (resources / "loaders.cache.in").write_text(cache + "\n")


if __name__ == "__main__":
    main()
