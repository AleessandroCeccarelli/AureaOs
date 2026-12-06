#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Validate the KIWI Fedora UEFI Live ISO boot chain and AureaOS payload.
set -Eeuo pipefail
usage() { echo "Usage: $0 ISO_PATH" >&2; exit 2; }
fail() { echo "AureaOS Live ISO validation: $*" >&2; exit 1; }
[[ $# == 1 ]] || usage
ISO="$(realpath -- "$1")"
[[ -s "$ISO" ]] || fail "ISO is missing or empty: $ISO"
for tool in xorriso unsquashfs mktemp grep find mdir lsinitrd stat; do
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
mdir -i "$EFI_IMAGE" ::/EFI/BOOT > "$TEMP/efi-boot-directory.txt" 2>&1 || fail "UEFI FAT image has no readable EFI/BOOT directory"
# mdir prints FAT 8.3 names as separate basename and extension columns (BOOTX64 EFI).
grep -Eiq 'BOOTX64[[:space:]]+EFI' "$TEMP/efi-boot-directory.txt" || fail "UEFI FAT image does not contain BOOTX64.EFI"
# KIWI NG places its first-stage GRUB configuration beside the EFI
# fallback loader. Do not expect an earlyboot.cfg file: it is not part of
# KIWI's generated Fedora ISO layout.
xorriso -osirrox on -indev "$ISO" -extract /EFI/BOOT/grub.cfg "$TEMP/efi-grub.cfg" >/dev/null 2>&1 || fail "KIWI EFI/BOOT/grub.cfg is missing"
[[ -s "$TEMP/efi-grub.cfg" ]] || fail "KIWI EFI/BOOT/grub.cfg is empty"

# Inspect the generated GRUB menu and the exact kernel/initramfs payload it
# references. These checks catch a broken EFI-to-GRUB handoff before hardware.
xorriso -osirrox on -indev "$ISO" -extract /boot/grub2/grub.cfg "$TEMP/grub.cfg" >/dev/null 2>&1 || fail "generated /boot/grub2/grub.cfg is missing"
grep -Fq 'terminal_output gfxterm' "$TEMP/grub.cfg" || fail "generated GRUB menu does not enable gfxterm"
grep -Fq 'set gfxmode=auto,1920x1080,1600x900,1366x768,1280x800,1280x720,1024x768' "$TEMP/grub.cfg" || fail "generated GRUB menu does not contain the configured firmware-preferred mode and fallbacks"
grep -Fq 'console=tty0' "$TEMP/grub.cfg" || fail "generated kernel command line does not retain the physical console"
grep -Fq 'root=live:CDLABEL=CDROM' "$TEMP/grub.cfg" || fail "generated kernel command line does not target KIWI's CDROM Live volume"
grep -Fq 'rd.live.image' "$TEMP/grub.cfg" || fail "generated kernel command line is missing rd.live.image"
grep -Fq 'rhgb' "$TEMP/grub.cfg" || fail "generated kernel command line does not enable the graphical boot splash"
grep -Fq 'quiet' "$TEMP/grub.cfg" || fail "generated kernel command line does not enable quiet graphical boot"
grep -Fq 'splash' "$TEMP/grub.cfg" || fail "generated kernel command line does not request a graphical splash"
xorriso -osirrox on -indev "$ISO" -extract /boot/x86_64/loader/linux "$TEMP/linux" >/dev/null 2>&1 || fail "KIWI x86_64 kernel payload is missing"
xorriso -osirrox on -indev "$ISO" -extract /boot/x86_64/loader/initrd "$TEMP/initrd" >/dev/null 2>&1 || fail "KIWI x86_64 initramfs payload is missing"
[[ -s "$TEMP/linux" && -s "$TEMP/initrd" ]] || fail "kernel or initramfs payload is empty"
lsinitrd "$TEMP/initrd" > "$TEMP/initrd.list" 2>&1 || fail "cannot inspect generated initramfs"
grep -Eiq 'kiwi-live' "$TEMP/initrd.list" || fail "generated initramfs does not contain the KIWI Live dracut module"
grep -Fq 'usr/share/plymouth/themes/aureaos/aureaos.plymouth' "$TEMP/initrd.list" || fail "generated initramfs does not contain the AureaOS Plymouth theme descriptor"
grep -Fq 'usr/share/plymouth/themes/aureaos/aureaos.script' "$TEMP/initrd.list" || fail "generated initramfs does not contain the AureaOS Plymouth theme script"
grep -Fq 'usr/lib64/plymouth/script.so' "$TEMP/initrd.list" || fail "generated initramfs does not contain the Plymouth script renderer"

# KIWI's default Live volume ID is CDROM. Ensure the ISO label agrees with the
# CDLABEL value embedded in the generated kernel command line.
PVD_INFO="$(xorriso -indev "$ISO" -pvd_info 2>&1)" || fail "cannot inspect ISO primary volume descriptor"
grep -Eiq 'Volume Id.*CDROM' <<<"$PVD_INFO" || fail "ISO volume ID does not match root=live:CDLABEL=CDROM"

# Validate the actual compressed root and the product payload.
xorriso -osirrox on -indev "$ISO" -extract /LiveOS/squashfs.img "$TEMP/squashfs.img" >/dev/null 2>&1 || fail "KIWI LiveOS/squashfs.img is missing"
[[ -s "$TEMP/squashfs.img" ]] || fail "LiveOS/squashfs.img is empty"
mkdir "$TEMP/rootfs"
unsquashfs -no-progress -no-xattrs -d "$TEMP/rootfs" "$TEMP/squashfs.img" \
    usr/lib/os-release usr/bin/aurea-desktop usr/libexec/aureaos/aurea-live-session \
    usr/bin/aurea-diagnose usr/lib/systemd/system/aurea-desktop.service \
    etc/pam.d/aurea-desktop etc/os-release etc/systemd/system/multi-user.target.wants/aurea-desktop.service \
    etc/systemd/system/getty@tty1.service \
    etc/systemd/system/getty@tty2.service.d/override.conf \
    etc/systemd/system/default.target \
    etc/sudoers.d/aurea-recovery etc/passwd etc/group \
    etc/profile.d/aurea-recovery.sh \
    etc/plymouth/plymouthd.conf \
    usr/share/plymouth/themes/aureaos/aureaos.plymouth \
    usr/share/plymouth/themes/aureaos/aureaos.script \
    usr/share/icons/AureaOS-Light/index.theme \
    usr/share/icons/AureaOS-Light/cursors \
    usr/share/icons/AureaOS-Dark/index.theme \
    usr/share/icons/AureaOS-Dark/cursors \
    usr/share/aureaos/human-interfaces/icons/generated/context-menu \
    usr/share/aureaos/human-interfaces/icons/generated/trash \
    usr/share/aureaos/human-interfaces/icons/generated/launcher \
    usr/share/aureaos/human-interfaces/symbols/generated/settings \
    usr/share/aureaos/human-interfaces/symbols/generated/launcher-power-actions \
    usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher >/dev/null || fail "cannot extract required AureaOS files"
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

[[ -s "$TEMP/rootfs/etc/plymouth/plymouthd.conf" ]] || fail "Plymouth daemon configuration is missing"
grep -Fq 'Theme=aureaos' "$TEMP/rootfs/etc/plymouth/plymouthd.conf" || fail "Plymouth default theme is not AureaOS"
[[ -s "$TEMP/rootfs/usr/share/plymouth/themes/aureaos/aureaos.plymouth" ]] || fail "AureaOS Plymouth theme descriptor is missing from SquashFS"
[[ -s "$TEMP/rootfs/usr/share/plymouth/themes/aureaos/aureaos.script" ]] || fail "AureaOS Plymouth theme script is missing from SquashFS"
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
grep -Eq '^auth[[:space:]]+required[[:space:]]+pam_permit\.soSESSION_LAUNCHER="$TEMP/rootfs/usr/libexec/aureaos/aurea-live-session"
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
echo "AureaOS Fedora UEFI Live ISO boot-chain, initramfs and payload validation passed: $ISO"
 "$PAM_SESSION" || fail "AureaOS PAM service does not permit the non-interactive systemd authentication phase"
grep -Eq '^account[[:space:]]+required[[:space:]]+pam_permit\.soSESSION_LAUNCHER="$TEMP/rootfs/usr/libexec/aureaos/aurea-live-session"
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
echo "AureaOS Fedora UEFI Live ISO boot-chain, initramfs and payload validation passed: $ISO"
 "$PAM_SESSION" || fail "AureaOS PAM service does not permit the non-interactive systemd account phase"
grep -Eq '^session[[:space:]]+required[[:space:]]+pam_systemd\.soSESSION_LAUNCHER="$TEMP/rootfs/usr/libexec/aureaos/aurea-live-session"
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
echo "AureaOS Fedora UEFI Live ISO boot-chain, initramfs and payload validation passed: $ISO"
 "$PAM_SESSION" || fail "AureaOS PAM session does not register with systemd-logind"
[[ -s "$TEMP/rootfs/usr/lib64/security/pam_permit.so" ]] || fail "Fedora PAM permit module is missing from the Live image"
[[ -s "$TEMP/rootfs/usr/lib64/security/pam_systemd.so" ]] || fail "Fedora systemd PAM module is missing from the Live image"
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
echo "AureaOS Fedora UEFI Live ISO boot-chain, initramfs and payload validation passed: $ISO"
