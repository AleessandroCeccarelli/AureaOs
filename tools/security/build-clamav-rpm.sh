#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build the isolated Aurea Shield ClamAV RPM from authenticated upstream sources.
set -Eeuo pipefail

readonly VERSION="1.5.5"
readonly ARCHIVE_SHA256="90284644e5568732c15fc4f4312fd0f09ac14c14e5b29fba3909d4da4e281b1e"
readonly JSONC_VERSION="0.18"
readonly JSONC_ARCHIVE_SHA256="876ab046479166b869afc6896d288183bbc0e5843f141200c677b3e8dfb11724"
readonly TALOS_PRIMARY_FINGERPRINT="5BADCA2665EF59DCF8A23D8B707F0DB480836771"
readonly SOURCE_URL="https://www.clamav.net/downloads/production/clamav-${VERSION}.tar.gz"
readonly SIGNATURE_URL="${SOURCE_URL}.sig"
readonly TALOS_KEY_URL="https://raw.githubusercontent.com/Cisco-Talos/clamav-documentation/main/src/manual/cisco-talos.gpg"
readonly JSONC_SOURCE_URL="https://s3.amazonaws.com/json-c_releases/releases/json-c-${JSONC_VERSION}.tar.gz"

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/../.." && pwd -P)"
SPEC="$REPO_ROOT/packaging/aurea-shield-clamav/aurea-shield-clamav.spec"
WORK_ROOT="${WORK_ROOT:-$HOME/aurea-shield-rpm-build}"
TOPDIR="$WORK_ROOT/rpmbuild"
DOWNLOADS="$WORK_ROOT/downloads"
GNUPG_HOME="$WORK_ROOT/gnupg"

fail() {
    printf 'Aurea Shield ClamAV RPM: %s\n' "$*" >&2
    exit 1
}

for tool in curl sha256sum gpg rpmbuild rpm; do
    command -v "$tool" >/dev/null 2>&1 || fail "required build tool is missing: $tool"
done
[[ -s "$SPEC" ]] || fail "RPM spec is missing: $SPEC"

PACKAGING_DIR="$REPO_ROOT/packaging/aurea-shield-clamav"
for source_file in clamd.conf freshclam.conf aurea-shield.sysusers.conf aurea-shield.tmpfiles.conf aurea-shield-clamd.service aurea-shield-freshclam.service aurea-shield-freshclam.timer; do
    [[ -s "$PACKAGING_DIR/$source_file" ]] || fail "RPM packaging source is missing: $PACKAGING_DIR/$source_file"
done

CURRENT_BRANCH="$(git -C "$REPO_ROOT" branch --show-current)"
[[ "$CURRENT_BRANCH" == "main" ]] || fail "builds must run from main; current branch is: ${CURRENT_BRANCH:-detached HEAD}"
[[ -z "$(git -C "$REPO_ROOT" status --porcelain --untracked-files=all)" ]] || \
    fail "repository must be clean before producing a release RPM"

install -d -m 0755 "$DOWNLOADS" "$TOPDIR/SOURCES" "$TOPDIR/SPECS" \
    "$TOPDIR/BUILD" "$TOPDIR/BUILDROOT" "$TOPDIR/RPMS" "$TOPDIR/SRPMS"
install -d -m 0700 "$GNUPG_HOME"

ARCHIVE="$DOWNLOADS/clamav-$VERSION.tar.gz"
SIGNATURE="$DOWNLOADS/clamav-$VERSION.tar.gz.sig"
TALOS_KEY="$DOWNLOADS/cisco-talos.gpg"
JSONC_ARCHIVE="$DOWNLOADS/json-c-$JSONC_VERSION.tar.gz"

curl --fail --location --retry 3 "$SOURCE_URL" --output "$ARCHIVE"
curl --fail --location --retry 3 "$SIGNATURE_URL" --output "$SIGNATURE"
curl --fail --location --retry 3 "$TALOS_KEY_URL" --output "$TALOS_KEY"
curl --fail --location --retry 3 "$JSONC_SOURCE_URL" --output "$JSONC_ARCHIVE"

ACTUAL_SHA256="$(sha256sum "$ARCHIVE" | awk '{print $1}')"
[[ "$ACTUAL_SHA256" == "$ARCHIVE_SHA256" ]] || fail "ClamAV source archive SHA-256 mismatch"
ACTUAL_JSONC_SHA256="$(sha256sum "$JSONC_ARCHIVE" | awk '{print $1}')"
[[ "$ACTUAL_JSONC_SHA256" == "$JSONC_ARCHIVE_SHA256" ]] || fail "json-c source archive SHA-256 mismatch"

gpg --homedir "$GNUPG_HOME" --batch --import "$TALOS_KEY" >/dev/null 2>&1
ACTUAL_PRIMARY_FINGERPRINT="$(
    gpg --homedir "$GNUPG_HOME" --batch --with-colons --fingerprint |
    awk -F: '$1 == "fpr" { print $10; exit }'
)"
[[ "$ACTUAL_PRIMARY_FINGERPRINT" == "$TALOS_PRIMARY_FINGERPRINT" ]] || \
    fail "Talos signing key fingerprint mismatch"

STATUS_FILE="$WORK_ROOT/gpg-verification.status"
if ! gpg --homedir "$GNUPG_HOME" --batch --status-fd=1 \
    --verify "$SIGNATURE" "$ARCHIVE" >"$STATUS_FILE" 2>&1; then
    cat "$STATUS_FILE" >&2
    fail "upstream ClamAV source signature verification failed"
fi
VALIDATED_PRIMARY_FINGERPRINT="$(
    awk '$2 == "VALIDSIG" { print $NF }' "$STATUS_FILE" | tail -n 1
)"
[[ "$VALIDATED_PRIMARY_FINGERPRINT" == "$TALOS_PRIMARY_FINGERPRINT" ]] || {
    cat "$STATUS_FILE" >&2
    fail "ClamAV source signature was not made by the pinned Talos primary key"
}

install -m 0644 "$ARCHIVE" "$TOPDIR/SOURCES/clamav-$VERSION.tar.gz"
install -m 0644 "$JSONC_ARCHIVE" "$TOPDIR/SOURCES/json-c-$JSONC_VERSION.tar.gz"
install -m 0644 "$SPEC" "$TOPDIR/SPECS/aurea-shield-clamav.spec"
install -m 0644 "$PACKAGING_DIR/clamd.conf" "$TOPDIR/SOURCES/clamd.conf"
install -m 0644 "$PACKAGING_DIR/freshclam.conf" "$TOPDIR/SOURCES/freshclam.conf"
install -m 0644 "$PACKAGING_DIR/aurea-shield.sysusers.conf" "$TOPDIR/SOURCES/aurea-shield.sysusers.conf"
install -m 0644 "$PACKAGING_DIR/aurea-shield.tmpfiles.conf" "$TOPDIR/SOURCES/aurea-shield.tmpfiles.conf"
install -m 0644 "$PACKAGING_DIR/aurea-shield-clamd.service" "$TOPDIR/SOURCES/aurea-shield-clamd.service"
install -m 0644 "$PACKAGING_DIR/aurea-shield-freshclam.service" "$TOPDIR/SOURCES/aurea-shield-freshclam.service"
install -m 0644 "$PACKAGING_DIR/aurea-shield-freshclam.timer" "$TOPDIR/SOURCES/aurea-shield-freshclam.timer"

printf 'Authenticated source: ClamAV %s\n' "$VERSION"
printf 'ClamAV SHA-256: %s\n' "$ACTUAL_SHA256"
printf 'Talos primary fingerprint: %s\n' "$ACTUAL_PRIMARY_FINGERPRINT"
printf 'Pinned build dependency: json-c %s (%s)\n' "$JSONC_VERSION" "$ACTUAL_JSONC_SHA256"
printf 'Building isolated Aurea Shield RPM...\n'

# Keep the build tree until the post-build feature checks have completed.
# Without --noclean, rpmbuild removes %{_builddir} before the checks below,
# making the generated-header validation fail after a successful RPM build.
rpmbuild -ba --noclean "$TOPDIR/SPECS/aurea-shield-clamav.spec" \
    --define "_topdir $TOPDIR"

CLAMAV_CONFIG_HEADER="$(find "$TOPDIR/BUILD" -type f -name clamav-config.h -print -quit)"
[[ -n "$CLAMAV_CONFIG_HEADER" ]] || fail "ClamAV build did not produce clamav-config.h"
grep -Fqx '#define HAVE_FD_PASSING 1' "$CLAMAV_CONFIG_HEADER" || \
    fail "ClamAV was built without HAVE_FD_PASSING; Aurea Shield requires Unix FILDES"

printf '\nRPM artifacts:\n'
find "$TOPDIR/RPMS" "$TOPDIR/SRPMS" -type f -name '*.rpm' -print | sort
