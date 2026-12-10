#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS
# Copyright (C) 2026 Alessandro Ceccarelli
#
# Export the canonical AureaOS launcher symbol to bounded RGBA8 textures.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly SCRIPT_DIR
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
readonly REPO_ROOT
readonly SOURCE="${REPO_ROOT}/aurea-human-interfaces/icons/source/system/aureaos-launcher-symbol.svg"
readonly OUTPUT_ROOT="${REPO_ROOT}/aurea-human-interfaces/icons/generated/launcher"
readonly SIZES=(96 128 192 256)

RENDERER="${RSVG_CONVERT:-rsvg-convert}"
PYTHON="${PYTHON:-python3}"

[[ -s "${SOURCE}" ]] || { printf 'Missing AureaOS launcher SVG: %s\n' "${SOURCE}" >&2; exit 1; }
command -v "${RENDERER}" >/dev/null 2>&1 || {
    printf 'Launcher export requires rsvg-convert (Fedora: sudo dnf install librsvg2-tools).\n' >&2
    exit 1
}
command -v "${PYTHON}" >/dev/null 2>&1 || {
    printf 'Launcher export requires Python 3.\n' >&2
    exit 1
}

renderer_version="$("${RENDERER}" --version 2>&1 | head -n 1)"
temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"

manifest="${OUTPUT_ROOT}/EXPORT-MANIFEST.txt"
{
    printf 'AureaOS launcher mark RGBA8 assets\n'
    printf 'Source: aurea-human-interfaces/icons/source/system/aureaos-launcher-symbol.svg\n'
    printf 'Renderer: %s\n' "${renderer_version}"
    printf 'Sizes: %s\n' "${SIZES[*]}"
    printf 'Format: tightly packed premultiplied RGBA8\n'
} > "${manifest}"

for size in "${SIZES[@]}"; do
    png="${temporary_dir}/launcher-${size}.png"
    output="${OUTPUT_ROOT}/aureaos-launcher-symbol-${size}.rgba"
    "${RENDERER}" --format=png --width="${size}" --height="${size}" \
        "${SOURCE}" --output="${png}"
    "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${output}"

    expected_bytes=$((size * size * 4))
    actual_bytes="$(stat -c '%s' "${output}")"
    [[ "${actual_bytes}" -eq "${expected_bytes}" ]] || {
        printf 'Invalid launcher RGBA length at %s px: %s (expected %s)\n' \
            "${size}" "${actual_bytes}" "${expected_bytes}" >&2
        exit 1
    }
done

printf 'Generated AureaOS launcher mark assets with %s\n' "${renderer_version}"
