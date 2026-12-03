#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
SOURCE="${ROOT}/aurea-human-interfaces/resources/illustrations/colosseum-launcher-relief.svg"
OUT="${ROOT}/aurea-human-interfaces/resources/illustrations/generated/colosseum-launcher"
RENDERER="${RSVG_CONVERT:-rsvg-convert}"
PYTHON="${PYTHON:-python3}"
command -v "${RENDERER}" >/dev/null 2>&1 || { echo "Missing rsvg-convert" >&2; exit 1; }
tmp="$(mktemp -d)"
trap 'rm -rf "${tmp}"' EXIT
mkdir -p "${OUT}"
for theme in light dark; do
  for size in 256; do
    themed="${tmp}/${theme}.svg"
    if [[ "${theme}" == light ]]; then
      sed 's/#ffffff/#30343a/g; s/#000000/#ffffff/g' "${SOURCE}" > "${themed}"
    else
      sed 's/#ffffff/#ffffff/g; s/#000000/#000000/g' "${SOURCE}" > "${themed}"
    fi
    png="${tmp}/${theme}-${size}.png"
    "${RENDERER}" --format=png --width="${size}" --height="${size}" "${themed}" --output="${png}"
    "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${OUT}/colosseum-relief-${theme}-${size}.rgba"
    expected=$((size * size * 4))
    [[ "$(stat -c '%s' "${OUT}/colosseum-relief-${theme}-${size}.rgba")" -eq "${expected}" ]]
  done
done
printf 'Generated Colosseum Launcher relief textures.\n'
