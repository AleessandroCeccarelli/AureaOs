#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -Eeuo pipefail

# AureaOS installation preflight. This checks host CPU/RAM and DRM/KMS
# device presence. EGL/GLES initialization is validated by the compositor.
readonly MIN_MEMORY_KIB=$((8 * 1024 * 1024))
CPUINFO_PATH="${AUREAOS_CPUINFO_PATH:-/proc/cpuinfo}"
MEMINFO_PATH="${AUREAOS_MEMINFO_PATH:-/proc/meminfo}"

failures=0

fail() {
  printf 'ERRORE: %s\n' "$*" >&2
  failures=$((failures + 1))
}

printf '%s\n' '===== Verifica requisiti hardware AureaOS ====='

if [[ "$(uname -m)" != "x86_64" ]]; then
  fail "AureaOS richiede architettura AMD64/x86-64; rilevata: $(uname -m)"
else
  echo "Architettura: AMD64"
fi

if [[ ! -r "$CPUINFO_PATH" ]]; then
  fail "Impossibile leggere le funzionalità CPU da $CPUINFO_PATH"
else
  # Linux exposes AVX only when the OS has enabled the required extended
  # processor state, so checking the kernel flags also covers OSXSAVE/XCR0.
  required_flags=(
    cx16 lahf_lm popcnt sse3 ssse3 sse4_1 sse4_2
    avx avx2 bmi1 bmi2 f16c fma lzcnt movbe xsave
  )
  cpu_flags="$(awk -F: '/^[[:space:]]*flags[[:space:]]*:/ { sub(/^[[:space:]]*/, "", $2); print $2; exit }' "$CPUINFO_PATH")"
  missing_flags=()
  for flag in "${required_flags[@]}"; do
    if [[ " $cpu_flags " != *" $flag "* ]]; then
      missing_flags+=("$flag")
    fi
  done

  if (("${#missing_flags[@]}" > 0)); then
    fail "CPU non compatibile con x86-64-v3; istruzioni mancanti: ${missing_flags[*]}"
  else
    echo "CPU: x86-64-v3 verificato (vendor Intel/AMD non vincolante)"
  fi
fi

if [[ ! -r "$MEMINFO_PATH" ]]; then
  fail "Impossibile leggere la memoria di sistema da $MEMINFO_PATH"
else
  total_kib="$(awk '/^MemTotal:/ { print $2; exit }' "$MEMINFO_PATH")"
  if [[ ! "$total_kib" =~ ^[0-9]+$ ]] || ((total_kib < MIN_MEMORY_KIB)); then
    fail "RAM insufficiente: richiesti almeno 8 GiB"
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
  printf 'DRM/KMS: %d dispositivo/i rilevato/i\\n' "${#drm_nodes[@]}"
fi

# Do not gate installation on a renderer API loader. The supported graphics
# path is Smithay GLES2/EGL; only the live compositor can validate the actual
# EGL device, GLES context, GBM allocator and KMS presentation combination.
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
