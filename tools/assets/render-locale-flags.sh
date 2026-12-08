#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Export the vendored Flag Icons SVG masters to small offline RGBA8 assets.
# Upstream: https://github.com/lipis/flag-icons (MIT license).
# Flags are hints beside native language names, not the language identifiers.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
SOURCE_ROOT="${REPO_ROOT}/aurea-human-interfaces/flags/source"
OUTPUT_ROOT="${REPO_ROOT}/aurea-human-interfaces/flags/generated"
PYTHON="${PYTHON:-python3}"
RENDERER="${RSVG_CONVERT:-rsvg-convert}"
FLAGS=(it us gb de fr es br nl pl ru jp cn sa)
SIZE=48

command -v "${RENDERER}" >/dev/null 2>&1 || {
    echo "Locale flag export requires rsvg-convert (Fedora: librsvg2-tools)." >&2
    exit 1
}
[[ -s "${SOURCE_ROOT}/LICENSE" ]] || {
    echo "Flag Icons MIT license is missing." >&2
    exit 1
}

temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"

{
    echo "AureaOS locale flag assets"
    echo "Upstream: https://github.com/lipis/flag-icons"
    echo "License: MIT; see source/LICENSE"
    echo "Locales: ${FLAGS[*]}"
    echo "Output: ${SIZE}x$((SIZE * 3 / 4)) premultiplied RGBA8"
    echo "Runtime SVG dependency: none"
} > "${OUTPUT_ROOT}/EXPORT-MANIFEST.txt"

for code in "${FLAGS[@]}"; do
    source="${SOURCE_ROOT}/${code}.svg"
    [[ -s "${source}" ]] || {
        echo "Missing locale flag source: ${source}" >&2
        exit 1
    }
    png="${temporary_dir}/${code}.png"
    rgba="${OUTPUT_ROOT}/${code}-${SIZE}.rgba"
    "${RENDERER}" --format=png --width="${SIZE}" --height="$((SIZE * 3 / 4))" \
        "${source}" --output="${png}"
    "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${rgba}"
    expected_bytes=$(( SIZE * (SIZE * 3 / 4) * 4 ))
    actual_bytes="$(stat -c '%s' "${rgba}")"
    [[ "${actual_bytes}" -eq "${expected_bytes}" ]] || {
        echo "Invalid locale flag payload: ${rgba}" >&2
        exit 1
    }
done

echo "Generated ${#FLAGS[@]} offline locale flags at ${SIZE}x$((SIZE * 3 / 4))."
