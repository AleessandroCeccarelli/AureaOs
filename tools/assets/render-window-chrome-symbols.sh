#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS
# Copyright (C) 2026 Alessandro Ceccarelli
#
# Export the canonical Microsoft Fluent window-caption symbols as bounded,
# premultiplied RGBA8 assets. SVG parsing remains a host-side operation.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly SCRIPT_DIR
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
readonly REPO_ROOT
readonly SOURCE_ROOT="${REPO_ROOT}/aurea-human-interfaces/symbols/source/fluent-ui"
readonly OUTPUT_ROOT="${REPO_ROOT}/aurea-human-interfaces/symbols/generated/window-chrome"
readonly PYTHON="${PYTHON:-python3}"
readonly RENDERER="${RSVG_CONVERT:-rsvg-convert}"
readonly SIZE=24

if ! command -v "${RENDERER}" >/dev/null 2>&1; then
    printf 'Window chrome symbol export requires rsvg-convert.\n' >&2
    printf 'Fedora Linux 45: sudo dnf5 install librsvg2-tools\n' >&2
    exit 1
fi
if ! command -v "${PYTHON}" >/dev/null 2>&1; then
    printf 'Window chrome symbol export requires Python 3.\n' >&2
    exit 1
fi

temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"

# Semantic names map to the exact Fluent 24 px Regular source files.
declare -A SYMBOLS=(
    [minimize]="Subtract"
    [maximize]="Maximize"
    [restore]="Window"
    [close]="Dismiss"
)

manifest="${OUTPUT_ROOT}/EXPORT-MANIFEST.txt"
{
    printf 'AureaOS window caption Fluent symbols\n'
    printf 'Source: Microsoft Fluent UI System Icons (MIT)\n'
    printf 'Raster size: %s x %s px\n' "${SIZE}" "${SIZE}"
    printf 'Format: tightly packed premultiplied RGBA8\n'
    printf 'Runtime SVG dependency: none\n'
    for semantic in minimize maximize restore close; do
        printf '%s=%s/SVG/ic_fluent_%s_24_regular.svg\n' \
            "${semantic}" "${SYMBOLS[${semantic}]}" \
            "$(printf '%s' "${SYMBOLS[${semantic}]}" | tr '[:upper:]' '[:lower:]')"
    done
} > "${manifest}"

for semantic in minimize maximize restore close; do
    symbol="${SYMBOLS[${semantic}]}"
    filename="$(printf '%s' "${symbol}" | tr '[:upper:]' '[:lower:]')"
    source="${SOURCE_ROOT}/${symbol}/SVG/ic_fluent_${filename}_24_regular.svg"
    if [[ ! -s "${source}" ]]; then
        printf 'Missing Fluent source: %s\n' "${source}" >&2
        exit 1
    fi

    for theme in light dark; do
        themed_source="${temporary_dir}/${semantic}-${theme}.svg"
        if [[ "${theme}" == dark ]]; then
            sed 's/#212121/#f5f5f5/g' "${source}" > "${themed_source}"
        else
            cp -- "${source}" "${themed_source}"
        fi

        png="${temporary_dir}/${semantic}-${theme}.png"
        rgba="${OUTPUT_ROOT}/${semantic}-${theme}-${SIZE}.rgba"
        "${RENDERER}" --format=png --width="${SIZE}" --height="${SIZE}" \
            "${themed_source}" --output="${png}"
        "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${rgba}"

        expected_bytes=$(( SIZE * SIZE * 4 ))
        actual_bytes="$(stat -c '%s' "${rgba}")"
        if [[ "${actual_bytes}" -ne "${expected_bytes}" ]]; then
            printf 'Unexpected RGBA length for %s: %s (expected %s)\n' \
                "${rgba}" "${actual_bytes}" "${expected_bytes}" >&2
            exit 1
        fi
    done
done

printf 'Exported Fluent window caption symbols (light/dark) to %s\n' "${OUTPUT_ROOT}"
