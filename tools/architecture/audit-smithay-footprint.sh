#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS — Full-workspace Smithay footprint inventory
# Copyright (C) 2026 Alessandro Ceccarelli
#
# Reports direct dependency declarations, Rust imports/usages and lockfile
# packages. This is an inventory tool, not a migration gate: findings are
# expected until every consumer has moved to AureaOS-owned services.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

printf '%s\n' '=== Cargo manifests: Smithay dependencies ==='
if ! git grep -n -I -E '^[[:space:]]*(smithay|smithay-client-toolkit)[[:space:]]*=' -- '**/Cargo.toml' Cargo.toml; then
    printf '%s\n' 'None found.'
fi

printf '\n%s\n' '=== Rust sources: Smithay imports and macros ==='
if ! git grep -n -I -E 'smithay(::|_client_toolkit::)|use[[:space:]]+smithay|delegate_[a-z_]+!\(' -- '*.rs'; then
    printf '%s\n' 'None found.'
fi

printf '\n%s\n' '=== Cargo.lock: Smithay packages ==='
if ! git grep -n -I -E '^name = "smithay(-client-toolkit)?"$' -- Cargo.lock; then
    printf '%s\n' 'None found.'
fi

printf '\n%s\n' 'Inventory complete. Findings are not automatically safe to delete.'
printf '%s\n' 'Classify each use by owner, behavior, lifecycle and actual consumer before changing it.'
