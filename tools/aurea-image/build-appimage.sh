#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
APP_ROOT="$ROOT/tools/aurea-image"
DIST_ROOT="$APP_ROOT/dist"
WORK_ROOT="$APP_ROOT/.build"
APPDIR="$WORK_ROOT/AureaImage.AppDir"
APP_NAME="Aurea-Image"
ARCH="${ARCH:-x86_64}"
APPIMAGETOOL="${APPIMAGETOOL:-}"

case "$ARCH" in
  x86_64|aarch64) ;;
  *) echo "Unsupported ARCH: $ARCH (supported: x86_64, aarch64)" >&2; exit 2 ;;
esac

if [[ -z "$APPIMAGETOOL" ]]; then
  echo "Set APPIMAGETOOL to a local AppImageKit appimagetool executable." >&2
  echo "Download it from the official AppImage/appimagetool releases." >&2
  exit 2
fi
if [[ ! -x "$APPIMAGETOOL" ]]; then
  echo "APPIMAGETOOL is not executable: $APPIMAGETOOL" >&2
  exit 2
fi

command -v python3 >/dev/null || { echo "python3 is required" >&2; exit 2; }
HOST_ARCH="$(uname -m)"
case "$ARCH:$HOST_ARCH" in
  x86_64:x86_64|aarch64:aarch64) ;;
  *) echo "Build must run natively: requested $ARCH, host is $HOST_ARCH" >&2; exit 2 ;;
esac
mkdir -p "$WORK_ROOT"
python3 -m venv "$WORK_ROOT/venv"
"$WORK_ROOT/venv/bin/python" -m pip install --upgrade pip
"$WORK_ROOT/venv/bin/python" -m pip install -r "$APP_ROOT/requirements-build.txt"

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/share/icons/hicolor/scalable/apps" "$APPDIR/usr/share/applications" "$DIST_ROOT"

(
  cd "$APP_ROOT"
  "$WORK_ROOT/venv/bin/python" -m PyInstaller \
    --noconfirm --clean --windowed --onefile \
    --name aurea-image \
    --add-data "aurea-image.desktop:." \
    aurea_image.py
)

mkdir -p "$APPDIR/usr/bin"
install -m 0755 "$APP_ROOT/dist/aurea-image" "$APPDIR/usr/bin/aurea-image"
install -m 0644 "$APP_ROOT/aurea-image.desktop" "$APPDIR/$APP_NAME.desktop"
install -m 0644 "$APP_ROOT/aurea-image.desktop" "$APPDIR/usr/share/applications/$APP_NAME.desktop"
sed -i 's|^Exec=.*|Exec=aurea-image|' "$APPDIR/$APP_NAME.desktop" "$APPDIR/usr/share/applications/$APP_NAME.desktop"

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/aurea-image" "$@"
APPRUN
chmod 0755 "$APPDIR/AppRun"

cat > "$APPDIR/AppImage.svg" <<'ICON'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
  <path fill="#1689DC" d="M20 20h88v88H20z" opacity=".0"/>
  <path fill="none" stroke="#1689DC" stroke-width="8" stroke-linecap="round" stroke-linejoin="round" d="M18 26h92v76H18zM18 44h92"/>
  <path fill="none" stroke="#1689DC" stroke-width="8" stroke-linecap="round" stroke-linejoin="round" d="m34 60 17 12-17 12m32 0h25"/>
</svg>
ICON
install -m 0644 "$APPDIR/AppImage.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/aurea-image.svg"
ln -sf aurea-image.svg "$APPDIR/.DirIcon"

export ARCH
"$APPIMAGETOOL" "$APPDIR" "$DIST_ROOT/$APP_NAME-$ARCH.AppImage"
chmod 0755 "$DIST_ROOT/$APP_NAME-$ARCH.AppImage"
echo "Created: $DIST_ROOT/$APP_NAME-$ARCH.AppImage"
