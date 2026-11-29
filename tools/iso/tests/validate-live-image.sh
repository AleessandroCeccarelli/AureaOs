#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Validate the KIWI Fedora UEFI Live ISO layout and AureaOS payload.
set -Eeuo pipefail
usage() { echo "Usage: $0 ISO_PATH" >&2; exit 2; }
fail() { echo "AureaOS Live ISO validation: $*" >&2; exit 1; }
[[ $# == 1 ]] || usage
ISO="$(realpath -- "$1")"
[[ -s "$ISO" ]] || fail "ISO is missing or empty: $ISO"
for tool in xorriso unsquashfs mktemp grep; do
    command -v "$tool" >/dev/null 2>&1 || fail "required validation tool not found: $tool"
done
TEMP="$(mktemp -d "${TMPDIR:-/tmp}/aureaos-iso-validation.XXXXXX")"
# SquashFS preserves root-owned, read-only modes and SELinux labels. Validation
# only needs file contents, so do not restore xattrs onto the unprivileged host.
# Make the extracted tree writable before cleanup because source modes are kept.
cleanup() {
    if [[ -d "$TEMP/rootfs" ]]; then
        chmod -R u+rwX -- "$TEMP/rootfs" 2>/dev/null || true
    fi
    rm -rf -- "$TEMP"
}
trap cleanup EXIT
ELTORITO="$(xorriso -indev "$ISO" -report_el_torito as_mkisofs 2>&1)" || fail "cannot read El Torito catalog"
grep -Eq -- '(^|[[:space:]])-e([[:space:]]|$)' <<<"$ELTORITO" || fail "UEFI El Torito entry is missing"
xorriso -osirrox on -indev "$ISO" -extract /LiveOS/squashfs.img "$TEMP/squashfs.img" >/dev/null 2>&1 || fail "KIWI LiveOS/squashfs.img is missing"
[[ -s "$TEMP/squashfs.img" ]] || fail "LiveOS/squashfs.img is empty"
mkdir "$TEMP/rootfs"
unsquashfs -no-progress -no-xattrs -d "$TEMP/rootfs" "$TEMP/squashfs.img" \
    usr/lib/os-release usr/local/bin/aurea-desktop usr/local/bin/aurea-live-session \
    etc/os-release etc/systemd/system/aurea-desktop.service usr/share/icons/AureaOS-Light/index.theme \
    usr/share/icons/AureaOS-Dark/index.theme >/dev/null || fail "cannot extract required AureaOS files"
[[ -x "$TEMP/rootfs/usr/local/bin/aurea-desktop" ]] || fail "AureaOS desktop binary is missing"
[[ -x "$TEMP/rootfs/usr/local/bin/aurea-live-session" ]] || fail "AureaOS session launcher is missing"
[[ -L "$TEMP/rootfs/etc/os-release" ]] || fail "etc/os-release is not linked to product release metadata"
[[ -s "$TEMP/rootfs/etc/systemd/system/aurea-desktop.service" ]] || fail "AureaOS systemd session unit is missing"
[[ -s "$TEMP/rootfs/usr/share/icons/AureaOS-Light/index.theme" ]] || fail "light cursor theme is missing"
[[ -s "$TEMP/rootfs/usr/share/icons/AureaOS-Dark/index.theme" ]] || fail "dark cursor theme is missing"
grep -Fxq 'ID=aureaos' "$TEMP/rootfs/usr/lib/os-release" || fail "AureaOS product identity is missing"
grep -Fxq 'ID_LIKE=fedora' "$TEMP/rootfs/usr/lib/os-release" || fail "Fedora compatibility identity is missing"
echo "AureaOS Fedora UEFI Live ISO structural and payload validation passed: $ISO"
