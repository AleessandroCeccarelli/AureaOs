#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Exercise the installed-session wrapper with isolated DRM and desktop stubs.
set -Eeuo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)"
LAUNCHER="$ROOT_DIR/tools/iso/scripts/aurea-live-session"
TEMP="$(mktemp -d "${TMPDIR:-/tmp}/aurea-live-session-test.XXXXXX")"
trap 'rm -rf -- "$TEMP"' EXIT

mkdir -p "$TEMP/bin" "$TEMP/dev"
FAKE_DRI="$TEMP/dev/dri"
FAKE_TTY="$TEMP/tty"
DESKTOP_STUB="$TEMP/aurea-desktop"
TEST_LAUNCHER="$TEMP/aurea-live-session"
LOGGER_OUTPUT="$TEMP/logger.log"
DESKTOP_CALLED="$TEMP/desktop-called"

# Substitute only host-specific absolute paths. The actual launcher logic is
# executed unchanged, with a temporary DRM directory and a harmless desktop stub.
sed \
    -e "s@/dev/dri@$FAKE_DRI@g" \
    -e "s@/dev/tty@$FAKE_TTY@g" \
    -e "s@/usr/bin/aurea-desktop@$DESKTOP_STUB@g" \
    "$LAUNCHER" > "$TEST_LAUNCHER"
chmod 0755 "$TEST_LAUNCHER"

cat > "$TEMP/bin/logger" <<'LOGGER'
#!/bin/sh
printf '%s\n' "$*" >> "$LOGGER_OUTPUT"
LOGGER
cat > "$TEMP/bin/sleep" <<'SLEEP'
#!/bin/sh
# The startup timeout is exercised without slowing down the test suite.
exit 0
SLEEP
cat > "$DESKTOP_STUB" <<'DESKTOP'
#!/bin/sh
printf 'called\n' >> "$DESKTOP_CALLED"
exit "${DESKTOP_EXIT_STATUS:-0}"
DESKTOP
chmod 0755 "$TEMP/bin/logger" "$TEMP/bin/sleep" "$DESKTOP_STUB"

export PATH="$TEMP/bin:$PATH"
export LOGGER_OUTPUT DESKTOP_CALLED

assert_contains() {
    local needle="$1"
    local file="$2"
    if ! grep -Fq -- "$needle" "$file"; then
        printf 'Expected to find %q in %s\n' "$needle" "$file" >&2
        cat "$file" >&2 || true
        exit 1
    fi
}

# Missing DRM must fail before attempting to start the compositor.
rm -rf -- "$FAKE_DRI" "$LOGGER_OUTPUT" "$DESKTOP_CALLED"
set +e
"$TEST_LAUNCHER"
status=$?
set -e
[[ "$status" -eq 1 ]] || { printf 'Expected missing-DRM exit 1, got %s\n' "$status" >&2; exit 1; }
[[ ! -e "$DESKTOP_CALLED" ]] || { printf 'Desktop must not start without a DRM card\n' >&2; exit 1; }
assert_contains "directory appeared within the 15-second startup window" "$LOGGER_OUTPUT"

# A DRM card allows the desktop process to start and a clean exit is informational.
mkdir -p "$FAKE_DRI"
ln -s /dev/null "$FAKE_DRI/card0"
: > "$LOGGER_OUTPUT"
rm -f "$DESKTOP_CALLED"
export DESKTOP_EXIT_STATUS=0
"$TEST_LAUNCHER"
assert_contains "called" "$DESKTOP_CALLED"
assert_contains "stopped cleanly" "$LOGGER_OUTPUT"
if grep -Fq -- "priority err" "$LOGGER_OUTPUT"; then
    printf 'A clean desktop exit must not be logged as an error\n' >&2
    exit 1
fi

# An abnormal compositor exit must be returned and reported.
: > "$LOGGER_OUTPUT"
rm -f "$DESKTOP_CALLED"
export DESKTOP_EXIT_STATUS=7
set +e
"$TEST_LAUNCHER"
status=$?
set -e
[[ "$status" -eq 7 ]] || { printf 'Expected compositor exit 7, got %s\n' "$status" >&2; exit 1; }
assert_contains "compositor stopped with exit status 7" "$LOGGER_OUTPUT"
assert_contains "aurea-desktop.service journal" "$LOGGER_OUTPUT"

printf 'AureaOS live-session launcher behavior tests passed.\n'
