#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# AureaOS component test manager. All generated output stays under target/.

set -uo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

usage() {
    cat <<'EOF'
Usage:
  tools/tests/test-manager.sh --list
  tools/tests/test-manager.sh --all
  tools/tests/test-manager.sh --package <cargo-package> [--filter <test-name-substring>]

Examples:
  tools/tests/test-manager.sh --package aurea-clipboard
  tools/tests/test-manager.sh --package aurea-security
  tools/tests/test-manager.sh --package aurea-compositor --filter drm
  tools/tests/test-manager.sh --all

Each package is executed independently. Logs and the final report are written to
target/aurea-test-manager/; no test artifacts are written into source directories.
EOF
}

MODE=""
PACKAGE=""
FILTER=""

while (($#)); do
    case "$1" in
        --all|--list)
            [[ -z "$MODE" ]] || { usage >&2; exit 2; }
            MODE="$1"
            shift
            ;;
        --package)
            [[ -z "$PACKAGE" && $# -ge 2 ]] || { usage >&2; exit 2; }
            PACKAGE="$2"
            shift 2
            ;;
        --filter)
            [[ -z "$FILTER" && $# -ge 2 ]] || { usage >&2; exit 2; }
            FILTER="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            printf 'Unknown argument: %s\n' "$1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

if [[ -n "$PACKAGE" ]]; then
    [[ -z "$MODE" ]] || { usage >&2; exit 2; }
    MODE="--package"
elif [[ -z "$MODE" || -n "$FILTER" ]]; then
    usage >&2
    exit 2
fi

command -v cargo >/dev/null || { echo "cargo is required" >&2; exit 127; }
command -v python3 >/dev/null || { echo "python3 is required" >&2; exit 127; }

OUT="$ROOT/target/aurea-test-manager"
mkdir -p "$OUT"
METADATA="$OUT/workspace-metadata.json"
cargo metadata --locked --format-version 1 --no-deps > "$METADATA" || exit $?

mapfile -t PACKAGES < <(python3 - "$METADATA" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as stream:
    data = json.load(stream)
for package in sorted(data["packages"], key=lambda item: item["name"]):
    print(package["name"])
PY
)

if [[ "$MODE" == "--list" ]]; then
    printf '%s\n' "${PACKAGES[@]}"
    exit 0
fi

if [[ "$MODE" == "--package" ]]; then
    found=0
    for name in "${PACKAGES[@]}"; do
        [[ "$name" == "$PACKAGE" ]] && found=1
    done
    ((found)) || { printf 'Unknown Cargo package: %s\n' "$PACKAGE" >&2; exit 2; }
    PACKAGES=("$PACKAGE")
fi

REPORT="$OUT/report.tsv"
: > "$REPORT"
passed=0
failed=0

for name in "${PACKAGES[@]}"; do
    log="$OUT/$name.log"
    printf '\n===== AureaOS tests: %s =====\n' "$name"
    if [[ -n "$FILTER" ]]; then
        cargo test --locked -p "$name" --all-targets -- "$FILTER" 2>&1 | tee "$log"
        status=${PIPESTATUS[0]}
    else
        cargo test --locked -p "$name" --all-targets 2>&1 | tee "$log"
        status=${PIPESTATUS[0]}
    fi
    if ((status == 0)); then
        printf '%s\tPASS\n' "$name" >> "$REPORT"
        ((passed += 1))
    else
        printf '%s\tFAIL\t%s\n' "$name" "$status" >> "$REPORT"
        ((failed += 1))
    fi
done

printf '\n===== AureaOS test summary =====\n'
printf 'Passed components: %d\nFailed components: %d\n' "$passed" "$failed"
printf 'Detailed report: %s\n' "$REPORT"
cat "$REPORT"

((failed == 0))
