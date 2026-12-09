#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Export the approved Aurea Terminal tile and compact symbol as bounded RGBA8 textures.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
SOURCE_ROOT="${REPO_ROOT}/aurea-human-interfaces/icons/source/applications"
OUTPUT_ROOT="${REPO_ROOT}/aurea-human-interfaces/icons/generated/applications"
RENDERER="${RSVG_CONVERT:-rsvg-convert}"
PYTHON="${PYTHON:-python3}"
TILE_SIZES=(96 128 192 256)
SYMBOL_SIZES=(24 36 48 72)

for source in aurea-terminal-icon.svg aurea-terminal-symbol.svg; do
    [[ -s "${SOURCE_ROOT}/${source}" ]] || { printf 'Missing application icon source: %s\n' "${SOURCE_ROOT}/${source}" >&2; exit 1; }
done
command -v "${RENDERER}" >/dev/null 2>&1 || { printf 'Application icon export requires rsvg-convert.\n' >&2; exit 1; }
command -v "${PYTHON}" >/dev/null 2>&1 || { printf 'Application icon export requires Python 3.\n' >&2; exit 1; }

renderer_version="$("${RENDERER}" --version 2>&1 | head -n 1)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"
{
    printf 'Aurea Terminal application artwork RGBA8 assets\n'
    printf 'Tile source: aurea-human-interfaces/icons/source/applications/aurea-terminal-icon.svg\n'
    printf 'Symbol source: aurea-human-interfaces/icons/source/applications/aurea-terminal-symbol.svg\n'
    printf 'Renderer: %s\n' "${renderer_version}"
    printf 'Format: tightly packed premultiplied RGBA8\n'
} > "${OUTPUT_ROOT}/EXPORT-MANIFEST.txt"

export_variant() {
    local source="$1" stem="$2" size="$3"
    local png="${temporary_dir}/${stem}-${size}.png"
    local output="${OUTPUT_ROOT}/${stem}-${size}.rgba"
    "${RENDERER}" --format=png --width="${size}" --height="${size}" "${SOURCE_ROOT}/${source}" --output="${png}"
    "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${output}"
    local expected_bytes=$((size * size * 4))
    local actual_bytes="$(stat -c '%s' "${output}")"
    [[ "${actual_bytes}" -eq "${expected_bytes}" ]] || { printf 'Invalid RGBA byte length: %s\n' "${output}" >&2; exit 1; }
}

for size in "${TILE_SIZES[@]}"; do export_variant aurea-terminal-icon.svg aurea-terminal-icon "${size}"; done
for size in "${SYMBOL_SIZES[@]}"; do export_variant aurea-terminal-symbol.svg aurea-terminal-symbol "${size}"; done
printf 'Generated Aurea Terminal application artwork with %s\n' "${renderer_version}"
