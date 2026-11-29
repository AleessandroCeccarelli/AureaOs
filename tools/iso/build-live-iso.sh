#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -Eeuo pipefail

readonly SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
readonly REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd -P)"
readonly PROFILE_SOURCE="$SCRIPT_DIR/fedora"
OUTPUT_DIR="${OUTPUT_DIR:-$HOME/Documenti}"
BUILD_ROOT="${BUILD_ROOT:-${TMPDIR:-/var/tmp}/aureaos-kiwi-build-$(git -C "$REPO_ROOT" rev-parse --short=12 HEAD)}"

usage() {
    cat <<'USAGE'
Build the AureaOS Fedora 45 Live ISO with KIWI NG.

Usage:
  bash tools/iso/build-live-iso.sh

Environment:
  OUTPUT_DIR  ISO destination (default: ~/Documenti)
  BUILD_ROOT  Persistent build workspace (default: /var/tmp/aureaos-kiwi-build-<commit>)

The build snapshots the exact clean Git commit at launch. Failed workspaces and
KIWI logs are preserved. Choose a new BUILD_ROOT for a fresh attempt.
USAGE
}

if (($#)); then
    case "$1" in --help|-h) usage; exit 0 ;; *) echo "Unknown option: $1" >&2; usage >&2; exit 2 ;; esac
fi

for tool in git tar realpath flock sudo dnf sha256sum xorriso python3 find install stat awk date; do
    command -v "$tool" >/dev/null 2>&1 || { echo "Required Fedora host command not found: $tool" >&2; exit 1; }
done

if [[ -n "$(git -C "$REPO_ROOT" status --porcelain --untracked-files=all)" ]]; then
    echo "The repository has uncommitted or untracked changes; commit the intended source before building." >&2
    exit 1
fi

readonly SOURCE_COMMIT="$(git -C "$REPO_ROOT" rev-parse HEAD)"
readonly SOURCE_SHORT="${SOURCE_COMMIT:0:12}"
readonly SOURCE_BRANCH="$(git -C "$REPO_ROOT" branch --show-current)"
readonly SOURCE_REMOTE="$(git -C "$REPO_ROOT" remote get-url origin 2>/dev/null || true)"

[[ -d "$PROFILE_SOURCE" ]] || { echo "Fedora KIWI profile is missing: $PROFILE_SOURCE" >&2; exit 1; }
[[ -s "$PROFILE_SOURCE/config.xml" && -x "$PROFILE_SOURCE/config.sh" ]] || {
    echo "Fedora KIWI profile is incomplete." >&2
    exit 1
}

if [[ "$OUTPUT_DIR" != /* || "$BUILD_ROOT" != /* ]]; then
    echo "Output and build paths must be absolute." >&2
    exit 2
fi
OUTPUT_DIR="$(realpath -m -- "$OUTPUT_DIR")"
BUILD_ROOT="$(realpath -m -- "$BUILD_ROOT")"
case "$OUTPUT_DIR/" in "$REPO_ROOT/"*) echo "Output directory must be outside the repository." >&2; exit 2 ;; esac
case "$BUILD_ROOT/" in "$REPO_ROOT/"*) echo "Build directory must be outside the repository." >&2; exit 2 ;; esac

mkdir -p -- "$OUTPUT_DIR" "$(dirname -- "$BUILD_ROOT")"
exec 9>"$BUILD_ROOT.lock"
flock -n 9 || { echo "Another AureaOS build is using $BUILD_ROOT." >&2; exit 1; }

if [[ -e "$BUILD_ROOT" || -L "$BUILD_ROOT" ]]; then
    echo "Build workspace already exists: $BUILD_ROOT" >&2
    echo "Preserve it for diagnostics and choose a new BUILD_ROOT for a fresh build." >&2
    exit 1
fi
mkdir -p -- "$BUILD_ROOT"

cleanup_snapshot() {
    [[ -z "${SOURCE_SNAPSHOT:-}" ]] || rm -rf -- "$SOURCE_SNAPSHOT"
}
trap cleanup_snapshot EXIT

SOURCE_SNAPSHOT="$(mktemp -d "${TMPDIR:-/var/tmp}/aureaos-source-$SOURCE_SHORT.XXXXXX")"
git -C "$REPO_ROOT" archive --format=tar "$SOURCE_COMMIT" | tar -xf - -C "$SOURCE_SNAPSHOT"

DESCRIPTION="$BUILD_ROOT/description"
RESULT_DIR="$BUILD_ROOT/result"
mkdir -p "$DESCRIPTION/root/usr/src/aureaos" "$RESULT_DIR"
cp -a "$PROFILE_SOURCE/." "$DESCRIPTION/"
cp -a "$SOURCE_SNAPSHOT/." "$DESCRIPTION/root/usr/src/aureaos/"

# Record the exact source and builder provenance next to the retained workspace.
cat > "$BUILD_ROOT/build-provenance.txt" <<EOF
project=AureaOS
source_commit=$SOURCE_COMMIT
source_branch=$SOURCE_BRANCH
source_remote=$SOURCE_REMOTE
builder=KIWI NG
target_distribution=Fedora Linux 45
architecture=x86_64
image_type=hybrid-live-iso
bootloader=GRUB2
live_initrd=dracut-kiwi-live
EOF

if ! command -v kiwi-ng >/dev/null 2>&1; then
    echo "Installing the official Fedora KIWI NG build dependencies..."
    sudo dnf install -y kiwi kiwi-systemdeps distribution-gpg-keys kiwi-systemdeps-iso-media kiwi-systemdeps-bootloaders
fi
command -v kiwi-ng >/dev/null 2>&1 || { echo "kiwi-ng is still unavailable after dependency installation." >&2; exit 1; }

echo "AureaOS source commit: $SOURCE_COMMIT"
echo "KIWI description: $DESCRIPTION"
echo "Build workspace: $BUILD_ROOT"
echo "ISO destination: $OUTPUT_DIR"

sudo kiwi-ng --debug --logfile "$BUILD_ROOT/kiwi.log" system build \
    --description "$DESCRIPTION" \
    --target-dir "$RESULT_DIR"

mapfile -t ISO_FILES < <(find "$RESULT_DIR" -maxdepth 1 -type f -name '*.iso' -size +0c -print | sort)
if (("${#ISO_FILES[@]}" != 1)); then
    echo "Expected exactly one non-empty KIWI ISO; found ${#ISO_FILES[@]}." >&2
    find "$RESULT_DIR" -maxdepth 2 -type f -printf '%p (%s bytes)\n' >&2
    exit 1
fi
ISO_PATH="${ISO_FILES[0]}"

bash "$SCRIPT_DIR/tests/validate-live-image.sh" "$ISO_PATH"

# Verify the image's boot catalog and hybrid partition map before publishing.
ELTORITO_REPORT="$(xorriso -indev "$ISO_PATH" -report_el_torito as_mkisofs 2>&1)" || {
    echo "$ELTORITO_REPORT" >&2
    echo "Unable to inspect KIWI's El Torito boot catalog." >&2
    exit 1
}
grep -Eq -- '(^|[[:space:]])-b([[:space:]]|$)' <<<"$ELTORITO_REPORT" || {
    echo "$ELTORITO_REPORT" >&2
    echo "BIOS El Torito boot entry was not found." >&2
    exit 1
}
grep -Eq -- '(^|[[:space:]])-e([[:space:]]|$)' <<<"$ELTORITO_REPORT" || {
    echo "$ELTORITO_REPORT" >&2
    echo "UEFI El Torito boot entry was not found." >&2
    exit 1
}
SYSTEM_AREA_REPORT="$(xorriso -indev "$ISO_PATH" -report_system_area plain 2>&1)" || {
    echo "$SYSTEM_AREA_REPORT" >&2
    echo "Unable to inspect the ISO system area." >&2
    exit 1
}
grep -Eiq 'GPT|GUID Partition Table' <<<"$SYSTEM_AREA_REPORT" || {
    echo "$SYSTEM_AREA_REPORT" >&2
    echo "Hybrid GPT partition map was not detected." >&2
    exit 1
}

BUILD_ID="$(date -u +%Y%m%dT%H%M%SZ)-$SOURCE_SHORT"
CANDIDATE_NAME="AureaOS-$BUILD_ID.iso"
CANDIDATE="$OUTPUT_DIR/$CANDIDATE_NAME"
[[ ! -e "$CANDIDATE" ]] || { echo "Refusing to overwrite existing ISO: $CANDIDATE" >&2; exit 1; }
install -m 0644 "$ISO_PATH" "$CANDIDATE"
ISO_SHA256="$(sha256sum "$CANDIDATE" | awk '{print $1}')"
ISO_BYTES="$(stat -c '%s' "$CANDIDATE")"
export BUILD_ID SOURCE_COMMIT SOURCE_BRANCH ISO_SHA256 ISO_BYTES
printf '%s  %s\n' "$ISO_SHA256" "$CANDIDATE_NAME" > "$CANDIDATE.sha256"

python3 - "$OUTPUT_DIR/AureaOS-$BUILD_ID.manifest.json" <<'PY'
import json, os, sys
manifest = {
    "project": "AureaOS",
    "artifact": os.path.basename(sys.argv[1]).replace(".manifest.json", ".iso"),
    "build_id": os.environ["BUILD_ID"],
    "source_commit": os.environ["SOURCE_COMMIT"],
    "source_branch": os.environ["SOURCE_BRANCH"],
    "builder": "KIWI NG",
    "distribution": "Fedora Linux 45",
    "architecture": "x86_64",
    "image_type": "hybrid-live-iso",
    "bootloader": "GRUB2",
    "live_initrd": "dracut-kiwi-live",
    "validation": {
        "iso_non_empty": True,
        "el_torito_bios": True,
        "el_torito_uefi": True,
        "hybrid_gpt": True,
        "hardware_boot": "pending"
    },
    "size_bytes": int(os.environ["ISO_BYTES"]),
    "sha256": os.environ["ISO_SHA256"]
}
with open(sys.argv[1], "w", encoding="utf-8") as stream:
    json.dump(manifest, stream, indent=2, sort_keys=True)
    stream.write("\n")
PY

# Publish the convenience alias only after the uniquely named candidate and
# its structural checks have succeeded.
STABLE_TMP="$OUTPUT_DIR/.AureaOS.iso.tmp.$$"
install -m 0644 "$CANDIDATE" "$STABLE_TMP"
mv -f -- "$STABLE_TMP" "$OUTPUT_DIR/AureaOS.iso"
printf '%s  AureaOS.iso\n' "$ISO_SHA256" > "$OUTPUT_DIR/AureaOS.iso.sha256"

echo
echo "AureaOS Fedora Live ISO generated and structurally validated:"
echo "  Candidate: $CANDIDATE"
echo "  Stable:    $OUTPUT_DIR/AureaOS.iso"
echo "  Manifest:  $OUTPUT_DIR/AureaOS-$BUILD_ID.manifest.json"
echo "  Size:      $ISO_BYTES bytes"
echo "  SHA-256:   $ISO_SHA256"
echo "  Workspace: $BUILD_ROOT"
