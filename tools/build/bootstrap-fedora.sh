#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Prepare the Fedora root tree from the versioned KIWI image description.
set -Eeuo pipefail

usage() {
    echo "Usage: $0 --description ABSOLUTE_DIR --root ABSOLUTE_DIR [--logfile ABSOLUTE_FILE]" >&2
    exit 2
}
fail() { echo "AureaOS Fedora bootstrap: $*" >&2; exit 1; }

DESCRIPTION=""
ROOT=""
LOGFILE=""
while (($#)); do
    case "$1" in
        --description|--root|--logfile)
            (($# >= 2)) || usage
            case "$1" in
                --description) [[ -z "$DESCRIPTION" ]] || usage; DESCRIPTION="$2" ;;
                --root) [[ -z "$ROOT" ]] || usage; ROOT="$2" ;;
                --logfile) [[ -z "$LOGFILE" ]] || usage; LOGFILE="$2" ;;
            esac
            shift 2
            ;;
        *) usage ;;
    esac
done
[[ -n "$DESCRIPTION" && -n "$ROOT" ]] || usage
[[ "$DESCRIPTION" == /* && "$ROOT" == /* ]] || fail "description and root paths must be absolute"
[[ -s "$DESCRIPTION/config.xml" ]] || fail "KIWI config.xml is missing"
[[ -x "$DESCRIPTION/config.sh" ]] || fail "KIWI config.sh is missing or not executable"
[[ ! -e "$ROOT" && ! -L "$ROOT" ]] || fail "refusing to overwrite an existing root tree: $ROOT"
command -v sudo >/dev/null 2>&1 || fail "sudo is required"
command -v kiwi-ng >/dev/null 2>&1 || fail "kiwi-ng is missing; install Fedora package kiwi-cli"

KIWI_COMPAT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../iso/kiwi-compat" && pwd -P)"
[[ -s "$KIWI_COMPAT_DIR/sitecustomize.py" ]] || fail "Fedora 45 KIWI compatibility shim is missing"
mkdir -p "$(dirname "$ROOT")"
if [[ -n "$LOGFILE" ]]; then
    mkdir -p "$(dirname "$LOGFILE")"
    sudo env PYTHONPATH="$KIWI_COMPAT_DIR" kiwi-ng --debug --logfile "$LOGFILE" system prepare --description "$DESCRIPTION" --root "$ROOT"
else
    sudo env PYTHONPATH="$KIWI_COMPAT_DIR" kiwi-ng --debug system prepare --description "$DESCRIPTION" --root "$ROOT"
fi

[[ -s "$ROOT/etc/os-release" ]] || fail "prepared root tree has no os-release metadata"
[[ -x "$ROOT/usr/local/bin/aurea-desktop" ]] || fail "AureaOS desktop binary was not installed by config.sh"
[[ -s "$ROOT/etc/systemd/system/aurea-desktop.service" ]] || fail "AureaOS desktop service was not installed"
[[ -d "$ROOT/image" ]] || fail "KIWI image metadata directory is missing"
echo "AureaOS Fedora root tree prepared successfully: $ROOT"
