#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Validate the KIWI Fedora UEFI Live ISO boot chain and AureaOS payload.
set -Eeuo pipefail
usage() { echo "Usage: $0 ISO_PATH" >&2; exit 2; }
fail() { echo "AureaOS Live ISO validation: $*" >&2; exit 1; }
[[ $# == 1 ]] || usage
ISO="$(realpath -- "$1")"
[[ -s "$ISO" ]] || fail "ISO is missing or empty: $ISO"
for tool in xorriso unsquashfs mktemp grep find mdir lsinitrd stat sha256sum; do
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
grep -Fq 'root=live:CDLABEL=AUREAOS_ROMA_1_0' "$TEMP/grub.cfg" || fail "generated kernel command line does not target the AureaOS Live volume"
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

# Verify the ISO's public identity, not merely the filesystem payload.
PVD_INFO="$(xorriso -indev "$ISO" -pvd_info 2>&1)" || fail "cannot inspect ISO primary volume descriptor"
grep -Fq 'AUREAOS_ROMA_1_0' <<<"$PVD_INFO" || fail "ISO volume ID is not the AureaOS volume label"
grep -Fq 'AureaOS Project' <<<"$PVD_INFO" || fail "ISO publisher metadata is not AureaOS Project"
grep -Fq 'AureaOS Roma 1.0 Live' <<<"$PVD_INFO" || fail "ISO application metadata is not AureaOS Roma 1.0 Live"

# Validate the actual compressed root and the product payload.
xorriso -osirrox on -indev "$ISO" -extract /LiveOS/squashfs.img "$TEMP/squashfs.img" >/dev/null 2>&1 || fail "KIWI LiveOS/squashfs.img is missing"
[[ -s "$TEMP/squashfs.img" ]] || fail "LiveOS/squashfs.img is empty"
mkdir "$TEMP/rootfs"
unsquashfs -no-progress -no-xattrs -d "$TEMP/rootfs" "$TEMP/squashfs.img" \
    usr/lib/os-release usr/bin/aurea-desktop usr/bin/aurea-terminal \
    usr/bin/aurea-diagnose usr/libexec/aureaos/aurea-live-session \
    usr/bin/clamd usr/bin/freshclam usr/bin/aurea-shield-clamd-config \
    usr/lib/systemd/system/clamd@.service \
    usr/lib/systemd/system/clamav-freshclam.service \
    usr/share/aureaos/shield/clamd.conf.reference \
    usr/share/applications/org.aureaos.Terminal.desktop \
    usr/lib/systemd/system/aurea-desktop.service \
    etc/pam.d/aurea-desktop etc/os-release etc/systemd/system/multi-user.target.wants/aurea-desktop.service \
    etc/systemd/system/getty@tty1.service \
    etc/systemd/system/getty@tty2.service.d/override.conf \
    etc/systemd/system/getty.target.wants/getty@tty2.service \
    etc/systemd/system/default.target \
    etc/sudoers.d/aurea-recovery etc/passwd etc/group \
    usr/lib64/security/pam_permit.so usr/lib64/security/pam_systemd.so \
    etc/profile.d/aurea-recovery.sh \
    etc/plymouth/plymouthd.conf \
    usr/share/plymouth/themes/aureaos/aureaos.plymouth \
    usr/share/plymouth/themes/aureaos/aureaos.script \
    usr/share/icons/AureaOS-Light/index.theme \
    usr/share/icons/AureaOS-Light/cursors \
    usr/share/icons/AureaOS-Dark/index.theme \
    usr/share/icons/AureaOS-Dark/cursors \
    usr/share/icons/hicolor/scalable/apps/org.aureaos.Terminal.svg \
    usr/share/icons/hicolor/256x256/apps/org.aureaos.Terminal.png \
    usr/share/aureaos/human-interfaces/icons/applications/org.aureaos.Terminal/icon.toml \
    usr/share/aureaos/human-interfaces/icons/applications/org.aureaos.Terminal/light.svg \
    usr/share/aureaos/human-interfaces/icons/applications/org.aureaos.Terminal/dark.svg \
    usr/share/aureaos/human-interfaces/icons/generated/context-menu \
    usr/share/aureaos/human-interfaces/icons/generated/trash \
    usr/share/aureaos/human-interfaces/icons/generated/launcher \
    usr/share/aureaos/human-interfaces/symbols/generated/settings \
    usr/share/fonts/aureaos \
    usr/share/icons/AureaOS-Light \
    usr/share/icons/AureaOS-Dark \
    usr/share/aureaos/human-interfaces/flags \
    usr/share/aureaos/human-interfaces/icons/generated/context-menu \
    usr/share/aureaos/human-interfaces/icons/generated/trash \
    usr/share/aureaos/human-interfaces/icons/generated/applications \
    usr/share/aureaos/human-interfaces/symbols/generated/window-chrome \
    usr/share/aureaos/human-interfaces/symbols/generated/fluent-ui \
    usr/share/aureaos/human-interfaces/symbols/generated/launcher-power-actions \
    usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher \
    usr/share/aureaos/source-snapshot.txt \
    usr/share/aureaos/source-snapshot.sha256 \
    usr/share/aureaos/installed-applications.json \
    usr/src/aureaos >/dev/null || fail "cannot extract the complete AureaOS repository snapshot"
for size in 96 128 192 256; do
    launcher_asset="$TEMP/rootfs/usr/share/aureaos/human-interfaces/icons/generated/launcher/aureaos-launcher-symbol-$size.rgba"
    expected_bytes=$((size * size * 4))
    [[ -s "$launcher_asset" ]] || fail "AureaOS launcher mark asset is missing: $size"
    [[ "$(stat -c '%s' "$launcher_asset")" == "$expected_bytes" ]] || fail "AureaOS launcher mark asset has an invalid byte length: $size"
done

# Validate that the Live image carries a source snapshot of the exact repository,
# including workspace manifests, platform code, terminal code, tests and architecture docs.
# Validate every retained Fluent RGBA texture, not just two representative glyphs.
FLUENT_RUNTIME="$TEMP/rootfs/usr/share/aureaos/human-interfaces/symbols/generated/fluent-ui"
[[ -s "$FLUENT_RUNTIME/EXPORT-MANIFEST.txt" ]] || fail "Fluent symbol export manifest is missing"
FLUENT_ASSET_COUNT=0
while IFS= read -r -d '' asset; do
    filename="$(basename -- "$asset")"
    size="${filename%.rgba}"
    size="${size##*-}"
    case "$size" in 24|36|48|72) ;;
        *) fail "Fluent symbol has an unexpected raster size: $filename" ;;
    esac
    expected_bytes=$((size * size * 4))
    [[ -s "$asset" ]] || fail "Fluent symbol is empty: $filename"
    [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Fluent symbol has an invalid RGBA8 length: $filename"
    FLUENT_ASSET_COUNT=$((FLUENT_ASSET_COUNT + 1))
done < <(find "$FLUENT_RUNTIME" -maxdepth 1 -type f -name 'ic_fluent_*.rgba' -print0)
[[ "$FLUENT_ASSET_COUNT" -eq 1440 ]] || fail "expected 1,440 retained Fluent symbol textures (180 SVG variants × 2 themes × 4 sizes), found $FLUENT_ASSET_COUNT"

# Aurea Shield ships Fedora's ClamAV engine and its safe provisioning assets.
# Presence in the image is not equivalent to an enabled scanner: no daemon or
# updater is enabled by the Live-image build.
[[ -x "$TEMP/rootfs/usr/bin/clamd" ]] || fail "Fedora ClamD executable is missing from the Live image"
[[ -x "$TEMP/rootfs/usr/bin/freshclam" || -x "$TEMP/rootfs/usr/sbin/freshclam" ]] || fail "Fedora FreshClam executable is missing from the Live image"
[[ -s "$TEMP/rootfs/usr/lib/systemd/system/clamd@.service" ]] || fail "Fedora ClamD systemd template is missing from the Live image"
[[ -s "$TEMP/rootfs/usr/lib/systemd/system/clamav-freshclam.service" ]] || fail "Fedora FreshClam systemd unit is missing from the Live image"
[[ -x "$TEMP/rootfs/usr/bin/aurea-shield-clamd-config" ]] || fail "Aurea Shield ClamD provisioning command is missing from the Live image"
[[ -s "$TEMP/rootfs/usr/share/aureaos/shield/clamd.conf.reference" ]] || fail "Aurea Shield ClamD reference profile is missing from the installed image"
grep -Fxq 'StreamMaxLength 100M' "$TEMP/rootfs/usr/share/aureaos/shield/clamd.conf.reference" || fail "Aurea Shield ClamD reference profile is not aligned with the bounded INSTREAM client"
[[ ! -e "$TEMP/rootfs/etc/systemd/system/multi-user.target.wants/clamd@scan.service" ]] || fail "ClamD must not be enabled before Shield broker integration is complete"
[[ ! -e "$TEMP/rootfs/etc/systemd/system/multi-user.target.wants/clamav-freshclam.service" ]] || fail "FreshClam must remain independently managed and disabled in the Live image"

SOURCE_ROOT="$TEMP/rootfs/usr/src/aureaos"
[[ ! -e "$TEMP/rootfs/var/lib/aureaos-build-source" ]] || fail "disposable AureaOS build source tree leaked into the final image"
[[ -s "$TEMP/rootfs/usr/share/aureaos/source-snapshot.txt" ]] || fail "AureaOS source snapshot manifest is missing"
[[ -s "$SOURCE_ROOT/Cargo.toml" && -s "$SOURCE_ROOT/Cargo.lock" ]] || fail "AureaOS workspace source snapshot is incomplete"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-security/Cargo.toml" ]] || fail "Aurea Shield source is missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Terminal/aurea-terminal-runtime/Cargo.toml" ]] || fail "Aurea Terminal source is missing from the Live image"
[[ -d "$SOURCE_ROOT/docs/architecture" ]] || fail "AureaOS architecture documentation is missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-security/tests/unit/clamd_client.rs" ]] || fail "Aurea Shield external test suite is missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-security/src/clamd/client.rs" ]] || fail "Aurea Shield ClamD adapter source is missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-security/src/clamd/coordinator.rs" ]] || fail "Aurea Shield scan coordinator source is missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-security/src/ipc/server.rs" ]] || fail "Aurea Shield IPC server source is missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-security/src/ipc/broker.rs" ]] || fail "Aurea Shield trusted broker source is missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-security/src/shield/systemd.rs" ]] || fail "Aurea Shield systemd adapter source is missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-security/tests/unit/clamd_coordinator.rs" ]] || fail "Aurea Shield coordinator tests are missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-security/tests/unit/shield_ipc_integration.rs" ]] || fail "Aurea Shield IPC integration tests are missing from the Live image"
[[ -s "$SOURCE_ROOT/tools/security/configure-fedora-clamd.sh" ]] || fail "Aurea Shield Fedora ClamD provisioning tool is missing from the Live image"
[[ -s "$SOURCE_ROOT/packaging/aurea-shield-clamav/clamd.conf" ]] || fail "Aurea Shield ClamD reference profile is missing from the Live image"
[[ -s "$SOURCE_ROOT/Aurea-Platform/aurea-compositor/tests/unit/drm_modeset.rs" ]] || fail "AureaOS compositor external test suite is missing from the Live image"
[[ -s "$TEMP/rootfs/usr/share/aureaos/source-snapshot.sha256" ]] || fail "complete repository checksum manifest is missing from the Live image"
[[ -s "$TEMP/rootfs/usr/share/aureaos/installed-applications.json" ]] || fail "trusted native application identity manifest is missing from the Live image"
python3 - "$TEMP/rootfs/usr/share/aureaos/installed-applications.json" "$TEMP/rootfs/usr/bin/aurea-terminal" <<'PY'
import hashlib
import json
import sys
from pathlib import Path

manifest_path, terminal_path = map(Path, sys.argv[1:])
document = json.loads(manifest_path.read_text(encoding="utf-8"))
if document.get("schema_version") != 1 or not isinstance(document.get("applications"), list):
    raise SystemExit("native application identity manifest has an unsupported schema")
matches = [
    item for item in document["applications"]
    if item.get("application_id") == "org.aureaos.Terminal"
    and item.get("executable") == "/usr/bin/aurea-terminal"
]
if len(matches) != 1:
    raise SystemExit("Aurea Terminal must have exactly one trusted image identity record")
digest = hashlib.sha256(terminal_path.read_bytes()).hexdigest()
if matches[0].get("sha256") != digest:
    raise SystemExit("Aurea Terminal executable does not match its trusted image identity record")
if set(matches[0].get("capabilities", [])) != {"clipboard-read", "clipboard-write"}:
    raise SystemExit("Aurea Terminal image identity does not declare the Clipboard capabilities")
PY
(
    cd "$SOURCE_ROOT"
    sha256sum --quiet --check "$TEMP/rootfs/usr/share/aureaos/source-snapshot.sha256"
) || fail "one or more files from the exact Git repository snapshot are missing or modified in the Live image"

# Validate the actual installed font payloads, not just the repository sources.
FONT_ROOT="$TEMP/rootfs/usr/share/fonts/aureaos"
for font in \
    noto-sans/NotoSans-Variable.ttf \
    noto-sans/NotoSans-Italic-Variable.ttf \
    noto-color-emoji/NotoColorEmoji.ttf \
    noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf \
    noto-sans-math/NotoSansMath-Regular.ttf \
    source-code-pro/SourceCodePro-Regular.ttf \
    source-code-pro/SourceCodePro-Bold.ttf; do
    [[ -s "$FONT_ROOT/$font" ]] || fail "AureaOS font is missing from the Live image: $font"
done

# Verify the standard Freedesktop hicolor application icon fallback.
HICOLOR_ROOT="$TEMP/rootfs/usr/share/icons/hicolor"
[[ -s "$HICOLOR_ROOT/scalable/apps/org.aureaos.Terminal.svg" ]] || fail "Aurea Terminal scalable hicolor icon is missing"
[[ -s "$HICOLOR_ROOT/256x256/apps/org.aureaos.Terminal.png" ]] || fail "Aurea Terminal 256 px hicolor PNG fallback is missing"
python3 - "$HICOLOR_ROOT/256x256/apps/org.aureaos.Terminal.png" <<'PY'
import struct
import sys
from pathlib import Path

data = Path(sys.argv[1]).read_bytes()
if len(data) < 24 or data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR":
    raise SystemExit("Aurea Terminal hicolor PNG fallback is not a valid PNG")
if struct.unpack(">II", data[16:24]) != (256, 256):
    raise SystemExit("Aurea Terminal hicolor PNG fallback has invalid dimensions")
PY

# Verify that Human Interfaces receives the normalized AAIB application bundle,
# including both approved appearance variants, independently of hicolor fallback.
AAIB_TERMINAL_ROOT="$TEMP/rootfs/usr/share/aureaos/human-interfaces/icons/applications/org.aureaos.Terminal"
for asset in icon.toml light.svg dark.svg; do
    [[ -s "$AAIB_TERMINAL_ROOT/$asset" ]] || fail "Aurea Terminal AAIB asset is missing: $asset"
done
grep -Fq 'format = "aurea-icon"' "$AAIB_TERMINAL_ROOT/icon.toml" || fail "Aurea Terminal AAIB format marker is invalid"
grep -Fq 'desktop_id = "org.aureaos.Terminal"' "$AAIB_TERMINAL_ROOT/icon.toml" || fail "Aurea Terminal AAIB Desktop Entry ID is invalid"
grep -Fq 'light = "light.svg"' "$AAIB_TERMINAL_ROOT/icon.toml" || fail "Aurea Terminal AAIB Light variant is not normalized"
grep -Fq 'dark = "dark.svg"' "$AAIB_TERMINAL_ROOT/icon.toml" || fail "Aurea Terminal AAIB Dark variant is not normalized"
for variant in light.svg dark.svg; do
    grep -Fq '<svg' "$AAIB_TERMINAL_ROOT/$variant" || fail "Aurea Terminal AAIB variant is not an SVG document: $variant"
done

# Verify all cursor theme indexes and representative native Xcursor roles.
for theme in AureaOS-Light AureaOS-Dark; do
    cursor_root="$TEMP/rootfs/usr/share/icons/$theme"
    [[ -s "$cursor_root/index.theme" ]] || fail "AureaOS cursor theme index is missing: $theme"
    for cursor in default left_ptr pointer text crosshair grab grabbing move ew-resize ns-resize; do
        [[ -s "$cursor_root/cursors/$cursor" ]] || fail "AureaOS cursor role is missing: $theme/$cursor"
    done
done

# Verify offline locale flags and the principal generated application/system artwork.
for locale in it us gb de fr es pt; do
    flag="$TEMP/rootfs/usr/share/aureaos/human-interfaces/flags/$locale-48.rgba"
    [[ -s "$flag" ]] || fail "AureaOS offline locale flag is missing: $locale"
    [[ "$(stat -c '%s' "$flag")" == 6912 ]] || fail "AureaOS locale flag has an invalid RGBA8 length: $locale"
done
for theme in light dark; do
    context="$TEMP/rootfs/usr/share/aureaos/human-interfaces/icons/generated/context-menu/context-menu-$theme-256.rgba"
    [[ -s "$context" && "$(stat -c '%s' "$context")" == 262144 ]] || fail "AureaOS context-menu artwork is missing or invalid: $theme"
    for state in empty half full; do
        for size in 64 96 128 192; do
            trash="$TEMP/rootfs/usr/share/aureaos/human-interfaces/icons/generated/trash/trash-$theme-$state-$size.rgba"
            [[ -s "$trash" ]] || fail "AureaOS Trash artwork is missing: $theme/$state/$size"
            [[ "$(stat -c '%s' "$trash")" == "$((size * size * 4))" ]] || fail "AureaOS Trash artwork has an invalid RGBA8 length: $theme/$state/$size"
        done
    done
    for size in 64 96 128 192; do
        terminal="$TEMP/rootfs/usr/share/aureaos/human-interfaces/icons/generated/applications/aurea-terminal-symbol-$theme-$size.rgba"
        [[ -s "$terminal" ]] || fail "Aurea Terminal artwork is missing: $theme/$size"
        [[ "$(stat -c '%s' "$terminal")" == "$((size * size * 4))" ]] || fail "Aurea Terminal artwork has an invalid RGBA8 length: $theme/$size"
    done
done

# Verify every exported window-caption control is present for both themes.
WINDOW_CHROME_ROOT="$TEMP/rootfs/usr/share/aureaos/human-interfaces/symbols/generated/window-chrome"
for symbol in minimize maximize restore close; do
    for theme in light dark; do
        asset="$WINDOW_CHROME_ROOT/$symbol-$theme-24.rgba"
        [[ -s "$asset" ]] || fail "Fluent window-caption asset is missing: $symbol/$theme"
        [[ "$(stat -c '%s' "$asset")" == 2304 ]] || fail "Fluent window-caption asset has an invalid RGBA8 length: $symbol/$theme"
    done
done

# The compositor preloads semantic Fluent symbols for context menus and
# desktop commands. Ensure the Fedora image includes the complete generated set.
FLUENT_ROOT="$TEMP/rootfs/usr/share/aureaos/human-interfaces/symbols/generated/fluent-ui"
[[ -d "$FLUENT_ROOT" ]] || fail "generated Fluent runtime symbol directory is missing"
FLUENT_ASSET_COUNT="$(find "$FLUENT_ROOT" -maxdepth 1 -type f -name '*.rgba' | wc -l)"
[[ "$FLUENT_ASSET_COUNT" -gt 0 ]] || fail "no generated Fluent runtime symbols are installed"
for required in ic_fluent_document_add_24_regular-light-24.rgba ic_fluent_folder_open_24_regular-light-24.rgba; do
    [[ -s "$FLUENT_ROOT/$required" ]] || fail "required Fluent desktop symbol is missing: $required"
    [[ "$(stat -c '%s' "$FLUENT_ROOT/$required")" == 2304 ]] || fail "required Fluent desktop symbol has an invalid RGBA8 length: $required"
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
[[ -x "$TEMP/rootfs/usr/bin/aurea-diagnose" ]] || fail "AureaOS diagnostic collector is missing"
[[ -x "$TEMP/rootfs/usr/bin/aurea-terminal" ]] || fail "Aurea Terminal Wayland executable is missing"
TERMINAL_DESKTOP="$TEMP/rootfs/usr/share/applications/org.aureaos.Terminal.desktop"
[[ -s "$TERMINAL_DESKTOP" ]] || fail "Aurea Terminal desktop entry is missing"
grep -Fxq 'Exec=/usr/bin/aurea-terminal' "$TERMINAL_DESKTOP" || fail "Aurea Terminal desktop entry does not launch the installed executable"
grep -Fxq 'Icon=org.aureaos.Terminal' "$TERMINAL_DESKTOP" || fail "Aurea Terminal desktop entry does not use its canonical icon identity"
grep -Fxq 'StartupWMClass=org.aureaos.Terminal' "$TERMINAL_DESKTOP" || fail "Aurea Terminal desktop entry does not match the Wayland application id"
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
for x_server in usr/bin/Xwayland usr/bin/Xorg usr/bin/X; do
    [[ ! -e "$TEMP/rootfs/$x_server" ]] || fail "Wayland-only image must not ship an X server: $x_server"
done
FLATPAK_OVERRIDE="$TEMP/rootfs/var/lib/flatpak/overrides/global"
[[ -s "$FLATPAK_OVERRIDE" ]] || fail "Flatpak Wayland-only override is missing"
grep -Eq '^sockets=.*!x11' "$FLATPAK_OVERRIDE" || fail "Flatpak override does not remove the x11 socket"
grep -Eq '^sockets=.*!fallback-x11' "$FLATPAK_OVERRIDE" || fail "Flatpak override does not remove the fallback-x11 socket"
PAM_SESSION="$TEMP/rootfs/etc/pam.d/aurea-desktop"
[[ -s "$PAM_SESSION" ]] || fail "AureaOS PAM session definition is missing"
grep -Eq '^auth[[:space:]]+required[[:space:]]+pam_permit\.so$' "$PAM_SESSION" || fail "AureaOS PAM service does not permit the non-interactive systemd authentication phase"
grep -Eq '^account[[:space:]]+required[[:space:]]+pam_permit\.so$' "$PAM_SESSION" || fail "AureaOS PAM service does not permit the non-interactive systemd account phase"
grep -Eq '^session[[:space:]]+required[[:space:]]+pam_systemd\.so$' "$PAM_SESSION" || fail "AureaOS PAM session does not register with systemd-logind"
[[ -s "$TEMP/rootfs/usr/lib64/security/pam_permit.so" ]] || fail "Fedora PAM permit module is missing from the Live image"
[[ -s "$TEMP/rootfs/usr/lib64/security/pam_systemd.so" ]] || fail "Fedora systemd PAM module is missing from the Live image"
SESSION_LAUNCHER="$TEMP/rootfs/usr/libexec/aureaos/aurea-live-session"
grep -Fq '/usr/bin/aurea-desktop' "$SESSION_LAUNCHER" || fail "Live session launcher does not start the native desktop binary"
grep -Fq 'has_drm_card' "$SESSION_LAUNCHER" || fail "Live session launcher does not wait for a DRM device before starting the compositor"
grep -Fq "while [ \"\$waited\" -lt 80 ]; do" "$SESSION_LAUNCHER" || fail "Live session launcher does not allow the bounded 20-second DRM startup window"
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
grep -Fxq 'aureaos' "$TEMP/rootfs/etc/hostname" || fail "AureaOS host name is missing"
grep -Fq 'AureaOS' "$TEMP/rootfs/etc/profile.d/aurea-prompt.sh" || fail "AureaOS shell prompt is missing"
echo "AureaOS Fedora UEFI Live ISO boot-chain, initramfs and payload validation passed: $ISO"
