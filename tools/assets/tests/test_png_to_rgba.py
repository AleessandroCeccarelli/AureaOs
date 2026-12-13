#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Regression tests for the bounded PNG-to-RGBA asset converter."""

from __future__ import annotations

import importlib.util
import struct
import unittest
import zlib
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "png_to_rgba.py"
SPEC = importlib.util.spec_from_file_location("png_to_rgba", SCRIPT)
assert SPEC and SPEC.loader
CONVERTER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CONVERTER)


def chunk(kind: bytes, payload: bytes) -> bytes:
    body = kind + payload
    return struct.pack(">I", len(payload)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)


def png(width: int, height: int, color_type: int, rows: list[bytes], *,
        bit_depth: int = 8, interlace: int = 0, filter_method: int = 0) -> bytes:
    channels = 3 if color_type == 2 else 4
    raw = b"".join(b"\x00" + row for row in rows)
    header = struct.pack(">IIBBBBB", width, height, bit_depth, color_type, 0, filter_method, interlace)
    return (
        CONVERTER.PNG_SIGNATURE
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw))
        + chunk(b"IEND", b"")
    )


class PngToRgbaTests(unittest.TestCase):
    def test_rgb8_is_expanded_with_opaque_alpha(self) -> None:
        source = png(2, 1, 2, [bytes((255, 0, 10, 4, 5, 6))])
        width, height, rgba = CONVERTER.decode_rgba8(source)
        self.assertEqual((width, height), (2, 1))
        self.assertEqual(rgba, bytes((255, 0, 10, 255, 4, 5, 6, 255)))

    def test_rgba8_preserves_transparency(self) -> None:
        expected = bytes((100, 50, 25, 128, 9, 8, 7, 0))
        source = png(2, 1, 6, [expected])
        self.assertEqual(CONVERTER.decode_rgba8(source), (2, 1, expected))

    def test_all_png_scanline_filters_decode(self) -> None:
        # A one-pixel row exercises each filter's zero-neighbour case.
        for filter_type in range(5):
            row = bytes((10, 20, 30))
            raw = bytes((filter_type,)) + row
            header = struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)
            source = (CONVERTER.PNG_SIGNATURE + chunk(b"IHDR", header)
                      + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))
            with self.subTest(filter_type=filter_type):
                self.assertEqual(
                    CONVERTER.decode_rgba8(source)[2],
                    bytes((10, 20, 30, 255)),
                )

    def test_rejects_truncated_chunk(self) -> None:
        with self.assertRaisesRegex(ValueError, "truncated"):
            CONVERTER.decode_rgba8(CONVERTER.PNG_SIGNATURE + b"\x00\x00\x00\x0dIHDR")

    def test_rejects_crc_mismatch(self) -> None:
        source = bytearray(png(1, 1, 2, [bytes((1, 2, 3))]))
        source[-5] ^= 0x01
        with self.assertRaisesRegex(ValueError, "CRC"):
            CONVERTER.decode_rgba8(bytes(source))

    def test_rejects_unsupported_bit_depth_and_interlace(self) -> None:
        for options in ({"bit_depth": 16}, {"interlace": 1}):
            with self.subTest(options=options):
                source = png(1, 1, 2, [bytes((1, 2, 3))], **options)
                with self.assertRaisesRegex(ValueError, "only non-interlaced"):
                    CONVERTER.decode_rgba8(source)

    def test_rejects_oversized_dimensions(self) -> None:
        source = png(513, 1, 2, [bytes((1, 2, 3))])
        with self.assertRaisesRegex(ValueError, "dimensions"):
            CONVERTER.decode_rgba8(source)


if __name__ == "__main__":
    unittest.main()
