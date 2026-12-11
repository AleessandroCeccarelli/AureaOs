#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Build normalized AAIB application bundles from validated source manifests."""
from __future__ import annotations

import argparse
import os
import shutil
import sys
import tempfile
import tomllib
from pathlib import Path

from validate_aurea_icons import ValidationError, validate_manifest


def toml_string(value: str) -> str:
    # JSON basic strings are a compatible subset for the strings used by AAIB.
    import json
    return json.dumps(value, ensure_ascii=False)


def render_package_manifest(data: dict) -> str:
    artwork = data["artwork"]
    variants = data["variants"]
    export = data["export"]
    lines = [
        "# SPDX-License-Identifier: GPL-3.0-or-later",
        "# Generated from the canonical *.aurea-icon.toml source manifest.",
        "# Do not edit this generated file; update the source manifest instead.",
        "",
        'format = "aurea-icon"',
        "version = 1",
        f"desktop_id = {toml_string(data['desktop_id'])}",
        f"display_name = {toml_string(data.get('display_name', data['desktop_id']))}",
        f"logical_size = {int(data.get('logical_size', 64))}",
        f"view_box = {toml_string(data['view_box'])}",
        "",
        "[artwork]",
        f"kind = {toml_string(artwork['kind'])}",
        f"symbol_only = {str(artwork['symbol_only']).lower()}",
        f"transparent_canvas = {str(artwork['transparent_canvas']).lower()}",
        f"preserve_alpha = {str(artwork['preserve_alpha']).lower()}",
        'container = "none"',
        f"preserve_brand_colors = {str(artwork.get('preserve_brand_colors', True)).lower()}",
        "",
        "[variants]",
        'light = "light.svg"',
        'dark = "dark.svg"',
        "",
        "[export]",
        f"source_format = {toml_string(export['source_format'])}",
        f"runtime_format = {toml_string(export['runtime_format'])}",
        "pixel_sizes = [" + ", ".join(str(size) for size in export["pixel_sizes"]) + "]",
        "",
    ]
    return "\n".join(lines)


def build_one(manifest_path: Path, output_root: Path) -> Path:
    validate_manifest(manifest_path)
    data = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
    desktop_id = data["desktop_id"]
    target = output_root / desktop_id
    if target.exists() or target.is_symlink():
        raise ValidationError(
            f"{target}: output already exists; move it aside before rebuilding"
        )

    source_root = manifest_path.parent.resolve()
    output_root.mkdir(parents=True, exist_ok=True)
    stage: Path | None = None
    try:
        with tempfile.TemporaryDirectory(prefix=".aaib-", dir=output_root) as temporary:
            stage = Path(temporary) / desktop_id
            stage.mkdir()
            shutil.copyfile(
                source_root / data["variants"]["light"], stage / "light.svg"
            )
            shutil.copyfile(
                source_root / data["variants"]["dark"], stage / "dark.svg"
            )
            (stage / "icon.toml").write_text(
                render_package_manifest(data), encoding="utf-8"
            )
            # Publish the complete bundle in one same-filesystem rename.
            os.replace(stage, target)
    except OSError:
        if target.exists():
            shutil.rmtree(target)
        raise
    return target


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "manifests",
        nargs="*",
        type=Path,
        help="source manifests; defaults to all *.aurea-icon.toml files",
    )
    parser.add_argument(
        "--output-root",
        type=Path,
        help="bundle output directory (default: Aurea-Design/icons/generated/applications)",
    )
    args = parser.parse_args()

    repo_root = Path(__file__).resolve().parents[2]
    source_root = repo_root / "Aurea-Design/icons/source/applications"
    output_root = (args.output_root or (
        repo_root / "Aurea-Design/icons/generated/applications"
    )).resolve()
    manifests = [
        path.resolve() for path in (args.manifests or sorted(source_root.glob("*.aurea-icon.toml")))
    ]
    if not manifests:
        print("No AAIB source manifests found.", file=sys.stderr)
        return 2

    errors = 0
    for manifest in manifests:
        try:
            output = build_one(manifest, output_root)
            print(f"BUILT {manifest.name} -> {output}")
        except (ValidationError, OSError, KeyError, TypeError, ValueError) as exc:
            errors += 1
            print(f"ERROR {manifest}: {exc}", file=sys.stderr)

    if errors:
        print(f"AAIB build completed with {errors} error(s).", file=sys.stderr)
        return 1
    print(f"AAIB build complete: {len(manifests)} bundle(s) generated.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
