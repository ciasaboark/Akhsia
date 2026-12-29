"""Tests of the keyboard shortcut conversion in docs/hooks/shortcuts.py and of the check against the application.

Run from the project root: python3 -m unittest discover -s docs/tools -p "test_*.py"
"""

import importlib.util
import sys
import types
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

spec = importlib.util.spec_from_file_location("shortcuts_hook", ROOT / "docs" / "hooks" / "shortcuts.py")
hook = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hook)

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_shortcuts  # noqa: E402


class Page:
    """Stands in for a page of the site, which the hook only uses for its name."""

    def __init__(self, name="manual/test.md"):
        self.file = types.SimpleNamespace(src_path=name)


class ConversionTests(unittest.TestCase):
    def test_primary_is_ctrl_on_windows_and_linux_and_command_on_the_mac(self):
        self.assertEqual(hook.parts_for("<Primary>s", "win"), ["Ctrl", "S"])
        self.assertEqual(hook.parts_for("<Primary>s", "linux"), ["Ctrl", "S"])
        self.assertEqual(hook.parts_for("<Primary>s", "mac"), ["⌘", "S"])

    def test_several_modifiers_keep_their_order(self):
        self.assertEqual(hook.parts_for("<Primary><Shift>s", "win"), ["Ctrl", "Shift", "S"])
        self.assertEqual(hook.parts_for("<Primary><Shift>s", "mac"), ["⇧", "⌘", "S"])
        self.assertEqual(hook.parts_for("<Alt>1", "mac"), ["⌥", "1"])

    def test_the_mac_puts_the_modifiers_in_its_own_order(self):
        # Control, Option, Shift, Command, whatever order the application lists them in.
        self.assertEqual(hook.parts_for("<Primary><Alt><Shift><Control>x", "mac"), ["⌃", "⌥", "⇧", "⌘", "X"])
        # The other systems keep the order of the application.
        self.assertEqual(hook.parts_for("<Primary><Alt><Shift><Control>x", "win"), ["Ctrl", "Alt", "Shift", "Ctrl", "X"])

    def test_keys_that_are_not_letters_are_named(self):
        self.assertEqual(hook.parts_for("<Primary>comma", "win"), ["Ctrl", ","])
        self.assertEqual(hook.parts_for("F5", "mac"), ["F5"])
        self.assertEqual(hook.parts_for("<Primary>Tab", "linux"), ["Ctrl", "Tab"])

    def test_the_mac_writes_its_keys_together_and_the_others_with_plus(self):
        self.assertNotIn("<span>+</span>", hook.render_keys(["⌘", "S"], "mac"))
        self.assertIn("<span>+</span>", hook.render_keys(["Ctrl", "S"], "win"))

    def test_mistakes_in_the_file_are_errors(self):
        with self.assertRaises(hook.PluginError):
            hook.parts_for("<Hyper>s", "win")
        with self.assertRaises(hook.PluginError):
            hook.parts_for("<Primary>", "win")

    def test_systems_that_agree_share_one_version(self):
        markup = hook.render({"accelerator": "<Primary>s"})
        self.assertEqual(markup.count('class="os-key"'), 2)
        self.assertIn('data-os-for="win linux"', markup)
        self.assertIn('data-os-for="mac"', markup)

    def test_a_system_that_differs_gets_its_own_version(self):
        markup = hook.render({"accelerator": "<Primary>q", "os": {"win": "<Alt>F4"}})
        self.assertEqual(markup.count('class="os-key"'), 3)
        self.assertIn('data-os-for="win"', markup)
        self.assertIn('data-os-for="mac"', markup)
        self.assertIn('data-os-for="linux"', markup)
        self.assertIn("Alt", markup.split('data-os-for="win"')[1].split("</span></span>")[0])

    def test_text_in_a_key_is_escaped(self):
        self.assertIn("&lt;", hook.render_keys(["<"], "win"))


class PageTests(unittest.TestCase):
    def setUp(self):
        hook.on_config({})

    def test_a_key_token_is_replaced_in_a_page(self):
        out = hook.on_page_markdown("Press {{ key:save }} to save.", Page(), {}, [])
        self.assertIn("<kbd", out)
        self.assertNotIn("{{", out)
        self.assertIn("Press ", out)

    def test_every_shortcut_in_the_file_can_be_written(self):
        for shortcut_id in hook._shortcuts:
            out = hook.on_page_markdown("{{ key:%s }}" % shortcut_id, Page(), {}, [])
            self.assertIn("os-key", out, shortcut_id)

    def test_an_unknown_shortcut_stops_the_build(self):
        with self.assertRaises(hook.PluginError):
            hook.on_page_markdown("{{ key:no-such-thing }}", Page(), {}, [])

    def test_the_table_lists_every_shortcut(self):
        out = hook.on_page_markdown("{{ shortcuts-table }}", Page(), {}, [])
        self.assertEqual(out.count("\n| "), len(hook._shortcuts) + 1)
        self.assertIn("**File** > Save As", out)


class ApplicationTests(unittest.TestCase):
    def test_the_file_matches_the_application(self):
        self.assertEqual(check_shortcuts.problems(), [])

    def test_the_check_notices_a_difference(self):
        original = check_shortcuts.in_documentation
        try:
            check_shortcuts.in_documentation = lambda: {**original(), "accel-save": "<Primary>q", "accel-bogus": "F9"}
            found = " ".join(check_shortcuts.problems())
            self.assertIn("accel-save", found)
            self.assertIn("accel-bogus", found)
        finally:
            check_shortcuts.in_documentation = original


if __name__ == "__main__":
    unittest.main()
