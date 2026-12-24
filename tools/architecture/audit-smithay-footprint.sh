#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS — Smithay removal acceptance gate
# Copyright (C) 2026 Alessandro Ceccarelli
#
# Checks tracked manifests, the resolved lockfile and Rust source. The audit
# script is intentionally excluded from its own search. Historical documents
# are reviewed separately and must not be mistaken for active dependencies.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

failed=0

check_group() {
    local heading="$1"
    local pattern="$2"
    shift 2

    printf '\n=== %s ===\n' "$heading"
    if git grep -n -I -E -e "$pattern" -- "$@"; then
        failed=1
    else
        printf '%s\n' 'Clean.'
    fi
}

check_group 'Cargo manifests and lockfile' \
    '(^|[[:space:]])smithay(-client-toolkit)?([[:space:]]|=|")' \
    'Cargo.toml' '**/Cargo.toml' 'Cargo.lock'

check_group 'Rust source: Smithay crates, types and protocol delegation macros' \
    'smithay(::|[-_]|[[:space:]])|Smithay[A-Za-z_]*|delegate_(compositor|shm|seat|output|pointer|keyboard|data_device|xdg_shell|xdg_window|tablet_manager|pointer_gestures|cursor_shape)!' \
    '*.rs'

if (( failed != 0 )); then
    printf '\n%s\n' 'FAIL: Smithay footprint remains. Do not mark the removal complete.'
    exit 1
fi

printf '\n%s\n' 'PASS: no tracked Smithay dependency or Rust source footprint found.'
