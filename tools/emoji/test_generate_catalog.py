#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later

from pathlib import Path
import importlib.util
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("generate_catalog.py")
SPEC = importlib.util.spec_from_file_location("generate_catalog", SCRIPT)
MODULE = importlib.util.module_from_spec(SPEC)
assert SPEC and SPEC.loader
sys.modules[SPEC.name] = MODULE
SPEC.loader.exec_module(MODULE)


class CatalogGeneratorTests(unittest.TestCase):
    def test_reads_fully_qualified_sequences_and_cldr_terms(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            emoji_test = root / "emoji-test.txt"
            annotations = root / "en.xml"
            emoji_test.write_text(
                "# group: Smileys & Emotion\\n"
                "1F600 ; fully-qualified # 😀 E1.0 grinning face\\n"
                "1F600 ; minimally-qualified # 😀 E1.0 grinning face\\n"
                "# group: People & Body\\n"
                "1F44D ; fully-qualified # 👍 E0.6 thumbs up\\n"
                "# group: Component\\n"
                "1F3FB ; component # 🏻 E1.0 light skin tone\\n",
                encoding="utf-8",
            )
            annotations.write_text(
                '<ldml><annotations>'
                '<annotation cp="😀" type="tts">grinning face</annotation>'
                '<annotation cp="😀">smile | happy</annotation>'
                '<annotation cp="👍" type="tts">thumbs up</annotation>'
                '<annotation cp="👍">approve | like</annotation>'
                '</annotations></ldml>',
                encoding="utf-8",
            )

            output, count, _, _ = MODULE.generate(emoji_test, annotations, "en")

            self.assertEqual(count, 2)
            self.assertEqual(output.count('glyph: "😀"'), 1)
            self.assertIn('category: "smileys-emotion"', output)
            self.assertIn('"grinning face", "smile", "happy"', output)
            self.assertIn('glyph: "👍"', output)
            self.assertNotIn('glyph: "🏻"', output)

    def test_rejects_empty_unicode_catalog(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            emoji_test = root / "emoji-test.txt"
            annotations = root / "en.xml"
            emoji_test.write_text("# group: Component\\n", encoding="utf-8")
            annotations.write_text("<ldml/>", encoding="utf-8")
            with self.assertRaises(ValueError):
                MODULE.generate(emoji_test, annotations, "en")


if __name__ == "__main__":
    unittest.main()
