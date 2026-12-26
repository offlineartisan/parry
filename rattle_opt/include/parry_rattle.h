#ifndef PARRY_RATTLE_H
#define PARRY_RATTLE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Verified scalar 63-bit 3D Morton batch encoder (parry_base).
 *
 * Computes for every k in [0, n):
 *   out[k] = split_by_3_u64(xs[k]) | (split_by_3_u64(ys[k]) << 1) | (split_by_3_u64(zs[k]) << 2)
 * matching dimforge/parry's src/utils/morton.rs bit-for-bit.
 *
 * Preconditions (requires):
 *   - xs_len == ys_len == zs_len == out_len
 *   - All slice pointers are valid for their respective lengths (non-NULL when len > 0)
 *   - `out` does not alias `xs`, `ys`, or `zs`
 */
void parry_morton_encode_u64_batch_base(
    const uint64_t *xs_ptr, size_t xs_len,
    const uint64_t *ys_ptr, size_t ys_len,
    const uint64_t *zs_ptr, size_t zs_len,
    uint64_t *out_ptr, size_t out_len);

/*
 * Verified 4-lane AVX2 u64x4 63-bit 3D Morton batch encoder (parry_opt).
 *
 * Proved 0-bit identical to parry_morton_encode_u64_batch_base for all inputs.
 *
 * Preconditions (requires):
 *   - xs_len == ys_len == zs_len == out_len
 *   - All slice pointers are valid for their respective lengths (non-NULL when len > 0)
 *   - `out` does not alias `xs`, `ys`, or `zs`
 */
void parry_morton_encode_u64_batch_opt(
    const uint64_t *xs_ptr, size_t xs_len,
    const uint64_t *ys_ptr, size_t ys_len,
    const uint64_t *zs_ptr, size_t zs_len,
    uint64_t *out_ptr, size_t out_len);

#ifdef __cplusplus
}
#endif

#endif /* PARRY_RATTLE_H */
