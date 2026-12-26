#!/usr/bin/env bash
# End-to-end reproducible verification gate for dimforge/parry (rattle-opt + perf/ploc-morton-batch).
set -euo pipefail

RATTLE_DSP="${RATTLE_DSP:-${RATTLE_DSP:-$HOME/rattle}}"
RATTLE_OPT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
REPO_DIR="$(cd "$RATTLE_OPT_DIR/.." && pwd)"
DISK_CACHE="${RATTLE_BAZEL_DISK_CACHE:-$HOME/.cache/rattle-bazel-disk-cache}"
BACKPORT_REF="${BACKPORT_REF:-perf/ploc-morton-batch}"
CHECK_TMP="${PARRY_CHECK_TMP:-$HOME/scratch/parry-check-run}"

cleanup() {
    rm -rf "$CHECK_TMP"
}
trap cleanup EXIT

mkdir -p "$DISK_CACHE" "$CHECK_TMP/bp"

echo "=== [1/5] Portable Rattle proofs + libparry_rattle.so ==="
(
    cd "$RATTLE_OPT_DIR"
    bazel test --override_module=rattle="${RATTLE_DSP:-$HOME/rattle}/rattle" --override_module=rattle_dsp_proofs="${RATTLE_DSP:-$HOME/rattle}/proofs" --disk_cache="$DISK_CACHE" --nocache_test_results \
        @rattle_dsp_proofs//dsp_core:dsp_core_test //base/... //opt/...
    bazel build --override_module=rattle="${RATTLE_DSP:-$HOME/rattle}/rattle" --override_module=rattle_dsp_proofs="${RATTLE_DSP:-$HOME/rattle}/proofs" --disk_cache="$DISK_CACHE" //:parry_bridge //:libparry_rattle.so
)
test -f "$RATTLE_OPT_DIR/bazel-bin/libparry_rattle.so"

echo "=== [2/5] Zero-axiom audit + dup_scan.py ==="
if grep -rnE 'proved\s*=\s*False|axioms\s*=|\bunproved\b|\badmit\b|\bsorry\b' \
    "$RATTLE_OPT_DIR/BUILD.bazel" "$RATTLE_OPT_DIR/base" "$RATTLE_OPT_DIR/opt" \
    "$RATTLE_OPT_DIR/src" "$RATTLE_OPT_DIR/proofs" "$RATTLE_DSP/proofs/dsp_core"; then
    echo "FAIL: forbidden axiom/unproved token found!"
    exit 1
fi
echo "Zero-axiom audit: PASS"

DUP_OUT="$(python3 "$RATTLE_DSP/docs/dsp/tools/dup_scan.py" --min 2 --extra "$RATTLE_OPT_DIR")"
echo "$DUP_OUT"
if echo "$DUP_OUT" | grep -q "parry"; then
    echo "FAIL: dup_scan reported duplicate symbols in parry!"
    exit 1
fi
echo "dup_scan audit: PASS (0 duplicates)"

echo "=== [3/5] Clean topic branch zero-leakage check ($BACKPORT_REF) ==="
if git -C "$REPO_DIR" ls-tree -r --name-only "$BACKPORT_REF" | grep -E '(^|/)rattle_opt/|\.rt$|\.antt$|BUILD\.bazel$|MODULE\.bazel$'; then
    echo "FAIL: Rattle/Bazel files leaked onto $BACKPORT_REF!"
    exit 1
fi
echo "Zero-leakage check ($BACKPORT_REF): PASS"

echo "=== [4/5] Native Rust build, fmt, clippy, release tests, no_std & cross-target checks ($BACKPORT_REF) ==="
git -C "$REPO_DIR" archive "$BACKPORT_REF" | tar -x -C "$CHECK_TMP/bp"
(
    cd "$CHECK_TMP/bp"
    rustfmt --check src/utils/morton.rs src/partitioning/bvh/bvh_ploc_build.rs src/partitioning/bvh/bvh_tests.rs
    if CARGO_TARGET_DIR="$CHECK_TMP/target" cargo clippy --lib -p parry3d -p parry3d-f64 -p parry2d -p parry2d-f64 2>&1 \
        | grep -E "morton\.rs|bvh_ploc_build\.rs|bvh_tests\.rs"; then
        echo "FAIL: clippy warning in touched files!"
        exit 1
    fi
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo test -p parry3d --release --lib
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo test -p parry3d-f64 --release --lib
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo test -p parry2d --release --lib
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo test -p parry2d-f64 --release --lib
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo test -p parry3d --features enhanced-determinism --lib -- morton bvh
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo test -p parry3d --doc morton
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo check -p parry3d --no-default-features --features required-features
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo check -p parry3d --no-default-features --features required-features,alloc
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo check -p parry3d --no-default-features --features required-features --target thumbv7em-none-eabi
    CARGO_TARGET_DIR="$CHECK_TMP/target" cargo check -p parry3d --target wasm32-unknown-unknown
)

echo "=== [5/5] Direct Rust FFI parity, pinned CPU-0 benchmark & linked size ==="
bash "$RATTLE_OPT_DIR/scripts/bench.sh"

echo "ALL_CHECKS_PASSED"
