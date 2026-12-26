#!/usr/bin/env bash
# Pinned CPU-0 multi-arm parity, benchmark, and linked code-size script for dimforge/parry.
# Compares:
#   - upstream-shipped (upstream/master)
#   - native-backport  (perf/ploc-morton-batch)
#   - rattle-base      (libparry_rattle.so::parry_morton_encode_u64_batch_base)
#   - rattle-opt       (libparry_rattle.so::parry_morton_encode_u64_batch_opt)
set -euo pipefail

RATTLE_OPT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
REPO_DIR="$(cd "$RATTLE_OPT_DIR/.." && pwd)"
UPSTREAM_REF="${UPSTREAM_REF:-upstream/master}"
BACKPORT_REF="${BACKPORT_REF:-perf/ploc-morton-batch}"
DISK_CACHE="${RATTLE_BAZEL_DISK_CACHE:-$HOME/.cache/rattle-bazel-disk-cache}"
WORK_DIR="${PARRY_BENCH_WORK_DIR:-$HOME/scratch/parry-bench-run}"

cleanup() {
    if [ "${KEEP_BENCH_TMP:-0}" != "1" ]; then
        rm -rf "$WORK_DIR"
    fi
}
trap cleanup EXIT

rm -rf "$WORK_DIR"
mkdir -p "$WORK_DIR/upstream" "$WORK_DIR/backport" "$WORK_DIR/lib" "$WORK_DIR/h_up" "$WORK_DIR/h_bp" "$WORK_DIR/size_up/src" "$WORK_DIR/size_bp/src" "$WORK_DIR/target"

echo "=== [bench] Preparing libparry_rattle.so ==="
if [ ! -f "$RATTLE_OPT_DIR/bazel-bin/libparry_rattle.so" ]; then
    (cd "$RATTLE_OPT_DIR" && bazel build --disk_cache="$DISK_CACHE" //:parry_bridge //:libparry_rattle.so)
fi
cp -f "$RATTLE_OPT_DIR/bazel-bin/libparry_rattle.so" "$WORK_DIR/lib/libparry_rattle.so"

echo "=== [bench] Exporting $UPSTREAM_REF and $BACKPORT_REF ==="
git -C "$REPO_DIR" archive "$UPSTREAM_REF" | tar -x -C "$WORK_DIR/upstream"
git -C "$REPO_DIR" archive "$BACKPORT_REF" | tar -x -C "$WORK_DIR/backport"

cp -r "$RATTLE_OPT_DIR/harness/." "$WORK_DIR/h_up/"
cp -r "$RATTLE_OPT_DIR/harness/." "$WORK_DIR/h_bp/"
rm -f "$WORK_DIR/h_up/Cargo.lock" "$WORK_DIR/h_bp/Cargo.lock"
sed -i "s|../../crates/parry3d|$WORK_DIR/upstream/crates/parry3d|" "$WORK_DIR/h_up/Cargo.toml"
sed -i "s|../../crates/parry3d|$WORK_DIR/backport/crates/parry3d|" "$WORK_DIR/h_bp/Cargo.toml"

echo "=== [bench] Building upstream-shipped and native-backport harnesses (--release) ==="
PARRY_RATTLE_LIB_DIR="$WORK_DIR/lib" CARGO_TARGET_DIR="$WORK_DIR/target/up" \
    cargo build --release --manifest-path "$WORK_DIR/h_up/Cargo.toml"
PARRY_RATTLE_LIB_DIR="$WORK_DIR/lib" CARGO_TARGET_DIR="$WORK_DIR/target/bp" \
    cargo build --release --features with-batch --manifest-path "$WORK_DIR/h_bp/Cargo.toml"

echo "=== [bench] Parity & Oracle Digest Check (upstream vs backport vs rattle-base vs rattle-opt) ==="
UP_PARITY="$(taskset -c 0 "$WORK_DIR/target/up/release/parry-rattle-harness" --parity)"
BP_PARITY="$(taskset -c 0 "$WORK_DIR/target/bp/release/parry-rattle-harness" --parity)"
echo "--- upstream-shipped ---"
echo "$UP_PARITY"
echo "--- native-backport ---"
echo "$BP_PARITY"

for key in ORACLE_MORTON_16387_SHA256 ORACLE_PLOC_BVH_4096_SHA256 ORACLE_VOXELS_16384_SHA256; do
    v_up="$(echo "$UP_PARITY" | grep "^${key}=" | cut -d= -f2)"
    v_bp="$(echo "$BP_PARITY" | grep "^${key}=" | cut -d= -f2)"
    if [ -z "$v_up" ] || [ "$v_up" != "$v_bp" ]; then
        echo "FAIL: oracle digest mismatch for $key (upstream=$v_up, backport=$v_bp)"
        exit 1
    fi
done
echo "ORACLE_DIGEST_MATCH: PASS (all 3 SHA-256 digests identical)"

echo "=== [bench] Pinned CPU-0 Morton Multi-Arm Benchmark (30 rounds after warm-up) ==="
echo "--- ARM: upstream-shipped ($UPSTREAM_REF @ $(git -C "$REPO_DIR" rev-parse --short "$UPSTREAM_REF")) ---"
taskset -c 0 "$WORK_DIR/target/up/release/parry-rattle-harness" --bench | grep "^BENCH_MORTON"
echo "--- ARM: native-backport ($BACKPORT_REF @ $(git -C "$REPO_DIR" rev-parse --short "$BACKPORT_REF")) ---"
taskset -c 0 "$WORK_DIR/target/bp/release/parry-rattle-harness" --bench | grep "^BENCH_MORTON"

echo "=== [bench] Pinned CPU-0 Interleaved A/B End-to-End PLOC BVH & Voxels::new Benchmark ==="
mkdir -p "$WORK_DIR/ab/src"
sed 's/version = "0.31.1"/version = "0.31.2"/' "$WORK_DIR/backport/Cargo.toml" > "$WORK_DIR/backport/Cargo.toml.ab"
mv "$WORK_DIR/backport/Cargo.toml.ab" "$WORK_DIR/backport/Cargo.toml"
cat > "$WORK_DIR/ab/Cargo.toml" <<EOF
[package]
name = "parry-ab-probe"
version = "0.1.0"
edition = "2021"
[workspace]
[dependencies]
parry_up = { package = "parry3d", path = "$WORK_DIR/upstream/crates/parry3d" }
parry_bp = { package = "parry3d", path = "$WORK_DIR/backport/crates/parry3d" }
EOF
cat > "$WORK_DIR/ab/src/main.rs" <<'EOF'
use std::hint::black_box;
use std::time::Instant;

struct XorShift64(u64);
impl XorShift64 {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.0 = x; x
    }
    fn next_f32(&mut self) -> f32 { ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32) }
}
fn median(mut v: Vec<u64>) -> u64 { v.sort_unstable(); v[v.len() / 2] }

fn main() {
    for &n in &[1024usize, 8192, 32768] {
        let mut rng = XorShift64(0x123456789abcdef0 ^ (n as u64));
        let mut aabbs_up = Vec::with_capacity(n);
        let mut aabbs_bp = Vec::with_capacity(n);
        for _ in 0..n {
            let cx = rng.next_f32() * 100.0 - 50.0;
            let cy = rng.next_f32() * 100.0 - 50.0;
            let cz = rng.next_f32() * 100.0 - 50.0;
            let hx = 0.05 + rng.next_f32() * 0.5;
            let hy = 0.05 + rng.next_f32() * 0.5;
            let hz = 0.05 + rng.next_f32() * 0.5;
            aabbs_up.push(parry_up::bounding_volume::Aabb::new(
                parry_up::math::Vector::new(cx-hx, cy-hy, cz-hz),
                parry_up::math::Vector::new(cx+hx, cy+hy, cz+hz),
            ));
            aabbs_bp.push(parry_bp::bounding_volume::Aabb::new(
                parry_bp::math::Vector::new(cx-hx, cy-hy, cz-hz),
                parry_bp::math::Vector::new(cx+hx, cy+hy, cz+hz),
            ));
        }
        for _ in 0..3 {
            black_box(parry_up::partitioning::Bvh::from_leaves(parry_up::partitioning::BvhBuildStrategy::Ploc, black_box(&aabbs_up)));
            black_box(parry_bp::partitioning::Bvh::from_leaves(parry_bp::partitioning::BvhBuildStrategy::Ploc, black_box(&aabbs_bp)));
        }
        let (mut t_up, mut t_bp) = (Vec::with_capacity(25), Vec::with_capacity(25));
        for _ in 0..25 {
            let t0 = Instant::now();
            black_box(parry_up::partitioning::Bvh::from_leaves(parry_up::partitioning::BvhBuildStrategy::Ploc, black_box(&aabbs_up)));
            t_up.push(t0.elapsed().as_nanos() as u64);
            let t1 = Instant::now();
            black_box(parry_bp::partitioning::Bvh::from_leaves(parry_bp::partitioning::BvhBuildStrategy::Ploc, black_box(&aabbs_bp)));
            t_bp.push(t1.elapsed().as_nanos() as u64);
        }
        let (mu, mb) = (median(t_up), median(t_bp));
        println!("INTERLEAVED_PLOC n={n} up_med_ns={mu} bp_med_ns={mb} ratio={:.3}x", mu as f64 / mb as f64);
    }

    let mut rng = XorShift64(0xfedcba9876543210);
    let (mut c_up, mut c_bp) = (Vec::with_capacity(16384), Vec::with_capacity(16384));
    for _ in 0..16384 {
        let x = ((rng.next_u64() % 256) as i32) - 128;
        let y = ((rng.next_u64() % 256) as i32) - 128;
        let z = ((rng.next_u64() % 256) as i32) - 128;
        c_up.push(parry_up::math::IVector::new(x, y, z));
        c_bp.push(parry_bp::math::IVector::new(x, y, z));
    }
    for _ in 0..2 {
        black_box(parry_up::shape::Voxels::new(parry_up::math::Vector::splat(0.25), black_box(&c_up)));
        black_box(parry_bp::shape::Voxels::new(parry_bp::math::Vector::splat(0.25), black_box(&c_bp)));
    }
    let (mut t_up, mut t_bp) = (Vec::with_capacity(20), Vec::with_capacity(20));
    for _ in 0..20 {
        let t0 = Instant::now();
        black_box(parry_up::shape::Voxels::new(parry_up::math::Vector::splat(0.25), black_box(&c_up)));
        t_up.push(t0.elapsed().as_nanos() as u64);
        let t1 = Instant::now();
        black_box(parry_bp::shape::Voxels::new(parry_bp::math::Vector::splat(0.25), black_box(&c_bp)));
        t_bp.push(t1.elapsed().as_nanos() as u64);
    }
    let (mu, mb) = (median(t_up), median(t_bp));
    println!("INTERLEAVED_VOXELS n=16384 up_med_ns={mu} bp_med_ns={mb} ratio={:.3}x", mu as f64 / mb as f64);
}
EOF
CARGO_TARGET_DIR="$WORK_DIR/target/ab" cargo build --release --manifest-path "$WORK_DIR/ab/Cargo.toml"
taskset -c 0 "$WORK_DIR/target/ab/release/parry-ab-probe"

echo "=== [bench] Linked Code Size & External Symbol Cost (minimal release binary) ==="
cat > "$WORK_DIR/size_up/Cargo.toml" <<EOF
[package]
name = "parry-size-probe"
version = "0.1.0"
edition = "2021"
[workspace]
[dependencies]
parry3d = { path = "$WORK_DIR/upstream/crates/parry3d" }
EOF

cat > "$WORK_DIR/size_bp/Cargo.toml" <<EOF
[package]
name = "parry-size-probe"
version = "0.1.0"
edition = "2021"
[workspace]
[dependencies]
parry3d = { path = "$WORK_DIR/backport/crates/parry3d" }
EOF

cat > "$WORK_DIR/size_up/src/main.rs" <<'EOF'
use parry3d::bounding_volume::Aabb;
use parry3d::math::Vector;
use parry3d::partitioning::{Bvh, BvhBuildStrategy};
use std::hint::black_box;

fn main() {
    let leaves: Vec<Aabb> = (0..64)
        .map(|i| {
            let p = Vector::splat(i as f32);
            Aabb::new(p, p + Vector::splat(0.5))
        })
        .collect();
    let bvh = Bvh::from_leaves(BvhBuildStrategy::Ploc, black_box(&leaves));
    println!("{}", bvh.leaf_count());
}
EOF
cp "$WORK_DIR/size_up/src/main.rs" "$WORK_DIR/size_bp/src/main.rs"

CARGO_TARGET_DIR="$WORK_DIR/target/size_up" cargo build --release --manifest-path "$WORK_DIR/size_up/Cargo.toml"
CARGO_TARGET_DIR="$WORK_DIR/target/size_bp" cargo build --release --manifest-path "$WORK_DIR/size_bp/Cargo.toml"

echo "--- size (upstream-shipped vs native-backport) ---"
size "$WORK_DIR/target/size_up/release/parry-size-probe" "$WORK_DIR/target/size_bp/release/parry-size-probe"

nm -u "$WORK_DIR/target/size_up/release/parry-size-probe" | sort > "$WORK_DIR/nm_up.txt"
nm -u "$WORK_DIR/target/size_bp/release/parry-size-probe" | sort > "$WORK_DIR/nm_bp.txt"
echo "--- nm -u diff (new external/runtime helpers) ---"
diff -u "$WORK_DIR/nm_up.txt" "$WORK_DIR/nm_bp.txt" || true
echo "BENCH_COMPLETE"
