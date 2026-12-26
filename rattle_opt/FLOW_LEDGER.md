# Flow Ledger: `dimforge/parry` (`rattle-opt`)

## 1. Project Rules & Provenance Audit

- **Repository:** `dimforge/parry` (fork: `offlineartisan/parry`)
- **Base commit:** `b3c3584ce9be9bf6edb821fd7548b817087131ff` (`upstream/master`)
- **Topic branch commit:** `de60df2488e9948599dd11385632d6f5707e408a` (`perf/ploc-morton-batch`)
- **Effective license:** `Apache-2.0` (repo root `LICENSE`, workspace `Cargo.toml`); `src/utils/morton.rs` derived from `obvhs` under `MIT/Apache 2` license; `src/partitioning/bvh/bvh_ploc_build.rs` under root `Apache-2.0`. Permissive — `rattle-opt` has no copyleft restriction.
- **AI policy (quoted):** No AI restriction in `CONTRIBUTING.md`; repo ships `Claude.md` ("This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.").
- **Issue-first rule (`CONTRIBUTING.md`):** "It is strongly recommended to open an issue or to discuss with us on Discord before fixing complicated issues, or implementing new features." (Not a mandatory gate for focused optimizations; flagged for lead before upstream submission.)
- **Base branch & template:** `master`; no PR template in `.github/`.
- **Required checks (`.github/workflows/parry-ci-build.yml`):** `cargo fmt -- --check`, `RUSTFLAGS="-D warnings" cargo clippy`, `cargo test` (`parry3d`, `parry3d-f64`, `parry2d`, `parry2d-f64`), `no_std` (`x86_64-unknown-linux-gnu`, `thumbv7em-none-eabi` with and without `alloc`), `wasm32-unknown-unknown`, `enhanced-determinism`, `simd8`, `cargo doc --workspace --no-deps`.
- **Open/recent PRs on target files:** None (`#482`, `#468`, `#465`, `#447` do not touch `src/utils/morton.rs` or `src/partitioning/bvh/bvh_ploc_build.rs`).

## 2. `dsp_core` Reuse & Jev Match Log

- **Direct `dsp_core` reuse (`/home/offlineartisan/rattle/proofs/dsp_core/`):**
  - `dsp_core::expand_bits2_u64` (`specs/Morton.antt::expand2_u64`): bit-for-bit identical constants and shift-or-mask stages to `parry::utils::morton::split_by_3_u64` (`0x1fffff`, `<< 32 & 0x001f00000000ffff`, `<< 16 & 0x001f0000ff0000ff`, `<< 8 & 0x100f00f00f00f00f`, `<< 4 & 0x10c30c30c30c30c3`, `<< 2 & 0x1249249249249249`).
  - `dsp_core::expand_bits2_u64x4`: 4-lane `u64x4` SIMD expansion proved lane-by-lane equal to `expand2_u64`.
  - `dsp_core::load_u64x4` / `dsp_core::store_u64x4`: verified 4-lane slice load/store helpers.
  - Axis order difference vs ArborX: `dsp_core::morton64_scalar(x, y, z)` encodes `(expand(x) << 2) | (expand(y) << 1) | expand(z)`, whereas `parry` encodes `expand(x) | (expand(y) << 1) | (expand(z) << 2)`. `parry_base` and `parry_opt` call `dsp_core::expand_bits2_u64` and `dsp_core::expand_bits2_u64x4` directly with Parry's `x | (y << 1) | (z << 2)` order.
  - `dup_scan.py --min 2 --extra rattle_opt`: **0 duplicates**.
  - Note: `jev_proof_match.py match` exited with parser error (`failed to locate body for pub fn load_f64x4`); scout dossier recorded Jev coverage `2.23` (`morton_spatial`, `p=1.00`, `head=2.19`), and direct `dsp_core` inspection confirmed exact match.

## 3. Frozen Oracle Digests & Numerical Contract

- **Regime A:** Exact 63-bit integer bit-interleaving (`0`-bit error).
- **Frozen SHA-256 digests** (identical on unmodified `upstream/master` @ `b3c3584` and `perf/ploc-morton-batch` @ `de60df2`, and `0 / 16387` diffs across independent bit-by-bit reference, `parry3d` scalar, `parry3d` batch, `rattle-base`, and `rattle-opt`):
  - `ORACLE_MORTON_16387_SHA256 = c191b42286f5473a2e922ff7ab26f87cf5b41ecf92fc7f802eb131385d6499fb`
  - `ORACLE_PLOC_BVH_4096_SHA256 = cecf38d4b4218e48639798b3e98f8ff1b300ea13f773ef424cfdd7847bbf4059`
  - `ORACLE_VOXELS_16384_SHA256 = 261c4fcd424bbce7f2e4fd5f036ceb9b18d212fc09b1b5c07f3bc03c5dd1d21e`

## 4. Proved Rattle Crates (`rattle_opt/`)

- **Platform:** x86-64 Linux (`AMD Ryzen 9 7900X3D`), Bazel 8.4.2, `--disk_cache="$HOME/.cache/rattle-bazel-disk-cache"`.
- **Targets verified (`bazel test --nocache_test_results` + `bazel build`):**
  - `@rattle_dsp_proofs//dsp_core:dsp_core_test`: **PASSED** (`#![total]`, `proved = True`, **0 axioms**)
  - `//base:parry_base_test` (`parry_base`): **PASSED** (`#![total]`, `proved = True`, **0 axioms**)
  - `//opt:parry_opt_test` (`parry_opt`): **PASSED** (`#![total]`, `proved = True`, **0 axioms**)
  - `//:parry_bridge` + `//:libparry_rattle.so`: **BUILT** (`#![total]`, `proved = True`, **0 axioms**)
- **Theorem proved:** `morton_encode_u64_batch_avx2` (`parry_opt`) computes `parry_morton64_spec (xs[k]) (ys[k]) (zs[k])` for every `k < len` with 0-bit error, identical to `morton_encode_u64_batch_scalar` (`parry_base`), handling arbitrary non-multiple-of-4 lengths with zero bounds/overflow traps.
- **Disassembly check (`objdump -d bazel-bin/libparry_rattle.so`):** `parry_opt::morton_encode_u64_batch_avx2` emits 256-bit AVX2 `vpsllq` / `vpand` / `vpor` on `%ymm` registers; 0 `ud2` instructions inside either Morton kernel.
- **Rattle planted-bug checks:**
  1. `base/src/lib.rt`: `<< 2` -> `<< 1` in `morton_encode_u64_scalar` -> refused by prover (`//base:parry_base_test FAILED TO BUILD`), restored.
  2. `opt/src/lib.rt`: `u64x4::splat(2)` -> `u64x4::splat(1)` in `morton_encode_u64x4` -> refused by prover (`//opt:parry_opt_test FAILED TO BUILD`), restored.

## 5. Optimization Triage (Bucket A vs Bucket B)

- **Bucket A (Backported to native Rust on `perf/ploc-morton-batch`):**
  1. 4-lane AVX2 `u64x4` magic-bit expansion (`split_by_3_u64x4_avx2`) paired with vectorized AVX2 quantization (`_mm_mul_ps` / `_mm_max_ps` / `_mm_cmplt_ps` / `_mm_cvttps_epi32` / `_mm256_cvtepu32_epi64` for `f32`, `_mm256_*_pd` for `f64`, with `#[cold]` scalar fallback for coordinates `>= 1024.0` or `+Inf`).
  2. Single batch-level AVX2 dispatch (`std::arch::is_x86_feature_detected!("avx2")` under `std`, compile-time `target_feature = "avx2"` under `no_std`), keeping all magic masks resident in YMM registers across the whole batch.
  3. Portable `no_std` 4-way `[u64; 4]` magic-bit fallback (`split_by_3_u64x4_scalar`) for non-AVX2, `no_std`, ARM, and WASM targets.
  4. Batch indexed Morton encoding (`encode_u64_unorm_indexed`) + `sort_unstable()` on `(u64, usize)` + direct gather into reused `next_leaves` buffer in `Bvh::rebuild_range_ploc` (exact same stable tie-breaking order as `sort_by_cached_key`).
- **Bucket B (Rattle-only):**
  1. Machine-checked totality (`#![total]`), bounds-check proof discharge, and formal lane-by-lane equivalence proof between `morton_encode_u64_batch_avx2` and `parry_morton64_spec`.

## 6. Native Verification Matrix & Planted-Bug Checks (`perf/ploc-morton-batch` @ `de60df2`)

- **Host / Toolchain:** Linux x86-64, `AMD Ryzen 9 7900X3D 12-Core Processor`, `rustc 1.100.1`, `cargo 1.100.1`, `--release` default flags.
- **Formatting & lints:**
  - `rustfmt --check` on touched files: **PASS**
  - `cargo clippy --lib -p parry3d -p parry3d-f64 -p parry2d -p parry2d-f64`: **0 warnings in touched files**
- **Test matrix:**
  - `parry3d --release --lib` (default `dim3,f32,std,spade`): **84 passed, 0 failed** (run)
  - `parry3d-f64 --release --lib` (`dim3,f64,std,spade`): **83 passed, 0 failed** (run)
  - `parry2d --release --lib` (`dim2,f32,std,spade`): **101 passed, 0 failed** (run)
  - `parry2d-f64 --release --lib` (`dim2,f64,std,spade`): **101 passed, 0 failed** (run)
  - `parry3d --features enhanced-determinism --lib -- morton bvh`: **8 passed, 0 failed** (run)
  - `parry3d`, `parry3d-f64`, `parry2d`, `parry2d-f64` `--doc morton`: **4/4 passed** (run)
  - `parry3d --features simd8`: **PASS** (compiled only)
  - `parry3d --no-default-features --features required-features` & `required-features,alloc`: **PASS** (compiled only)
  - `parry3d --no-default-features --features required-features[,alloc] --target thumbv7em-none-eabi`: **PASS** (compiled only)
  - `parry3d` & `parry2d --target wasm32-unknown-unknown`: **PASS** (compiled only)
  - ARM64 / macOS hardware: **not tested**
- **Native planted-bug checks (`cargo test -p parry3d --lib`):**
  1. `bug1_avx2_z_shift` (`::<2>` -> `::<1>`): **RED** (`batch_encode_matches_scalar_all_remainders` failed), restored.
  2. `bug2_avx2_lane_swap` (`p0.x`/`p1.x` swapped): **RED** (`batch_encode_matches_scalar_all_remainders` failed), restored.
  3. `bug3_avx2_overflow_guard` (`!= 0xF` -> `== 0x10`): **RED** (`batch_encode_matches_scalar_all_remainders` failed), restored.
  4. `bug4_magic_mask_5` (`0x1249_2492_4924_9249` -> `0x1249_2492_4924_9248`): **RED** (`split_by_3_and_encode_match_bit_reference` & `unit_axis_bit_order_matches_reference` failed), restored.
  5. `bug5_ploc_gather_idx` (`leaves[idx]` -> `leaves[0]`): **RED** (`ploc_build_identical_centroids_and_remainders` failed), restored.

## 7. Pinned CPU-0 Multi-Arm Benchmarks & Complete Cost

- **Setup:** `taskset -c 0`, `AMD Ryzen 9 7900X3D`, `rustc 1.100.1 --release`, default `parry3d` (`dim3,f32,std,spade`), medians over 30 rounds (Morton) / 25 rounds interleaved A/B (PLOC BVH) / 20 rounds interleaved A/B (`Voxels::new`) after warm-up.

### 7.1 Morton Batch Encoding (AoS `Vector`s for Parry arms; pre-quantized SoA `u64`s for Rattle FFI ceiling)

| Size `N` | `upstream-shipped` scalar loop (ns) | `native-backport` `morton_encode_u64_unorm_batch` (ns) | Speedup vs shipped | `rattle-base` FFI SoA (ns) | `rattle-opt` FFI SoA (ns) |
|---:|---:|---:|---:|---:|---:|
| 1,024 | 3,978 | 1,563 | **2.55x** | 1,242 | 921 |
| 16,384 | 63,721 | 25,328 | **2.52x** | 19,036 | 14,548 |
| 65,536 | 252,826 | 101,221 | **2.50x** | 76,484 | 65,233 |

Note: `rattle-opt` FFI operates on pre-quantized SoA `u64` coordinate slices; `native-backport` starts from AoS `Vector` (`f32`) slices and performs float quantization + AoS-to-SoA packing + 63-bit Morton bit-interleaving.

### 7.2 End-to-End PLOC BVH & `Voxels::new` (interleaved A/B on CPU 0)

| Workload | `upstream-shipped` median (ns) | `native-backport` median (ns) | Speedup vs shipped | Delta |
|---|---:|---:|---:|---:|
| `Bvh::from_leaves(Ploc, N=1,024)` | 663,991 | 662,298 | 1.003x | -1.7 µs |
| `Bvh::from_leaves(Ploc, N=8,192)` | 5,393,041 | 5,329,360 | 1.012x | -63.7 µs |
| `Bvh::from_leaves(Ploc, N=32,768)` | 21,835,359 | 21,632,437 | 1.009x | -202.9 µs |
| `Voxels::new(N=16,384 voxels)` | 45,018,217 | 45,009,290 | 1.000x | -8.9 µs |

Note: In `rebuild_range_ploc`, the O(N·R) neighbor-search merge loop (`SEARCH_RADIUS = 16`) dominates (~92% of total build time); in `Voxels::new`, chunk hashing and voxel neighbor-state recomputation dominate (~95%). `BvhBuildStrategy::Binned` (default) does not execute Morton encoding and sees no change.

### 7.3 Complete Cost (minimal linked `parry3d --release` binary calling `Bvh::from_leaves(Ploc, ...)`)

| Metric | `upstream-shipped` | `native-backport` | Delta |
|---|---:|---:|---:|
| Linked `.text` (`size`) | 340,544 B | 348,825 B | +8,281 B (+2.4%) |
| Linked total `dec` (`size`) | 358,306 B | 366,537 B | +8,231 B (+2.3%) |
| New external/runtime helpers (`nm -u`) | — | — | **0 symbols** |
| Stack usage | `< 64 B` | `< 256 B` (register/fixed `[u64; 4]`) | negligible |
| Diff footprint (`perf/ploc-morton-batch`) | — | 3 files (`+646 / -19`, incl. unit tests & doc-test) | self-contained in `morton.rs` & `bvh_ploc_build.rs` |
