#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"
SOURCE_DIR="${REPO_ROOT}/components/aurea-compositor/shaders"
OUTPUT_DIR="${1:-${REPO_ROOT}/target/aurea-shaders}"

if ! command -v glslangValidator >/dev/null 2>&1; then
    printf '%s\n' "glslangValidator is required." "  Fedora Linux 45: sudo dnf5 install glslang-tools" "  Fedora:    sudo dnf install glslang"
    exit 1
fi

mkdir -p "${OUTPUT_DIR}"

glslangValidator -V --target-env vulkan1.3 \
    -S vert "${SOURCE_DIR}/triangle.vert" \
    -o "${OUTPUT_DIR}/triangle.vert.spv"

glslangValidator -V --target-env vulkan1.3 \
    -S frag "${SOURCE_DIR}/triangle.frag" \
    -o "${OUTPUT_DIR}/triangle.frag.spv"

glslangValidator -V --target-env vulkan1.3 \
    -S vert "${SOURCE_DIR}/surface_texture.vert" \
    -o "${OUTPUT_DIR}/surface_texture.vert.spv"

glslangValidator -V --target-env vulkan1.3 \
    -S frag "${SOURCE_DIR}/surface_texture.frag" \
    -o "${OUTPUT_DIR}/surface_texture.frag.spv"

glslangValidator -V --target-env vulkan1.3 \
    -S vert "${SOURCE_DIR}/display_color.vert" \
    -o "${OUTPUT_DIR}/display_color.vert.spv"

glslangValidator -V --target-env vulkan1.3 \
    -S frag "${SOURCE_DIR}/display_color.frag" \
    -o "${OUTPUT_DIR}/display_color.frag.spv"

printf 'Compiled Vulkan shaders into %s\n' "${OUTPUT_DIR}"
