#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Launch a checksum-verified AureaOS Live ISO in a disposable UEFI VM.
set -Eeuo pipefail

fail() { printf 'AureaOS QEMU UEFI test: %s\n' "$*" >&2; exit 1; }
usage() {
    cat <<'USAGE'
Usage:
  bash tools/iso/test-uefi-boot.sh /absolute/path/to/AureaOS.iso

Optional environment:
  OVMF_CODE  Read-only OVMF firmware code image
  OVMF_VARS  Writable OVMF variables template

The VM is diagnostic only. It checks the UEFI/GRUB/Live boot path and allows
visual inspection of the recovery console and desktop. It does not replace
physical Lenovo validation or prove that the physical GPU works.
USAGE
}

[[ $# -eq 1 ]] || { usage >&2; exit 2; }
ISO="$(realpath -- "$1")"
[[ -s "$ISO" ]] || fail "ISO is missing or empty: $ISO"

for tool in qemu-system-x86_64 sha256sum realpath find cp mktemp; do
    command -v "$tool" >/dev/null 2>&1 || fail "required command is missing: $tool"
done

SIDECAR="$ISO.sha256"
if [[ -s "$SIDECAR" ]]; then
    (cd -- "$(dirname -- "$ISO")" && sha256sum --check --status "$(basename -- "$SIDECAR")") \
        || fail "ISO checksum does not match $SIDECAR"
    echo "ISO checksum: verified"
else
    echo "WARNING: no adjacent .sha256 sidecar; booting an unverified ISO." >&2
fi

find_firmware() {
    local pattern="$1"
    find /usr/share/edk2 /usr/share/OVMF -type f -name "$pattern" -print -quit 2>/dev/null || true
}

OVMF_CODE="${OVMF_CODE:-$(find_firmware 'OVMF_CODE.fd')}"
OVMF_VARS="${OVMF_VARS:-$(find_firmware 'OVMF_VARS.fd')}"
[[ -s "$OVMF_CODE" ]] || fail "OVMF_CODE.fd not found; install Fedora's edk2-ovmf package or set OVMF_CODE"
[[ -s "$OVMF_VARS" ]] || fail "OVMF_VARS.fd not found; install Fedora's edk2-ovmf package or set OVMF_VARS"

DISPLAY_BACKENDS="$(qemu-system-x86_64 -display help 2>&1 || true)"
grep -Eq '(^|[[:space:]])gtk([[:space:]]|$)' <<<"$DISPLAY_BACKENDS" \
    || fail "QEMU GTK display backend is missing; install Fedora's qemu-system-x86 package"


TEMP="$(mktemp -d "${TMPDIR:-/var/tmp}/aureaos-qemu-uefi.XXXXXX")"
cleanup() { rm -rf -- "$TEMP"; }
trap cleanup EXIT
VARS_COPY="$TEMP/OVMF_VARS.fd"
cp -- "$OVMF_VARS" "$VARS_COPY"
chmod u+rw "$VARS_COPY"

echo "Starting AureaOS UEFI diagnostic VM."
echo "ISO: $ISO"
echo "Firmware: $OVMF_CODE"
echo "The VM uses a virtual display adapter; this is not physical GPU validation."
echo "Close the QEMU window to finish the test."

qemu-system-x86_64 \
    -name AureaOS-UEFI-Diagnostic \
    -machine q35,accel=kvm:tcg \
    -m 4096 \
    -smp 2 \
    -cpu max \
    -drive if=pflash,format=raw,readonly=on,file="$OVMF_CODE" \
    -drive if=pflash,format=raw,file="$VARS_COPY" \
    -drive file="$ISO",media=cdrom,readonly=on,format=raw \
    -boot order=d,menu=on \
    -device virtio-vga \
    -display gtk,gl=off \
    -device qemu-xhci \
    -device usb-tablet \
    -device usb-kbd \
    -net none \
    -no-reboot
