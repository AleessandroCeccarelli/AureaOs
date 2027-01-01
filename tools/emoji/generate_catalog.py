#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS
# Copyright (C) 2026 Alessandro Ceccarelli
"""Generate the AureaOS Rust emoji catalog from pinned Unicode and CLDR data.

No network access is performed. Inputs must be acquired from the official
Unicode/CLDR sources and reviewed/pinned in the asset manifest separately.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path

UNICODE_VERSION = "18.0"
CLDR_VERSION = "49.1"
GROUP_IDS = {
    "Smileys & Emotion": "smileys-emotion",
    "People & Body": "people-body",
    "Animals & Nature": "animals-nature",
    "Food & Drink": "food-drink",
    "Travel & Places": "travel-places",
    "Activities": "activities",
    "Objects": "objects",
    "Symbols": "symbols",
    "Flags": "flags",
}


@dataclass(frozen=True)
class Emoji:
    glyph: str
    category: str
    name: str
    keywords: tuple[str, ...]


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def verify_source_manifest(
    emoji_test: Path, emoji_data: Path, cldr_sources: list[tuple[str, Path]]
) -> None:
    """Verify every retained Unicode/CLDR input against AureaOS's source pins."""
    repo_root = Path(__file__).resolve().parents[2]
    manifest_path = repo_root / "assets/emoji/metadata/source-manifest.toml"
    if not manifest_path.is_file():
        raise ValueError(f"pinned emoji source manifest is missing: {manifest_path}")

    top_level: dict[str, object] = {}
    pinned_files: dict[str, tuple[str, int]] = {}
    current: dict[str, object] = {}

    def store_current() -> None:
        if not current:
            return
        relative_path = current.get("path")
        digest = current.get("sha256")
        byte_length = current.get("bytes")
        if not isinstance(relative_path, str) or not isinstance(digest, str):
            raise ValueError("invalid file entry in pinned emoji source manifest")
        if not isinstance(byte_length, int):
            raise ValueError(f"missing byte length for pinned source: {relative_path}")
        if relative_path in pinned_files:
            raise ValueError(f"duplicate pinned source path: {relative_path}")
        pinned_files[relative_path] = (digest, byte_length)

    for raw_line in manifest_path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        if line == "[[files]]":
            store_current()
            current = {}
            continue
        if "=" not in line:
            continue
        key, raw_value = (part.strip() for part in line.split("=", 1))
        if key in {"unicode_emoji_version", "cldr_version", "cldr_locales"} and not current:
            top_level[key] = json.loads(raw_value)
        elif key == "path":
            current["path"] = json.loads(raw_value)
        elif key == "sha256":
            current["sha256"] = json.loads(raw_value)
        elif key == "bytes":
            current["bytes"] = int(raw_value)
    store_current()

    if top_level.get("unicode_emoji_version") != UNICODE_VERSION:
        raise ValueError("pinned Unicode version does not match the catalog generator")
    if top_level.get("cldr_version") != CLDR_VERSION:
        raise ValueError("pinned CLDR version does not match the catalog generator")
    expected_locales = top_level.get("cldr_locales")
    supplied_locales = [locale for locale, _ in cldr_sources]
    if expected_locales != supplied_locales:
        raise ValueError(
            f"CLDR locales do not match the pinned source manifest: "
            f"expected {expected_locales}, received {supplied_locales}"
        )

    for relative_path, (expected_digest, expected_bytes) in pinned_files.items():
        relative = Path(relative_path)
        if relative.is_absolute() or ".." in relative.parts:
            raise ValueError(f"unsafe path in pinned emoji source manifest: {relative_path}")
        source_path = repo_root / relative
        if not source_path.is_file():
            raise ValueError(f"pinned emoji source file is missing: {relative_path}")
        actual_bytes = source_path.stat().st_size
        if actual_bytes != expected_bytes:
            raise ValueError(
                f"pinned emoji source byte length mismatch: {relative_path} "
                f"(expected {expected_bytes}, got {actual_bytes})"
            )
        if sha256(source_path) != expected_digest:
            raise ValueError(f"pinned emoji source SHA-256 mismatch: {relative_path}")

    supplied_paths = [emoji_test, emoji_data, *(path for _, path in cldr_sources)]
    for source_path in supplied_paths:
        try:
            relative_path = source_path.resolve().relative_to(repo_root).as_posix()
        except ValueError as error:
            raise ValueError(
                f"emoji generator input is outside the AureaOS repository: {source_path}"
            ) from error
        if relative_path not in pinned_files:
            raise ValueError(f"emoji generator input is not pinned: {relative_path}")


def annotation_key(sequence: str) -> str:
    """CLDR annotation keys omit U+FE0F by specification."""
    return sequence.replace("\ufe0f", "")


def read_cldr(path: Path) -> dict[str, tuple[str, tuple[str, ...]]]:
    """Return normalized codepoint-sequence -> (short name, keywords) from CLDR XML."""
    root = ET.parse(path).getroot()
    names: dict[str, str] = {}
    keywords: dict[str, list[str]] = {}
    for node in root.iter():
        if node.tag.rsplit("}", 1)[-1] != "annotation":
            continue
        sequence = annotation_key(node.attrib.get("cp", ""))
        if not sequence:
            continue
        value = (node.text or "").strip()
        if node.attrib.get("type") == "tts":
            if value:
                names[sequence] = value
        elif value:
            keywords.setdefault(sequence, []).extend(
                part.strip() for part in value.split("|") if part.strip()
            )
    return {
        sequence: (
            names.get(sequence, ""),
            tuple(dict.fromkeys(keywords.get(sequence, []))),
        )
        for sequence in set(keywords) | set(names)
    }


def read_emoji_presentation(path: Path) -> list[tuple[int, int]]:
    """Read and merge Unicode Emoji_Presentation scalar ranges."""
    ranges: list[tuple[int, int]] = []
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#") or ";" not in line:
            continue
        codepoints, property_data = (part.strip() for part in line.split(";", 1))
        property_name = property_data.split("#", 1)[0].strip()
        if property_name != "Emoji_Presentation":
            continue
        if ".." in codepoints:
            first_text, last_text = codepoints.split("..", 1)
            first, last = int(first_text, 16), int(last_text, 16)
        else:
            first = last = int(codepoints, 16)
        if first > last or last > 0x10FFFF:
            raise ValueError("invalid Emoji_Presentation code point range")
        ranges.append((first, last))
    ranges.sort()
    merged: list[tuple[int, int]] = []
    for first, last in ranges:
        if merged and first <= merged[-1][1] + 1:
            previous_first, previous_last = merged[-1]
            merged[-1] = (previous_first, max(previous_last, last))
        else:
            merged.append((first, last))
    ranges = merged
    if not ranges:
        raise ValueError("emoji-data.txt contains no Emoji_Presentation ranges")
    return ranges

def read_unicode_emoji(path: Path) -> list[tuple[str, str, str]]:
    """Read fully-qualified entries, groups and official Unicode fallback names."""
    current_group: str | None = None
    entries: list[tuple[str, str, str]] = []
    seen: set[str] = set()
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if line.startswith("# group:"):
            current_group = line.split(":", 1)[1].strip()
            continue
        if not line or line.startswith("#") or ";" not in line:
            continue
        codepoints, remainder = (part.strip() for part in line.split(";", 1))
        status, _, comment = remainder.partition("#")
        if status.strip() != "fully-qualified" or current_group not in GROUP_IDS:
            continue
        glyph = "".join(chr(int(value, 16)) for value in codepoints.split())
        match = re.search(r"E[0-9]+(?:\.[0-9]+)?\s+(?:\[\d+\]\s*)?(.*)$", comment.strip())
        unicode_name = match.group(1).strip() if match else ""
        if glyph not in seen:
            entries.append((glyph, GROUP_IDS[current_group], unicode_name))
            seen.add(glyph)
    if not entries:
        raise ValueError("emoji-test.txt produced no fully-qualified entries")
    return entries

def rust_string(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def derive_skin_tone_variants(
    unicode_entries: list[tuple[str, str, str]],
) -> list[tuple[str, str]]:
    """Return (base, variant) pairs only when the unmodified base is present."""
    glyphs = {glyph for glyph, _, _ in unicode_entries}
    variants: list[tuple[str, str]] = []
    for glyph, _, _ in unicode_entries:
        scalars = [ord(character) for character in glyph]
        if not any(0x1F3FB <= scalar <= 0x1F3FF for scalar in scalars):
            continue
        base = "".join(
            chr(scalar) for scalar in scalars
            if not 0x1F3FB <= scalar <= 0x1F3FF
        )
        if base in glyphs and base != glyph:
            variants.append((base, glyph))
    return variants


def generate(
    emoji_test: Path, emoji_data: Path, cldr_sources: list[tuple[str, Path]]
) -> tuple[str, int, int, int, str, str, list[tuple[str, str]]]:
    if not cldr_sources:
        raise ValueError("at least one CLDR annotation source is required")
    annotations_by_locale = [
        (locale, read_cldr(path)) for locale, path in cldr_sources
    ]
    _, primary_annotations = next(
        ((locale, data) for locale, data in annotations_by_locale if locale == "en"),
        annotations_by_locale[0],
    )
    unicode_entries = read_unicode_emoji(emoji_test)
    skin_tone_variants = derive_skin_tone_variants(unicode_entries)
    emoji_presentation_ranges = read_emoji_presentation(emoji_data)
    generated: list[Emoji] = []
    missing_names: list[str] = []

    for glyph, category, unicode_name in unicode_entries:
        primary_name, primary_terms = primary_annotations.get(annotation_key(glyph), ("", ()))
        if not primary_name:
            missing_names.append(" ".join(f"{ord(char):04X}" for char in glyph))
            primary_name = primary_terms[0] if primary_terms else unicode_name
        if not primary_name:
            primary_name = "emoji"
        all_terms: list[str] = [unicode_name.casefold()] if unicode_name else []
        for _, annotations in annotations_by_locale:
            name, terms = annotations.get(annotation_key(glyph), ("", ()))
            all_terms.extend(term.casefold() for term in (name, *terms) if term.strip())
        search_terms = tuple(dict.fromkeys(all_terms))
        generated.append(Emoji(glyph, category, primary_name, search_terms))

    lines = [
        "// @generated by tools/emoji/generate_catalog.py; do not edit by hand.",
        f"// Unicode Emoji {UNICODE_VERSION}; CLDR {CLDR_VERSION}; locales {', '.join(locale for locale, _ in cldr_sources)}.",
        "pub const EMOJI_CATALOG: &[EmojiEntry] = &[",
    ]
    for entry in generated:
        keywords = ", ".join(rust_string(term) for term in entry.keywords)
        lines.append(
            "    EmojiEntry { glyph: "
            + rust_string(entry.glyph)
            + ", category: "
            + rust_string(entry.category)
            + ", keywords: &["
            + keywords
            + "] },"
        )
    lines.extend([
        "];",
        "pub const EMOJI_VARIANTS: &[EmojiVariant] = &[",
    ])
    for base_glyph, variant_glyph in skin_tone_variants:
        lines.append(
            "    EmojiVariant { base_glyph: "
            + rust_string(base_glyph)
            + ", glyph: "
            + rust_string(variant_glyph)
            + ", kind: EmojiVariantKind::SkinTone },"
        )
    lines.extend([
        "];",
        "pub const EMOJI_PRESENTATION_RANGES: &[(u32, u32)] = &[",
    ])
    for first, last in emoji_presentation_ranges:
        lines.append(f"    (0x{first:04X}, 0x{last:04X}),")
    lines.append("];")
    if missing_names:
        print(
            f"warning: {len(missing_names)} sequences have no CLDR short name; "
            "they remain in the catalog with a fallback label",
            file=sys.stderr,
        )
    return (
        "\n".join(lines) + "\n",
        len(generated),
        len(skin_tone_variants),
        len(emoji_presentation_ranges),
        sha256(emoji_test),
        sha256(emoji_data),
        [(locale, sha256(path)) for locale, path in cldr_sources],
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--emoji-test", required=True, type=Path)
    parser.add_argument("--emoji-data", required=True, type=Path)
    parser.add_argument(
        "--cldr-annotations",
        required=True,
        action="append",
        metavar="LOCALE=PATH",
        help="CLDR annotation XML; repeat for each searchable language",
    )
    parser.add_argument(
        "--output",
        type=Path,
        default=Path("Aurea-APIs/aurea-desktop-api/src/emoji_catalog_generated.rs"),
    )
    parser.add_argument(
        "--manifest",
        type=Path,
        default=Path("assets/emoji/metadata/catalog-source.toml"),
    )
    args = parser.parse_args()

    try:
        cldr_sources = []
        seen_locales = set()
        for source in args.cldr_annotations:
            locale, separator, path = source.partition("=")
            if not separator or not locale.strip() or not path.strip():
                raise ValueError("--cldr-annotations must use LOCALE=PATH")
            locale = locale.strip().lower()
            if locale in seen_locales:
                raise ValueError(f"duplicate CLDR locale: {locale}")
            seen_locales.add(locale)
            cldr_sources.append((locale, Path(path.strip())))
        verify_source_manifest(args.emoji_test, args.emoji_data, cldr_sources)
        content, count, variant_count, range_count, unicode_hash, emoji_data_hash, cldr_hashes = generate(
            args.emoji_test, args.emoji_data, cldr_sources
        )
    except (OSError, ET.ParseError, ValueError) as error:
        print(f"emoji catalog generation failed: {error}", file=sys.stderr)
        return 2

    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(content, encoding="utf-8", newline="\n")
    args.manifest.parent.mkdir(parents=True, exist_ok=True)
    manifest = (
        "# Generated by tools/emoji/generate_catalog.py.\n"
        f'unicode_emoji_version = "{UNICODE_VERSION}"\n'
        f'cldr_version = "{CLDR_VERSION}"\n'
        f'cldr_locales = [{", ".join(rust_string(locale) for locale, _ in cldr_sources)}]\n'
        f'emoji_test_sha256 = "{unicode_hash}"\n'
        f'emoji_data_sha256 = "{emoji_data_hash}"\n'
        + "".join(
            f'cldr_{locale.replace("-", "_")}_sha256 = "{digest}"\n'
            for locale, digest in cldr_hashes
        )
        + f"fully_qualified_entry_count = {count}\n"
        + f"skin_tone_variant_count = {variant_count}\n"
        + f"emoji_presentation_range_count = {range_count}\n"
        'unicode_source = "https://www.unicode.org/Public/emoji/18.0/emoji-test.txt"\n'
        'cldr_source = "https://github.com/unicode-org/cldr"\n'
    )
    args.manifest.write_text(manifest, encoding="utf-8", newline="\n")
    print(f"generated {count} emoji entries and {variant_count} skin-tone variants -> {args.output}")
    print(f"source manifest -> {args.manifest}")
    print(f"search languages: {', '.join(locale for locale, _ in cldr_sources)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
