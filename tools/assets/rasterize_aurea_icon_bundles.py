#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Rasterize validated AAIB SVG variants into premultiplied RGBA8 runtime assets."""
from __future__ import annotations

import argparse
import subprocess
import tempfile
import tomllib
from pathlib import Path


def rasterize(bundle: Path, converter: Path, renderer: str) -> None:
    bundle = bundle.resolve()
    manifest = tomllib.loads((bundle / "icon.toml").read_text(encoding="utf-8"))
    desktop_id = manifest["desktop_id"]
    if bundle.name != desktop_id:
        raise ValueError(f"{bundle}: directory does not match desktop_id {desktop_id!r}")
    sizes = manifest["export"]["pixel_sizes"]
    if not sizes or any(type(size) is not int or not 1 <= size <= 512 for size in sizes):
        raise ValueError(f"{bundle}: pixel_sizes must be within 1..512")

    generated = bundle / "generated"
    generated.mkdir(parents=True, exist_ok=True)
    for appearance in ("light", "dark"):
        source = bundle / f"{appearance}.svg"
        if not source.is_file():
            raise ValueError(f"{bundle}: missing {appearance}.svg")
        for size in sizes:
            destination = generated / f"{appearance}-{size}.rgba"
            with tempfile.TemporaryDirectory(prefix=".aaib-raster-", dir=generated) as tmp:
                png = Path(tmp) / "icon.png"
                subprocess.run(
                    [renderer, f"--width={size}", f"--height={size}",
                     f"--output={png}", str(source)],
                    check=True,
                )
                subprocess.run(
                    ["python3", str(converter), str(png), str(destination)],
                    check=True,
                )
            expected = size * size * 4
            if destination.stat().st_size != expected:
                raise ValueError(
                    f"{destination}: expected {expected} RGBA bytes, "
                    f"got {destination.stat().st_size}"
                )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--png-to-rgba", type=Path, required=True)
    parser.add_argument("--renderer", default="rsvg-convert")
    parser.add_argument("bundles", nargs="+", type=Path)
    args = parser.parse_args()
    converter = args.png_to_rgba.resolve()
    if not converter.is_file():
        parser.error(f"PNG converter does not exist: {converter}")
    for bundle in args.bundles:
        rasterize(bundle, converter, args.renderer)
        print(f"RASTERIZED {bundle}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
