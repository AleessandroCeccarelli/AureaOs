#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# AureaOS — Platform boundary guard
# Copyright (C) 2026 Alessandro Ceccarelli
#
# EN: Public contracts and reusable text services must not depend on Smithay.
# IT: I contratti pubblici e i servizi testo riutilizzabili non devono dipendere da Smithay.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

failed=0

for manifest in \
    Aurea-APIs/aurea-desktop-api/Cargo.toml \
    Aurea-APIs/aurea-text-services/Cargo.toml
do
    if grep -nE '^[[:space:]]*(smithay|smithay[[:space:]]*=)' "$manifest"; then
        printf 'ERROR: Smithay dependency is forbidden in %s\n' "$manifest" >&2
        printf 'ERRORE: la dipendenza Smithay non è consentita in %s\n' "$manifest" >&2
        failed=1
    fi
done

for source_dir in \
    Aurea-APIs/aurea-desktop-api/src \
    Aurea-APIs/aurea-text-services/src
do
    if grep -R -n --include='*.rs' 'smithay::' "$source_dir"; then
        printf 'ERROR: Smithay types leaked into %s\n' "$source_dir" >&2
        printf 'ERRORE: tipi Smithay fuoriusciti in %s\n' "$source_dir" >&2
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
