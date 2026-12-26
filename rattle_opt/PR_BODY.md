> **AI disclosure:** AI agents wrote this patch, its tests and this description, working under my direction.

Callers batch-encoding 63-bit Morton codes with `parry::utils::morton` see a 2.50x to 2.55x faster encoding pass (63.7 us down to 25.3 us for 16,384 3D points on an AMD Ryzen 9 7900X3D with `rustc 1.100.1 --release`). End-to-end PLOC BVH builds (`BvhBuildStrategy::Ploc`) run about 1% faster (21.84 ms down to 21.63 ms at 32,768 leaves) with identical outputs.

## What users get

Measured on pinned CPU 0 (`taskset -c 0`) on Linux x86-64 (AMD Ryzen 9 7900X3D) with `rustc 1.100.1`. All runs use default `parry3d` features (`dim3`, `f32`, `std`, `spade`) in `--release`, comparing unmodified `master` (`b3c3584`) against this branch:

| Workload | Before (median) | After (median) | Speedup |
|---|---:|---:|---:|
| Morton encode, 1,024 3D points (30 rounds) | 3,978 ns | 1,563 ns | 2.55x |
| Morton encode, 16,384 3D points (30 rounds) | 63,721 ns | 25,328 ns | 2.52x |
| Morton encode, 65,536 3D points (30 rounds) | 252,826 ns | 101,221 ns | 2.50x |
| `Bvh::from_leaves(Ploc)`, 1,024 leaves (25 interleaved rounds) | 663,991 ns | 662,298 ns | 1.003x |
| `Bvh::from_leaves(Ploc)`, 8,192 leaves (25 interleaved rounds) | 5,393,041 ns | 5,329,360 ns | 1.012x |
| `Bvh::from_leaves(Ploc)`, 32,768 leaves (25 interleaved rounds) | 21,835,359 ns | 21,632,437 ns | 1.009x |
| `Voxels::new`, 16,384 voxels (20 interleaved rounds) | 45,018,217 ns | 45,009,290 ns | 1.000x |

- **Default configuration:** `parry3d` (`dim3,f32,std,spade`) uses one runtime `is_x86_feature_detected!("avx2")` check per batch on x86-64. Under `no_std` without compile-time `+avx2`, or on non-x86 targets, it runs a portable 4-way `[u64; 4]` magic-bit loop.
- **Who sees no change:** `BvhBuildStrategy::Binned` (the default `BvhBuildStrategy`) and incremental `Bvh::insert` do not call Morton encoding. In `Bvh::from_leaves(BvhBuildStrategy::Ploc, ...)`, the neighbor-search loop (`SEARCH_RADIUS = 16`) dominates build time (~92%). That limits end-to-end PLOC speedup to ~1% (-203 us at 32,768 leaves). In `Voxels::new`, chunk hashing and state recomputation dominate (~95%).
- **Cost:** Tested on a minimal linked `--release` `parry3d` binary calling `Bvh::from_leaves(BvhBuildStrategy::Ploc, ...)`. `.text` grows by 8,281 bytes (340,544 B to 348,825 B, +2.4%), and total `size` grows by 8,231 bytes (358,306 B to 366,537 B). Zero new external runtime helpers appear in `nm -u`. Stack usage stays under 256 bytes (fixed `[u64; 4]` arrays in registers). Diff is 3 files (+646 / -19 lines, mostly unit tests).

## What changed

- `src/utils/morton.rs`:
  - Added `pub fn morton_encode_u64_unorm_batch(points: &[Vector], out: &mut [u64])` and crate-internal `encode_u64_unorm_indexed`.
  - Both encode 4 points per iteration using 4-lane AVX2 `u64x4` magic-bit expansion or a portable `#![no_std]` 4-way `[u64; 4]` loop. The AVX2 path vectorizes float quantization and falls back via a `#[cold]` helper for coordinates >= 1024.0 or `+Inf`.
  - Kept `morton_encode_u64_unorm` unchanged for single-point callers.
  - Added unit tests for edge values (`NaN`, `+/-Inf`, `-0.0`, `>= 1024.0`), bit-by-bit reference checks, and remainder lengths `0..=17` plus `1027`.
- `src/partitioning/bvh/bvh_ploc_build.rs`:
  - Replaced `leaves.sort_by_cached_key(...)` in `Bvh::rebuild_range_ploc` with `morton::encode_u64_unorm_indexed` and `keys_and_indices.sort_unstable()`. Sorted leaves gather directly into the `next_leaves` buffer already allocated for the merge passes.
  - Each original index `0..len` is unique, so sorting `(morton_code, original_index)` preserves the exact tie-breaking order of `sort_by_cached_key`.
  - Reached by `Bvh::from_leaves(BvhBuildStrategy::Ploc, ...)`, `Bvh::from_iter(BvhBuildStrategy::Ploc, ...)`, `Bvh::rebuild_with_strategy(..., BvhBuildStrategy::Ploc)`, and `Voxels::new`.
- `src/partitioning/bvh/bvh_tests.rs`:
  - Added `ploc_build_identical_centroids_and_remainders` covering duplicate centroids (identical Morton keys) and leaf counts `0..=20` plus `515`.

## Testing

> **Parity scope:** "bit-exact", "0 ULP", "0 LSB" and similar wording here means our tests found no differences on x86-64 Linux (AMD Ryzen 9 7900X3D), with `rustc 1.100.1` and default `--release` flags. We have not tested other architectures.

- **Parity:** 0 differences over 16,387 deterministic points (including `NaN`, `+/-Inf`, `-0.0`, negative values, and `>= 1024.0`) against both unmodified `master` and an independent bit-by-bit Morton reference. SHA-256 digests match for `Bvh::from_leaves(BvhBuildStrategy::Ploc)` (4,096 leaves) and `Voxels::new` (16,384 voxels).
- **Unit and doc tests (run on x86-64 Linux):**
  - `cargo test -p parry3d --release --lib`: 84 passed, 0 failed
  - `cargo test -p parry3d-f64 --release --lib`: 83 passed, 0 failed
  - `cargo test -p parry2d --release --lib`: 101 passed, 0 failed
  - `cargo test -p parry2d-f64 --release --lib`: 101 passed, 0 failed
  - `cargo test -p parry3d --features enhanced-determinism --lib -- morton bvh`: 8 passed, 0 failed
  - `cargo test -p parry3d --doc morton` (and `parry3d-f64`, `parry2d`, `parry2d-f64`): 4/4 passed
  - `rustfmt --check` on touched files: passed
  - `cargo clippy --lib -p parry3d -p parry3d-f64 -p parry2d -p parry2d-f64`: 0 warnings in touched files
- **Cross-targets and feature checks (compiled only):**
  - `cargo check -p parry3d --features simd8`
  - `cargo check -p parry3d --no-default-features --features required-features` and `required-features,alloc`
  - `cargo check -p parry3d --no-default-features --features required-features --target thumbv7em-none-eabi` (with and without `alloc`)
  - `cargo check -p parry3d --target wasm32-unknown-unknown` and `-p parry2d --target wasm32-unknown-unknown`
- **Not tested:** ARM64 / macOS hardware.

## Proof

> **Proof scope:** the proofs cover our separate Rattle kernels, not this patch.

A separate 4-lane `u64x4` Morton batch encoder (`parry_opt::morton_encode_u64_batch_avx2`) reuses `dsp_core::expand_bits2_u64x4`, `load_u64x4`, and `store_u64x4`. Rattle checked it (`#![total]`, 0 axioms) against the scalar 63-bit Morton encoder `x | (y << 1) | (z << 2)` for every element and slice length (`bazel test @rattle_dsp_proofs//dsp_core:dsp_core_test //base/... //opt/...`). The separate Rattle proof branch (`rattle-opt`) is local only and not published.
