#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS
# Copyright (C) 2026 Alessandro Ceccarelli
#
# Export the language-neutral context-menu SVG masters to bounded RGBA8 assets.
# Localized labels are rendered by the compositor from the shared message catalog.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly SCRIPT_DIR
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
readonly REPO_ROOT
readonly SOURCE_ROOT="${REPO_ROOT}/aurea-human-interfaces/icons/source/system/context-menu"
readonly OUTPUT_ROOT="${REPO_ROOT}/aurea-human-interfaces/icons/generated/context-menu"
readonly SIZE=256

RENDERER="${RSVG_CONVERT:-rsvg-convert}"
PYTHON="${PYTHON:-python3}"

if ! command -v "${RENDERER}" >/dev/null 2>&1; then
    printf 'Context-menu export requires rsvg-convert.\n' >&2
    printf 'Fedora Linux 45: sudo dnf install librsvg2-tools\n' >&2
    exit 1
fi
if ! command -v "${PYTHON}" >/dev/null 2>&1; then
    printf 'Context-menu export requires Python 3.\n' >&2
    exit 1
fi
# Capture the complete output before selecting the first line. Piping this
# Rust-based renderer to `head` closes stdout early; with pipefail enabled,
# librsvg panics on the broken pipe and exits 101 even though --version worked.
renderer_version_output="$("${RENDERER}" --version 2>&1)" || {
    renderer_status=$?
    printf 'Failed to query context-menu renderer version (exit %s):\n%s\n' \
        "$renderer_status" "$renderer_version_output" >&2
    exit "$renderer_status"
}
renderer_version="${renderer_version_output%%$'\n'*}"
temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"

manifest="${OUTPUT_ROOT}/EXPORT-MANIFEST.txt"
{
    printf 'AureaOS desktop context-menu RGBA8 assets\n'
    printf 'Renderer: %s\n' "${renderer_version}"
    printf 'Labels: omitted from artwork; rendered at runtime from locale catalogs\n'
    printf 'Dimensions: %s x %s\n' "${SIZE}" "${SIZE}"
    printf 'Format: tightly packed premultiplied RGBA8, row-major, no row padding\n'
} > "${manifest}"

for theme in light dark; do
    source="${SOURCE_ROOT}/${theme}.svg"
    output="${OUTPUT_ROOT}/context-menu-${theme}-${SIZE}.rgba"
    temporary_png="${temporary_dir}/context-menu-${theme}.png"

    if [[ ! -s "${source}" ]]; then
        printf 'Missing context-menu SVG source: %s\n' "${source}" >&2
        exit 1
    fi

    "${RENDERER}" --format=png --width="${SIZE}" --height="${SIZE}" \
        "${source}" --output="${temporary_png}"
    "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${temporary_png}" "${output}"

    expected_bytes=$(( SIZE * SIZE * 4 ))
    actual_bytes="$(stat -c '%s' "${output}")"
    if [[ "${actual_bytes}" -ne "${expected_bytes}" ]]; then
        printf 'Unexpected RGBA byte length for %s: %s (expected %s)\n' \
            "${output}" "${actual_bytes}" "${expected_bytes}" >&2
        exit 1
    fi
done

printf 'Generated light and dark context-menu RGBA8 assets with %s\n' "${renderer_version}"
