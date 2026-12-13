#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Convert bounded RGB8/RGBA8 PNG assets to raw RGBA."""

from __future__ import annotations

import argparse
import struct
import zlib
from pathlib import Path

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
# Fluent Launcher power artwork is exported at 288 px; keep a bounded 512 px ceiling.
MAX_DIMENSION = 512
MAX_OUTPUT_BYTES = MAX_DIMENSION * MAX_DIMENSION * 4


def paeth(left: int, above: int, upper_left: int) -> int:
    estimate = left + above - upper_left
    distances = (
        abs(estimate - left),
        abs(estimate - above),
        abs(estimate - upper_left),
    )
    return (left, above, upper_left)[distances.index(min(distances))]


def decode_rgba8(data: bytes) -> tuple[int, int, bytes]:
    if not data.startswith(PNG_SIGNATURE):
        raise ValueError("input is not a PNG file")

    offset = len(PNG_SIGNATURE)
    width = height = bit_depth = color_type = interlace = None
    compressed = bytearray()
    saw_end = False

    while offset + 12 <= len(data):
        length = struct.unpack_from(">I", data, offset)[0]
        chunk_type = data[offset + 4:offset + 8]
        chunk_end = offset + 12 + length
        if chunk_end > len(data):
            raise ValueError("truncated PNG chunk")
        chunk = data[offset + 8:offset + 8 + length]
        expected_crc = struct.unpack_from(">I", data, offset + 8 + length)[0]
        actual_crc = zlib.crc32(chunk_type + chunk) & 0xFFFFFFFF
        if actual_crc != expected_crc:
            raise ValueError("PNG chunk CRC mismatch")

        if chunk_type == b"IHDR":
            if width is not None or length != 13:
                raise ValueError("invalid PNG header")
            width, height, bit_depth, color_type, compression, filtering, interlace = (
                struct.unpack(">IIBBBBB", chunk)
            )
            if compression != 0 or filtering != 0:
                raise ValueError("unsupported PNG compression or filter method")
        elif chunk_type == b"IDAT":
            compressed.extend(chunk)
            if len(compressed) > MAX_OUTPUT_BYTES + 65536:
                raise ValueError("compressed PNG exceeds the asset budget")
        elif chunk_type == b"IEND":
            saw_end = True
            break
        elif chunk_type[0] & 0x20 == 0 and chunk_type not in (b"IHDR",):
            raise ValueError(f"unsupported critical PNG chunk: {chunk_type!r}")

        offset = chunk_end

    if not saw_end or width is None or height is None:
        raise ValueError("incomplete PNG file")
    if not (1 <= width <= MAX_DIMENSION and 1 <= height <= MAX_DIMENSION):
        raise ValueError("PNG dimensions exceed the asset limit")
    if bit_depth != 8 or color_type not in (2, 6) or interlace != 0:
        raise ValueError("only non-interlaced 8-bit RGB or RGBA PNG is supported")

    # librsvg may omit the alpha channel when an SVG is fully opaque. Decode
    # both RGB and RGBA scanlines, then normalize them to the RGBA contract
    # consumed by the compositor's premultiplied-alpha texture pipeline.
    bytes_per_pixel = 3 if color_type == 2 else 4
    source_stride = width * bytes_per_pixel
    output_stride = width * 4
    expected = height * (source_stride + 1)
    decompressor = zlib.decompressobj()
    raw = decompressor.decompress(bytes(compressed), expected + 1)
    if len(raw) > expected or decompressor.unconsumed_tail:
        raise ValueError("PNG decompressed data exceeds the expected image size")
    raw += decompressor.flush()
    if len(raw) != expected or not decompressor.eof or decompressor.unused_data:
        raise ValueError("PNG decompressed data length is invalid")

    pixels = bytearray(height * output_stride)
    source_offset = 0
    previous = bytearray(source_stride)
    for y in range(height):
        filter_type = raw[source_offset]
        source_offset += 1
        row = bytearray(raw[source_offset:source_offset + source_stride])
        source_offset += source_stride

        for x in range(source_stride):
            left = row[x - bytes_per_pixel] if x >= bytes_per_pixel else 0
            above = previous[x]
            upper_left = (
                previous[x - bytes_per_pixel] if x >= bytes_per_pixel else 0
            )
            if filter_type == 1:
                row[x] = (row[x] + left) & 0xFF
            elif filter_type == 2:
                row[x] = (row[x] + above) & 0xFF
            elif filter_type == 3:
                row[x] = (row[x] + ((left + above) // 2)) & 0xFF
            elif filter_type == 4:
                row[x] = (row[x] + paeth(left, above, upper_left)) & 0xFF
            elif filter_type != 0:
                raise ValueError(f"unsupported PNG filter: {filter_type}")

        output_offset = y * output_stride
        if color_type == 6:
            pixels[output_offset:output_offset + output_stride] = row
        else:
            for x in range(width):
                source_pixel = x * 3
                target_pixel = output_offset + x * 4
                pixels[target_pixel:target_pixel + 3] = row[source_pixel:source_pixel + 3]
                pixels[target_pixel + 3] = 255
        previous = row

    return width, height, bytes(pixels)
    return width, height, bytes(pixels)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()

    width, height, rgba = decode_rgba8(args.source.read_bytes())

    # AureaOS's textured compositor pipeline uses premultiplied-alpha blending
    # (ONE, ONE_MINUS_SRC_ALPHA). PNG stores unassociated alpha, so convert here
    # before producing the runtime artwork payload.
    premultiplied = bytearray(rgba)
    for offset in range(0, len(premultiplied), 4):
        alpha = premultiplied[offset + 3]
        for channel in range(3):
            premultiplied[offset + channel] = (
                premultiplied[offset + channel] * alpha + 127
            ) // 255

    args.destination.parent.mkdir(parents=True, exist_ok=True)
    args.destination.write_bytes(premultiplied)
    print(
        f"{width}x{height} premultiplied RGBA8 "
        f"({len(premultiplied)} bytes): {args.destination}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
