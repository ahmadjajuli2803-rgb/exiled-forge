#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MANIFEST="${SCRIPT_DIR}/Cargo.toml"

usage() {
    cat <<'EOF'
Usage: e2e/run_e2e.sh (--tier 1|2|3|4 | --all | --help)

Options:
  --tier N   Run a single E2E tier (1, 2, 3, or 4). Also accepts --tier=N.
  --all      Run Tiers 1, 2, 3, and 4 sequentially with a combined summary.
  -h, --help Show this usage help and exit 0.

Exit codes:
  0  All selected tiers compiled and passed with 0 failed and 0 ignored tests.
  1  Compilation error, missing target, failed test, or ignored test.
  2  Invalid CLI arguments.
EOF
}

if [[ $# -eq 0 ]]; then
    echo "error: missing required option (--tier N or --all)" >&2
    usage >&2
    exit 2
fi

MODE=""
SELECTED_TIER=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        -h|--help)
            usage
            exit 0
            ;;
        --all)
            if [[ -n "$MODE" ]]; then
                echo "error: --all cannot be combined with other tier flags" >&2
                usage >&2
                exit 2
            fi
            MODE="all"
            shift
            ;;
        --tier)
            if [[ -n "$MODE" ]]; then
                echo "error: --tier specified multiple times or combined with --all" >&2
                usage >&2
                exit 2
            fi
            if [[ $# -lt 2 ]]; then
                echo "error: --tier requires a numeric value (1, 2, 3, or 4)" >&2
                usage >&2
                exit 2
            fi
            MODE="tier"
            SELECTED_TIER="$2"
            shift 2
            ;;
        --tier=*)
            if [[ -n "$MODE" ]]; then
                echo "error: --tier specified multiple times or combined with --all" >&2
                usage >&2
                exit 2
            fi
            MODE="tier"
            SELECTED_TIER="${1#--tier=}"
            shift
            ;;
        *)
            echo "error: unknown argument: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

declare -a TIERS=()
if [[ "$MODE" == "all" ]]; then
    TIERS=(1 2 3 4)
elif [[ "$MODE" == "tier" ]]; then
    case "$SELECTED_TIER" in
        1|2|3|4)
            TIERS=("$SELECTED_TIER")
            ;;
        *)
            echo "error: invalid tier '$SELECTED_TIER' (expected 1, 2, 3, or 4)" >&2
            usage >&2
            exit 2
            ;;
    esac
else
    echo "error: no mode selected" >&2
    usage >&2
    exit 2
fi

if [[ ! -f "$MANIFEST" ]]; then
    echo "error: E2E Cargo manifest not found at $MANIFEST" >&2
    exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

declare -a SUMMARY_ROWS=()
TOTAL_PASSED=0
TOTAL_FAILED=0
TOTAL_IGNORED=0
ALL_TIERS_OK=1

parse_cargo_log() {
    local log_file="$1"
    python3 - "$log_file" <<'PY'
import re
import sys

ansi_re = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")
result_re = re.compile(
    r"^test result: (?:ok|FAILED)\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;\s+(\d+)\s+ignored;"
)

passed = 0
failed = 0
ignored = 0
lines = 0

with open(sys.argv[1], "r", encoding="utf-8", errors="replace") as handle:
    for raw in handle:
        clean = ansi_re.sub("", raw).strip()
        match = result_re.match(clean)
        if match:
            lines += 1
            passed += int(match.group(1))
            failed += int(match.group(2))
            ignored += int(match.group(3))

print(f"{passed} {failed} {ignored} {lines}")
PY
}

run_tier() {
    local tier="$1"
    local -a test_args=()
    local expected_targets=0

    case "$tier" in
        1)
            test_args=(--test tier1_core_combat --test tier1_world_rpg_dungeons)
            expected_targets=2
            ;;
        2)
            test_args=(--test tier2_core_combat --test tier2_world_rpg_dungeons)
            expected_targets=2
            ;;
        3)
            test_args=(--test tier3_cross_feature)
            expected_targets=1
            ;;
        4)
            test_args=(--test tier4_scenarios)
            expected_targets=1
            ;;
        *)
            echo "error: unsupported tier $tier" >&2
            exit 2
            ;;
    esac

    local tier_log="${TMP_DIR}/tier_${tier}.log"
    echo ">>> Running E2E Tier ${tier}: cargo test --manifest-path ${MANIFEST} --no-fail-fast ${test_args[*]}"

    local cargo_rc=0
    set +e
    cargo test --manifest-path "$MANIFEST" --no-fail-fast "${test_args[@]}" 2>&1 | tee "$tier_log"
    cargo_rc=${PIPESTATUS[0]}
    set -e

    local parsed
    parsed="$(parse_cargo_log "$tier_log")"
    local passed failed ignored result_lines
    read -r passed failed ignored result_lines <<<"$parsed"

    local total=$((passed + failed + ignored))
    local status="FAIL"
    if [[ "$cargo_rc" -eq 0 && "$result_lines" -eq "$expected_targets" && "$failed" -eq 0 && "$ignored" -eq 0 && "$passed" -gt 0 ]]; then
        status="PASS"
    elif [[ "$cargo_rc" -ne 0 && "$result_lines" -eq 0 ]]; then
        status="BUILD_ERR"
        ALL_TIERS_OK=0
    else
        status="FAIL"
        ALL_TIERS_OK=0
    fi

    TOTAL_PASSED=$((TOTAL_PASSED + passed))
    TOTAL_FAILED=$((TOTAL_FAILED + failed))
    TOTAL_IGNORED=$((TOTAL_IGNORED + ignored))

    SUMMARY_ROWS+=("$(printf "Tier %-2s %-10s %7d %8d %9d %7d %11d" "$tier" "$status" "$passed" "$failed" "$ignored" "$total" "$cargo_rc")")
}

for t in "${TIERS[@]}"; do
    run_tier "$t"
done

TOTAL_COUNT=$((TOTAL_PASSED + TOTAL_FAILED + TOTAL_IGNORED))
OVERALL_STATUS="FAIL"
if [[ "$ALL_TIERS_OK" -eq 1 && "$TOTAL_PASSED" -gt 0 && "$TOTAL_FAILED" -eq 0 && "$TOTAL_IGNORED" -eq 0 ]]; then
    OVERALL_STATUS="PASS"
fi

echo ""
echo "======================================================================="
echo "Exiled Forge E2E Test Summary"
echo "======================================================================="
printf "%-7s %-10s %7s %8s %9s %7s %11s\n" "Tier" "Status" "Passed" "Failed" "Ignored" "Total" "CargoExit"
echo "-----------------------------------------------------------------------"
for row in "${SUMMARY_ROWS[@]}"; do
    echo "$row"
done
echo "-----------------------------------------------------------------------"
printf "%-7s %-10s %7d %8d %9d %7d\n" "TOTAL" "$OVERALL_STATUS" "$TOTAL_PASSED" "$TOTAL_FAILED" "$TOTAL_IGNORED" "$TOTAL_COUNT"
echo "======================================================================="

if [[ "$OVERALL_STATUS" == "PASS" ]]; then
    exit 0
fi
exit 1
