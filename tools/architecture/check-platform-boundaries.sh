#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS — Platform boundary guard
# Copyright (C) 2026 Alessandro Ceccarelli
#

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

failed=0

for manifest in \
    Aurea-APIs/aurea-desktop-api/Cargo.toml \
    Aurea-APIs/aurea-text-services/Cargo.toml
do
        failed=1
    fi
done

for source_dir in \
    Aurea-APIs/aurea-desktop-api/src \
    Aurea-APIs/aurea-text-services/src
do
        failed=1
    fi
done

if (( failed != 0 )); then
    printf '\nPlatform boundary check failed. Keep platform details inside adapters.\n' >&2
    printf 'Verifica dei confini piattaforma fallita. Mantieni i dettagli della piattaforma negli adattatori.\n' >&2
    exit 1
fi

printf 'Platform boundary check passed.\n'
printf 'Verifica dei confini piattaforma superata.\n'
