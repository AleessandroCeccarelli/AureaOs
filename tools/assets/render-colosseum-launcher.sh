#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
SOURCE="${ROOT}/aurea-human-interfaces/resources/illustrations/colosseum-launcher-relief.svg"
OUT="${ROOT}/aurea-human-interfaces/resources/illustrations/generated/colosseum-launcher"
RENDERER="${RSVG_CONVERT:-rsvg-convert}"
PYTHON="${PYTHON:-python3}"

command -v "${RENDERER}" >/dev/null 2>&1 || {
  echo "Missing rsvg-convert" >&2
  exit 1
}
[[ -s "${SOURCE}" ]] || {
  echo "Missing approved Colosseum relief source: ${SOURCE}" >&2
  exit 1
}

tmp="$(mktemp -d)"
trap 'rm -rf "${tmp}"' EXIT
mkdir -p "${OUT}"

for theme in light dark; do
  size=256
  themed="${tmp}/${theme}.svg"
  # Both themes use the exact same approved source image. Theme contrast is
  # controlled by the compositor's material opacity, not by altering the art.
  cp "${SOURCE}" "${themed}"

  png="${tmp}/${theme}-${size}.png"
  "${RENDERER}" --format=png --width="${size}" --height="${size}" "${themed}" --output="${png}"
  "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${OUT}/colosseum-relief-${theme}-${size}.rgba"

  expected=$((size * size * 4))
  actual="$(stat -c '%s' "${OUT}/colosseum-relief-${theme}-${size}.rgba")"
  [[ "${actual}" -eq "${expected}" ]] || {
    echo "Invalid ${theme} Colosseum texture size: ${actual} (expected ${expected})" >&2
    exit 1
  }
done

printf 'Generated approved-image Colosseum Launcher textures.\n'
