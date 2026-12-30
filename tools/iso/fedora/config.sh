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

SOURCE=/var/lib/aureaos-build-source
SYSTEMD_SOURCE="$SOURCE/tools/iso/systemd/aurea-desktop.service"
PAM_SOURCE="$SOURCE/tools/iso/pam/aurea-desktop"
SESSION_SOURCE="$SOURCE/tools/iso/scripts/aurea-live-session"
FLATPAK_OVERRIDE_SOURCE="$SOURCE/tools/iso/flatpak/global-overrides"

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

# Require the optional Wacom model adapter and Fedora-maintained model database.
# libwacom pulls libwacom-data as a runtime dependency; no development headers
# or X11-only Wacom utilities are needed by AureaOS.
for tablet_package in libwacom libwacom-data; do
    rpm -q "$tablet_package" >/dev/null 2>&1 || fail "Wacom model metadata package is missing: $tablet_package"
done
ldconfig
ldconfig -p | grep -F "libwacom.so.9" >/dev/null || fail "Wacom model metadata runtime library is not registered"

# Fail early if the Fedora target root does not contain the complete native
# DRM/GBM/EGL/GLES runtime. These are runtime libraries and drivers, not an X11
# desktop stack; libX11 may remain as a transitive Mesa EGL library dependency.
for graphics_package in libdrm mesa-libgbm mesa-libEGL libglvnd-egl libglvnd-gles mesa-dri-drivers; do
    rpm -q "$graphics_package" >/dev/null 2>&1 || fail "required Fedora graphics runtime package is missing: $graphics_package"
done
ldconfig
GRAPHICS_LIBRARIES="$(ldconfig -p)"
for graphics_soname in libEGL.so.1 libGLESv2.so.2 libgbm.so.1 libdrm.so.2; do
    grep -F "$graphics_soname" <<< "$GRAPHICS_LIBRARIES" >/dev/null || fail "required graphics runtime library is not registered: $graphics_soname"
done

# Use Fedora's official repositories only. AureaOS owns the integration
# layer; it does not add third-party package repositories or install external
# end-user applications.
dnf5 makecache --refresh

# Ship Fedora's supported ClamAV engine as Aurea Shield's scanning substrate.
# The Live image carries the engine and a reviewed AureaOS profile, but does
# not provision /etc/clamd.d/scan.conf or enable/start ClamD/FreshClam:
# the broker daemon, authorization and persistent storage gates are not closed.
dnf5 install -y clamav clamd clamav-freshclam
for shield_package in clamav clamd clamav-freshclam; do
    rpm -q "$shield_package" >/dev/null 2>&1 || fail "Aurea Shield Fedora package is missing: $shield_package"
done
[[ -x /usr/bin/clamd ]] || fail "Fedora ClamD executable is missing"
command -v freshclam >/dev/null 2>&1 || fail "Fedora FreshClam executable is missing"
install -D -m 0644 "$SOURCE/packaging/aurea-shield-clamav/clamd.conf" \
    /usr/share/aureaos/shield/clamd.conf.reference
install -D -m 0755 "$SOURCE/tools/security/configure-fedora-clamd.sh" \
    /usr/bin/aurea-shield-clamd-config

# Nano is the lightweight, immediately usable terminal editor shipped by AureaOS.
# Vim and Neovim remain optional packages from Fedora official repositories.
rpm -q nano >/dev/null 2>&1 || fail "Nano terminal editor package is missing"
command -v nano >/dev/null 2>&1 || fail "Nano executable is missing from the target root"

# Remove every Fedora-packaged Google Noto font before installing the
# repository-pinned AureaOS copies. This prevents duplicate families and
# Fontconfig choosing a distro payload instead of our audited asset.
mapfile -t FEDORA_NOTO_PACKAGES < <(rpm -qa --qf '%{NAME}\n' 'google-noto-*' | sort -u)
if (("${#FEDORA_NOTO_PACKAGES[@]}" > 0)); then
    printf 'Removing Fedora-provided Noto font packages:\n'
    printf '  %s\n' "${FEDORA_NOTO_PACKAGES[@]}"
    dnf5 remove -y "${FEDORA_NOTO_PACKAGES[@]}"
fi
if rpm -qa --qf '%{NAME}\n' 'google-noto-*' | grep -q .; then
    fail "Fedora Google Noto font packages remain installed; refusing mixed font inventory"
fi

# Verify each exact repository-managed font against its Git blob object ID.
# Git's blob identity is SHA-1("blob <length>\\0" + file bytes); compute it
# directly so this check does not require Git in the target image.
while read -r expected_blob relative_path; do
    [[ -n "$expected_blob" && -n "$relative_path" ]] || fail "invalid AureaOS font blob manifest row"
    font_file="$SOURCE/$relative_path"
    [[ -s "$font_file" ]] || fail "AureaOS font source is missing: $relative_path"
    actual_blob="$(
        {
            printf 'blob %s\\0' "$(stat -c '%s' "$font_file")"
            cat "$font_file"
        } | sha1sum | awk '{print $1}'
    )"
    [[ "$actual_blob" == "$expected_blob" ]] || fail "AureaOS font source identity mismatch: $relative_path"
done < "$SOURCE/Aurea-Design/fonts/GIT-BLOBSUMS"

# AureaOS owns and ships its complete selected typography stack. Fedora only
# supplies the fontconfig/FreeType infrastructure used to load these assets.
FONT_SOURCE="$SOURCE/Aurea-Design/fonts/source"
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
PLYMOUTH_BRAND_SOURCE="$SOURCE/Aurea-Design/icons/source/system/aureaos-symbol.svg"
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
[[ -s /usr/lib64/security/pam_permit.so ]] || fail "Fedora PAM permit module is missing"

export CARGO_HOME=/var/cache/aureaos-cargo
export CARGO_NET_RETRY=3
export CARGO_HTTP_TIMEOUT=120
export CARGO_BUILD_JOBS=1
export CARGO_INCREMENTAL=0
export PATH="/usr/bin:/bin"

# Aurea Shield's Flatpak source verifier uses the official libostree bindings.
# Check the Fedora development metadata now so Cargo does not spend minutes
# compiling unrelated crates before reporting a missing ostree-1.pc.
for ostree_package in ostree-libs ostree-devel; do
    rpm -q "$ostree_package" >/dev/null 2>&1 || fail "required Fedora libostree package is missing: $ostree_package"
done
pkg-config --exists 'ostree-1 >= 2025.2' || fail "Fedora libostree development metadata is missing or older than 2025.2"

# librpm-sys invokes bindgen through libclang. Fedora keeps Clang's builtin
# headers in a versioned resource directory; pass the path reported by the
# matching Clang driver explicitly so bindgen can resolve stddef.h and friends.
command -v clang >/dev/null 2>&1 || fail "Clang driver is missing from the build root"
CLANG_RESOURCE_DIR="$(clang -print-resource-dir)"
[[ -s "$CLANG_RESOURCE_DIR/include/stddef.h" ]] || fail "Clang builtin headers are missing from $CLANG_RESOURCE_DIR"
export BINDGEN_EXTRA_CLANG_ARGS="${BINDGEN_EXTRA_CLANG_ARGS:+$BINDGEN_EXTRA_CLANG_ARGS }-resource-dir=$CLANG_RESOURCE_DIR"

cd "$SOURCE"
# Generate runtime assets directly; repository test suites run in CI/development,
# never as part of the production ISO assembly pipeline.
# The default desktop background is embedded at compile time. Validate the
# exact source asset here so a broken source snapshot fails before Cargo builds
# a binary that could only show the fallback desktop color.
WALLPAPER_SOURCE="$SOURCE/Aurea-Design/resources/wallpapers/aureaos-blue-flow.jpg"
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

# Build the native Wayland Terminal host as a separately launchable application.
# It runs the user's shell with themed chrome (menu row, tabs, dropdown menus),
# command palette, find bar and standard Wayland clipboard; see
# Aurea-Terminal/README.md for what is still open.
cargo build \
    --manifest-path "$SOURCE/Cargo.toml" \
    --release --locked \
    --package aurea-terminal-wayland \
    --bin aurea-terminal-wayland

install -D -m 0755 "$SOURCE/target/release/aurea-desktop" /usr/bin/aurea-desktop
install -D -m 0755 "$SOURCE/target/release/aurea-terminal-wayland" /usr/bin/aurea-terminal

# Bind first-party native executable identities to the exact binaries shipped
# in this image. Runtime resolution also compares the opened executable inode
# with /proc/PID/exe, so a matching pathname alone can never authenticate a peer.
python3 - <<'PY'
import hashlib
import json
from pathlib import Path

applications = []
for app_id, executable in [
    ("org.aureaos.Terminal", Path("/usr/bin/aurea-terminal")),
]:
    if not executable.is_file():
        raise SystemExit(f"missing first-party executable: {executable}")
    applications.append({
        "application_id": app_id,
        "executable": str(executable),
        "sha256": hashlib.sha256(executable.read_bytes()).hexdigest(),
        "capabilities": ["clipboard-read", "clipboard-write"],
    })
target = Path("/usr/share/aureaos/installed-applications.json")
target.parent.mkdir(parents=True, exist_ok=True)
target.write_text(
    json.dumps({"schema_version": 1, "applications": applications}, indent=2, sort_keys=True) + "\n",
    encoding="utf-8",
)
target.chmod(0o644)
PY

install -D -m 0644 "$SYSTEMD_SOURCE" /usr/lib/systemd/system/aurea-desktop.service
install -D -m 0644 "$PAM_SOURCE" /etc/pam.d/aurea-desktop
install -D -m 0755 "$SESSION_SOURCE" /usr/libexec/aureaos/aurea-live-session
# Wayland-only policy: Flatpak never grants X11 sockets (see BUILD-STRATEGY.md).
[[ -s "$FLATPAK_OVERRIDE_SOURCE" ]] || fail "Flatpak Wayland-only override is missing"
install -D -m 0644 "$FLATPAK_OVERRIDE_SOURCE" /var/lib/flatpak/overrides/global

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
CURSOR_SOURCE="$SOURCE/Aurea-Design/cursors"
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

ASSET_SOURCE="$SOURCE/Aurea-Design/icons/generated/context-menu"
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
LAUNCHER_ASSET_SOURCE="$SOURCE/Aurea-Design/icons/generated/launcher"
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
COLOSSEUM_SOURCE="$SOURCE/Aurea-Design/resources/illustrations/generated/colosseum-launcher"
COLOSSEUM_TARGET=/usr/share/aureaos/human-interfaces/illustrations/generated/colosseum-launcher
install -d -m 0755 "$COLOSSEUM_TARGET"
for theme in light dark; do
    asset="$COLOSSEUM_SOURCE/colosseum-relief-$theme-256.rgba"
    [[ -s "$asset" ]] || fail "generated Colosseum Launcher relief is missing: $theme"
    [[ "$(stat -c '%s' "$asset")" == 262144 ]] || fail "Colosseum Launcher relief has an invalid byte length: $theme"
    install -m 0644 "$asset" "$COLOSSEUM_TARGET/"
done

# Export the Fluent window-caption controls (Minimize, Maximize, Restore,
# Close) in both themes. They are retained as runtime-ready assets even while
# the final caption interaction layer is being completed.
bash "$SOURCE/tools/assets/render-window-chrome-symbols.sh"
WINDOW_CHROME_SOURCE="$SOURCE/Aurea-Design/symbols/generated/window-chrome"
WINDOW_CHROME_TARGET=/usr/share/aureaos/human-interfaces/symbols/generated/window-chrome
install -d -m 0755 "$WINDOW_CHROME_TARGET"
for symbol in minimize maximize restore close; do
    for theme in light dark; do
        asset="$WINDOW_CHROME_SOURCE/$symbol-$theme-24.rgba"
        [[ -s "$asset" ]] || fail "Fluent window-caption symbol is missing: $symbol/$theme"
        [[ "$(stat -c '%s' "$asset")" == 2304 ]] || fail "Fluent window-caption symbol has an invalid RGBA8 length: $symbol/$theme"
        install -m 0644 "$asset" "$WINDOW_CHROME_TARGET/"
    done
done

# Package the canonical Aurea Terminal AAIB bundle into Human Interfaces.
# This is AureaOS's native Light/Dark identity source; the standard hicolor
# export below remains the interoperability fallback for ordinary Linux apps.
TERMINAL_ICON_MANIFEST="$SOURCE/Aurea-Design/icons/source/applications/aurea-terminal.aurea-icon.toml"
AAIB_BUNDLE_ROOT=/usr/share/aureaos/human-interfaces/icons/applications
[[ -s "$TERMINAL_ICON_MANIFEST" ]] || fail "Aurea Terminal AAIB source manifest is missing"
python3 "$SOURCE/tools/assets/validate_aurea_icons.py" "$TERMINAL_ICON_MANIFEST"
AAIB_BUILD_ROOT="$(mktemp -d /tmp/aureaos-aaib.XXXXXX)"
trap 'rm -rf -- "$AAIB_BUILD_ROOT"' EXIT
python3 "$SOURCE/tools/assets/build_aurea_icon_bundles.py" \
    --output-root "$AAIB_BUILD_ROOT" "$TERMINAL_ICON_MANIFEST"
[[ -s "$AAIB_BUILD_ROOT/org.aureaos.Terminal/icon.toml" ]] || fail "Aurea Terminal AAIB manifest was not generated"
install -d -m 0755 "$AAIB_BUNDLE_ROOT"
install -d -m 0755 "$AAIB_BUNDLE_ROOT/org.aureaos.Terminal"
install -m 0644 "$AAIB_BUILD_ROOT/org.aureaos.Terminal/icon.toml" \
    "$AAIB_BUNDLE_ROOT/org.aureaos.Terminal/icon.toml"
install -m 0644 "$AAIB_BUILD_ROOT/org.aureaos.Terminal/light.svg" \
    "$AAIB_BUNDLE_ROOT/org.aureaos.Terminal/light.svg"
install -m 0644 "$AAIB_BUILD_ROOT/org.aureaos.Terminal/dark.svg" \
    "$AAIB_BUNDLE_ROOT/org.aureaos.Terminal/dark.svg"
# Generate every AAIB runtime density outside the compositor frame loop.
python3 "$SOURCE/tools/assets/rasterize_aurea_icon_bundles.py" \
    --png-to-rgba "$SOURCE/tools/assets/png_to_rgba.py" \
    "$AAIB_BUILD_ROOT/org.aureaos.Terminal"
install -d -m 0755 "$AAIB_BUNDLE_ROOT/org.aureaos.Terminal/generated"
for theme in light dark; do
    for size in 64 96 128 192; do
        asset="$AAIB_BUILD_ROOT/org.aureaos.Terminal/generated/$theme-$size.rgba"
        expected_bytes=$((size * size * 4))
        [[ -s "$asset" ]] || fail "Aurea Terminal AAIB raster is missing: $theme/$size"
        [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Aurea Terminal AAIB raster has an invalid RGBA8 length: $theme/$size"
        install -m 0644 "$asset" "$AAIB_BUNDLE_ROOT/org.aureaos.Terminal/generated/"
    done
done
rm -rf -- "$AAIB_BUILD_ROOT"
trap - EXIT

# Publish the canonical Light artwork through the standard Freedesktop
# hicolor fallback. Any conforming desktop can resolve Icon=org.aureaos.Terminal
# without knowing anything about AAIB or AureaOS's private runtime assets.
TERMINAL_ICON_SOURCE="$SOURCE/Aurea-Design/icons/source/applications/aurea-terminal-symbol.svg"
TERMINAL_ICON_THEME=/usr/share/icons/hicolor
[[ -s "$TERMINAL_ICON_SOURCE" ]] || fail "Aurea Terminal canonical hicolor SVG source is missing"
install -d -m 0755 "$TERMINAL_ICON_THEME/scalable/apps" "$TERMINAL_ICON_THEME/256x256/apps"
install -m 0644 "$TERMINAL_ICON_SOURCE" \
    "$TERMINAL_ICON_THEME/scalable/apps/org.aureaos.Terminal.svg"
rsvg-convert --width=256 --height=256 \
    --output="$TERMINAL_ICON_THEME/256x256/apps/org.aureaos.Terminal.png" \
    "$TERMINAL_ICON_SOURCE"
[[ -s "$TERMINAL_ICON_THEME/256x256/apps/org.aureaos.Terminal.png" ]] || fail "Aurea Terminal hicolor PNG fallback could not be rendered"

# Register Aurea Terminal as a normal Linux desktop application. This makes its
# identity discoverable by XDG application catalogs; the AureaOS Launcher/Dock
# still needs its own application-catalog activation wiring.
install -d -m 0755 /usr/share/applications
cat > /usr/share/applications/org.aureaos.Terminal.desktop <<'AUREA_TERMINAL_DESKTOP'
[Desktop Entry]
Type=Application
Version=1.0
Name=Aurea Terminal
Name[it]=Aurea Terminal
Comment=Terminale nativo di AureaOS
Comment[it]=Terminale nativo di AureaOS
Exec=/usr/bin/aurea-terminal
Icon=org.aureaos.Terminal
Terminal=false
StartupNotify=true
StartupWMClass=org.aureaos.Terminal
Categories=System;TerminalEmulator;Development;
Keywords=terminal;shell;console;comandi;
Keywords[it]=terminale;shell;console;comandi;
AUREA_TERMINAL_DESKTOP
chmod 0644 /usr/share/applications/org.aureaos.Terminal.desktop


# Export the Microsoft Fluent Settings symbol into bounded RGBA8 assets.
# SVG parsing stays in the build environment; the compositor uses OpenGL ES textures.
bash "$SOURCE/tools/assets/render-settings-symbols.sh"
SETTINGS_SYMBOL_SOURCE="$SOURCE/Aurea-Design/symbols/generated/settings"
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

# Export the complete retained Fluent semantic symbol subset consumed by
# compositor menus and desktop controls. The runtime must never depend on SVG.
bash "$SOURCE/tools/assets/render-fluent-symbols.sh"
FLUENT_SYMBOL_SOURCE="$SOURCE/Aurea-Design/symbols/generated/fluent-ui"
FLUENT_SYMBOL_TARGET=/usr/share/aureaos/human-interfaces/symbols/generated/fluent-ui
[[ -d "$FLUENT_SYMBOL_SOURCE" ]] || fail "generated Fluent symbol directory is missing"
[[ -n "$(find "$FLUENT_SYMBOL_SOURCE" -maxdepth 1 -type f -name '*.rgba' -print -quit)" ]] || fail "no generated Fluent RGBA8 symbols were produced"
install -d -m 0755 "$FLUENT_SYMBOL_TARGET"
cp -a "$FLUENT_SYMBOL_SOURCE/." "$FLUENT_SYMBOL_TARGET/"
FLUENT_LICENSE_TARGET=/usr/share/licenses/aureaos-fluent-ui
install -d -m 0755 "$FLUENT_LICENSE_TARGET"
install -m 0644 "$SOURCE/Aurea-Design/symbols/source/fluent-ui/LICENSE" "$FLUENT_LICENSE_TARGET/LICENSE"

# Export the Launcher shutdown, restart and standby controls from Microsoft Fluent SVGs.
bash "$SOURCE/tools/assets/render-launcher-power-actions.sh"
LAUNCHER_POWER_SOURCE="$SOURCE/Aurea-Design/symbols/generated/launcher-power-actions"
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
    for action in shutdown restart suspend; do
        asset="$LAUNCHER_POWER_SOURCE/confirmation-$action-$theme-192.rgba"
        expected_bytes=$((192 * 192 * 4))
        [[ -s "$asset" ]] || fail "Power confirmation symbol is missing: $action/$theme"
        [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Power confirmation symbol has an invalid byte length: $action/$theme"
        install -m 0644 "$asset" "$LAUNCHER_POWER_TARGET/"
    done
done

# Generate the six approved Trash SVG variants as bounded RGBA8 runtime
# textures. The SVG masters stay in Human Interfaces; librsvg and the PNG
# conversion helper are build-only tools and are removed with SOURCE below.
bash "$SOURCE/tools/assets/render-trash-icons.sh"
TRASH_ASSET_SOURCE="$SOURCE/Aurea-Design/icons/generated/trash"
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

# Export both transparent prompt-glyph variants. Theme selection is owned by Human Interfaces.
bash "$SOURCE/tools/assets/render-aurea-terminal-icon.sh"
TERMINAL_SYMBOL_SOURCE="$SOURCE/Aurea-Design/icons/generated/applications"
TERMINAL_SYMBOL_TARGET=/usr/share/aureaos/human-interfaces/icons/generated/applications
install -d -m 0755 "$TERMINAL_SYMBOL_TARGET"
for theme in light dark; do
    for size in 64 96 128 192; do
        asset="$TERMINAL_SYMBOL_SOURCE/aurea-terminal-symbol-$theme-$size.rgba"
        expected_bytes=$((size * size * 4))
        [[ -s "$asset" ]] || fail "Aurea Terminal $theme symbol is missing: $size"
        [[ "$(stat -c '%s' "$asset")" == "$expected_bytes" ]] || fail "Aurea Terminal $theme symbol has an invalid byte length: $size"
        install -m 0644 "$asset" "$TERMINAL_SYMBOL_TARGET/"
    done
done

# Bundle offline language flags as compact premultiplied RGBA assets.
# SVG masters and their MIT license remain in Human Interfaces; no network or
# SVG decoder is required by the installed desktop at runtime.
bash "$SOURCE/tools/assets/render-locale-flags.sh"
LOCALE_FLAG_SOURCE="$SOURCE/Aurea-Design/flags/generated"
LOCALE_FLAG_TARGET=/usr/share/aureaos/human-interfaces/flags
LOCALE_FLAG_LICENSE_TARGET=/usr/share/licenses/aureaos-flag-icons
install -d -m 0755 "$LOCALE_FLAG_TARGET" "$LOCALE_FLAG_LICENSE_TARGET"
install -m 0644 "$SOURCE/Aurea-Design/flags/source/LICENSE" "$LOCALE_FLAG_LICENSE_TARGET/LICENSE"
for code in it us gb de fr es pt; do
    asset="$LOCALE_FLAG_SOURCE/$code-48.rgba"
    [[ -s "$asset" ]] || fail "generated locale flag is missing: $code"
    [[ "$(stat -c '%s' "$asset")" == 6912 ]] || fail "locale flag has an invalid byte length: $code"
    install -m 0644 "$asset" "$LOCALE_FLAG_TARGET/"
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

# Make the adopted update policy visible in the delivered system image.
# This is an informational warning only: runtime enforcement is a separate release gate.
UPDATE_WARNING='AUREAOS SYSTEM UPDATES: AUREA UPDATE ONLY.
Do not run sudo dnf update, sudo dnf upgrade, dnf distro-sync or Fedora system-upgrade commands.
Direct Fedora/DNF system updates are unsupported and may break AureaOS compatibility.
Use Aurea Update for official system updates.
NOTICE: this image displays the policy; direct-update enforcement is not yet implemented.'
install -d -m 0755 /etc
printf '%s\n' "$UPDATE_WARNING" > /etc/motd
printf '%s\n' "$UPDATE_WARNING" > /etc/issue
chmod 0644 /etc/motd /etc/issue

install -d -m 0755 /etc/profile.d
cat > /etc/profile.d/aurea-update-policy.sh <<'AUREA_UPDATE_POLICY'
# Inform interactive terminal users of the supported AureaOS update path.
if [[ $- == *i* ]] && [[ -z "${AUREA_UPDATE_POLICY_SHOWN:-}" ]]; then
    export AUREA_UPDATE_POLICY_SHOWN=1
    printf '\n\033[1;33mAUREAOS SYSTEM UPDATES: ONLY AUREA UPDATE\033[0m\n'
    printf 'Do not run sudo dnf update / upgrade or Fedora system-upgrade commands.\n'
    printf 'Direct Fedora/DNF system updates are unsupported and may break AureaOS.\n'
    printf 'Use Aurea Update for official system updates.\n'
    printf '\033[1;31mThis notice is informational: enforcement is not yet implemented in this image.\033[0m\n\n'
fi
AUREA_UPDATE_POLICY
chmod 0644 /etc/profile.d/aurea-update-policy.sh

# The shell must present AureaOS, never the base distribution: set the host
# name and the interactive bash prompt. Fedora's /etc/bashrc sources
# /etc/profile.d/*.sh after it sets PS1, so this file has the last word.
printf '%s\n' 'aureaos' > /etc/hostname
chmod 0644 /etc/hostname
cat > /etc/profile.d/aurea-prompt.sh <<'AUREA_PROMPT'
# AureaOS interactive prompt: [user@AureaOS directory]$
if [ -n "${BASH_VERSION:-}" ] && [[ $- == *i* ]]; then
    # OSC 133;A marks each prompt so Aurea Terminal can jump between them.
    PS1='\[\e]133;A\a\][\u@\[\e[1;34m\]AureaOS\[\e[0m\] \W]\$ '
    # Command marks (133;C at start, 133;D;status at end) let Aurea Terminal
    # notify when a long command finishes while the window is not in use.
    PS0=$'\e]133;C\a'
    __aurea_command_done() {
        local status=$?
        printf '\e]133;D;%s\a' "$status"
        return "$status"
    }
    case "$(declare -p PROMPT_COMMAND 2>/dev/null)" in
        *__aurea_command_done*) ;;
        "declare -a"*) PROMPT_COMMAND=(__aurea_command_done "${PROMPT_COMMAND[@]}") ;;
        *) PROMPT_COMMAND="__aurea_command_done${PROMPT_COMMAND:+;$PROMPT_COMMAND}" ;;
    esac
fi
AUREA_PROMPT
chmod 0644 /etc/profile.d/aurea-prompt.sh

systemd-analyze verify /usr/lib/systemd/system/aurea-desktop.service
# Keep tty1 exclusively for the native compositor, but always provide an
# independent Fedora text login on tty2 for recovery and graphics diagnosis.
systemctl --root=/ mask getty@tty1.service
systemctl --root=/ enable getty@tty2.service
systemctl --root=/ enable NetworkManager.service
systemctl --root=/ enable aurea-desktop.service
systemctl --root=/ set-default multi-user.target
systemctl --root=/ is-enabled aurea-desktop.service >/dev/null || fail "native desktop service was not enabled"

# Preserve the complete tracked AureaOS repository snapshot in the Live image.
# The build script copied the exact clean main-branch commit into /usr/src/aureaos.
# Keep source, architecture docs, tests, packaging and design assets available
# for inspection on the machine; remove only generated build products and caches.
[[ -s "$SOURCE/Cargo.toml" && -s "$SOURCE/Cargo.lock" ]] || fail "complete AureaOS source snapshot disappeared before image finalization"
install -d -m 0755 /usr/share/aureaos
cat > /usr/share/aureaos/source-snapshot.txt <<'AUREAOS_SOURCE_SNAPSHOT'
AureaOS complete source snapshot
Location: /usr/src/aureaos
Contents: all tracked files from the exact clean Git commit archived by build-live-iso.sh.
Git metadata (.git directory) is intentionally not included; build provenance is recorded beside the ISO.
The source tree includes implementation, APIs, applications, tests, documentation, packaging, and design assets.
AUREAOS_SOURCE_SNAPSHOT
rm -rf "$SOURCE/target" "$CARGO_HOME" /tmp/rustup-init /root/.cargo /root/.rustup
# The byte-for-byte user-facing source archive lives separately at /usr/src/aureaos.
# Remove the disposable build copy so no compiler tree or build cache enters the ISO.
rm -rf -- "$SOURCE"
