#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Validate the KIWI Fedora UEFI Live ISO boot chain and AureaOS payload.
set -Eeuo pipefail
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
usage() { echo "Usage: $0 ISO_PATH" >&2; exit 2; }
fail() { echo "AureaOS Live ISO validation: $*" >&2; exit 1; }
[[ $# == 1 ]] || usage
ISO="$(realpath -- "$1")"
[[ -s "$ISO" ]] || fail "ISO is missing or empty: $ISO"
for tool in xorriso unsquashfs mktemp grep find mdir mcopy file lsinitrd stat rpm lddtree systemd-analyze sha256sum; do
    command -v "$tool" >/dev/null 2>&1 || fail "required validation tool not found: $tool"
done
TEMP="$(mktemp -d "${TMPDIR:-/tmp}/aureaos-iso-validation.XXXXXX")"
cleanup() {
    if [[ -d "$TEMP/rootfs" ]]; then
        chmod -R u+rwX -- "$TEMP/rootfs" 2>/dev/null || true
    fi
    rm -rf -- "$TEMP"
}
trap cleanup EXIT

# Check the actual El Torito UEFI boot image, not only the presence of an
# EFI catalog record. xorriso extracts appended EFI partitions as boot images.
ELTORITO="$(xorriso -indev "$ISO" -report_el_torito as_mkisofs 2>&1)" || fail "cannot read El Torito catalog"
grep -Eq -- '(^|[[:space:]])-e([[:space:]]|$)' <<<"$ELTORITO" || fail "UEFI El Torito entry is missing"
mkdir -p "$TEMP/boot-images"
xorriso -osirrox on -indev "$ISO" -extract_boot_images "$TEMP/boot-images" >/dev/null 2>&1 || fail "cannot extract El Torito boot images"
mapfile -t EFI_IMAGES < <(find "$TEMP/boot-images" -maxdepth 1 -type f -name 'eltorito_img*_uefi.img' -size +0c -print)
(("${#EFI_IMAGES[@]}" == 1)) || fail "expected exactly one non-empty UEFI El Torito FAT image; found ${#EFI_IMAGES[@]}"
EFI_IMAGE="${EFI_IMAGES[0]}"
# mdir hides files carrying the FAT hidden/system attributes unless -a is
# supplied. Inspect the canonical removable-media loader by extracting it
# directly instead of parsing a directory listing that may omit that entry.
mcopy -i "$EFI_IMAGE" ::/EFI/BOOT/bootx64.efi "$TEMP/BOOTX64.EFI" >/dev/null 2>&1 || fail "UEFI FAT image does not contain EFI/BOOT/BOOTX64.EFI"
[[ -s "$TEMP/BOOTX64.EFI" ]] || fail "UEFI BOOTX64.EFI loader is empty"
file "$TEMP/BOOTX64.EFI" | grep -Eiq 'PE32\+.*(EFI|application)' || fail "UEFI BOOTX64.EFI is not a valid PE32+ executable"
# KIWI NG places the EFI entry-point configuration beside BOOTX64.EFI
# on the ISO filesystem at /EFI/BOOT/grub.cfg. It does not create an
# /boot/grub2/earlyboot.cfg file for this Fedora GRUB2-UEFI layout.
xorriso -osirrox on -indev "$ISO" -extract /EFI/BOOT/grub.cfg "$TEMP/efi-grub.cfg" >/dev/null 2>&1 || fail "KIWI EFI entry-point /EFI/BOOT/grub.cfg is missing"
grep -Fq 'search --file --set=root /boot/' "$TEMP/efi-grub.cfg" || fail "EFI GRUB configuration does not search for the KIWI boot identifier"
grep -Fq 'configfile ($root)/boot/grub2/grub.cfg' "$TEMP/efi-grub.cfg" || fail "EFI GRUB configuration does not hand off to KIWI's generated GRUB menu"

# Inspect the generated GRUB menu and the exact kernel/initramfs payload it
# references. These checks catch a broken EFI-to-GRUB handoff before hardware.
xorriso -osirrox on -indev "$ISO" -extract /boot/grub2/grub.cfg "$TEMP/grub.cfg" >/dev/null 2>&1 || fail "generated /boot/grub2/grub.cfg is missing"
grep -Fq 'terminal_output gfxterm' "$TEMP/grub.cfg" || fail "generated GRUB menu does not enable gfxterm"
grep -Fq 'set gfxmode=auto,1920x1080,1600x900,1366x768,1280x800,1280x720,1024x768' "$TEMP/grub.cfg" || fail "generated GRUB menu does not contain the configured firmware-preferred mode and fallbacks"
grep -Fq 'console=tty0' "$TEMP/grub.cfg" || fail "generated kernel command line does not retain the physical console"
grep -Fq 'console=ttyS0,115200n8' "$TEMP/grub.cfg" || fail "generated kernel command line does not retain the diagnostic serial console"
grep -Fq 'root=live:CDLABEL=CDROM' "$TEMP/grub.cfg" || fail "generated kernel command line does not target KIWI's CDROM Live volume"
grep -Fq 'rd.live.image' "$TEMP/grub.cfg" || fail "generated kernel command line is missing rd.live.image"
xorriso -osirrox on -indev "$ISO" -extract /boot/x86_64/loader/linux "$TEMP/linux" >/dev/null 2>&1 || fail "KIWI x86_64 kernel payload is missing"
xorriso -osirrox on -indev "$ISO" -extract /boot/x86_64/loader/initrd "$TEMP/initrd" >/dev/null 2>&1 || fail "KIWI x86_64 initramfs payload is missing"
[[ -s "$TEMP/linux" && -s "$TEMP/initrd" ]] || fail "kernel or initramfs payload is empty"
lsinitrd "$TEMP/initrd" > "$TEMP/initrd.list" 2>&1 || fail "cannot inspect generated initramfs"
grep -Eiq 'kiwi-live' "$TEMP/initrd.list" || fail "generated initramfs does not contain the KIWI Live dracut module"

# KIWI's default Live volume ID is CDROM. Ensure the ISO label agrees with the
# CDLABEL value embedded in the generated kernel command line.
PVD_INFO="$(xorriso -indev "$ISO" -pvd_info 2>&1)" || fail "cannot inspect ISO primary volume descriptor"
grep -Eiq 'Volume Id.*CDROM' <<<"$PVD_INFO" || fail "ISO volume ID does not match root=live:CDLABEL=CDROM"

# Validate the actual compressed root and the product payload.
xorriso -osirrox on -indev "$ISO" -extract /LiveOS/squashfs.img "$TEMP/squashfs.img" >/dev/null 2>&1 || fail "KIWI LiveOS/squashfs.img is missing"
[[ -s "$TEMP/squashfs.img" ]] || fail "LiveOS/squashfs.img is empty"
sha256sum "$ISO" >"$TEMP/iso.sha256"
sha256sum "$TEMP/squashfs.img" >"$TEMP/squashfs.sha256"
SQUASHFS_INFO="$(unsquashfs -s "$TEMP/squashfs.img" 2>&1)" || {
    printf '%s\n' "$SQUASHFS_INFO" >&2
    fail "unsquashfs could not read the superblock of the ISO-extracted Live filesystem"
}
grep -Eiq 'Compression[[:space:]]+gzip' <<<"$SQUASHFS_INFO" || fail "Live root filesystem is not using the configured gzip compression"
unsquashfs -version >"$TEMP/unsquashfs-version.txt" 2>&1 || true
xorriso -version >"$TEMP/xorriso-version.txt" 2>&1 || true
mkdir "$TEMP/rootfs"
if ! unsquashfs -no-progress -no-xattrs -d "$TEMP/rootfs" "$TEMP/squashfs.img" >"$TEMP/unsquashfs-extract.log" 2>&1; then
    printf '%s\n' "SquashFS extracted from ISO: $TEMP/squashfs.img" \
        "SHA-256: $(awk '{print $1}' "$TEMP/squashfs.sha256")" \
        "unsquashfs: $(head -n 1 "$TEMP/unsquashfs-version.txt")" \
        "xorriso: $(head -n 1 "$TEMP/xorriso-version.txt")" \
        "ISO SHA-256: $(awk '{print $1}' "$TEMP/iso.sha256")" >&2
    cat "$SQUASHFS_INFO" >&2
    cat "$TEMP/unsquashfs-extract.log" >&2
    fail "full SquashFS extraction failed; diagnostics are shown above"
fi
AUREAOS_ISO_SHA256_AFTER="$(sha256sum "$ISO" | awk '{print $1}')"
[[ "$(awk '{print $1}' "$TEMP/iso.sha256")" == "$AUREAOS_ISO_SHA256_AFTER" ]] || fail "ISO changed while its SquashFS payload was being validated"
AUREAOS_FONT_ROOT="$TEMP/rootfs/usr/share/fonts/aureaos"
for font_file in \
    "$AUREAOS_FONT_ROOT/noto-sans/NotoSans-Variable.ttf" \
    "$AUREAOS_FONT_ROOT/noto-sans/NotoSans-Italic-Variable.ttf" \
    "$AUREAOS_FONT_ROOT/noto-color-emoji/NotoColorEmoji.ttf" \
    "$AUREAOS_FONT_ROOT/noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf" \
    "$AUREAOS_FONT_ROOT/noto-sans-math/NotoSansMath-Regular.ttf" \
    "$AUREAOS_FONT_ROOT/source-code-pro/SourceCodePro-Regular.ttf" \
    "$AUREAOS_FONT_ROOT/source-code-pro/SourceCodePro-Bold.ttf"; do
    [[ -s "$font_file" ]] || fail "AureaOS-managed font is missing from the Live image: $font_file"
done
for size in 96 128 192 256; do
    launcher_asset="$TEMP/rootfs/usr/share/aureaos/human-interfaces/icons/generated/launcher/aureaos-launcher-symbol-$size.rgba"
    expected_bytes=$((size * size * 4))
    [[ -s "$launcher_asset" ]] || fail "AureaOS launcher mark asset is missing: $size"
    [[ "$(stat -c '%s' "$launcher_asset")" == "$expected_bytes" ]] || fail "AureaOS launcher mark asset has an invalid byte length: $size"
done

# Validate every generated runtime artwork family consumed by the current
# Launcher and Settings surfaces, not only the launcher mark and desktop icons.
SYMBOL_ROOT="$TEMP/rootfs/usr/share/aureaos/human-interfaces/symbols/generated"
ILLUSTRATION_ROOT="$TEMP/rootfs/usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher"
for theme in light dark; do
    for size in 24 36 48 72; do
        asset="$SYMBOL_ROOT/settings/settings-regular-$theme-$size.rgba"
        expected_bytes=$((size * size * 4))
        [[ -s "$asset" ]] || fail "generated Settings symbol is missing from the Live image: $theme/$size"
        [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Settings symbol has an invalid byte length in the Live image: $theme/$size"
    done
    for action in shutdown restart suspend; do
        for size in 96 144 192 288; do
            asset="$SYMBOL_ROOT/launcher-power-actions/launcher-power-$action-$theme-$size.rgba"
            expected_bytes=$((size * size * 4))
            [[ -s "$asset" ]] || fail "Launcher power artwork is missing from the Live image: $action/$theme/$size"
            [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Launcher power artwork has an invalid byte length in the Live image: $action/$theme/$size"
        done
    done
    relief="$ILLUSTRATION_ROOT/colosseum-relief-$theme-256.rgba"
    [[ -s "$relief" ]] || fail "Colosseum Launcher artwork is missing from the Live image: $theme"
    [[ "$(stat -c '%s' "$relief")" == 262144 ]] || fail "Colosseum Launcher artwork has an invalid byte length in the Live image: $theme"
done

[[ -x "$TEMP/rootfs/usr/bin/aurea-desktop" ]] || fail "AureaOS desktop binary is missing"
[[ -x "$TEMP/rootfs/usr/libexec/aureaos/aurea-live-session" ]] || fail "AureaOS session launcher is missing"
[[ -L "$TEMP/rootfs/etc/os-release" ]] || fail "etc/os-release is not linked to product release metadata"
[[ -s "$TEMP/rootfs/usr/lib/systemd/system/aurea-desktop.service" ]] || fail "AureaOS systemd session unit is missing"
grep -Eq '^aurea:[^:]*:[0-9]+:' "$TEMP/rootfs/etc/passwd" || fail "dedicated AureaOS desktop account is missing"
[[ -L "$TEMP/rootfs/etc/systemd/system/default.target" ]] || fail "system default target symlink is missing"
default_target="$(readlink "$TEMP/rootfs/etc/systemd/system/default.target")"
[[ "$default_target" == *multi-user.target ]] || fail "Live image default target is not multi-user.target"
SESSION_UNIT="$TEMP/rootfs/usr/lib/systemd/system/aurea-desktop.service"
grep -Fxq 'User=aurea' "$SESSION_UNIT" || fail "native desktop service does not run as the dedicated AureaOS user"
grep -Fxq 'PAMName=aurea-desktop' "$SESSION_UNIT" || fail "native desktop service does not register a PAM/logind session"
grep -Fxq 'TTYPath=/dev/tty1' "$SESSION_UNIT" || fail "native desktop service is not attached to the primary graphical VT"
grep -Fxq 'Environment=LIBSEAT_BACKEND=logind' "$SESSION_UNIT" || fail "native desktop service does not select the logind seat backend"
grep -Fxq 'ExecStart=/usr/libexec/aureaos/aurea-live-session' "$SESSION_UNIT" || fail "native desktop service does not start the Live session launcher"
grep -Fxq 'Restart=no' "$SESSION_UNIT" || fail "native desktop service must not restart a failed compositor into a visible boot loop"
PAM_SESSION="$TEMP/rootfs/etc/pam.d/aurea-desktop"
[[ -s "$PAM_SESSION" ]] || fail "AureaOS PAM session definition is missing"
grep -Fq 'pam_systemd.so' "$PAM_SESSION" || fail "AureaOS PAM session does not register with systemd-logind"
SESSION_LAUNCHER="$TEMP/rootfs/usr/libexec/aureaos/aurea-live-session"
grep -Fq '/usr/bin/aurea-desktop' "$SESSION_LAUNCHER" || fail "Live session launcher does not start the native desktop binary"
grep -Fq 'has_drm_card' "$SESSION_LAUNCHER" || fail "Live session launcher does not wait for a DRM device before starting the compositor"
grep -Fq "while [ \"\$waited\" -lt 240 ]; do" "$SESSION_LAUNCHER" || fail "Live session launcher does not allow the bounded 60-second DRM startup window"
[[ -L "$TEMP/rootfs/etc/systemd/system/multi-user.target.wants/aurea-desktop.service" ]] || fail "AureaOS desktop session is not enabled for the default multi-user target"
unit_link="$TEMP/rootfs/etc/systemd/system/multi-user.target.wants/aurea-desktop.service"
unit_target="$(readlink "$unit_link")"
if [[ "$unit_target" == /* ]]; then
    unit_target="$TEMP/rootfs$unit_target"
else
    unit_target="$(realpath -m "$(dirname "$unit_link")/$unit_target")"
fi
[[ "$unit_target" == "$TEMP/rootfs/usr/lib/systemd/system/aurea-desktop.service" ]] || fail "AureaOS desktop enablement symlink does not resolve inside the image to the vendor unit in /usr/lib/systemd/system"
[[ -L "$TEMP/rootfs/etc/systemd/system/getty@tty1.service" ]] || fail "tty1 getty was not masked; it could conflict with the native graphical session"
[[ "$(readlink "$TEMP/rootfs/etc/systemd/system/getty@tty1.service")" == "/dev/null" ]] || fail "tty1 getty mask does not point to /dev/null"
[[ -x "$TEMP/rootfs/usr/bin/aurea-diagnose" ]] || fail "AureaOS recovery diagnostic command is missing or not executable"
[[ -s "$TEMP/rootfs/etc/profile.d/aurea-recovery.sh" ]] || fail "tty2 recovery instructions are missing"
grep -Fq 'sudo aurea-diagnose' "$TEMP/rootfs/etc/profile.d/aurea-recovery.sh" || fail "tty2 recovery instructions do not identify the diagnostic command"
[[ -s "$TEMP/rootfs/etc/systemd/system/getty@tty2.service.d/override.conf" ]] || fail "tty2 recovery getty override is missing"
grep -Fq -- '--autologin aurea-recovery' "$TEMP/rootfs/etc/systemd/system/getty@tty2.service.d/override.conf" || fail "tty2 is not configured for the dedicated recovery account"
grep -Fq "ExecStart=-/sbin/agetty --autologin aurea-recovery --noclear %I \$TERM" "$TEMP/rootfs/etc/systemd/system/getty@tty2.service.d/override.conf" || fail "tty2 recovery getty does not launch the expected autologin console"
TTY2_ENABLEMENT="$TEMP/rootfs/etc/systemd/system/getty.target.wants/getty@tty2.service"
[[ -L "$TTY2_ENABLEMENT" ]] || fail "tty2 getty is not enabled for the systemd getty target"
tty2_unit_target="$(readlink "$TTY2_ENABLEMENT")"
if [[ "$tty2_unit_target" == /* ]]; then
    tty2_unit_target="$TEMP/rootfs$tty2_unit_target"
else
    tty2_unit_target="$(realpath -m "$(dirname "$TTY2_ENABLEMENT")/$tty2_unit_target")"
fi
[[ "$tty2_unit_target" == "$TEMP/rootfs/usr/lib/systemd/system/getty@.service" ]] || fail "tty2 getty enablement does not resolve to Fedora's getty template"
grep -Eq '^aurea-recovery:[^:]*:[0-9]+:' "$TEMP/rootfs/etc/passwd" || fail "dedicated recovery account is missing"
grep -Eq '^aurea-recovery:[^:]*:[0-9]+:' "$TEMP/rootfs/etc/group" || fail "dedicated recovery group is missing"
grep -Eq '^wheel:[^:]*:[0-9]+:([^,]*,)*aurea-recovery([,]|$)' "$TEMP/rootfs/etc/group" || fail "recovery account is not a member of the Fedora wheel group"
grep -Fq 'aurea-recovery ALL=(ALL) NOPASSWD: ALL' "$TEMP/rootfs/etc/sudoers.d/aurea-recovery" || fail "recovery sudo policy is missing"
[[ -s "$TEMP/rootfs/usr/share/icons/AureaOS-Light/index.theme" ]] || fail "light cursor theme is missing"
[[ -s "$TEMP/rootfs/usr/share/icons/AureaOS-Dark/index.theme" ]] || fail "dark cursor theme is missing"

# Check the actual canonical Xcursor payload in SquashFS, not just index.theme.
# Keep this list aligned with the build-time checks in Fedora config.sh.
CURSOR_NAMES=(
    default left_ptr pointer text vertical-text crosshair help busy left_ptr_watch
    not-allowed copy alias grab grabbing move all-scroll ew-resize ns-resize
    resize-nesw resize-nwse pencil up-arrow pin person zoom-in zoom-out context-menu
)
for theme in AureaOS-Light AureaOS-Dark; do
    cursor_root="$TEMP/rootfs/usr/share/icons/$theme/cursors"
    [[ -d "$cursor_root" ]] || fail "cursor payload directory is missing: $theme"
    for cursor in "${CURSOR_NAMES[@]}"; do
        [[ -s "$cursor_root/$cursor" ]] || fail "cursor payload is missing from the Live image: $theme/$cursor"
    done
done

# Validate the actual SquashFS payload consumed by the compositor.
ASSET_ROOT="$TEMP/rootfs/usr/share/aureaos/human-interfaces/icons/generated"
for theme in light dark; do
    context_menu="$ASSET_ROOT/context-menu/context-menu-$theme-256.rgba"
    [[ -s "$context_menu" ]] || fail "generated $theme context-menu artwork is missing from the Live image"
    [[ "$(stat -c '%s' "$context_menu")" == 262144 ]] || fail "$theme context-menu artwork has an invalid byte length in the Live image"
done

trash_asset_count=0
for theme in light dark; do
    for state in empty half full; do
        for size in 64 96 128 192; do
            asset="$ASSET_ROOT/trash/trash-$theme-$state-$size.rgba"
            expected_bytes=$((size * size * 4))
            [[ -s "$asset" ]] || fail "generated Trash artwork is missing from the Live image: $theme/$state/$size"
            [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Trash artwork has an invalid byte length in the Live image: $theme/$state/$size"
            ((trash_asset_count += 1))
        done
    done
done
[[ "$trash_asset_count" == 24 ]] || fail "expected 24 generated Trash assets, found $trash_asset_count"
grep -Fxq 'ID=aureaos' "$TEMP/rootfs/usr/lib/os-release" || fail "AureaOS product identity is missing"
grep -Fxq 'ID_LIKE=fedora' "$TEMP/rootfs/usr/lib/os-release" || fail "Fedora compatibility identity is missing"
AUDIT_DIR="${AUREAOS_AUDIT_DIR:-$TEMP/audit}"
mkdir -p "$AUDIT_DIR"
bash "$SCRIPT_DIR/validate-rootfs.sh" "$TEMP/rootfs" "$AUDIT_DIR"
echo "AureaOS Fedora UEFI Live ISO boot-chain, complete rootfs, RPM, ELF and systemd validation passed: $ISO"
