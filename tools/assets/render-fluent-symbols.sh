#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS
# Copyright (C) 2026 Alessandro Ceccarelli
#
# Generate the complete retained Fluent subset as bounded compositor RGBA8 assets.
# SVG parsing is host-side only; the Rust compositor consumes RGBA8 at runtime.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly SCRIPT_DIR
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
readonly REPO_ROOT
readonly SOURCE_ROOT="${REPO_ROOT}/Aurea-Design/symbols/source/fluent-ui"
readonly OUTPUT_ROOT="${REPO_ROOT}/Aurea-Design/symbols/generated/fluent-ui"
readonly PYTHON="${PYTHON:-python3}"
readonly RENDERER="${RSVG_CONVERT:-rsvg-convert}"
readonly SIZES=(24 36 48 72)
readonly THEMES=(light dark)

if ! command -v "${RENDERER}" >/dev/null 2>&1; then
    printf 'Fluent symbol export requires rsvg-convert.\n' >&2
    printf 'Fedora Linux 45: sudo dnf5 install librsvg2-tools\n' >&2
    exit 1
fi
if ! command -v "${PYTHON}" >/dev/null 2>&1; then
    printf 'Fluent symbol export requires Python 3.\n' >&2
    exit 1
fi

temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"

manifest="${OUTPUT_ROOT}/EXPORT-MANIFEST.txt"
{
    printf 'AureaOS retained Fluent symbol RGBA8 assets\n'
    printf 'Source collection: Microsoft Fluent UI System Icons\n'
    printf 'Source license: MIT (retained in symbols/source/fluent-ui)\n'
    printf 'Raster sizes: %s\n' "${SIZES[*]}"
    printf 'Themes: %s\n' "${THEMES[*]}"
    printf 'Variants: regular and filled when present in the curated source subset\n'
    printf 'Format: tightly packed premultiplied RGBA8\n'
    printf 'Runtime SVG/font dependency: none\n'
} > "${manifest}"

count=0
while IFS= read -r -d '' source; do
    filename="$(basename -- "${source}")"
    stem="${filename%.svg}"
    case "${stem}" in
        *_24_regular|*_24_filled) ;;
        *) continue ;;
    esac

    for theme in "${THEMES[@]}"; do
        themed_source="${temporary_dir}/${stem}-${theme}.svg"
        if [[ "${theme}" == "dark" ]]; then
            sed 's/#212121/#f5f5f5/g' "${source}" > "${themed_source}"
        else
            cp -- "${source}" "${themed_source}"
        fi

        for size in "${SIZES[@]}"; do
            png="${temporary_dir}/${stem}-${theme}-${size}.png"
            rgba="${OUTPUT_ROOT}/${stem}-${theme}-${size}.rgba"
            "${RENDERER}" --format=png --width="${size}" --height="${size}" \
                "${themed_source}" --output="${png}"
            "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${rgba}"

            expected_bytes=$(( size * size * 4 ))
            actual_bytes="$(stat -c '%s' "${rgba}")"
            if [[ "${actual_bytes}" -ne "${expected_bytes}" ]]; then
                printf 'Unexpected RGBA byte length for %s: %s (expected %s)\n' \
                    "${rgba}" "${actual_bytes}" "${expected_bytes}" >&2
                exit 1
            fi
            count=$((count + 1))
        done
    done
done < <(find "${SOURCE_ROOT}" -type f -path '*/SVG/ic_fluent_*_24_*.svg' -print0 | sort -z)

if [[ "${count}" -eq 0 ]]; then
    printf 'No retained Fluent SVG symbols were found under %s\n' "${SOURCE_ROOT}" >&2
    exit 1
fi

printf 'Generated %s Fluent RGBA8 symbol assets at %s px.\n' "${count}" "${SIZES[*]}"
