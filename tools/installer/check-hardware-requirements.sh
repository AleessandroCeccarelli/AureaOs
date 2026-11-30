#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -Eeuo pipefail

# Coarse installer preflight. The compositor performs authoritative EGL/GLES
# and DRM/KMS presentation checks when the graphical session starts.
readonly RECOMMENDED_MEMORY_KIB=$((8 * 1024 * 1024))
CPUINFO_PATH="${AUREAOS_CPUINFO_PATH:-/proc/cpuinfo}"
MEMINFO_PATH="${AUREAOS_MEMINFO_PATH:-/proc/meminfo}"

failures=0
warnings=0

fail() {
  printf 'ERRORE: %s\n' "$*" >&2
  failures=$((failures + 1))
}

warn() {
  printf 'AVVISO: %s\n' "$*" >&2
  warnings=$((warnings + 1))
}

printf '%s\n' '===== Verifica requisiti hardware AureaOS ====='

if [[ "$(uname -m)" != "x86_64" ]]; then
  fail "AureaOS Roma 1.0 richiede architettura AMD64/x86-64; rilevata: $(uname -m)"
else
  echo "Architettura: AMD64"
fi

if [[ ! -r "$MEMINFO_PATH" ]]; then
  warn "Impossibile leggere la memoria di sistema da $MEMINFO_PATH"
else
  total_kib="$(awk '/^MemTotal:/ { print $2; exit }' "$MEMINFO_PATH")"
  if [[ ! "$total_kib" =~ ^[0-9]+$ ]]; then
    warn "Impossibile determinare la RAM disponibile"
  elif ((total_kib < RECOMMENDED_MEMORY_KIB)); then
    printf 'RAM rilevata: %.1f GiB\n' "$(awk -v kib="$total_kib" 'BEGIN { print kib / 1048576 }')"
    warn "8 GiB sono consigliati; sistemi con meno memoria richiedono una sessione ridotta e non sono ancora certificati"
  else
    printf 'RAM: %.1f GiB\n' "$(awk -v kib="$total_kib" 'BEGIN { print kib / 1048576 }')"
  fi
fi

DRI_PATH="${AUREAOS_DRI_PATH:-/dev/dri}"
shopt -s nullglob
drm_nodes=("$DRI_PATH"/card*)
shopt -u nullglob
if (("${#drm_nodes[@]}" == 0)); then
  fail "Nessun dispositivo DRM/KMS trovato in $DRI_PATH"
else
  printf 'DRM/KMS: %d dispositivo/i rilevato/i\n' "${#drm_nodes[@]}"
fi

# Do not gate installation on a renderer API loader. Smithay GLES2/EGL is the
# selected hardware path; the live compositor validates the real device,
# context, GBM allocator, buffer formats and KMS presentation combination.
echo "Grafica: DRM/KMS presente; EGL/GLES verrà verificato all’avvio del compositor"

if ((failures > 0)); then
  printf '\nInstallazione bloccata: %d requisito/i non soddisfatto/i.\n' "$failures" >&2
  exit 1
fi

cat <<'NOTICE'

Preflight superato.
NOTA: la presenza di DRM/KMS non certifica EGL/GLES, DMA-BUF, formati/modifier,
sincronizzazione o presentazione. Il compositor deve verificare queste capacità
sul dispositivo durante l'inizializzazione grafica.
NOTICE

if ((warnings > 0)); then
  printf 'Completato con %d avviso/i: la compatibilità finale non è certificata.\n' "$warnings"
fi
