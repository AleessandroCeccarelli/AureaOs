#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
SOURCE="${ROOT}/aurea-human-interfaces/resources/illustrations/colosseum-launcher-relief.svg"
SOURCE_IMAGE="${ROOT}/aurea-human-interfaces/external-resources/87126BA7-D698-4610-9AAC-00510AE16E32.png"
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
[[ -s "${SOURCE_IMAGE}" ]] || {
  echo "Missing original Colosseum PNG photograph: ${SOURCE_IMAGE}" >&2
  exit 1
}
[[ "$(od -An -tx1 -N8 "${SOURCE_IMAGE}" | tr -d "[:space:]")" == "89504e470d0a1a0a" ]] || {
  echo "Invalid original Colosseum PNG signature: ${SOURCE_IMAGE}" >&2
  exit 1
}

tmp="$(mktemp -d)"
trap 'rm -rf "${tmp}"' EXIT
mkdir -p "${OUT}"

for theme in light dark; do
  size=256
  # Render the canonical SVG in place: its relative image reference must
  # resolve against the Human Interfaces directory, not the temporary folder.
  # Both themes use the exact same approved PNG; compositor opacity provides
  # contrast without altering the source photograph.
  png="${tmp}/${theme}-${size}.png"
  "${RENDERER}" --format=png --width="${size}" --height="${size}" "${SOURCE}" --output="${png}"
  "${PYTHON}" "${SCRIPT_DIR}/png_to_rgba.py" "${png}" "${OUT}/colosseum-relief-${theme}-${size}.rgba"

  expected=$((size * size * 4))
  actual="$(stat -c '%s' "${OUT}/colosseum-relief-${theme}-${size}.rgba")"
  [[ "${actual}" -eq "${expected}" ]] || {
    echo "Invalid ${theme} Colosseum texture size: ${actual} (expected ${expected})" >&2
    exit 1
  }
done

printf 'Generated approved-image Colosseum Launcher textures.\n'
