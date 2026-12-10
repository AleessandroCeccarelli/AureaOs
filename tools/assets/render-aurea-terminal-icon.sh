#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Export the Aurea Terminal's single circular symbol as bounded RGBA8 textures.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
SOURCE_ROOT="${REPO_ROOT}/aurea-human-interfaces/icons/source/applications"
OUTPUT_ROOT="${REPO_ROOT}/aurea-human-interfaces/icons/generated/applications"
RENDERER="${RSVG_CONVERT:-rsvg-convert}"
PYTHON="${PYTHON:-python3}"
# Application icons share the desktop's 64-logical-pixel footprint.
# These raster variants cover 1x, 1.5x, 2x and 3x output scale.
SYMBOL_SIZES=(64 96 128 192)
SOURCE="aurea-terminal-symbol.svg"

[[ -s "${SOURCE_ROOT}/${SOURCE}" ]] || { printf 'Missing application symbol source: %s\n' "${SOURCE_ROOT}/${SOURCE}" >&2; exit 1; }
command -v "${RENDERER}" >/dev/null 2>&1 || { printf 'Application symbol export requires rsvg-convert.\n' >&2; exit 1; }
command -v "${PYTHON}" >/dev/null 2>&1 || { printf 'Application symbol export requires Python 3.\n' >&2; exit 1; }

renderer_version="$("${RENDERER}" --version 2>&1 | head -n 1)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"
{
    printf 'Aurea Terminal circular symbol RGBA8 assets\n'
    printf 'Source: aurea-human-interfaces/icons/source/applications/%s\n' "${SOURCE}"
    printf 'Renderer: %s\n' "${renderer_version}"
    printf 'Format: tightly packed premultiplied RGBA8\n'
    printf 'Visual contract: black circle and white prompt only; transparent outside the circle.\n'
} > "${OUTPUT_ROOT}/EXPORT-MANIFEST.txt"

for size in "${SYMBOL_SIZES[@]}"; do
    png="${temporary_dir}/aurea-terminal-symbol-${size}.png"
    output="${OUTPUT_ROOT}/aurea-terminal-symbol-${size}.rgba"
    "${RENDERER}" --format=png --width="${size}" --height="${size}" "${SOURCE_ROOT}/${SOURCE}" --output="${png}"
    "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${output}"
    expected_bytes=$((size * size * 4))
    actual_bytes="$(stat -c '%s' "${output}")"
    [[ "${actual_bytes}" -eq "${expected_bytes}" ]] || { printf 'Invalid RGBA byte length: %s\n' "${output}" >&2; exit 1; }
done
printf 'Generated Aurea Terminal circular symbol with %s\n' "${renderer_version}"
