#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Export the standalone Aurea Terminal mark for Light and Dark appearances.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
SOURCE_ROOT="${REPO_ROOT}/Aurea-Design/icons/source/applications"
OUTPUT_ROOT="${REPO_ROOT}/Aurea-Design/icons/generated/applications"
RENDERER="${RSVG_CONVERT:-rsvg-convert}"
PYTHON="${PYTHON:-python3}"
SIZES=(64 96 128 192)

command -v "${RENDERER}" >/dev/null 2>&1 || { printf 'Application symbol export requires rsvg-convert.\n' >&2; exit 1; }
command -v "${PYTHON}" >/dev/null 2>&1 || { printf 'Application symbol export requires Python 3.\n' >&2; exit 1; }

renderer_version="$("${RENDERER}" --version 2>&1 | head -n 1)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"

{
    printf 'Aurea Terminal application symbol exports\n'
    printf 'Light source: aurea-terminal-symbol.svg\n'
    printf 'Dark source: aurea-terminal-symbol-dark.svg\n'
    printf 'Renderer: %s\n' "${renderer_version}"
    printf 'Format: tightly packed premultiplied RGBA8\n'
    printf 'Visual contract: standalone prompt glyph only; transparent canvas; no backing shape.\n'
} > "${OUTPUT_ROOT}/aurea-terminal-icon-export.txt"

for theme in light dark; do
    if [[ "${theme}" == light ]]; then
        source="aurea-terminal-symbol.svg"
    else
        source="aurea-terminal-symbol-dark.svg"
    fi
    [[ -s "${SOURCE_ROOT}/${source}" ]] || { printf 'Missing %s application symbol source: %s\n' "${theme}" "${source}" >&2; exit 1; }

    for size in "${SIZES[@]}"; do
        png="${temporary_dir}/aurea-terminal-symbol-${theme}-${size}.png"
        output="${OUTPUT_ROOT}/aurea-terminal-symbol-${theme}-${size}.rgba"
        "${RENDERER}" --format=png --width="${size}" --height="${size}" "${SOURCE_ROOT}/${source}" --output="${png}"
        "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${output}"
        expected_bytes=$((size * size * 4))
        actual_bytes="$(stat -c '%s' "${output}")"
        [[ "${actual_bytes}" -eq "${expected_bytes}" ]] || { printf 'Invalid RGBA byte length: %s\n' "${output}" >&2; exit 1; }
    done
done
printf 'Generated Light/Dark Aurea Terminal symbol variants with %s\n' "${renderer_version}"
