#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build AureaOS from a clean Git snapshot using Fedora 45 + KIWI NG.
set -Eeuo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd -P)"
readonly SCRIPT_DIR REPO_ROOT
readonly PROFILE_SOURCE="$SCRIPT_DIR/fedora"
OUTPUT_DIR="${OUTPUT_DIR:-$HOME/Documenti}"
BUILD_ROOT="${BUILD_ROOT:-/var/tmp/aureaos-kiwi-build-$(git -C "$REPO_ROOT" rev-parse --short=12 HEAD)}"
RESUME="${RESUME:-0}"

usage() {
    cat <<'USAGE'
Build AureaOS Roma 1.0 Live ISO with Fedora 45 and KIWI NG.

Usage:
  bash tools/iso/build-live-iso.sh

Environment:
  OUTPUT_DIR  ISO destination (default: ~/Documenti)
  BUILD_ROOT  Persistent workspace (default: /var/tmp/aureaos-kiwi-build-<commit>)
  RESUME=1    Reuse a root tree whose KIWI prepare phase completed successfully

The build snapshots the exact clean Git commit at launch. Failed workspaces and
logs are preserved. If the root preparation completed but ISO creation failed,
retry with RESUME=1 and the same BUILD_ROOT.
USAGE
}

if (($#)); then
    case "$1" in --help|-h) usage; exit 0 ;; *) echo "Unknown option: $1" >&2; usage >&2; exit 2 ;; esac
fi

for tool in git tar realpath flock sudo dnf rpm uname sha256sum python3 find install stat awk date strings df; do
    command -v "$tool" >/dev/null 2>&1 || { echo "Required Fedora host command not found: $tool" >&2; exit 1; }
done

[[ "$(uname -m)" == "x86_64" ]] || {
    echo "AureaOS Roma 1.0 ISO builds currently require an x86_64 Fedora host." >&2
    exit 1
}

[[ -r /etc/os-release ]] || {
    echo "Cannot identify the build host: /etc/os-release is missing." >&2
    exit 1
}
# shellcheck disable=SC1091
. /etc/os-release
if [[ "${ID:-}" != "fedora" || "${VERSION_ID:-}" != "45" ]]; then
    echo "AureaOS Roma 1.0 ISO builds require Fedora Linux 45 x86_64; detected ${PRETTY_NAME:-unknown}." >&2
    echo "Upgrade the build host to Fedora 45 before running the ISO factory." >&2
    exit 1
fi

# Install the complete, explicit host toolchain when any required executable
# or KIWI entry point is missing. Checking only kiwi-ng was insufficient:
# an existing partial KIWI installation could lack xorriso or unsquashfs.
HOST_TOOLS=(git tar realpath flock sha256sum xorriso python3 find install stat awk date strings df unsquashfs kiwi-ng mdir lsinitrd rpm lddtree systemd-analyze qemu-system-x86_64 qemu-img)
HOST_TOOLS_MISSING=0
for tool in "${HOST_TOOLS[@]}"; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        HOST_TOOLS_MISSING=1
        break
    fi
done
QEMU_SDL_MISSING=0
if ((HOST_TOOLS_MISSING == 0)); then
    QEMU_DISPLAY_BACKENDS="$(qemu-system-x86_64 -display help 2>&1 || true)"
    if ! grep -Eq '(^|[[:space:]])sdl([[:space:]]|$)' <<<"$QEMU_DISPLAY_BACKENDS"; then
        QEMU_SDL_MISSING=1
    fi
fi
if ((HOST_TOOLS_MISSING || QEMU_SDL_MISSING)); then
    echo "Installing the Fedora KIWI NG toolchain and minimal SDL-based QEMU UEFI diagnostic components..."
    sudo dnf install -y git tar coreutils util-linux findutils gawk python3 binutils \
        kiwi-cli kiwi-systemdeps kiwi-systemdeps-iso-media \
        kiwi-systemdeps-bootloaders distribution-gpg-keys xorriso squashfs-tools mtools dracut rpm pax-utils systemd qemu-system-x86-core qemu-ui-sdl qemu-device-display-virtio-vga qemu-img edk2-ovmf
fi

for tool in "${HOST_TOOLS[@]}"; do
    command -v "$tool" >/dev/null 2>&1 || {
        echo "Required Fedora host command is still missing after dependency installation: $tool" >&2
        exit 1
    }
done
QEMU_DISPLAY_BACKENDS="$(qemu-system-x86_64 -display help 2>&1 || true)"
grep -Eq '(^|[[:space:]])sdl([[:space:]]|$)' <<<"$QEMU_DISPLAY_BACKENDS" || {
    echo "QEMU SDL display backend is missing; install Fedora's qemu-ui-sdl package." >&2
    exit 1
}

if [[ -n "$(git -C "$REPO_ROOT" status --porcelain --untracked-files=all)" ]]; then
    echo "The repository has uncommitted or untracked changes; commit the intended source before building." >&2
    exit 1
fi

SOURCE_COMMIT="$(git -C "$REPO_ROOT" rev-parse HEAD)"
SOURCE_SHORT="${SOURCE_COMMIT:0:12}"
SOURCE_BRANCH="$(git -C "$REPO_ROOT" branch --show-current)"
if [[ "$SOURCE_BRANCH" != "main" ]]; then
    echo "AureaOS ISO builds must use the main branch; detected: ${SOURCE_BRANCH:-detached HEAD}." >&2
    exit 1
fi
SOURCE_REMOTE="$(git -C "$REPO_ROOT" remote get-url origin 2>/dev/null || true)"

# `git archive` does not materialize gitlinks (submodules). Refuse to produce
# an image that claims to contain the complete repository while silently
# omitting a submodule's working tree.
if git -C "$REPO_ROOT" ls-files --stage | awk '$1 == "160000" { found = 1 } END { exit !found }'; then
    echo "The repository contains Git submodules; git archive would omit their contents from the Live image." >&2
    echo "Vendor the required source into the repository before building the complete-source ISO." >&2
    exit 1
fi


[[ -d "$PROFILE_SOURCE" ]] || { echo "Fedora KIWI profile is missing: $PROFILE_SOURCE" >&2; exit 1; }
[[ -s "$PROFILE_SOURCE/config.xml" && -s "$PROFILE_SOURCE/config.sh" && -s "$PROFILE_SOURCE/post_bootstrap.sh" ]] || {
    echo "Fedora KIWI profile is incomplete: config.xml, config.sh and the mandatory post_bootstrap.sh policy hook are required." >&2
    exit 1
}
[[ -f "$SCRIPT_DIR/../build/bootstrap-fedora.sh" ]] || {
    echo "Fedora root bootstrap script is missing." >&2
    exit 1
}

for path in "$OUTPUT_DIR" "$BUILD_ROOT"; do
    [[ "$path" == /* ]] || { echo "Output and build paths must be absolute." >&2; exit 2; }
done
OUTPUT_DIR="$(realpath -m -- "$OUTPUT_DIR")"
BUILD_ROOT="$(realpath -m -- "$BUILD_ROOT")"
case "$OUTPUT_DIR/" in "$REPO_ROOT/"*) echo "Output directory must be outside the repository." >&2; exit 2 ;; esac
case "$BUILD_ROOT/" in "$REPO_ROOT/"*) echo "Build directory must be outside the repository." >&2; exit 2 ;; esac

mkdir -p -- "$OUTPUT_DIR" "$(dirname -- "$BUILD_ROOT")"
# Root trees, Cargo release artifacts, the repository snapshot, and final ISO
# validation need several gigabytes. TMPDIR may be a small tmpfs, so never use
# it implicitly for this persistent workspace and reject undersized filesystems
# before KIWI starts downloading packages or compiling Rust.
BUILD_SPACE_PATH="$BUILD_ROOT"
[[ -e "$BUILD_SPACE_PATH" ]] || BUILD_SPACE_PATH="$(dirname -- "$BUILD_ROOT")"
AVAILABLE_BUILD_BYTES="$(df -Pk -- "$BUILD_SPACE_PATH" | awk 'NR == 2 { print $4 * 1024; exit }')"
MIN_BUILD_BYTES=$((20 * 1024 * 1024 * 1024))
[[ "$AVAILABLE_BUILD_BYTES" =~ ^[0-9]+$ ]] || { echo "Cannot determine available space for build workspace: $BUILD_SPACE_PATH" >&2; exit 1; }
if ((AVAILABLE_BUILD_BYTES < MIN_BUILD_BYTES)); then
    printf 'Build workspace filesystem has only %s bytes free; at least %s bytes are required: %s\n' \
        "$AVAILABLE_BUILD_BYTES" "$MIN_BUILD_BYTES" "$BUILD_SPACE_PATH" >&2
    exit 1
fi
exec 9>"$BUILD_ROOT.lock"
flock -n 9 || { echo "Another AureaOS build is using $BUILD_ROOT." >&2; exit 1; }

if ! command -v kiwi-ng >/dev/null 2>&1; then
    echo "Installing Fedora's supported KIWI NG build and ISO dependencies..."
    sudo dnf install -y kiwi-cli kiwi-systemdeps kiwi-systemdeps-iso-media \
        kiwi-systemdeps-bootloaders distribution-gpg-keys xorriso squashfs-tools
fi
command -v kiwi-ng >/dev/null 2>&1 || { echo "kiwi-ng is still unavailable after dependency installation." >&2; exit 1; }

DESCRIPTION="$BUILD_ROOT/description"
ROOT_TREE="$BUILD_ROOT/root"
PROVENANCE="$BUILD_ROOT/build-provenance.txt"
PREPARED_MARKER="$BUILD_ROOT/.aureaos-prepare-complete"

if [[ "$RESUME" == "1" ]]; then
    [[ -d "$BUILD_ROOT" && -s "$PROVENANCE" && -f "$PREPARED_MARKER" ]] || {
        echo "Cannot resume: no successfully prepared KIWI root tree exists in $BUILD_ROOT." >&2
        exit 1
    }
    # A resume intentionally reuses the already prepared source snapshot.
    # The current checkout may contain fixes to the build/validation procedure;
    # the image provenance must continue to identify the source used to create
    # the prepared root, not the newer build-script commit.
    PREPARED_SOURCE_COMMIT="$(sed -n 's/^source_commit=//p' "$PROVENANCE")"
    [[ "$PREPARED_SOURCE_COMMIT" =~ ^[0-9a-f]{40}$ ]] || {
        echo "Cannot resume: prepared source commit is missing or invalid." >&2
        exit 1
    }
    SOURCE_COMMIT="$PREPARED_SOURCE_COMMIT"
    SOURCE_SHORT="${SOURCE_COMMIT:0:12}"
    SOURCE_BRANCH="$(sed -n 's/^source_branch=//p' "$PROVENANCE")"
    SOURCE_REMOTE="$(sed -n 's/^source_remote=//p' "$PROVENANCE")"
    [[ -s "$DESCRIPTION/config.xml" && -d "$ROOT_TREE/image" ]] || {
        echo "Cannot resume: KIWI description or prepared root metadata is missing." >&2
        exit 1
    }
    # KIWI system create reads the normalized config stored inside the
    # prepared root, not only description/config.xml. When resuming after a
    # boot profile fix, synchronize bootloader and kernel command-line settings
    # so the generated ISO does not silently retain stale values.
    sudo python3 - "$PROFILE_SOURCE/config.xml" "$ROOT_TREE/image/config.xml" <<'PY'
import os
import sys
import tempfile
import xml.etree.ElementTree as ET

profile_path, prepared_path = sys.argv[1:]
profile = ET.parse(profile_path).getroot()
prepared_tree = ET.parse(prepared_path)
prepared = prepared_tree.getroot()
profile_type = profile.find("./preferences/type")
prepared_type = prepared.find("./preferences/type")
profile_bootloader = profile.find("./preferences/type/bootloader")
prepared_bootloader = prepared.find("./preferences/type/bootloader")
if any(node is None for node in (profile_type, prepared_type, profile_bootloader, prepared_bootloader)):
    raise SystemExit("AureaOS ISO resume: GRUB bootloader element is missing")
prepared_type.set("kernelcmdline", profile_type.get("kernelcmdline", ""))
# Keep ISO primary-volume and publisher identity synchronized on RESUME too.
for attribute in ("volid", "application_id", "publisher"):
    value = profile_type.get(attribute)
    if value is None:
        prepared_type.attrib.pop(attribute, None)
    else:
        prepared_type.set(attribute, value)
prepared_bootloader.attrib.clear()
prepared_bootloader.attrib.update(profile_bootloader.attrib)
directory = os.path.dirname(prepared_path)
fd, temporary_path = tempfile.mkstemp(prefix=".config.xml.", dir=directory)
try:
    with os.fdopen(fd, "wb") as stream:
        prepared_tree.write(stream, encoding="utf-8", xml_declaration=True)
    os.replace(temporary_path, prepared_path)
except BaseException:
    try:
        os.unlink(temporary_path)
    except FileNotFoundError:
        pass
    raise
print("Synchronized prepared KIWI boot settings:", f"kernelcmdline={profile_type.get('kernelcmdline', '')}", " ".join(f"{key}={value}" for key, value in profile_bootloader.attrib.items()))
PY
else
    if [[ -e "$BUILD_ROOT" || -L "$BUILD_ROOT" ]]; then
        echo "Build workspace already exists: $BUILD_ROOT" >&2
        echo "Preserve it for diagnostics. Use RESUME=1 only if prepare completed, or choose a new BUILD_ROOT." >&2
        exit 1
    fi
    mkdir -p -- "$BUILD_ROOT"

    SOURCE_SNAPSHOT="$(mktemp -d "/var/tmp/aureaos-source-$SOURCE_SHORT.XXXXXX")"
    trap 'rm -rf -- "$SOURCE_SNAPSHOT"' EXIT
    git -C "$REPO_ROOT" archive --format=tar "$SOURCE_COMMIT" | tar -xf - -C "$SOURCE_SNAPSHOT"

    mkdir -p "$DESCRIPTION/root/usr/src/aureaos"
    mkdir -p "$DESCRIPTION/root/var/lib/aureaos-build-source"
    cp -a "$PROFILE_SOURCE/." "$DESCRIPTION/"
    chmod 0755 "$DESCRIPTION/config.sh"
    # Preserve one byte-for-byte repository snapshot for users and build from
    # a separate disposable copy. KIWI config.sh generates assets in its SOURCE
    # tree; building in the preserved tree would invalidate the source manifest.
    cp -a "$SOURCE_SNAPSHOT/." "$DESCRIPTION/root/usr/src/aureaos/"
    cp -a "$SOURCE_SNAPSHOT/." "$DESCRIPTION/root/var/lib/aureaos-build-source/"

    # Produce a checksum manifest from the exact clean Git archive before
    # KIWI runs any build-time asset generators inside the copied source tree.
    # This lets the final ISO validator prove that every archived repository
    # file survived image assembly, not merely a handful of representative paths.
    install -d -m 0755 "$DESCRIPTION/root/usr/share/aureaos"
    (
        cd "$SOURCE_SNAPSHOT"
        find . \( -type f -o -type l \) -print0 | sort -z | xargs -0 -r sha256sum
    ) > "$DESCRIPTION/root/usr/share/aureaos/source-snapshot.sha256"
    [[ -s "$DESCRIPTION/root/usr/share/aureaos/source-snapshot.sha256" ]] || {
        echo "The clean AureaOS Git archive produced an empty source checksum manifest." >&2
        exit 1
    }

    rm -rf -- "$SOURCE_SNAPSHOT"
    trap - EXIT

    cat > "$PROVENANCE" <<EOF
project=AureaOS
source_commit=$SOURCE_COMMIT
source_branch=$SOURCE_BRANCH
source_remote=$SOURCE_REMOTE
builder=KIWI NG
target_distribution=Fedora Linux 45
architecture=x86_64
image_type=uefi-live-iso
bootloader=GRUB2-UEFI
live_initrd=dracut-kiwi-live
EOF

    echo "Preparing the Fedora root tree through KIWI NG..."
    bash "$SCRIPT_DIR/../build/bootstrap-fedora.sh" \
        --description "$DESCRIPTION" \
        --root "$ROOT_TREE" \
        --logfile "$BUILD_ROOT/prepare.log"
    touch "$PREPARED_MARKER"
fi

# KIWI removes build-only development packages after config.sh. DNF5 can
# consequently autoremove libinput, even though it is also a required runtime
# dependency for the native AureaOS input service. Restore the runtime closure after
# KIWI prepare so it survives into the final Live root. veritysetup is needed
# by the kiwi-live dracut module for dm-verity support.
RUNTIME_PACKAGES=(veritysetup libinput pam)
echo "Ensuring Fedora Live boot and input runtime packages are present..."
sudo dnf --installroot="$ROOT_TREE" --releasever=45 install -y "${RUNTIME_PACKAGES[@]}"
for package in "${RUNTIME_PACKAGES[@]}"; do
    sudo rpm --root "$ROOT_TREE" -q "$package" >/dev/null || {
        echo "Required Fedora runtime package is missing after installation: $package" >&2
        exit 1
    }
done
[[ -x "$ROOT_TREE/usr/bin/veritysetup" ]] || {
    echo "Fedora veritysetup package did not provide /usr/bin/veritysetup." >&2
    exit 1
}

RESULT_DIR="$BUILD_ROOT/result-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "$RESULT_DIR"

echo "AureaOS source commit: $SOURCE_COMMIT"
echo "KIWI description: $DESCRIPTION"
echo "Prepared root: $ROOT_TREE"
echo "Build workspace: $BUILD_ROOT"
echo "ISO destination: $OUTPUT_DIR"

KIWI_COMPAT_DIR="$SCRIPT_DIR/kiwi-compat"
[[ -s "$KIWI_COMPAT_DIR/sitecustomize.py" ]] || { echo "Fedora 45 KIWI compatibility shim is missing." >&2; exit 1; }
sudo env PYTHONPATH="$KIWI_COMPAT_DIR" kiwi-ng --debug --logfile "$BUILD_ROOT/create-$(basename "$RESULT_DIR").log" \
    system create --root "$ROOT_TREE" --target-dir "$RESULT_DIR"

mapfile -t ISO_FILES < <(find "$RESULT_DIR" -maxdepth 1 -type f -name '*.iso' -size +0c -print | sort)
if (("${#ISO_FILES[@]}" != 1)); then
    echo "Expected exactly one non-empty KIWI ISO; found ${#ISO_FILES[@]}." >&2
    find "$RESULT_DIR" -maxdepth 2 -type f -printf '%p (%s bytes)\n' >&2
    exit 1
fi
ISO_PATH="${ISO_FILES[0]}"

# Validate the actual generated UEFI Live image before publishing any artifact.
# This is a production integrity gate, not a test suite.
VALIDATOR="$SCRIPT_DIR/validate-live-image.sh"
[[ -s "$VALIDATOR" ]] || { echo "Structural ISO validator is missing: $VALIDATOR" >&2; exit 1; }
echo "Validating the generated Fedora UEFI Live ISO and AureaOS payload..."
TMPDIR="$BUILD_ROOT" bash "$VALIDATOR" "$ISO_PATH"
echo "Structural ISO validation completed successfully."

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
    "image_type": "uefi-live-iso",
    "bootloader": "GRUB2-UEFI",
    "live_initrd": "dracut-kiwi-live",
    "size_bytes": int(os.environ["ISO_BYTES"]),
    "sha256": os.environ["ISO_SHA256"],
    "structural_validation": "passed"
}
with open(sys.argv[1], "w", encoding="utf-8") as stream:
    json.dump(manifest, stream, indent=2, sort_keys=True)
    stream.write("\n")
PY

STABLE_TMP="$OUTPUT_DIR/.AureaOS.iso.tmp.$$"
install -m 0644 "$CANDIDATE" "$STABLE_TMP"
mv -f -- "$STABLE_TMP" "$OUTPUT_DIR/AureaOS.iso"
printf '%s  AureaOS.iso\n' "$ISO_SHA256" > "$OUTPUT_DIR/AureaOS.iso.sha256"

echo
echo "AureaOS Fedora Live ISO generated:"
echo "  Candidate: $CANDIDATE"
echo "  Stable:    $OUTPUT_DIR/AureaOS.iso"
echo "  Manifest:  $OUTPUT_DIR/AureaOS-$BUILD_ID.manifest.json"
echo "  Size:      $ISO_BYTES bytes"
echo "  SHA-256:   $ISO_SHA256"
echo "  Workspace: $BUILD_ROOT"

