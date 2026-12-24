#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS — Smithay removal acceptance gate
# Copyright (C) 2026 Alessandro Ceccarelli
#
# This gate covers server and client toolkit dependencies. It deliberately
# checks tracked repository content so removed files cannot remain hidden in
# manifests, source modules or the resolved dependency graph.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

failed=0

report_matches() {
    local heading="$1"
    shift
    printf '\n=== %s ===\n' "$heading"
    if git grep -n -I -E "$@" -- .; then
        failed=1
    else
        printf '%s\n' 'Clean.'
    fi
}

report_matches 'Cargo manifests and lockfile' \
    '(^|[[:space:]])smithay(-client-toolkit)?([[:space:]]|=|")'

report_matches 'Rust source: framework crates, types, macros and adapters' \
    'smithay(::|[-_]|[[:space:]])|Smithay[A-Za-z_]*|delegate_[a-z_]+!'

if (( failed != 0 )); then
    printf '\n%s\n' 'FAIL: Smithay footprint remains. Do not mark the removal complete.'
    exit 1
fi

printf '\n%s\n' 'PASS: no tracked Smithay dependency or source footprint found.'
