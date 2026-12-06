#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -Eeuo pipefail

# Report the exact failing command in KIWI's captured config.sh output.
# This keeps failures actionable even when the image builder truncates logs.
report_config_error() {
    local status=$?
    local line="${BASH_LINENO[0]:-${LINENO}}"
    printf 'AureaOS config.sh: command failed (exit %s) at line %s: %s\n' \
        "$status" "$line" "$BASH_COMMAND" >&2
    exit "$status"
}
trap report_config_error ERR

# shellcheck disable=SC1091
[[ ! -f /.kconfig ]] || . /.kconfig

SOURCE=/usr/src/aureaos
SYSTEMD_SOURCE="$SOURCE/tools/iso/systemd/aurea-desktop.service"
PAM_SOURCE="$SOURCE/tools/iso/pam/aurea-desktop"
SESSION_SOURCE="$SOURCE/tools/iso/scripts/aurea-live-session"

fail() {
    echo "AureaOS Fedora image configuration: $*" >&2
    exit 1
}

[[ -s "$SOURCE/Cargo.toml" && -s "$SOURCE/Cargo.lock" ]] || fail "repository source snapshot is missing"
# Fedora's derivative/remix guidance requires replacing branded release and logo
# packages in independently branded downstream images.
rpm -q generic-release >/dev/null 2>&1 || fail "Fedora generic-release replacement package is missing"
rpm -q generic-logos >/dev/null 2>&1 || fail "Fedora generic-logos replacement package is missing"
for branded_package in fedora-release fedora-logos fedora-release-notes; do
    if rpm -q "$branded_package" >/dev/null 2>&1; then
        fail "Fedora-branded package must not be shipped in AureaOS: $branded_package"
    fi
done

# Require Fedora's full in-tree kernel module package and the firmware subpackages
# split out of linux-firmware. Do not select or install a driver for one specific
# machine: kernel/udev bind the appropriate in-tree driver at boot.
for hardware_package in \
    kernel-modules \
    amd-gpu-firmware \
    intel-gpu-firmware \
    nvidia-gpu-firmware \
    amd-ucode-firmware \
    atheros-firmware \
    brcmfmac-firmware \
    cirrus-audio-firmware \
    intel-audio-firmware \
    iwlbluetooth-firmware \
    iwlegacy-firmware \
    iwlwifi-dvm-firmware \
    iwlwifi-mld-firmware \
    iwlwifi-mvm-firmware \
    libertas-firmware \
    mediatek-firmware \
    mt7xxx-firmware \
    nxpwireless-firmware \
    qcom-firmware \
    realtek-firmware \
    tiwilink-firmware; do
    rpm -q "$hardware_package" >/dev/null 2>&1 || fail "universal hardware support package is missing: $hardware_package"
done

# Verify that each selected firmware split actually contributes firmware files
# to the target root; package presence alone is not sufficient for a Live image.
for hardware_package in \
    amd-gpu-firmware intel-gpu-firmware nvidia-gpu-firmware \
    amd-ucode-firmware atheros-firmware brcmfmac-firmware cirrus-audio-firmware \
    intel-audio-firmware iwlbluetooth-firmware iwlegacy-firmware \
    iwlwifi-dvm-firmware iwlwifi-mld-firmware iwlwifi-mvm-firmware \
    libertas-firmware mediatek-firmware mt7xxx-firmware nxpwireless-firmware \
    qcom-firmware realtek-firmware tiwilink-firmware; do
    firmware_paths="$(rpm -ql "$hardware_package" | grep '^/usr/lib/firmware/' || true)"
    [[ -n "$firmware_paths" ]] || fail "Fedora firmware package contains no firmware payload: $hardware_package"
    while IFS= read -r firmware_path; do
        [[ -e "$firmware_path" || -L "$firmware_path" ]] || fail "Fedora firmware payload is missing: $hardware_package: $firmware_path"
    done <<< "$firmware_paths"
done

# Fail early if the Fedora target root does not contain the complete native
# DRM/GBM/EGL/GLES runtime. These are runtime libraries and drivers, not an X11
# desktop stack; libX11 may remain as a transitive Mesa EGL library dependency.
for graphics_package in libdrm mesa-libgbm mesa-libEGL libglvnd-egl libglvnd-gles mesa-dri-drivers; do
    rpm -q "$graphics_package" >/dev/null 2>&1 || fail "required Fedora graphics runtime package is missing: $graphics_package"
done
for graphics_soname in libEGL.so.1 libGLESv2.so.2 libgbm.so.1 libdrm.so.2; do
    ldconfig -p | grep -Fq "$graphics_soname" || fail "required graphics runtime library is not registered: $graphics_soname"
done

# Use Fedora's official repositories only. AureaOS owns the integration
# layer; it does not add third-party package repositories or install external
# end-user applications.
dnf5 makecache --refresh

# AureaOS owns and ships its complete selected typography stack. Fedora only
# supplies the fontconfig/FreeType infrastructure used to load these assets.
FONT_SOURCE="$SOURCE/aurea-human-interfaces/fonts/source"
FONT_TARGET=/usr/share/fonts/aureaos
FONT_LICENSE_TARGET=/usr/share/licenses/aureaos-fonts
for font_file in \
    "$FONT_SOURCE/google-fonts/noto-sans/NotoSans-Variable.ttf" \
    "$FONT_SOURCE/google-fonts/noto-sans/NotoSans-Italic-Variable.ttf" \
    "$FONT_SOURCE/google-fonts/noto-color-emoji/NotoColorEmoji.ttf" \
    "$FONT_SOURCE/google-fonts/noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf" \
    "$FONT_SOURCE/google-fonts/noto-sans-math/NotoSansMath-Regular.ttf" \
    "$FONT_SOURCE/adobe/source-code-pro/SourceCodePro-Regular.ttf" \
    "$FONT_SOURCE/adobe/source-code-pro/SourceCodePro-Bold.ttf"; do
    [[ -s "$font_file" ]] || fail "AureaOS-managed font source is missing: $font_file"
done
install -d -m 0755 \
    "$FONT_TARGET/noto-sans" \
    "$FONT_TARGET/noto-color-emoji" \
    "$FONT_TARGET/noto-sans-symbols-2" \
    "$FONT_TARGET/noto-sans-math" \
    "$FONT_TARGET/source-code-pro" \
    "$FONT_LICENSE_TARGET/noto-sans" \
    "$FONT_LICENSE_TARGET/noto-color-emoji" \
    "$FONT_LICENSE_TARGET/noto-sans-symbols-2" \
    "$FONT_LICENSE_TARGET/noto-sans-math" \
    "$FONT_LICENSE_TARGET/source-code-pro"
install -m 0644 "$FONT_SOURCE/google-fonts/noto-sans/NotoSans-Variable.ttf" "$FONT_TARGET/noto-sans/"
install -m 0644 "$FONT_SOURCE/google-fonts/noto-sans/NotoSans-Italic-Variable.ttf" "$FONT_TARGET/noto-sans/"
install -m 0644 "$FONT_SOURCE/google-fonts/noto-color-emoji/NotoColorEmoji.ttf" "$FONT_TARGET/noto-color-emoji/"
install -m 0644 "$FONT_SOURCE/google-fonts/noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf" "$FONT_TARGET/noto-sans-symbols-2/"
install -m 0644 "$FONT_SOURCE/google-fonts/noto-sans-math/NotoSansMath-Regular.ttf" "$FONT_TARGET/noto-sans-math/"
install -m 0644 "$FONT_SOURCE/adobe/source-code-pro/SourceCodePro-Regular.ttf" "$FONT_TARGET/source-code-pro/"
install -m 0644 "$FONT_SOURCE/adobe/source-code-pro/SourceCodePro-Bold.ttf" "$FONT_TARGET/source-code-pro/"
install -m 0644 "$FONT_SOURCE/google-fonts/noto-sans/OFL.txt" "$FONT_LICENSE_TARGET/noto-sans/"
install -m 0644 "$FONT_SOURCE/google-fonts/noto-color-emoji/LICENSE" "$FONT_LICENSE_TARGET/noto-color-emoji/"
install -m 0644 "$FONT_SOURCE/google-fonts/noto-sans-symbols-2/OFL.txt" "$FONT_LICENSE_TARGET/noto-sans-symbols-2/"
install -m 0644 "$FONT_SOURCE/google-fonts/noto-sans-math/OFL.txt" "$FONT_LICENSE_TARGET/noto-sans-math/"
install -m 0644 "$FONT_SOURCE/adobe/source-code-pro/LICENSE.md" "$FONT_LICENSE_TARGET/source-code-pro/"
cat > /etc/fonts/conf.d/60-aureaos-typography.conf <<'AUREAOS_FONTCONFIG'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>/usr/share/fonts/aureaos</dir>
  <alias>
    <family>sans-serif</family>
    <prefer><family>Noto Sans</family></prefer>
  </alias>
  <alias>
    <family>monospace</family>
    <prefer><family>Source Code Pro</family></prefer>
  </alias>
  <alias>
    <family>emoji</family>
    <prefer><family>Noto Color Emoji</family></prefer>
  </alias>
  <alias>
    <family>symbols</family>
    <prefer><family>Noto Sans Symbols 2</family></prefer>
  </alias>
  <alias>
    <family>math</family>
    <prefer><family>Noto Sans Math</family></prefer>
  </alias>
</fontconfig>
AUREAOS_FONTCONFIG
fc-cache --force --really-force "$FONT_TARGET"

# Verify the installed font files directly. fc-match may legitimately choose
# another file with the same family (for example a distro-provided Noto font),
# so checking its resolved file path is not a valid test of our installed
# assets. fc-query inspects the exact files shipped by AureaOS instead.
for font_spec in \
    "Noto Sans:$FONT_TARGET/noto-sans/NotoSans-Variable.ttf" \
    "Noto Sans:$FONT_TARGET/noto-sans/NotoSans-Italic-Variable.ttf" \
    "Noto Color Emoji:$FONT_TARGET/noto-color-emoji/NotoColorEmoji.ttf" \
    "Noto Sans Symbols 2:$FONT_TARGET/noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf" \
    "Noto Sans Math:$FONT_TARGET/noto-sans-math/NotoSansMath-Regular.ttf" \
    "Source Code Pro:$FONT_TARGET/source-code-pro/SourceCodePro-Regular.ttf" \
    "Source Code Pro:$FONT_TARGET/source-code-pro/SourceCodePro-Bold.ttf"; do
    expected_family="${font_spec%%:*}"
    font_file="${font_spec#*:}"
    [[ -s "$font_file" ]] || fail "AureaOS font file is missing: $font_file"
    fc-query --format='%{family}' "$font_file" | grep -Fq "$expected_family" || fail "AureaOS font metadata is invalid: $font_file"
done

# Check that the generic aliases resolve to the intended family, without
# requiring Fontconfig to choose one particular duplicate font file.
for generic_spec in \
    "sans-serif:Noto Sans" \
    "monospace:Source Code Pro" \
    "emoji:Noto Color Emoji" \
    "symbols:Noto Sans Symbols 2" \
    "math:Noto Sans Math"; do
    generic_family="${generic_spec%%:*}"
    expected_family="${generic_spec#*:}"
    fc-match --format='%{family}' "$generic_family" | grep -Fq "$expected_family" || fail "AureaOS generic font fallback failed for $generic_family (expected $expected_family)"
done

# Install the restrained AureaOS Plymouth splash using the canonical Human Interfaces mark.
# The emblem is reused unchanged; only the AureaOS wordmark is rendered from the
# project's bundled Noto Sans font. No Fedora logo or decorative artwork is used.
for boot_package in plymouth plymouth-plugin-script plymouth-scripts; do
    rpm -q "$boot_package" >/dev/null 2>&1 || fail "required graphical boot package is missing: $boot_package"
done
PLYMOUTH_THEME_DIR=/usr/share/plymouth/themes/aureaos
PLYMOUTH_BRAND_SOURCE="$SOURCE/aurea-human-interfaces/icons/source/system/aureaos-symbol.svg"
PLYMOUTH_FONT_SOURCE="$FONT_SOURCE/google-fonts/noto-sans/NotoSans-Variable.ttf"
[[ -s "$PLYMOUTH_BRAND_SOURCE" ]] || fail "canonical AureaOS Human Interfaces symbol is missing"
[[ -s "$PLYMOUTH_FONT_SOURCE" ]] || fail "AureaOS Noto Sans font is missing"
install -d -m 0755 "$PLYMOUTH_THEME_DIR" /etc/dracut.conf.d /etc/plymouth
install -m 0644 "$PLYMOUTH_BRAND_SOURCE" "$PLYMOUTH_THEME_DIR/aureaos-symbol.svg"
# Render the original transparent emblem and a simple wordmark into Plymouth-ready PNGs.
rsvg-convert --width=280 --height=187 \
    --output="$PLYMOUTH_THEME_DIR/aureaos-mark.png" "$PLYMOUTH_BRAND_SOURCE"
cat > "$PLYMOUTH_THEME_DIR/aureaos-wordmark.svg" <<'AUREAOS_WORDMARK'
<svg xmlns="http://www.w3.org/2000/svg" width="520" height="100" viewBox="0 0 520 100">
  <text x="260" y="72" text-anchor="middle"
        font-family="Noto Sans" font-size="66" font-weight="500"
        letter-spacing="0.5" fill="#F5F6F8">AureaOS</text>
</svg>
AUREAOS_WORDMARK
rsvg-convert --output="$PLYMOUTH_THEME_DIR/aureaos-wordmark.png" \
    "$PLYMOUTH_THEME_DIR/aureaos-wordmark.svg"
[[ -s "$PLYMOUTH_THEME_DIR/aureaos-mark.png" && -s "$PLYMOUTH_THEME_DIR/aureaos-wordmark.png" ]] || fail "AureaOS Plymouth artwork could not be rendered"
cat > "$PLYMOUTH_THEME_DIR/aureaos.plymouth" <<'AUREAOS_PLYMOUTH'
[Plymouth Theme]
Name=AureaOS
Description=AureaOS graphical boot
ModuleName=script

[script]
ImageDir=/usr/share/plymouth/themes/aureaos
ScriptFile=/usr/share/plymouth/themes/aureaos/aureaos.script
AUREAOS_PLYMOUTH
cat > "$PLYMOUTH_THEME_DIR/aureaos.script" <<'AUREAOS_PLYMOUTH_SCRIPT'
# Minimal AureaOS boot identity: original mark, Noto Sans wordmark, quiet background.
Window.SetBackgroundTopColor(0.035, 0.047, 0.071);
Window.SetBackgroundBottomColor(0.035, 0.047, 0.071);

screen_width = Window.GetWidth();
screen_height = Window.GetHeight();
center_x = screen_width / 2;
center_y = screen_height / 2;

mark_image = Image("aureaos-mark.png");
mark_sprite = Sprite(mark_image);
mark_sprite.SetPosition(
    center_x - mark_image.GetWidth() / 2,
    center_y - 169,
    10
);

wordmark_image = Image("aureaos-wordmark.png");
wordmark_sprite = Sprite(wordmark_image);
wordmark_sprite.SetPosition(
    center_x - wordmark_image.GetWidth() / 2,
    center_y + 32,
    10
);

# Small, understated progress indicator in the style of familiar Linux boots.
dot_image = Image.Text("•", 0.72, 0.75, 0.80);
dot_one = Sprite(dot_image);
dot_two = Sprite(dot_image);
dot_three = Sprite(dot_image);
dot_y = center_y + 150;
dot_one.SetPosition(center_x - 17, dot_y, 10);
dot_two.SetPosition(center_x - 3, dot_y, 10);
dot_three.SetPosition(center_x + 11, dot_y, 10);
phase = 0;
fun refresh_callback()
{
    phase += 0.12;
    dot_one.SetOpacity((Math.Cos(phase) + 1) / 2);
    dot_two.SetOpacity((Math.Cos(phase - 2.094) + 1) / 2);
    dot_three.SetOpacity((Math.Cos(phase - 4.188) + 1) / 2);
}
Plymouth.SetRefreshFunction(refresh_callback);
AUREAOS_PLYMOUTH_SCRIPT
cat > /etc/dracut.conf.d/20-aureaos-plymouth.conf <<'AUREAOS_DRACUT_PLYMOUTH'
# Carry the Plymouth renderer, theme definition, and exact AureaOS artwork into initramfs.
add_dracutmodules+=" plymouth "
install_items+=" /usr/share/plymouth/themes/aureaos/aureaos.plymouth /usr/share/plymouth/themes/aureaos/aureaos.script /usr/share/plymouth/themes/aureaos/aureaos-mark.png /usr/share/plymouth/themes/aureaos/aureaos-wordmark.png /usr/lib64/plymouth/script.so "
AUREAOS_DRACUT_PLYMOUTH
plymouth-set-default-theme aureaos
# Plymouth resolves its selected theme from the daemon configuration. Do not
# assume that Fedora exposes the alternatives-managed theme through a direct
# /usr/share/plymouth/themes/default.plymouth symlink.
cat > /etc/plymouth/plymouthd.conf <<'AUREAOS_PLYMOUTHD'
[Daemon]
Theme=aureaos
ShowDelay=0
AUREAOS_PLYMOUTHD
grep -Eq '^[[:space:]]*Theme=aureaos[[:space:]]*

# Fedora-provided GStreamer media and archive packages.
dnf5 install -y \
    gstreamer1-plugins-base \
    gstreamer1-plugins-good \
    gstreamer1-plugins-ugly-free \
    7zip \
    unar \
    libarchive \
    zip \
    unzip

for runtime_package in gstreamer1-plugins-base gstreamer1-plugins-good gstreamer1-plugins-ugly-free 7zip unar libarchive zip unzip; do
    rpm -q "$runtime_package" >/dev/null 2>&1 || fail "required Fedora media/archive package is missing: $runtime_package"
done

# Flatpak remains available as Fedora-supplied infrastructure, but no
# third-party remotes or external application catalogs are configured in the
# current first-party-only AureaOS image.
[[ -s "$SYSTEMD_SOURCE" && -s "$PAM_SOURCE" && -s "$SESSION_SOURCE" ]] || fail "desktop session integration files are missing"
[[ -s /usr/lib64/security/pam_systemd.so ]] || fail "Fedora systemd-pam module is missing"

export CARGO_HOME=/var/cache/aureaos-cargo
export CARGO_NET_RETRY=3
export CARGO_HTTP_TIMEOUT=120
export CARGO_BUILD_JOBS=1
export CARGO_INCREMENTAL=0
export PATH="/usr/bin:/bin"

cd "$SOURCE"
# The default desktop background is embedded at compile time. Validate the
# exact source asset here so a broken source snapshot fails before Cargo builds
# a binary that could only show the fallback desktop color.
WALLPAPER_SOURCE="$SOURCE/aurea-human-interfaces/resources/wallpapers/aureaos-blue-flow.jpg"
[[ -s "$WALLPAPER_SOURCE" ]] || fail "embedded default wallpaper is missing: $WALLPAPER_SOURCE"
WALLPAPER_SIGNATURE="$(od -An -tx1 -N3 "$WALLPAPER_SOURCE" | tr -d '[:space:]')"
[[ "$WALLPAPER_SIGNATURE" == "ffd8ff" ]] || fail "embedded default wallpaper is not a valid JPEG stream"

rustc --version
cargo --version

cargo build \
    --manifest-path "$SOURCE/Cargo.toml" \
    --release --locked \
    --features heif \
    --package aurea-desktop \
    --bin aurea-desktop

install -D -m 0755 "$SOURCE/target/release/aurea-desktop" /usr/bin/aurea-desktop
install -D -m 0644 "$SYSTEMD_SOURCE" /usr/lib/systemd/system/aurea-desktop.service
install -D -m 0644 "$PAM_SOURCE" /etc/pam.d/aurea-desktop
install -D -m 0755 "$SESSION_SOURCE" /usr/libexec/aureaos/aurea-live-session

# Provide an independent, passwordless local recovery console on tty2.
# The account is separate from the graphical user to avoid sharing its
# session state. This is a physical-console-only convenience for the Live ISO.
if ! id aurea-recovery >/dev/null 2>&1; then
    useradd --create-home --shell /bin/bash --groups wheel aurea-recovery
fi
usermod --append --groups wheel aurea-recovery
passwd --lock aurea-recovery >/dev/null
install -d -m 0755 /etc/systemd/system/getty@tty2.service.d
cat > /etc/systemd/system/getty@tty2.service.d/override.conf <<'GETTY_TTY2'
[Service]
ExecStart=
ExecStart=-/sbin/agetty --autologin aurea-recovery --noclear %I $TERM
GETTY_TTY2
install -d -m 0750 /etc/sudoers.d
cat > /etc/sudoers.d/aurea-recovery <<'SUDOERS'
# Live-image local recovery account; physical console access is required.
aurea-recovery ALL=(ALL) NOPASSWD: ALL
SUDOERS
chmod 0440 /etc/sudoers.d/aurea-recovery
visudo -cf /etc/sudoers.d/aurea-recovery >/dev/null || fail "recovery sudoers policy is invalid"

install -D -m 0755 "$SOURCE/tools/iso/scripts/aurea-diagnose" /usr/bin/aurea-diagnose

install -d -m 0755 /etc/profile.d
cat > /etc/profile.d/aurea-recovery.sh <<'RECOVERY_PROFILE'
if [[ -n "${BASH_VERSION:-}" && "$-" == *i* ]]; then
    printf '\nAureaOS recovery console (tty2)\n'
    printf 'Run: sudo aurea-diagnose\n'
    printf 'Report directory: /var/log/aureaos/diagnostics/\n'
    printf 'Useful commands: systemctl --failed ; journalctl -b -p warning..alert\n\n'
fi
RECOVERY_PROFILE
chmod 0644 /etc/profile.d/aurea-recovery.sh

# Generate the approved native cursor themes and the exact context-menu
# artwork consumed by the current compositor. Xcursor generation is a
# build-time operation only; no X server or X11 session is installed.
bash "$SOURCE/tools/assets/render-context-menu.sh"
CURSOR_SOURCE="$SOURCE/aurea-human-interfaces/cursors"
python3 "$SOURCE/tools/assets/build_cursor_theme.py" \
    --cursor-dir "$CURSOR_SOURCE" \
    --output "$CURSOR_SOURCE/generated/AureaOS-Light"
python3 "$SOURCE/tools/assets/build_cursor_theme.py" \
    --cursor-dir "$CURSOR_SOURCE" \
    --manifest "$CURSOR_SOURCE/manifest-dark.toml" \
    --output "$CURSOR_SOURCE/generated/AureaOS-Dark"

install -d -m 0755 /usr/share/icons
cp -a "$CURSOR_SOURCE/generated/AureaOS-Light" /usr/share/icons/
cp -a "$CURSOR_SOURCE/generated/AureaOS-Dark" /usr/share/icons/

ASSET_SOURCE="$SOURCE/aurea-human-interfaces/icons/generated/context-menu"
ASSET_TARGET=/usr/share/aureaos/human-interfaces/icons/generated/context-menu
install -d -m 0755 "$ASSET_TARGET"
for theme in light dark; do
    asset="$ASSET_SOURCE/context-menu-$theme-256.rgba"
    [[ -s "$asset" ]] || fail "generated $theme context-menu artwork is missing"
    [[ "$(stat -c '%s' "$asset")" == 262144 ]] || fail "$theme context-menu artwork has an invalid byte length"
    install -m 0644 "$asset" "$ASSET_TARGET/"
done

# Export the original AureaOS launcher symbol as bounded RGBA8 textures.
# The compositor consumes the generated payloads; SVG rasterization stays build-only.
bash "$SOURCE/tools/assets/render-launcher-mark.sh"
LAUNCHER_ASSET_SOURCE="$SOURCE/aurea-human-interfaces/icons/generated/launcher"
LAUNCHER_ASSET_TARGET=/usr/share/aureaos/human-interfaces/icons/generated/launcher
install -d -m 0755 "$LAUNCHER_ASSET_TARGET"
for size in 96 128 192 256; do
    asset="$LAUNCHER_ASSET_SOURCE/aureaos-launcher-symbol-$size.rgba"
    expected_bytes=$((size * size * 4))
    [[ -s "$asset" ]] || fail "generated AureaOS launcher mark is missing: $size"
    [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "launcher mark has an invalid byte length: $size"
    install -m 0644 "$asset" "$LAUNCHER_ASSET_TARGET/"
done

# Export the theme-aware Colosseum low-relief used by the Launcher.
bash "$SOURCE/tools/assets/render-colosseum-launcher.sh"
COLOSSEUM_SOURCE="$SOURCE/aurea-human-interfaces/resources/illustrations/generated/colosseum-launcher"
COLOSSEUM_TARGET=/usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher
install -d -m 0755 "$COLOSSEUM_TARGET"
for theme in light dark; do
    asset="$COLOSSEUM_SOURCE/colosseum-relief-$theme-256.rgba"
    [[ -s "$asset" ]] || fail "generated Colosseum Launcher relief is missing: $theme"
    [[ "$(stat -c '%s' "$asset")" == 262144 ]] || fail "Colosseum Launcher relief has an invalid byte length: $theme"
    install -m 0644 "$asset" "$COLOSSEUM_TARGET/"
done

# Export the Microsoft Fluent Settings symbol into bounded RGBA8 assets.
# SVG parsing stays in the build environment; the compositor uses OpenGL ES textures.
bash "$SOURCE/tools/assets/render-settings-symbols.sh"
SETTINGS_SYMBOL_SOURCE="$SOURCE/aurea-human-interfaces/symbols/generated/settings"
SETTINGS_SYMBOL_TARGET=/usr/share/aureaos/human-interfaces/symbols/generated/settings
install -d -m 0755 "$SETTINGS_SYMBOL_TARGET"
for theme in light dark; do
    for size in 24 36 48 72; do
        asset="$SETTINGS_SYMBOL_SOURCE/settings-regular-$theme-$size.rgba"
        expected_bytes=$((size * size * 4))
        [[ -s "$asset" ]] || fail "generated Fluent Settings symbol is missing: $theme/$size"
        [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Fluent Settings symbol has an invalid byte length: $theme/$size"
        install -m 0644 "$asset" "$SETTINGS_SYMBOL_TARGET/"
    done
done

# Export the Launcher shutdown, restart and standby controls from Microsoft Fluent SVGs.
bash "$SOURCE/tools/assets/render-launcher-power-actions.sh"
LAUNCHER_POWER_SOURCE="$SOURCE/aurea-human-interfaces/symbols/generated/launcher-power-actions"
LAUNCHER_POWER_TARGET=/usr/share/aureaos/human-interfaces/symbols/generated/launcher-power-actions
install -d -m 0755 "$LAUNCHER_POWER_TARGET"
for theme in light dark; do
    for action in shutdown restart suspend; do
        for size in 96 144 192 288; do
            asset="$LAUNCHER_POWER_SOURCE/launcher-power-$action-$theme-$size.rgba"
            expected_bytes=$((size * size * 4))
            [[ -s "$asset" ]] || fail "Launcher power artwork is missing: $action/$theme/$size"
            [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Launcher power artwork has an invalid byte length: $action/$theme/$size"
            install -m 0644 "$asset" "$LAUNCHER_POWER_TARGET/"
        done
    done
done

# Generate the six approved Trash SVG variants as bounded RGBA8 runtime
# textures. The SVG masters stay in Human Interfaces; librsvg and the PNG
# conversion helper are build-only tools and are removed with SOURCE below.
bash "$SOURCE/tools/assets/render-trash-icons.sh"
TRASH_ASSET_SOURCE="$SOURCE/aurea-human-interfaces/icons/generated/trash"
TRASH_ASSET_TARGET=/usr/share/aureaos/human-interfaces/icons/generated/trash
install -d -m 0755 "$TRASH_ASSET_TARGET"
for theme in light dark; do
    for state in empty half full; do
        for size in 64 96 128 192; do
            asset="$TRASH_ASSET_SOURCE/trash-$theme-$state-$size.rgba"
            expected_bytes=$((size * size * 4))
            [[ -s "$asset" ]] || fail "generated Trash artwork is missing: $theme/$state/$size"
            [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Trash artwork has an invalid byte length: $theme/$state/$size"
            install -m 0644 "$asset" "$TRASH_ASSET_TARGET/"
        done
    done
done

for theme in AureaOS-Light AureaOS-Dark; do
    theme_root="/usr/share/icons/$theme"
    [[ -s "$theme_root/index.theme" ]] || fail "cursor theme index is missing: $theme"
    for cursor in default left_ptr pointer text vertical-text crosshair help busy left_ptr_watch not-allowed copy alias grab grabbing move all-scroll ew-resize ns-resize resize-nesw resize-nwse pencil up-arrow pin person zoom-in zoom-out context-menu; do
        [[ -s "$theme_root/cursors/$cursor" ]] || fail "cursor asset is missing: $theme/$cursor"
    done
done

if ! id aurea >/dev/null 2>&1; then
    useradd --create-home --shell /bin/bash aurea
fi
passwd --lock aurea >/dev/null

if ! ldd /usr/bin/aurea-desktop > /tmp/aurea-desktop.ldd 2>&1; then
    cat /tmp/aurea-desktop.ldd >&2
    fail "unable to inspect desktop runtime dependencies"
fi
if grep -Fq 'not found' /tmp/aurea-desktop.ldd; then
    cat /tmp/aurea-desktop.ldd >&2
    fail "desktop binary has unresolved runtime libraries"
fi
rm -f /tmp/aurea-desktop.ldd

# Publish the AureaOS product identity while retaining Fedora compatibility.
# /etc/os-release is the standard symlink to this file on Fedora.
cat > /usr/lib/os-release <<'OS_RELEASE'
NAME="AureaOS"
ID=aureaos
ID_LIKE=fedora
PRETTY_NAME="AureaOS Roma 1.0"
ANSI_COLOR="0;34"
CPE_NAME="cpe:/o:aureaos:aureaos:1"
VERSION="Roma 1.0"
VERSION_ID="1.0"
VARIANT="Live"
VARIANT_ID=live
OS_RELEASE
chmod 0644 /usr/lib/os-release

systemd-analyze verify /usr/lib/systemd/system/aurea-desktop.service
# Keep tty1 exclusively for the native compositor, but always provide an
# independent Fedora text login on tty2 for recovery and graphics diagnosis.
systemctl --root=/ mask getty@tty1.service
systemctl --root=/ enable getty@tty2.service
systemctl --root=/ enable NetworkManager.service
systemctl --root=/ enable aurea-desktop.service
systemctl --root=/ set-default multi-user.target
systemctl --root=/ is-enabled aurea-desktop.service >/dev/null || fail "native desktop service was not enabled"

# Keep compiler inputs and caches out of the delivered Live filesystem.
rm -rf "$SOURCE" "$CARGO_HOME" /tmp/rustup-init /root/.cargo /root/.rustup
 /etc/plymouth/plymouthd.conf || fail "AureaOS Plymouth theme is not selected in plymouthd.conf"
[[ -s "$PLYMOUTH_THEME_DIR/aureaos.plymouth" && -s "$PLYMOUTH_THEME_DIR/aureaos.script" ]] || fail "AureaOS Plymouth theme files are incomplete"

# Fedora-provided GStreamer media and archive packages.
dnf5 install -y \
    gstreamer1-plugins-base \
    gstreamer1-plugins-good \
    gstreamer1-plugins-ugly-free \
    7zip \
    unar \
    libarchive \
    zip \
    unzip

for runtime_package in gstreamer1-plugins-base gstreamer1-plugins-good gstreamer1-plugins-ugly-free 7zip unar libarchive zip unzip; do
    rpm -q "$runtime_package" >/dev/null 2>&1 || fail "required Fedora media/archive package is missing: $runtime_package"
done

# Flatpak remains available as Fedora-supplied infrastructure, but no
# third-party remotes or external application catalogs are configured in the
# current first-party-only AureaOS image.
[[ -s "$SYSTEMD_SOURCE" && -s "$PAM_SOURCE" && -s "$SESSION_SOURCE" ]] || fail "desktop session integration files are missing"
[[ -s /usr/lib64/security/pam_systemd.so ]] || fail "Fedora systemd-pam module is missing"

export CARGO_HOME=/var/cache/aureaos-cargo
export CARGO_NET_RETRY=3
export CARGO_HTTP_TIMEOUT=120
export CARGO_BUILD_JOBS=1
export CARGO_INCREMENTAL=0
export PATH="/usr/bin:/bin"

cd "$SOURCE"
# The default desktop background is embedded at compile time. Validate the
# exact source asset here so a broken source snapshot fails before Cargo builds
# a binary that could only show the fallback desktop color.
WALLPAPER_SOURCE="$SOURCE/aurea-human-interfaces/resources/wallpapers/aureaos-blue-flow.jpg"
[[ -s "$WALLPAPER_SOURCE" ]] || fail "embedded default wallpaper is missing: $WALLPAPER_SOURCE"
WALLPAPER_SIGNATURE="$(od -An -tx1 -N3 "$WALLPAPER_SOURCE" | tr -d '[:space:]')"
[[ "$WALLPAPER_SIGNATURE" == "ffd8ff" ]] || fail "embedded default wallpaper is not a valid JPEG stream"

rustc --version
cargo --version

cargo build \
    --manifest-path "$SOURCE/Cargo.toml" \
    --release --locked \
    --features heif \
    --package aurea-desktop \
    --bin aurea-desktop

install -D -m 0755 "$SOURCE/target/release/aurea-desktop" /usr/bin/aurea-desktop
install -D -m 0644 "$SYSTEMD_SOURCE" /usr/lib/systemd/system/aurea-desktop.service
install -D -m 0644 "$PAM_SOURCE" /etc/pam.d/aurea-desktop
install -D -m 0755 "$SESSION_SOURCE" /usr/libexec/aureaos/aurea-live-session

# Provide an independent, passwordless local recovery console on tty2.
# The account is separate from the graphical user to avoid sharing its
# session state. This is a physical-console-only convenience for the Live ISO.
if ! id aurea-recovery >/dev/null 2>&1; then
    useradd --create-home --shell /bin/bash --groups wheel aurea-recovery
fi
usermod --append --groups wheel aurea-recovery
passwd --lock aurea-recovery >/dev/null
install -d -m 0755 /etc/systemd/system/getty@tty2.service.d
cat > /etc/systemd/system/getty@tty2.service.d/override.conf <<'GETTY_TTY2'
[Service]
ExecStart=
ExecStart=-/sbin/agetty --autologin aurea-recovery --noclear %I $TERM
GETTY_TTY2
install -d -m 0750 /etc/sudoers.d
cat > /etc/sudoers.d/aurea-recovery <<'SUDOERS'
# Live-image local recovery account; physical console access is required.
aurea-recovery ALL=(ALL) NOPASSWD: ALL
SUDOERS
chmod 0440 /etc/sudoers.d/aurea-recovery
visudo -cf /etc/sudoers.d/aurea-recovery >/dev/null || fail "recovery sudoers policy is invalid"

install -D -m 0755 "$SOURCE/tools/iso/scripts/aurea-diagnose" /usr/bin/aurea-diagnose

install -d -m 0755 /etc/profile.d
cat > /etc/profile.d/aurea-recovery.sh <<'RECOVERY_PROFILE'
if [[ -n "${BASH_VERSION:-}" && "$-" == *i* ]]; then
    printf '\nAureaOS recovery console (tty2)\n'
    printf 'Run: sudo aurea-diagnose\n'
    printf 'Report directory: /var/log/aureaos/diagnostics/\n'
    printf 'Useful commands: systemctl --failed ; journalctl -b -p warning..alert\n\n'
fi
RECOVERY_PROFILE
chmod 0644 /etc/profile.d/aurea-recovery.sh

# Generate the approved native cursor themes and the exact context-menu
# artwork consumed by the current compositor. Xcursor generation is a
# build-time operation only; no X server or X11 session is installed.
bash "$SOURCE/tools/assets/render-context-menu.sh"
CURSOR_SOURCE="$SOURCE/aurea-human-interfaces/cursors"
python3 "$SOURCE/tools/assets/build_cursor_theme.py" \
    --cursor-dir "$CURSOR_SOURCE" \
    --output "$CURSOR_SOURCE/generated/AureaOS-Light"
python3 "$SOURCE/tools/assets/build_cursor_theme.py" \
    --cursor-dir "$CURSOR_SOURCE" \
    --manifest "$CURSOR_SOURCE/manifest-dark.toml" \
    --output "$CURSOR_SOURCE/generated/AureaOS-Dark"

install -d -m 0755 /usr/share/icons
cp -a "$CURSOR_SOURCE/generated/AureaOS-Light" /usr/share/icons/
cp -a "$CURSOR_SOURCE/generated/AureaOS-Dark" /usr/share/icons/

ASSET_SOURCE="$SOURCE/aurea-human-interfaces/icons/generated/context-menu"
ASSET_TARGET=/usr/share/aureaos/human-interfaces/icons/generated/context-menu
install -d -m 0755 "$ASSET_TARGET"
for theme in light dark; do
    asset="$ASSET_SOURCE/context-menu-$theme-256.rgba"
    [[ -s "$asset" ]] || fail "generated $theme context-menu artwork is missing"
    [[ "$(stat -c '%s' "$asset")" == 262144 ]] || fail "$theme context-menu artwork has an invalid byte length"
    install -m 0644 "$asset" "$ASSET_TARGET/"
done

# Export the original AureaOS launcher symbol as bounded RGBA8 textures.
# The compositor consumes the generated payloads; SVG rasterization stays build-only.
bash "$SOURCE/tools/assets/render-launcher-mark.sh"
LAUNCHER_ASSET_SOURCE="$SOURCE/aurea-human-interfaces/icons/generated/launcher"
LAUNCHER_ASSET_TARGET=/usr/share/aureaos/human-interfaces/icons/generated/launcher
install -d -m 0755 "$LAUNCHER_ASSET_TARGET"
for size in 96 128 192 256; do
    asset="$LAUNCHER_ASSET_SOURCE/aureaos-launcher-symbol-$size.rgba"
    expected_bytes=$((size * size * 4))
    [[ -s "$asset" ]] || fail "generated AureaOS launcher mark is missing: $size"
    [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "launcher mark has an invalid byte length: $size"
    install -m 0644 "$asset" "$LAUNCHER_ASSET_TARGET/"
done

# Export the theme-aware Colosseum low-relief used by the Launcher.
bash "$SOURCE/tools/assets/render-colosseum-launcher.sh"
COLOSSEUM_SOURCE="$SOURCE/aurea-human-interfaces/resources/illustrations/generated/colosseum-launcher"
COLOSSEUM_TARGET=/usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher
install -d -m 0755 "$COLOSSEUM_TARGET"
for theme in light dark; do
    asset="$COLOSSEUM_SOURCE/colosseum-relief-$theme-256.rgba"
    [[ -s "$asset" ]] || fail "generated Colosseum Launcher relief is missing: $theme"
    [[ "$(stat -c '%s' "$asset")" == 262144 ]] || fail "Colosseum Launcher relief has an invalid byte length: $theme"
    install -m 0644 "$asset" "$COLOSSEUM_TARGET/"
done

# Export the Microsoft Fluent Settings symbol into bounded RGBA8 assets.
# SVG parsing stays in the build environment; the compositor uses OpenGL ES textures.
bash "$SOURCE/tools/assets/render-settings-symbols.sh"
SETTINGS_SYMBOL_SOURCE="$SOURCE/aurea-human-interfaces/symbols/generated/settings"
SETTINGS_SYMBOL_TARGET=/usr/share/aureaos/human-interfaces/symbols/generated/settings
install -d -m 0755 "$SETTINGS_SYMBOL_TARGET"
for theme in light dark; do
    for size in 24 36 48 72; do
        asset="$SETTINGS_SYMBOL_SOURCE/settings-regular-$theme-$size.rgba"
        expected_bytes=$((size * size * 4))
        [[ -s "$asset" ]] || fail "generated Fluent Settings symbol is missing: $theme/$size"
        [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Fluent Settings symbol has an invalid byte length: $theme/$size"
        install -m 0644 "$asset" "$SETTINGS_SYMBOL_TARGET/"
    done
done

# Export the Launcher shutdown, restart and standby controls from Microsoft Fluent SVGs.
bash "$SOURCE/tools/assets/render-launcher-power-actions.sh"
LAUNCHER_POWER_SOURCE="$SOURCE/aurea-human-interfaces/symbols/generated/launcher-power-actions"
LAUNCHER_POWER_TARGET=/usr/share/aureaos/human-interfaces/symbols/generated/launcher-power-actions
install -d -m 0755 "$LAUNCHER_POWER_TARGET"
for theme in light dark; do
    for action in shutdown restart suspend; do
        for size in 96 144 192 288; do
            asset="$LAUNCHER_POWER_SOURCE/launcher-power-$action-$theme-$size.rgba"
            expected_bytes=$((size * size * 4))
            [[ -s "$asset" ]] || fail "Launcher power artwork is missing: $action/$theme/$size"
            [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Launcher power artwork has an invalid byte length: $action/$theme/$size"
            install -m 0644 "$asset" "$LAUNCHER_POWER_TARGET/"
        done
    done
done

# Generate the six approved Trash SVG variants as bounded RGBA8 runtime
# textures. The SVG masters stay in Human Interfaces; librsvg and the PNG
# conversion helper are build-only tools and are removed with SOURCE below.
bash "$SOURCE/tools/assets/render-trash-icons.sh"
TRASH_ASSET_SOURCE="$SOURCE/aurea-human-interfaces/icons/generated/trash"
TRASH_ASSET_TARGET=/usr/share/aureaos/human-interfaces/icons/generated/trash
install -d -m 0755 "$TRASH_ASSET_TARGET"
for theme in light dark; do
    for state in empty half full; do
        for size in 64 96 128 192; do
            asset="$TRASH_ASSET_SOURCE/trash-$theme-$state-$size.rgba"
            expected_bytes=$((size * size * 4))
            [[ -s "$asset" ]] || fail "generated Trash artwork is missing: $theme/$state/$size"
            [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Trash artwork has an invalid byte length: $theme/$state/$size"
            install -m 0644 "$asset" "$TRASH_ASSET_TARGET/"
        done
    done
done

for theme in AureaOS-Light AureaOS-Dark; do
    theme_root="/usr/share/icons/$theme"
    [[ -s "$theme_root/index.theme" ]] || fail "cursor theme index is missing: $theme"
    for cursor in default left_ptr pointer text vertical-text crosshair help busy left_ptr_watch not-allowed copy alias grab grabbing move all-scroll ew-resize ns-resize resize-nesw resize-nwse pencil up-arrow pin person zoom-in zoom-out context-menu; do
        [[ -s "$theme_root/cursors/$cursor" ]] || fail "cursor asset is missing: $theme/$cursor"
    done
done

if ! id aurea >/dev/null 2>&1; then
    useradd --create-home --shell /bin/bash aurea
fi
passwd --lock aurea >/dev/null

if ! ldd /usr/bin/aurea-desktop > /tmp/aurea-desktop.ldd 2>&1; then
    cat /tmp/aurea-desktop.ldd >&2
    fail "unable to inspect desktop runtime dependencies"
fi
if grep -Fq 'not found' /tmp/aurea-desktop.ldd; then
    cat /tmp/aurea-desktop.ldd >&2
    fail "desktop binary has unresolved runtime libraries"
fi
rm -f /tmp/aurea-desktop.ldd

# Publish the AureaOS product identity while retaining Fedora compatibility.
# /etc/os-release is the standard symlink to this file on Fedora.
cat > /usr/lib/os-release <<'OS_RELEASE'
NAME="AureaOS"
ID=aureaos
ID_LIKE=fedora
PRETTY_NAME="AureaOS Roma 1.0"
ANSI_COLOR="0;34"
CPE_NAME="cpe:/o:aureaos:aureaos:1"
VERSION="Roma 1.0"
VERSION_ID="1.0"
VARIANT="Live"
VARIANT_ID=live
OS_RELEASE
chmod 0644 /usr/lib/os-release

systemd-analyze verify /usr/lib/systemd/system/aurea-desktop.service
# Keep tty1 exclusively for the native compositor, but always provide an
# independent Fedora text login on tty2 for recovery and graphics diagnosis.
systemctl --root=/ mask getty@tty1.service
systemctl --root=/ enable getty@tty2.service
systemctl --root=/ enable NetworkManager.service
systemctl --root=/ enable aurea-desktop.service
systemctl --root=/ set-default multi-user.target
systemctl --root=/ is-enabled aurea-desktop.service >/dev/null || fail "native desktop service was not enabled"

# Keep compiler inputs and caches out of the delivered Live filesystem.
rm -rf "$SOURCE" "$CARGO_HOME" /tmp/rustup-init /root/.cargo /root/.rustup
