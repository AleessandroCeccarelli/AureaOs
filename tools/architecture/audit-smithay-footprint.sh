#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS — complete Smithay removal acceptance gate
# Copyright (C) 2026 Alessandro Ceccarelli
#
# The removal is complete only when no tracked repository file retains a
# Smithay dependency, import, implementation, generated lockfile entry,
# operational reference, or obsolete architectural contract. This deliberately
# includes documentation: stale instructions are part of the migration debt.
# The gate excludes only itself so its own diagnostic strings do not match.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

pattern='[Ss][Mm][Ii][Tt][Hh][Aa][Yy]'

printf '%s\n' '=== Repository-wide Smithay footprint ==='
if git grep -n -I -E -e "$pattern" -- . ':!tools/architecture/audit-smithay-footprint.sh'; then
    printf '\n%s\n' 'FAIL: repository still contains Smithay references.'
    printf '%s\n' 'Remove or rewrite every reported source, manifest, lockfile, script and documentation reference.'
    exit 1
fi

printf '\n%s\n' 'PASS: no tracked Smithay footprint remains.'
