#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Audit the complete extracted Fedora root filesystem inside an AureaOS Live ISO.
set -Eeuo pipefail
fail() { echo "AureaOS rootfs audit: $*" >&2; exit 1; }
[[ $# == 2 ]] || { echo "Usage: $0 ROOTFS REPORT_DIR" >&2; exit 2; }
ROOTFS="$(realpath -- "$1")"
REPORT_DIR="$(realpath -m -- "$2")"
[[ -d "$ROOTFS/etc" && -d "$ROOTFS/usr" ]] || fail "root filesystem is incomplete: $ROOTFS"
for tool in rpm lddtree systemd-analyze sort wc; do
    command -v "$tool" >/dev/null 2>&1 || fail "required audit tool not found: $tool"
done
mkdir -p "$REPORT_DIR"
# SquashFS extraction preserves the target RPM database's ownership and
# read-only directory mode. rpm --verifydb needs to create a lock file, so
# copy the small database to a writable temporary directory and query its
# complete package inventory there. Required-package checks use the same copy.
RPM_DB_DIR="$ROOTFS/usr/lib/sysimage/rpm"
[[ -d "$RPM_DB_DIR" ]] || fail "target RPM database directory is missing: $RPM_DB_DIR"
RPM_DB_COPY="$(mktemp -d "${TMPDIR:-/tmp}/aureaos-rpmdb.XXXXXX")"
trap 'rm -rf -- "$RPM_DB_COPY"' EXIT
cp -R --no-preserve=mode,ownership "$RPM_DB_DIR/." "$RPM_DB_COPY/" || fail "cannot copy the target RPM database for verification"
chmod -R u+rwX "$RPM_DB_COPY" || fail "cannot make the temporary RPM database writable"
if ! rpm --dbpath "$RPM_DB_COPY" -qa --qf '%{NAME}-%{VERSION}-%{RELEASE}.%{ARCH}\n' \
    | sort >"$REPORT_DIR/rpm-inventory.txt"; then
    fail "target RPM database cannot be read"
fi
[[ -s "$REPORT_DIR/rpm-inventory.txt" ]] || fail "target RPM inventory is empty"

# AureaOS ships its own Smithay/Wayland desktop and GLES2 renderer. Reject
# desktop environments and Vulkan runtime packages even if they arrive through
# a transitive dependency rather than the explicit KIWI package list.
FORBIDDEN_RPM_PATTERNS=(
    '^(gnome|gnome-shell|gnome-session|gnome-control-center|gnome-software)(-|$)'
    '^(kde(-|$)|plasma(-|$)|kwin(-|$)|sddm(-|$)|kf[0-9]+-)'
    '^(vulkan|vulkan-loader|vulkan-tools|vulkan-validation-layers|libvulkan|mesa-vulkan)(-|$)'
)
: >"$REPORT_DIR/forbidden-rpms.txt"
for pattern in "${FORBIDDEN_RPM_PATTERNS[@]}"; do
    if grep -Ei "$pattern" "$REPORT_DIR/rpm-inventory.txt" >>"$REPORT_DIR/forbidden-rpms.txt"; then
        continue
    fi
done
if [[ -s "$REPORT_DIR/forbidden-rpms.txt" ]]; then
    cat "$REPORT_DIR/forbidden-rpms.txt" >&2
    fail "GNOME, KDE/Plasma, or Vulkan packages are present in the AureaOS image"
fi

# Minimum Fedora 45 package closure for live boot, logind and Smithay DRM/GBM/EGL/GLES.
REQUIRED_PACKAGES=(
    systemd systemd-pam systemd-udev kernel dracut dracut-kiwi-live
    libdrm mesa-libgbm mesa-libEGL libglvnd-egl libglvnd-gles mesa-dri-drivers
    libinput libseat
)
missing_packages=()
: >"$REPORT_DIR/required-rpms.txt"
for package in "${REQUIRED_PACKAGES[@]}"; do
    if rpm --dbpath "$RPM_DB_COPY" -q "$package" >>"$REPORT_DIR/required-rpms.txt" 2>&1; then
        continue
    fi
    missing_packages+=("$package")
done
if (("${#missing_packages[@]}" > 0)); then
    printf 'Missing required Fedora RPMs: %s\n' "${missing_packages[*]}" >&2
    fail "one or more required Fedora boot/graphics runtime RPMs are missing"
fi

# Confirm the complete AureaOS-managed typography stack is present in the extracted image.
AUREAOS_FONT_ROOT="$ROOTFS/usr/share/fonts/aureaos"
for font_file in \
    "$AUREAOS_FONT_ROOT/noto-sans/NotoSans-Variable.ttf" \
    "$AUREAOS_FONT_ROOT/noto-sans/NotoSans-Italic-Variable.ttf" \
    "$AUREAOS_FONT_ROOT/noto-color-emoji/NotoColorEmoji.ttf" \
    "$AUREAOS_FONT_ROOT/noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf" \
    "$AUREAOS_FONT_ROOT/noto-sans-math/NotoSansMath-Regular.ttf" \
    "$AUREAOS_FONT_ROOT/source-code-pro/SourceCodePro-Regular.ttf" \
    "$AUREAOS_FONT_ROOT/source-code-pro/SourceCodePro-Bold.ttf"; do
    [[ -s "$font_file" ]] || fail "AureaOS-managed font is missing from the extracted image: $font_file"
done

# lddtree parses ELF metadata without executing the target binary or resolving
# dependencies against the build host.
lddtree -R "$ROOTFS" /usr/bin/aurea-desktop >"$REPORT_DIR/aurea-desktop-elf-dependencies.txt" 2>&1 ||
    fail "AureaOS compositor has an unresolved ELF interpreter or shared-library dependency"

# Verify real systemd unit definitions and dependencies in the extracted image.
systemd-analyze --root="$ROOTFS" verify \
    aurea-desktop.service getty@tty2.service NetworkManager.service \
    >"$REPORT_DIR/systemd-unit-verify.log" 2>&1 ||
    fail "systemd unit verification failed; see systemd-unit-verify.log"

printf 'RPM packages audited: %s\n' "$(wc -l <"$REPORT_DIR/rpm-inventory.txt")"
printf 'ELF dependency report: %s\n' "$REPORT_DIR/aurea-desktop-elf-dependencies.txt"
printf 'systemd unit report: %s\n' "$REPORT_DIR/systemd-unit-verify.log"
printf 'Complete rootfs audit passed: %s\n' "$ROOTFS"
