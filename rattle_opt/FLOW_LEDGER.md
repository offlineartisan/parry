# Flow Ledger: `dimforge/parry` (`rattle-opt`)

## 1. Project Rules & Provenance Audit

- **Repository:** `dimforge/parry` (fork: `offlineartisan/parry`)
- **Base commit:** `b3c3584ce9be9bf6edb821fd7548b817087131ff` (`upstream/master`)
- **Effective license:** `Apache-2.0` (repo root `LICENSE`, workspace `Cargo.toml`); `src/utils/morton.rs` derived from `obvhs` under `MIT/Apache 2` license; `src/partitioning/bvh/bvh_ploc_build.rs` under root `Apache-2.0`. Permissive — `rattle-opt` has no copyleft restriction.
- **AI policy (quoted):** No AI restriction in `CONTRIBUTING.md`; repo ships `Claude.md` ("This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.").
- **Issue-first rule (`CONTRIBUTING.md`):** "It is strongly recommended to open an issue or to discuss with us on Discord before fixing complicated issues, or implementing new features." (Not a mandatory gate for focused optimizations, flagged for lead before upstream submission.)
- **Base branch & template:** `master`; no PR template in `.github/`.
- **Required checks (`.github/workflows/parry-ci-build.yml`):** `cargo fmt -- --check`, `RUSTFLAGS="-D warnings" cargo clippy`, `cargo test` (`parry3d`, `parry3d-f64`, `parry2d`, `parry2d-f64`), `no_std` (`x86_64-unknown-linux-gnu`, `thumbv7em-none-eabihf` with and without `alloc`), `wasm32-unknown-unknown`, `enhanced-determinism`, `simd8`, `cargo doc --workspace --no-deps`.
- **Open/recent PRs on target files:** None (`#482`, `#468`, `#465`, `#447` do not touch `src/utils/morton.rs` or `src/partitioning/bvh/bvh_ploc_build.rs`).

## 2. `dsp_core` Reuse & Jev Match Log

- **Direct `dsp_core` audit (`/home/offlineartisan/rattle/proofs/dsp_core/`):**
  - `dsp_core::expand_bits2_u64` (`specs/Morton.antt::expand2_u64`): bit-for-bit identical constants and shift-or-mask stages to `parry::utils::morton::split_by_3_u64` (`0x1fffff`, `<< 32 & 0x001f00000000ffff`, `<< 16 & 0x001f0000ff0000ff`, `<< 8 & 0x100f00f00f00f00f`, `<< 4 & 0x10c30c30c30c30c3`, `<< 2 & 0x1249249249249249`).
  - `dsp_core::expand_bits2_u64x4`: 4-lane `u64x4` SIMD expansion proved lane-by-lane equal to `expand2_u64`.
  - `dsp_core::load_u64x4` / `dsp_core::store_u64x4`: verified 4-lane slice load/store helpers.
  - Note on axis ordering: `dsp_core::morton64_scalar(x, y, z)` encodes `(expand(x) << 2) | (expand(y) << 1) | expand(z)` (ArborX order), whereas `parry` encodes `expand(x) | (expand(y) << 1) | (expand(z) << 2)` (`z` at bit 2, `y` at bit 1, `x` at bit 0). Therefore `parry_base` and `parry_opt` directly call `dsp_core::expand_bits2_u64` and `dsp_core::expand_bits2_u64x4` with `parry`'s exact `x | (y << 1) | (z << 2)` interleave order.
  - Note: `jev_proof_match.py match` exited with parser error (`failed to locate body for pub fn load_f64x4`), so direct `dsp_core` inspection was used per `rattlecage/SKILL.md` §2.2. Scout dossier also recorded Jev coverage `2.23` (`morton_spatial`, `p=1.00`, `head=2.19`).

## 3. Oracle & Numerical Contract

- **Regime A:** Exact 63-bit integer bit-interleaving (`0`-bit error).
- Oracle digests & independent bit-by-bit reference checks: *pending measurement in Step 3/5*.

## 4. Proved Rattle Crates (`rattle_opt/`)

*Pending Bazel build & test results in Step 2-3.*

## 5. Optimization Triage (Bucket A vs Bucket B)

- **Bucket A (Backported to native Rust on `perf/ploc-morton-batch`):**
  1. 4-lane AVX2 `u64x4` magicbits Morton bit-expansion (`_mm256_and_si256` / `_mm256_or_si256` / `_mm256_slli_epi64`) with a single batch-level `is_x86_feature_detected!("avx2")` dispatch (under `std`) or compile-time `target_feature = "avx2"` (under `no_std`), keeping the 5 magic-bit constants resident in YMM registers across the whole batch.
  2. Portable 4-way unrolled `[u64; 4]` magicbits fallback for `no_std` / non-AVX2 / ARM64 / WASM targets (auto-vectorizable and ILP-friendly).
  3. Batch leaf Morton key computation + `sort_unstable()` on `(u64, usize)` + single-pass gather into the already-allocated `next_leaves` buffer in `Bvh::rebuild_range_ploc` (exact same stable sort order as `sort_by_cached_key` because every leaf index `0..len` is unique).
- **Bucket B (Rattle-only):**
  1. Machine-checked totality (`#![total]`), zero-bounds-check proof discharge, and formal lane-by-lane equivalence proof between `morton_encode_u64_batch_avx2` and `parry_morton64_spec` (`morton_encode_u64_batch_scalar`).

## 6. Verification & Benchmark Results

*Pending execution in Steps 3-5.*
