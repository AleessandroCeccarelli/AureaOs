#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Validate Aurea Adaptive Icon Bundle source manifests (Python 3.11+)."""
from __future__ import annotations

import argparse
import re
import sys
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path

DESKTOP_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9_.-]*$")
SAFE_ASSET = re.compile(r"^[A-Za-z0-9][A-Za-z0-9_.-]*\.svg$")
FORBIDDEN_ELEMENTS = {"script", "foreignObject", "image"}
XLINK_HREF = "{http://www.w3.org/1999/xlink}href"


class ValidationError(Exception):
    pass


def fail(message: str) -> None:
    raise ValidationError(message)


def local_name(tag: str) -> str:
    return tag.rsplit("}", 1)[-1]


def validate_svg(path: Path, expected_view_box: str) -> None:
    try:
        root = ET.parse(path).getroot()
    except (ET.ParseError, OSError) as exc:
        fail(f"{path.name}: cannot parse SVG: {exc}")

    if local_name(root.tag) != "svg":
        fail(f"{path.name}: root element must be <svg>")

    view_box = root.attrib.get("viewBox")
    if view_box != expected_view_box:
        fail(f"{path.name}: viewBox must be exactly {expected_view_box!r}")

    for element in root.iter():
        name = local_name(element.tag)
        if name in FORBIDDEN_ELEMENTS:
            fail(f"{path.name}: forbidden SVG element <{name}>")
        for key, value in element.attrib.items():
            attr = local_name(key).lower()
            if attr.startswith("on"):
                fail(f"{path.name}: event-handler attribute {key!r} is forbidden")
            if key == XLINK_HREF or attr == "href":
                fail(f"{path.name}: external or embedded href references are forbidden")
            if "url(" in value.lower() and not re.fullmatch(
                r".*url\(#[A-Za-z_][A-Za-z0-9_.:-]*\).*", value
            ):
                fail(f"{path.name}: external CSS URL reference is forbidden")


def validate_manifest(manifest_path: Path) -> None:
    try:
        data = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, tomllib.TOMLDecodeError) as exc:
        fail(f"{manifest_path}: cannot read TOML: {exc}")

    if data.get("format") != "aurea-icon" or data.get("version") != 1:
        fail(f"{manifest_path}: expected format='aurea-icon' and version=1")
    desktop_id = data.get("desktop_id")
    if not isinstance(desktop_id, str) or not DESKTOP_ID.fullmatch(desktop_id):
        fail(f"{manifest_path}: desktop_id is missing or invalid")

    artwork = data.get("artwork", {})
    required_artwork = {
        "kind": "application-symbol",
        "symbol_only": True,
        "transparent_canvas": True,
        "preserve_alpha": True,
        "container": "none",
    }
    for key, expected in required_artwork.items():
        if artwork.get(key) != expected:
            fail(f"{manifest_path}: artwork.{key} must be {expected!r}")

    view_box = data.get("view_box")
    if not isinstance(view_box, str) or not view_box.strip():
        fail(f"{manifest_path}: view_box is required")

    variants = data.get("variants")
    if not isinstance(variants, dict):
        fail(f"{manifest_path}: [variants] table is required")

    source_root = manifest_path.parent.resolve()
    for appearance in ("light", "dark"):
        filename = variants.get(appearance)
        if not isinstance(filename, str) or not SAFE_ASSET.fullmatch(filename):
            fail(f"{manifest_path}: variants.{appearance} must be a local SVG filename")
        source_path = (source_root / filename).resolve()
        if source_path.parent != source_root:
            fail(f"{manifest_path}: variants.{appearance} escapes its source directory")
        if not source_path.is_file():
            fail(f"{manifest_path}: missing {appearance} source {filename!r}")
        validate_svg(source_path, view_box)

    export = data.get("export", {})
    if export.get("source_format") != "svg" or export.get("runtime_format") != "rgba8-premultiplied":
        fail(f"{manifest_path}: unsupported export formats")
    sizes = export.get("pixel_sizes")
    if not isinstance(sizes, list) or not sizes or any(
        type(size) is not int or size <= 0 for size in sizes
    ):
        fail(f"{manifest_path}: export.pixel_sizes must contain positive integers")
    if len(set(sizes)) != len(sizes):
        fail(f"{manifest_path}: export.pixel_sizes must not contain duplicates")

    print(f"OK  {desktop_id}: Light + Dark SVG sources are valid")


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Validate Aurea Adaptive Icon Bundle source manifests."
    )
    parser.add_argument(
        "manifests",
        nargs="*",
        type=Path,
        help="manifest paths; defaults to all *.aurea-icon.toml files in the source directory",
    )
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    manifests = args.manifests or sorted(
        (root / "Aurea-Design/icons/source/applications").glob("*.aurea-icon.toml")
    )
    if not manifests:
        print("No AAIB source manifests found.", file=sys.stderr)
        return 2

    errors = 0
    for manifest in manifests:
        try:
            validate_manifest(manifest.resolve())
        except ValidationError as exc:
            errors += 1
            print(f"ERROR {exc}", file=sys.stderr)
    if errors:
        print(f"AAIB validation failed: {errors} manifest(s) invalid.", file=sys.stderr)
        return 1
    print(f"AAIB validation complete: {len(manifests)} manifest(s) valid.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
