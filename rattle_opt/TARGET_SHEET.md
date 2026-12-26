# Target Sheet: `dimforge/parry`

## 1. Repository & Upstream Policy

- **Upstream URL:** `https://github.com/dimforge/parry`
- **Fork URL:** `https://github.com/offlineartisan/parry`
- **Base commit (frozen):** `b3c3584ce9be9bf6edb821fd7548b817087131ff` (`upstream/master`)
- **PR base branch:** `master` (verified via `git branch -r` and `.github/workflows/parry-ci-build.yml`)
- **License audit:**
  - Repo root `LICENSE`: `Apache-2.0`
  - `Cargo.toml` (`[workspace.package]`): `license = "Apache-2.0"`
  - `src/utils/morton.rs`: header states `From https://github.com/DGriffin91/obvhs/tree/main/src/ploc/morton.rs // MIT/Apache 2 license.`
  - `src/partitioning/bvh/bvh_ploc_build.rs`: no separate header; covered by root `Apache-2.0`.
  - Copyleft boundary: **None** (permissive `Apache-2.0` throughout). No `rattlecage-copyleft` restriction applies.
- **AI policy:**
  - AI-friendly: repository ships `Claude.md` in repo root with detailed guidance for AI contributors; `CONTRIBUTING.md` contains no AI restriction.
- **Issue-first / contribution rules (`CONTRIBUTING.md`):**
  - "It is strongly recommended to open an issue or to discuss with us on Discord before fixing complicated issues, or implementing new features." (Not a strict ban on small focused perf PRs, but note in PR staging.)
  - PR template: none in `.github/`.
- **Formatter & compiler/lint gates (`.github/workflows/parry-ci-build.yml`, `Cargo.toml`):**
  - `cargo fmt -- --check` (`rustfmt.toml` has defaults only, all options commented out)
  - `RUSTFLAGS="-D warnings" cargo clippy`
  - Workspace clippy lints in `Cargo.toml`:
    - `alloc_instead_of_core = "warn"`
    - `std_instead_of_alloc = "warn"`
    - `std_instead_of_core = "warn"`
  - `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --features bytemuck-serialize,serde-serialize,parallel --no-deps --document-private-items`
  - Rust edition: `2021` (workspace `Cargo.toml`), tested locally with `rustc 1.100.1`.
  - Doc-test rule (`Claude.md`): any doc-test importing `parry3d::` / `parry2d::` must gate on BOTH dimension and precision features (`#[cfg(all(feature = "dim3", feature = "f32"))]`, etc.).
- **Coding conventions (read from `src/utils/morton.rs` and `src/partitioning/bvh/bvh_ploc_build.rs`):**
  - `#![no_std]` compatible crate root: use `core::` and `alloc::`, never `std::` directly in `src/` unless behind `#[cfg(feature = "std")]`.
  - Shared source `src/` compiled by 4 workspace crates: `parry2d` (`dim2`, `f32`), `parry3d` (`dim3`, `f32`), `parry2d-f64` (`dim2`, `f64`), `parry3d-f64` (`dim3`, `f64`).
  - `#[inline]` / `#[inline(always)]` on small numeric helpers.
  - `src/utils/morton.rs` uses `#[cfg(feature = "dim2")]` and `#[cfg(feature = "dim3")]`, and `#[cfg_attr(feature = "f64", expect(clippy::unnecessary_cast))]`.
- **Work in flight (`gh pr list --repo dimforge/parry --state all --limit 40`):**
  - `#482` [OPEN] `fix: map leaf ids correctly in Bvh::from_iter for one or two leaves` — touches `bvh_tree.rs`, does not touch `morton.rs` or `bvh_ploc_build.rs`.
  - `#468` [OPEN] `fix: make enhanced-determinism cover the math calls that go to the platform's libm under std` — does not touch `morton.rs` or `bvh_ploc_build.rs`.
  - `#465` [OPEN] `fix(bvh): run check on root-level pairs in leaf_pairs` — does not touch `morton.rs` or `bvh_ploc_build.rs`.
  - `#447` [MERGED] `feat: add deformable polylines/meshes` — unrelated.
  - **Zero open PR conflicts** on `src/utils/morton.rs` or `src/partitioning/bvh/bvh_ploc_build.rs`.

## 2. Intended Execution Environments & Build Matrix

| Target / Preset | Hot-Path Backend | Compiler / Arch | Default FP Contraction | Stack Constraints | Verification Method |
|---|---|---|---|---|---|
| `parry3d` (default: `dim3,f32,std,spade`) | Scalar / runtime AVX2 batch Morton on x86-64 | `rustc 1.100.1` / `x86_64-unknown-linux-gnu` | None in Rust (`f32`/`f64` IEEE-754) | Standard OS stack | Native (`cargo test -p parry3d --release`) |
| `parry3d-f64` (default: `dim3,f64,std,spade`) | Scalar / runtime AVX2 batch Morton on x86-64 | `rustc 1.100.1` / `x86_64-unknown-linux-gnu` | None in Rust | Standard OS stack | Native (`cargo test -p parry3d-f64 --release`) |
| `parry2d` (default: `dim2,f32,std,spade`) | Scalar / runtime AVX2 batch Morton on x86-64 | `rustc 1.100.1` / `x86_64-unknown-linux-gnu` | None in Rust | Standard OS stack | Native (`cargo test -p parry2d --release`) |
| `parry2d-f64` (default: `dim2,f64,std,spade`) | Scalar / runtime AVX2 batch Morton on x86-64 | `rustc 1.100.1` / `x86_64-unknown-linux-gnu` | None in Rust | Standard OS stack | Native (`cargo test -p parry2d-f64 --release`) |
| `parry3d` + `enhanced-determinism` | Exact integer magicbits (scalar or AVX2, 0-bit identical); `glamx/scalar-math` | `rustc 1.100.1` / `x86_64-unknown-linux-gnu` | None | Standard OS stack | Native (`cargo test -p parry3d --features enhanced-determinism`) |
| `parry3d` + `simd8` | Same Morton integer path (`simd8` widens `SimdReal` only) | `rustc 1.100.1` / `x86_64-unknown-linux-gnu` | None | Standard OS stack | Native (`cargo check -p parry3d --features simd8`) |
| `no_std` (`--no-default-features --features required-features,alloc`) | Portable 4-way unrolled `[u64; 4]` magicbits (or compile-time `target_feature="avx2"`) | `rustc 1.100.1` / `x86_64-unknown-linux-gnu` | None | Embedded-friendly (small stack arrays only, `< 256 B`) | Native (`cargo check`) |
| Embedded ARM (`thumbv7em-none-eabi`) | Portable 4-way `[u64; 4]` magicbits | `rustc 1.100.1` / Cortex-M4/M7 | None | MCU SRAM-constrained (`< 256 B` local stack) | Compiled only (`cargo check --target thumbv7em-none-eabi`) |
| WebAssembly (`wasm32-unknown-unknown`) | Portable 4-way `[u64; 4]` magicbits | `rustc 1.100.1` / `wasm32` | None | WASM linear stack | Compiled only (`cargo check --target wasm32-unknown-unknown`) |
| ARM64 Linux (`aarch64-unknown-linux-musl`) | Portable 4-way `[u64; 4]` magicbits | `rustc 1.100.1` / `aarch64` | None | Standard OS stack | Not run / optional compile check |

## 3. Configuration Options

| Option | Default | Effect on output | Effect on speed or memory | Upstream tests that build it |
|---|---|---|---|---|
| `dim3` / `dim2` | Per crate (`parry3d` vs `parry2d`) | `dim2` encodes `(x, y, 0)`; `dim3` encodes `(x, y, z)` | `dim2` skips Z-axis bit expansion (2 axes vs 3) | All CI jobs |
| `f32` / `f64` | Per crate (`parry*` vs `parry*-f64`) | `morton_encode_u64_unorm` widens `p.{x,y,z} as f64 * (1u64 << 21) as f64` before `as u32` | `f32` has 32-byte `BvhNodeWide`/2; `f64` has larger `BvhNode` | `cargo test` workspace |
| `std` | Enabled by default | None (integer bit-interleaving identical) | Enables runtime `std::is_x86_feature_detected!("avx2")` dispatch on x86-64 | All desktop CI jobs |
| `alloc` | Enabled via `std`/`spade` | None (required for `Bvh` / `rebuild_range_ploc`) | Enables `Vec` | `build-no-std` (`alloc` job) |
| `enhanced-determinism` | Off | Forces `glamx/scalar-math` and `simba/libm_force`; integer Morton bits are 0-bit identical | Slightly slower float math outside Morton | `build-native` (`Check enhanced-determinism`) |
| `simd8` | Off | None on Morton keys | Widens BVH traversal SIMD (`f32` only) | `build-native` (`Build parry3d 8-lanes SIMD`) |
| `parallel` | Off | None on PLOC (currently sequential) | Enables rayon in other modules | `tests` (`Run tests (parallel)`) |
| `wavefront` | Off | None | Adds OBJ export | `tests` (`Run tests`) |

**Default configuration (headline):** `parry3d` (`dim3`, `f32`, `std`, `spade`) in `--release` on `x86_64-unknown-linux-gnu`.

## 4. Shipped-Build Impact Truth Table

| File / Symbol | Targets that execute it | Targets that bypass it |
|---|---|---|
| `src/utils/morton.rs`: `morton_encode_u64_unorm`, `morton_encode_u64_unorm_batch` / `morton_encode_u64_x4` | All 4 crates (`parry3d`, `parry3d-f64`, `parry2d`, `parry2d-f64`) when calling `morton::morton_encode_u64_unorm*` directly or building a BVH with `BvhBuildStrategy::Ploc` (including `Voxels::new` at `src/shape/voxels/voxels.rs:596`). | `BvhBuildStrategy::Binned` (default strategy in `BvhBuildStrategy::default()`) and incremental `Bvh::insert` do NOT call Morton encoding. |
| `src/partitioning/bvh/bvh_ploc_build.rs`: `Bvh::rebuild_range_ploc` | `Bvh::from_leaves(BvhBuildStrategy::Ploc, ...)`, `Bvh::from_iter(BvhBuildStrategy::Ploc, ...)`, `Bvh::rebuild_with_strategy(..., BvhBuildStrategy::Ploc)`, `Voxels::new(...)` (which explicitly passes `BvhBuildStrategy::Ploc`). | `BvhBuildStrategy::Binned` (`bvh_binned_build.rs`). |

## 5. Numerical & Cross-Backend API Contract

- **Precision Regime:** **Regime A (Exact integer bit-interleaving, 0-bit error)**.
  - For any integer coordinate triple `(x, y, z) : (u32, u32, u32)`:
    - `split_by_3_u64(a)` masks to the low 21 bits (`a as u64 & 0x1fffff`) and spreads bit `i ∈ [0, 20]` to bit position `3*i` via the 5 magic-bit shift-or-mask stages:
      - Stage 0: `x0 = v & 0x1fffff`
      - Stage 1: `x1 = (x0 | (x0 << 32)) & 0x001f_0000_0000_ffff`
      - Stage 2: `x2 = (x1 | (x1 << 16)) & 0x001f_0000_ff00_00ff`
      - Stage 3: `x3 = (x2 | (x2 << 8))  & 0x100f_00f0_0f00_f00f`
      - Stage 4: `x4 = (x3 | (x3 << 4))  & 0x10c3_0c30_c30c_30c3`
      - Stage 5: `x5 = (x4 | (x4 << 2))  & 0x1249_2492_4924_9249`
    - `morton_encode_u64(x, y, z) = split_by_3_u64(x) | (split_by_3_u64(y) << 1) | (split_by_3_u64(z) << 2)`.
  - For `morton_encode_u64_unorm(p: Vector)`:
    - Quantization remains **unchanged**: `(p.x as f64 * (1u64 << 21) as f64) as u32` (and `y`, plus `z` under `dim3`, or `0` under `dim2`).
    - Because Rust's `(f64 * 2097152.0) as u32` is saturating IEEE-754 float-to-int conversion (no FMA contraction, exact power-of-two scaling), and the bit-interleaving is pure integer bit arithmetic, outputs are **0-bit identical** across scalar, 4-way unrolled, and AVX2 `u64x4` paths, preserving `enhanced-determinism`.
  - For `rebuild_range_ploc`:
    - Leaf sorting preserves the exact stable order of `leaves.sort_by_cached_key(|node| morton_encode_u64_unorm((node.center() - aabb.mins) * inv_extents))` (ties broken by original leaf index `0..len`).
    - Resulting `Bvh` tree structure (nodes, parents, leaf indices) is bit-identical to unmodified upstream.
- **Two References:**
  1. **Previous implementation (compatibility / frozen oracle):** Unmodified `upstream/master` (`b3c3584ce9be9bf6edb821fd7548b817087131ff`) `morton_encode_u64_unorm` and `Bvh::from_leaves(BvhBuildStrategy::Ploc, ...)`.
  2. **Independent reference (accuracy):** Pure bit-by-bit loop placing bit `i` of `x & 0x1fffff` at `3*i`, bit `i` of `y & 0x1fffff` at `3*i + 1`, and bit `i` of `z & 0x1fffff` at `3*i + 2` for `i = 0..21`.

## 6. Stack Frame Budget

- `morton::split_by_3_u64` / `morton_encode_u64_unorm`: pure register/leaf arithmetic (`< 64 B` stack).
- Batch helper (`morton_encode_u64_x4` / `morton_encode_u64_unorm_batch`): operates in registers / small fixed arrays (`[u64; 4]` = 32 bytes; 3 coordinates = 96 bytes), well below embedded stack budgets (`< 256 B`). No large stack buffers are added to `rebuild_range_ploc`.

## 7. Role of Rattle on Each Target

- **x86-64 Linux (`rattle_opt/` on branch `rattle-opt`):** Proved `#![total]` Rattle kernels (`parry_base` reusing `@rattle_dsp_proofs//dsp_core::expand_bits2_u64`; `parry_opt` reusing `@rattle_dsp_proofs//dsp_core::{expand_bits2_u64x4, load_u64x4, store_u64x4}`) with 0 axioms, exported via `libparry_rattle.so` (`parry_bridge`) as the proved FFI reference & ceiling.
- **All upstream Rust targets (branch `perf/ploc-morton-batch`):** Clean, zero-Rattle idiomatic Rust backport in `src/utils/morton.rs` and `src/partitioning/bvh/bvh_ploc_build.rs`. Rattle proofs cover the separate x86-64 Rattle kernels only, never the native Rust patch.
