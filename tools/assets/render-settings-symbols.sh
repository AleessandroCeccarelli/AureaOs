#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS
# Copyright (C) 2026 Alessandro Ceccarelli
#
# Rasterize the canonical Microsoft Fluent Settings symbol for the GLES runtime.
# SVG and font parsing remain host-side; the compositor consumes bounded RGBA8.

set -euo pipefail

readonly SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
readonly SOURCE_ROOT="${REPO_ROOT}/aurea-human-interfaces/symbols/source/fluent-ui/Settings/SVG"
readonly OUTPUT_ROOT="${REPO_ROOT}/aurea-human-interfaces/symbols/generated/settings"
readonly PYTHON="${PYTHON:-python3}"
readonly RENDERER="${RSVG_CONVERT:-rsvg-convert}"
readonly SIZES=(24 36 48 72)
readonly VARIANTS=(regular filled)

if ! command -v "${RENDERER}" >/dev/null 2>&1; then
    printf 'Settings symbol export requires rsvg-convert.\n' >&2
    printf 'Fedora Linux 45: sudo dnf5 install librsvg2-tools\n' >&2
    exit 1
fi
if ! command -v "${PYTHON}" >/dev/null 2>&1; then
    printf 'Settings symbol export requires Python 3.\n' >&2
    exit 1
fi

temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"

manifest="${OUTPUT_ROOT}/EXPORT-MANIFEST.txt"
{
    printf 'AureaOS Fluent System Settings symbol assets\n'
    printf 'Source collection: Microsoft Fluent UI System Icons\n'
    printf 'Source license: MIT (retained in symbols/source/fluent-ui)\n'
    printf 'Raster sizes: %s\n' "${SIZES[*]}"
    printf 'Variants: %s\n' "${VARIANTS[*]}"
    printf 'Format: tightly packed premultiplied RGBA8\n'
    printf 'Runtime SVG/font dependency: none\n'
} > "${manifest}"

for variant in "${VARIANTS[@]}"; do
    source="${SOURCE_ROOT}/ic_fluent_settings_24_${variant}.svg"
    if [[ ! -s "${source}" ]]; then
        printf 'Missing Fluent Settings symbol: %s\n' "${source}" >&2
        exit 1
    fi

    for size in "${SIZES[@]}"; do
        png="${temporary_dir}/settings-${variant}-${size}.png"
        rgba="${OUTPUT_ROOT}/settings-${variant}-${size}.rgba"
        "${RENDERER}" --format=png --width="${size}" --height="${size}" \
            "${source}" --output="${png}"
        "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${rgba}"

        expected_bytes=$(( size * size * 4 ))
        actual_bytes="$(stat -c '%s' "${rgba}")"
        if [[ "${actual_bytes}" -ne "${expected_bytes}" ]]; then
            printf 'Unexpected RGBA byte length for %s: %s (expected %s)\n' \
                "${rgba}" "${actual_bytes}" "${expected_bytes}" >&2
            exit 1
        fi
    done
done

printf 'Generated Fluent Settings regular/filled RGBA8 assets at %s px.\n' "${SIZES[*]}"
