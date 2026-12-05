#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Run the AureaOS UEFI Live image through the openQA/os-autoinst QEMU backend.
set -Eeuo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
ISO="${1:-}"
[[ -n "$ISO" ]] || { echo "Usage: $0 ISO_PATH" >&2; exit 2; }
ISO="$(realpath -- "$ISO")"
[[ -s "$ISO" ]] || { echo "ISO is missing or empty: $ISO" >&2; exit 1; }

for tool in isotovideo qemu-system-x86_64 qemu-img; do
    command -v "$tool" >/dev/null 2>&1 || {
        echo "Required openQA/QEMU command not found: $tool" >&2
        echo "On Fedora 45 install: sudo dnf install os-autoinst qemu-system-x86-core qemu-img edk2-ovmf" >&2
        exit 1
    }
done

OPENQA_DIR="$(realpath -- "$SCRIPT_DIR/../openqa")"
[[ -s "$OPENQA_DIR/main.pm" && -s "$OPENQA_DIR/tests/boot_to_desktop.pm" ]] || {
    echo "AureaOS openQA distribution is incomplete: $OPENQA_DIR" >&2
    exit 1
}

WORKDIR="${AUREAOS_OPENQA_WORKDIR:-${TMPDIR:-/var/tmp}/aureaos-openqa-$(date -u +%Y%m%dT%H%M%SZ)}"
mkdir -p "$WORKDIR"
WORKDIR="$(realpath -- "$WORKDIR")"
UEFI_CODE=/usr/share/edk2/ovmf/OVMF_CODE.fd
UEFI_VARS_TEMPLATE=/usr/share/edk2/ovmf/OVMF_VARS.fd
UEFI_VARS="$WORKDIR/OVMF_VARS.fd"
[[ -s "$UEFI_CODE" && -s "$UEFI_VARS_TEMPLATE" ]] || {
    echo "Fedora OVMF firmware files are missing; install edk2-ovmf." >&2
    exit 1
}
install -m 0644 "$UEFI_VARS_TEMPLATE" "$UEFI_VARS"

echo "AureaOS ISO: $ISO"
echo "openQA work directory: $WORKDIR"
echo "Backend: QEMU + OVMF UEFI + virtio-vga (TCG, no KVM)"
echo "The test adds a serial console only to the GRUB command line inside this VM."

isotovideo --exit-status-from-test-results --workdir="$WORKDIR" \
    casedir="$OPENQA_DIR" \
    productdir="$OPENQA_DIR" \
    distri=aureaos version=Roma-1.0 flavor=Live build="$(basename "$ISO")" \
    arch=x86_64 backend=qemu iso="$ISO" \
    uefi=1 uefi_secure_boot=0 \
    uefi_pflash_code="$UEFI_CODE" uefi_pflash_vars="$UEFI_VARS" qemu_no_kvm=1 \
    qemu_video_device=virtio-vga qemuram=4096 qemucpus=2 vnc=91 novideo=1

echo "AureaOS openQA UEFI boot and desktop-session smoke test passed."
echo "Screenshots and test logs: $WORKDIR"
