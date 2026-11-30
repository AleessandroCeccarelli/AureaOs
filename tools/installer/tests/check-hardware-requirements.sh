#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -Eeuo pipefail

SCRIPT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd -P)/tools/installer/check-hardware-requirements.sh"
TMP="$(mktemp -d)"
trap 'rm -rf -- "$TMP"' EXIT

mkdir -p "$TMP/dri"
touch "$TMP/dri/card0"
printf 'processor : 0\nflags : sse2\n' > "$TMP/cpuinfo"
printf 'MemTotal: 4194304 kB\n' > "$TMP/meminfo"

# A baseline x86-64 CPU and 4 GiB RAM are not installer hard failures.
if ! AUREAOS_CPUINFO_PATH="$TMP/cpuinfo" AUREAOS_MEMINFO_PATH="$TMP/meminfo" AUREAOS_DRI_PATH="$TMP/dri" bash "$SCRIPT"; then
  echo "Expected AMD64 with DRM/KMS to pass despite conservative CPU flags and 4 GiB RAM." >&2
  exit 1
fi

# Vulkan tooling is deliberately irrelevant to the GLES2/EGL platform.
mkdir -p "$TMP/bin"
cat > "$TMP/bin/vulkaninfo" <<'VULKAN'
#!/usr/bin/env bash
exit 127
VULKAN
chmod +x "$TMP/bin/vulkaninfo"
if ! PATH="$TMP/bin:$PATH" AUREAOS_CPUINFO_PATH="$TMP/cpuinfo" AUREAOS_MEMINFO_PATH="$TMP/meminfo" AUREAOS_DRI_PATH="$TMP/dri" bash "$SCRIPT" >/dev/null; then
  echo "Expected hardware preflight not to depend on Vulkan tooling." >&2
  exit 1
fi

# Missing DRM/KMS remains a hard failure because this release targets a native
# graphical session with physical display output.
if AUREAOS_CPUINFO_PATH="$TMP/cpuinfo" AUREAOS_MEMINFO_PATH="$TMP/meminfo" AUREAOS_DRI_PATH="$TMP/missing-dri" bash "$SCRIPT" >/dev/null 2>&1; then
  echo "Expected a host without a DRM/KMS device to fail." >&2
  exit 1
fi

echo "Hardware preflight tests passed."
