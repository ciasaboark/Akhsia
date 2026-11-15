"""Portable regression tests for the macOS dependency collector's graph logic."""

import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("collector", Path(__file__).with_name("collect-macos-runtime.py"))
collector = importlib.util.module_from_spec(spec)
spec.loader.exec_module(collector)


class RuntimeCollectionTests(unittest.TestCase):
    """Exercise relocation decisions without requiring Apple tools on Linux."""

    def test_cyclic_dependencies_are_copied_once_and_relocated(self):
        """Cycles and filenames with spaces must not leave original imports or
        repeatedly enqueue libraries. Apple tool calls are recorded for review.
        """
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            executable = root / "akhsia"
            first = root / "prefix one/libshared.dylib"
            second = root / "prefix two/libshared.dylib"
            for path in [executable, first, second]:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"fixture")
            graph = {executable: [str(first), "/usr/lib/libSystem.B.dylib"],
                     first: [str(first), str(second)], second: [str(second), str(first)]}
            bundle = root / "Akhsia.app/Contents"
            instance = collector.Collector(bundle, executable, [])
            instance.add(executable, bundle / "MacOS/akhsia")
            with patch.object(collector, "dependencies", side_effect=lambda path: graph[path]), \
                    patch.object(collector, "run", return_value="fixture\ninstall-id"), \
                    patch.object(collector.subprocess, "check_call") as calls:
                instance.collect()
            self.assertEqual(len(instance.mapping), 3)
            self.assertNotEqual(instance.mapping[first], instance.mapping[second])
            changes = [call.args[0] for call in calls.call_args_list if "-change" in call.args[0]]
            self.assertEqual(len(changes), 3)
            self.assertTrue(all(command[3].startswith("@loader_path/") for command in changes))

    def test_unresolved_dependencies_fail_instead_of_shipping_partial_runtime(self):
        """Missing imports must stop packaging even if the main binary copied."""
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            instance = collector.Collector(root / "Contents", root / "akhsia", [])
            with self.assertRaisesRegex(RuntimeError, "Cannot resolve"):
                instance.resolve(str(root / "missing.dylib"), root / "akhsia")

    def test_inherited_runpaths_resolve_transitive_imports(self):
        """A leaf can use an @rpath declared by the executable ancestor."""
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            loader = root / "prefix/lib/leaf.dylib"
            ancestor = root / "prefix/bin/akhsia"
            target = root / "prefix/lib/transitive.dylib"
            target.parent.mkdir(parents=True)
            target.write_bytes(b"fixture")
            instance = collector.Collector(root / "Contents", ancestor, [])
            with patch.object(collector, "rpaths", return_value=[]):
                self.assertEqual(
                    instance.resolve("@rpath/transitive.dylib", loader, (target.parent,)),
                    target,
                )

    def test_intermediate_dependency_runpaths_reach_leaf_imports(self):
        """A dylib's LC_RPATH remains available to its transitive children."""
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            executable = root / "bin/akhsia"
            first = root / "lib/first.dylib"
            second = root / "lib/second.dylib"
            target = root / "private/transitive.dylib"
            for path in (executable, first, second, target):
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"fixture")
            graph = {
                executable: [str(first)],
                first: [str(second)],
                second: ["@rpath/transitive.dylib"],
                target: [],
            }
            path_sets = {
                executable: [],
                first: ["@loader_path/../private"],
                second: [],
                target: [],
            }
            bundle = root / "Akhsia.app/Contents"
            instance = collector.Collector(bundle, executable, [])
            instance.add(executable, bundle / "MacOS/akhsia")
            with patch.object(collector, "dependencies", side_effect=lambda path: graph[path]), \
                    patch.object(collector, "rpaths", side_effect=lambda path: path_sets[path]), \
                    patch.object(collector, "run", return_value="binary\n"), \
                    patch.object(collector.subprocess, "check_call") as calls:
                instance.collect()
            self.assertIn(target.resolve(), instance.mapping)
            self.assertTrue(any("@loader_path/" in call.args[0][3]
                                for call in calls.call_args_list
                                if "-change" in call.args[0]))

    def test_cache_path_escaping_handles_quotes_and_backslashes(self):
        """Relocated cache entries remain valid when the app path has quotes."""
        self.assertEqual(
            collector.escape_cache_path('C:\\Users\\A "B"'),
            'C:\\\\Users\\\\A \\"B\\"',
        )


if __name__ == "__main__":
    unittest.main()
