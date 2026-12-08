#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS
# Copyright (C) 2026 Alessandro Ceccarelli
#
# Render Launcher power controls from the retained Microsoft Fluent SVG masters.

set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly SCRIPT_DIR
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
readonly REPO_ROOT
readonly SYMBOL_ROOT="${REPO_ROOT}/aurea-human-interfaces/symbols/source/fluent-ui"
readonly OUTPUT_ROOT="${REPO_ROOT}/aurea-human-interfaces/symbols/generated/launcher-power-actions"
readonly RENDERER="${RSVG_CONVERT:-rsvg-convert}"
readonly PYTHON="${PYTHON:-python3}"
readonly SIZES=(96 144 192 288)

for tool in "${RENDERER}" "${PYTHON}"; do
    command -v "${tool}" >/dev/null 2>&1 || {
        printf 'Launcher power artwork requires %s.\n' "${tool}" >&2
        exit 1
    }
done

power_source="${SYMBOL_ROOT}/Power/SVG/ic_fluent_power_24_regular.svg"
restart_source="${SYMBOL_ROOT}/Arrow Clockwise/SVG/ic_fluent_arrow_clockwise_24_regular.svg"
standby_source="${SYMBOL_ROOT}/Pause/SVG/ic_fluent_pause_24_regular.svg"
[[ -s "${power_source}" ]] || { printf 'Missing Fluent Power source.\n' >&2; exit 1; }
[[ -s "${restart_source}" ]] || { printf 'Missing Fluent Arrow Clockwise source.\n' >&2; exit 1; }
[[ -s "${standby_source}" ]] || { printf 'Missing Fluent Pause source.\n' >&2; exit 1; }

extract_path() {
    sed -n 's/.*<path d="\([^"]*\)".*/\1/p' "$1" | head -n 1
}

power_path="$(extract_path "${power_source}")"
restart_path="$(extract_path "${restart_source}")"
standby_path="$(extract_path "${standby_source}")"
[[ -n "${power_path}" && -n "${restart_path}" && -n "${standby_path}" ]] || {
    printf 'Unable to read Fluent power-action path data.\n' >&2
    exit 1
}

temporary_dir="$(mktemp -d)"
trap 'rm -rf -- "${temporary_dir}"' EXIT
mkdir -p -- "${OUTPUT_ROOT}"

render_button() {
    local action="$1" label="$2" path_data="$3" theme="$4"
    local foreground background border themed_svg
    if [[ "${theme}" == dark ]]; then
        foreground="#f5f5f5"
        background="#ffffff"
        border="#ffffff"
    else
        foreground="#1a1a1a"
        background="#ffffff"
        border="#333333"
    fi

    themed_svg="${temporary_dir}/${action}-${theme}.svg"
    cat > "${themed_svg}" <<SVG
<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 96 96">
  <rect x="3" y="3" width="90" height="90" rx="16" fill="${background}" fill-opacity="0.16" stroke="${border}" stroke-opacity="0.24" stroke-width="1.2"/>
  <g transform="translate(36 17)" fill="${foreground}">
    <path d="${path_data}"/>
  </g>
  <text x="48" y="73" text-anchor="middle" font-family="Noto Sans, sans-serif" font-size="12" font-weight="500" fill="${foreground}">${label}</text>
</svg>
SVG

    for size in "${SIZES[@]}"; do
        local png="${temporary_dir}/${action}-${theme}-${size}.png"
        local rgba="${OUTPUT_ROOT}/launcher-power-${action}-${theme}-${size}.rgba"
        "${RENDERER}" --format=png --width="${size}" --height="${size}" "${themed_svg}" --output="${png}"
        "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${rgba}"
        [[ "$(stat -c '%s' "${rgba}")" == "$((size * size * 4))" ]] || {
            printf 'Invalid RGBA byte count: %s\n' "${rgba}" >&2
            exit 1
        }
    done
}

render_confirmation_symbol() {
    local action="$1" path_data="$2" theme="$3"
    local foreground themed_svg png rgba
    if [[ "${theme}" == dark ]]; then foreground="#f5f5f5"; else foreground="#1a1a1a"; fi
    themed_svg="${temporary_dir}/confirmation-${action}-${theme}.svg"
    cat > "${themed_svg}" <<SVG
<svg xmlns="http://www.w3.org/2000/svg" width="192" height="192" viewBox="0 0 192 192">
  <g transform="translate(72 72) scale(2)" fill="${foreground}">
    <path d="${path_data}"/>
  </g>
</svg>
SVG
    png="${temporary_dir}/confirmation-${action}-${theme}.png"
    rgba="${OUTPUT_ROOT}/confirmation-${action}-${theme}-192.rgba"
    "${RENDERER}" --format=png --width=192 --height=192 "${themed_svg}" --output="${png}"
    "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${rgba}"
    [[ "$(stat -c '%s' "${rgba}")" == "$((192 * 192 * 4))" ]] || {
        printf 'Invalid confirmation symbol byte count: %s\n' "${rgba}" >&2
        exit 1
    }
}

for theme in light dark; do
    render_button shutdown "Spegni" "${power_path}" "${theme}"
    render_button restart "Riavvia" "${restart_path}" "${theme}"
    render_button suspend "Standby" "${standby_path}" "${theme}"
    render_confirmation_symbol shutdown "${power_path}" "${theme}"
    render_confirmation_symbol restart "${restart_path}" "${theme}"
    render_confirmation_symbol suspend "${standby_path}" "${theme}"
done

{
    printf 'AureaOS Launcher power controls\n'
    printf 'Source: Microsoft Fluent UI System Icons (MIT)\n'
    printf 'Actions: shutdown, restart, suspend\n'
    printf 'Symbols: Power (shutdown), Arrow Clockwise (restart), Pause (standby)\n'
printf 'Locale: Italian default labels; runtime locale-aware artwork remains future work\n'
    printf 'Sizes: %s\n' "${SIZES[*]}"
    printf 'Format: tightly packed RGBA8\n'
} > "${OUTPUT_ROOT}/EXPORT-MANIFEST.txt"

printf 'Generated Launcher power controls at %s px.\n' "${SIZES[*]}"
