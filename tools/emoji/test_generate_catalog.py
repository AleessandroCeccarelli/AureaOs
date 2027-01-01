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
    def test_reads_fully_qualified_sequences_and_merges_locales(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            emoji_test = root / "emoji-test.txt"
            emoji_data = root / "emoji-data.txt"
            english = root / "en.xml"
            italian = root / "it.xml"
            emoji_test.write_text("\n".join([
                "# group: Smileys & Emotion",
                "1F600 ; fully-qualified # 😀 E1.0 grinning face",
                "1F600 ; minimally-qualified # 😀 E1.0 grinning face",
                "# group: People & Body",
                "1F44D ; fully-qualified # 👍 E0.6 thumbs up",
                "1F44D 1F3FB ; fully-qualified # 👍🏻 E1.0 thumbs up: light skin tone",
                "1F44D 1F3FD ; fully-qualified # 👍🏽 E1.0 thumbs up: medium skin tone",
                "# group: Component",
                "1F3FB ; component # 🏻 E1.0 light skin tone",
            ]), encoding="utf-8")
            emoji_data.write_text("1F600 ; Emoji_Presentation\\n1F44D ; Emoji_Presentation\\n", encoding="utf-8")
            english.write_text(
                '<ldml><annotations>'
                '<annotation cp="😀" type="tts">grinning face</annotation>'
                '<annotation cp="😀">smile | happy</annotation>'
                '<annotation cp="👍" type="tts">thumbs up</annotation>'
                '<annotation cp="👍">approve | like</annotation>'
                '</annotations></ldml>',
                encoding="utf-8",
            )
            italian.write_text(
                '<ldml><annotations>'
                '<annotation cp="😀" type="tts">faccina sorridente</annotation>'
                '<annotation cp="😀">sorriso | felice</annotation>'
                '<annotation cp="👍" type="tts">pollice in su</annotation>'
                '<annotation cp="👍">approvazione | mi piace</annotation>'
                '</annotations></ldml>',
                encoding="utf-8",
            )

            output, count, variant_count, range_count, _, _, hashes = MODULE.generate(
                emoji_test, emoji_data, [("en", english), ("it", italian)]
            )

            self.assertEqual(count, 4)
            self.assertEqual(variant_count, 2)
            self.assertEqual(range_count, 2)
            self.assertIn('pub const EMOJI_PRESENTATION_RANGES', output)
            self.assertEqual([locale for locale, _ in hashes], ["en", "it"])
            self.assertIn('EmojiVariant { base_glyph: "👍", glyph: "👍🏻", kind: EmojiVariantKind::SkinTone }', output)
            self.assertIn('EmojiVariant { base_glyph: "👍", glyph: "👍🏽", kind: EmojiVariantKind::SkinTone }', output)
            self.assertEqual(output.count('glyph: "😀"'), 1)
            self.assertIn('category: "smileys-emotion"', output)
            self.assertIn('"grinning face"', output)
            self.assertIn('"faccina sorridente"', output)
            self.assertIn('"sorriso"', output)
            self.assertIn('"thumbs up: light skin tone"', output)
            self.assertIn('"thumbs up: medium skin tone"', output)
            self.assertIn('glyph: "👍"', output)
            self.assertNotIn('glyph: "🏻"', output)

    def test_rejects_empty_unicode_catalog(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            emoji_test = root / "emoji-test.txt"
            emoji_data = root / "emoji-data.txt"
            annotations = root / "en.xml"
            emoji_test.write_text("# group: Component\n", encoding="utf-8")
            emoji_data.write_text("1F600 ; Emoji_Presentation\\n", encoding="utf-8")
            annotations.write_text("<ldml/>", encoding="utf-8")
            with self.assertRaises(ValueError):
                MODULE.generate(emoji_test, emoji_data, [("en", annotations)])

    def test_rejects_no_cldr_sources(self):
        with tempfile.TemporaryDirectory() as temporary:
            emoji_test = Path(temporary) / "emoji-test.txt"
            emoji_test.write_text("# group: Component\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                MODULE.generate(emoji_test, emoji_data, [])


if __name__ == "__main__":
    unittest.main()
