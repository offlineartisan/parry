use parry3d::bounding_volume::Aabb;
use parry3d::math::{IVector, Vector};
use parry3d::partitioning::{Bvh, BvhBuildStrategy};
use parry3d::shape::Voxels;
use parry3d::utils::morton;
use std::hint::black_box;
use std::time::Instant;

extern "C" {
    fn parry_morton_encode_u64_batch_base(
        xs_ptr: *const u64,
        xs_len: usize,
        ys_ptr: *const u64,
        ys_len: usize,
        zs_ptr: *const u64,
        zs_len: usize,
        out_ptr: *mut u64,
        out_len: usize,
    );

    fn parry_morton_encode_u64_batch_opt(
        xs_ptr: *const u64,
        xs_len: usize,
        ys_ptr: *const u64,
        ys_len: usize,
        zs_ptr: *const u64,
        zs_len: usize,
        out_ptr: *mut u64,
        out_len: usize,
    );
}

/// Independent bit-by-bit reference (exact 63-bit 3D Morton code: x at 3i, y at 3i+1, z at 3i+2).
fn ref_morton_encode_u64(x: u32, y: u32, z: u32) -> u64 {
    let mut code = 0u64;
    for i in 0..21u32 {
        let bx = ((x >> i) & 1) as u64;
        let by = ((y >> i) & 1) as u64;
        let bz = ((z >> i) & 1) as u64;
        code |= bx << (3 * i);
        code |= by << (3 * i + 1);
        code |= bz << (3 * i + 2);
    }
    code
}

/// Pure-Rust SHA-256 (FIPS 180-4) for deterministic oracle digests with zero extra crates.
struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bits: u64,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_bits: 0,
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(Self::K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        self.h[0] = self.h[0].wrapping_add(a);
        self.h[1] = self.h[1].wrapping_add(b);
        self.h[2] = self.h[2].wrapping_add(c);
        self.h[3] = self.h[3].wrapping_add(d);
        self.h[4] = self.h[4].wrapping_add(e);
        self.h[5] = self.h[5].wrapping_add(f);
        self.h[6] = self.h[6].wrapping_add(g);
        self.h[7] = self.h[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bits = self.total_bits.wrapping_add((data.len() as u64) * 8);
        while !data.is_empty() {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
    }

    fn update_u64(&mut self, v: u64) {
        self.update(&v.to_le_bytes());
    }

    fn update_u32(&mut self, v: u32) {
        self.update(&v.to_le_bytes());
    }

    fn update_f32(&mut self, v: f32) {
        self.update(&v.to_bits().to_le_bytes());
    }

    fn finish_hex(mut self) -> String {
        let bit_len = self.total_bits;
        self.update(&[0x80]);
        while self.buf_len != 56 {
            self.update(&[0x00]);
        }
        self.update(&bit_len.to_be_bytes());
        let mut out = String::with_capacity(64);
        for word in self.h {
            out.push_str(&format!("{:08x}", word));
        }
        out
    }
}

struct XorShift64(u64);

impl XorShift64 {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_unorm_f32(&mut self) -> f32 {
        // Uniform in [0.0, 1.0)
        ((self.next_u64() >> 40) as f32) * (1.0f32 / (1u32 << 24) as f32)
    }
}

fn hash_bvh(bvh: &Bvh) -> String {
    let mut h = Sha256::new();
    h.update_u32(bvh.leaf_count());
    let root = bvh.root_aabb();
    for v in [root.mins.x, root.mins.y, root.mins.z, root.maxs.x, root.maxs.y, root.maxs.z] {
        h.update_f32(v);
    }
    // Hash every leaf AABB by leaf id
    for leaf_id in 0..bvh.leaf_count() {
        if let Some(node) = bvh.leaf_node(leaf_id) {
            let aabb = node.aabb();
            for v in [aabb.mins.x, aabb.mins.y, aabb.mins.z, aabb.maxs.x, aabb.maxs.y, aabb.maxs.z] {
                h.update_f32(v);
            }
        }
    }
    // Hash full tree topology by DFS traversal over internal + leaf nodes
    let mut order = Vec::new();
    bvh.traverse(|node| {
        order.push((
            node.mins().x.to_bits(),
            node.mins().y.to_bits(),
            node.mins().z.to_bits(),
            node.maxs().x.to_bits(),
            node.maxs().y.to_bits(),
            node.maxs().z.to_bits(),
            node.leaf_data().unwrap_or(u32::MAX),
        ));
        parry3d::partitioning::TraversalAction::Continue
    });
    h.update_u64(order.len() as u64);
    for (a, b, c, d, e, f, lc) in order {
        h.update_u32(a);
        h.update_u32(b);
        h.update_u32(c);
        h.update_u32(d);
        h.update_u32(e);
        h.update_u32(f);
        h.update_u32(lc);
    }
    h.finish_hex()
}

fn make_points(n: usize, seed: u64) -> Vec<Vector> {
    let mut rng = XorShift64(seed);
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        if i == 0 {
            pts.push(Vector::new(0.0, 0.0, 0.0));
        } else if i == 1 {
            pts.push(Vector::new(1.0, 1.0, 1.0));
        } else if i == 2 {
            pts.push(Vector::new(1.0, 0.0, 0.0));
        } else if i == 3 {
            pts.push(Vector::new(0.0, 1.0, 0.0));
        } else if i == 4 {
            pts.push(Vector::new(0.0, 0.0, 1.0));
        } else if i == 5 {
            pts.push(Vector::new(0.99999994, 0.5, 0.25));
        } else {
            pts.push(Vector::new(
                rng.next_unorm_f32(),
                rng.next_unorm_f32(),
                rng.next_unorm_f32(),
            ));
        }
    }
    pts
}

fn make_aabbs(n: usize, seed: u64) -> Vec<Aabb> {
    let mut rng = XorShift64(seed);
    (0..n)
        .map(|_| {
            let cx = rng.next_unorm_f32() * 100.0 - 50.0;
            let cy = rng.next_unorm_f32() * 100.0 - 50.0;
            let cz = rng.next_unorm_f32() * 100.0 - 50.0;
            let hx = 0.05 + rng.next_unorm_f32() * 0.5;
            let hy = 0.05 + rng.next_unorm_f32() * 0.5;
            let hz = 0.05 + rng.next_unorm_f32() * 0.5;
            Aabb::new(
                Vector::new(cx - hx, cy - hy, cz - hz),
                Vector::new(cx + hx, cy + hy, cz + hz),
            )
        })
        .collect()
}

fn make_voxel_coords(n: usize, seed: u64) -> Vec<IVector> {
    let mut rng = XorShift64(seed);
    (0..n)
        .map(|_| {
            let x = ((rng.next_u64() % 256) as i32) - 128;
            let y = ((rng.next_u64() % 256) as i32) - 128;
            let z = ((rng.next_u64() % 256) as i32) - 128;
            IVector::new(x, y, z)
        })
        .collect()
}

fn run_parity() {
    let n = 16384 + 3; // non-multiple of 4 to test SIMD + tail
    let pts = make_points(n, 0x9e3779b97f4a7c15);
    let scale = (1u64 << 21) as f64;

    let mut xs = Vec::with_capacity(n);
    let mut ys = Vec::with_capacity(n);
    let mut zs = Vec::with_capacity(n);
    let mut out_ref = Vec::with_capacity(n);
    let mut out_parry = Vec::with_capacity(n);

    for &p in &pts {
        let x = (p.x as f64 * scale) as u32;
        let y = (p.y as f64 * scale) as u32;
        let z = (p.z as f64 * scale) as u32;
        xs.push(x as u64);
        ys.push(y as u64);
        zs.push(z as u64);
        out_ref.push(ref_morton_encode_u64(x, y, z));
        out_parry.push(morton::morton_encode_u64_unorm(p));
    }

    // Also test overflow bits above 21 bits on raw integer inputs
    let mut int_xs = xs.clone();
    let mut int_ys = ys.clone();
    let mut int_zs = zs.clone();
    int_xs[0] = 0x1f_ffff;
    int_ys[0] = 0x1f_ffff;
    int_zs[0] = 0x1f_ffff;
    int_xs[1] = 0x3f_ffff; // bit 21 set -> must mask to 0x1f_ffff
    int_ys[1] = 0x20_0000; // bit 21 set -> must mask to 0
    int_zs[1] = 0xff_ffff; // bits 21..23 set -> must mask to 0x1f_ffff

    let mut out_rattle_base = vec![0u64; n];
    let mut out_rattle_opt = vec![0u64; n];
    unsafe {
        parry_morton_encode_u64_batch_base(
            xs.as_ptr(), xs.len(), ys.as_ptr(), ys.len(), zs.as_ptr(), zs.len(),
            out_rattle_base.as_mut_ptr(), out_rattle_base.len(),
        );
        parry_morton_encode_u64_batch_opt(
            xs.as_ptr(), xs.len(), ys.as_ptr(), ys.len(), zs.as_ptr(), zs.len(),
            out_rattle_opt.as_mut_ptr(), out_rattle_opt.len(),
        );
    }

    let mut diffs_ref_parry = 0usize;
    let mut diffs_parry_base = 0usize;
    let mut diffs_parry_opt = 0usize;
    for i in 0..n {
        if out_ref[i] != out_parry[i] { diffs_ref_parry += 1; }
        if out_parry[i] != out_rattle_base[i] { diffs_parry_base += 1; }
        if out_parry[i] != out_rattle_opt[i] { diffs_parry_opt += 1; }
    }

    assert_eq!(diffs_ref_parry, 0, "ref vs parry3d mismatch");
    assert_eq!(diffs_parry_base, 0, "parry3d vs rattle-base mismatch");
    assert_eq!(diffs_parry_opt, 0, "parry3d vs rattle-opt mismatch");

    #[cfg(feature = "with-batch")]
    {
        let mut out_parry_batch = vec![0u64; n];
        morton::morton_encode_u64_unorm_batch(&pts, &mut out_parry_batch);
        let diffs_batch = (0..n).filter(|&i| out_parry[i] != out_parry_batch[i]).count();
        assert_eq!(diffs_batch, 0, "parry3d scalar vs parry3d batch mismatch");
        println!("PARITY_PARRY_BATCH: PASS (0 / {} diffs)", n);
    }

    // Raw integer overflow-bit masking parity
    let mut int_base = vec![0u64; n];
    let mut int_opt = vec![0u64; n];
    unsafe {
        parry_morton_encode_u64_batch_base(
            int_xs.as_ptr(), n, int_ys.as_ptr(), n, int_zs.as_ptr(), n, int_base.as_mut_ptr(), n,
        );
        parry_morton_encode_u64_batch_opt(
            int_xs.as_ptr(), n, int_ys.as_ptr(), n, int_zs.as_ptr(), n, int_opt.as_mut_ptr(), n,
        );
    }
    for i in 0..n {
        let r = ref_morton_encode_u64(int_xs[i] as u32, int_ys[i] as u32, int_zs[i] as u32);
        assert_eq!(int_base[i], r, "raw int base mismatch at {}", i);
        assert_eq!(int_opt[i], r, "raw int opt mismatch at {}", i);
    }

    // Oracle digests
    let mut hm = Sha256::new();
    for &c in &out_parry {
        hm.update_u64(c);
    }
    let morton_sha = hm.finish_hex();

    let aabbs = make_aabbs(4096, 0x123456789abcdef0);
    let bvh = Bvh::from_leaves(BvhBuildStrategy::Ploc, &aabbs);
    let bvh_sha = hash_bvh(&bvh);

    let vox_coords = make_voxel_coords(16384, 0xfedcba9876543210);
    let voxels = Voxels::new(Vector::splat(0.25), &vox_coords);
    let mut hv = Sha256::new();
    let dom = voxels.domain();
    for p in dom {
        hv.update_u32(p.x as u32);
        hv.update_u32(p.y as u32);
        hv.update_u32(p.z as u32);
    }
    // Query voxels via chunk BVH using a deterministic AABB intersection query
    let query_aabb = Aabb::new(Vector::splat(-10.0), Vector::splat(10.0));
    let mut hit_count = 0u64;
    for v in voxels.voxels_intersecting_local_aabb(&query_aabb) {
        hv.update_u32(v.grid_coords.x as u32);
        hv.update_u32(v.grid_coords.y as u32);
        hv.update_u32(v.grid_coords.z as u32);
        hit_count += 1;
    }
    hv.update_u64(hit_count);
    let vox_sha = hv.finish_hex();

    println!("PARITY_ALL: PASS (0 / {} diffs across ref, parry3d, rattle-base, rattle-opt)", n);
    println!("ORACLE_MORTON_16387_SHA256={}", morton_sha);
    println!("ORACLE_PLOC_BVH_4096_SHA256={}", bvh_sha);
    println!("ORACLE_VOXELS_16384_SHA256={}", vox_sha);
}

fn median_ns(mut samples: Vec<u64>) -> u64 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn bench_fn<F: FnMut()>(warmup: usize, rounds: usize, mut f: F) -> u64 {
    for _ in 0..warmup {
        f();
    }
    let mut times = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let t0 = Instant::now();
        f();
        times.push(t0.elapsed().as_nanos() as u64);
    }
    median_ns(times)
}

fn run_bench() {
    let rounds = 30usize;
    let warmup = 5usize;

    for &n in &[1024usize, 16384, 65536] {
        let pts = make_points(n, 0x9e3779b97f4a7c15 ^ (n as u64));
        let scale = (1u64 << 21) as f64;
        let xs: Vec<u64> = pts.iter().map(|p| (p.x as f64 * scale) as u32 as u64).collect();
        let ys: Vec<u64> = pts.iter().map(|p| (p.y as f64 * scale) as u32 as u64).collect();
        let zs: Vec<u64> = pts.iter().map(|p| (p.z as f64 * scale) as u32 as u64).collect();
        let mut out = vec![0u64; n];

        let t_parry_scalar = bench_fn(warmup, rounds, || {
            let p = black_box(&pts);
            let o = black_box(&mut out);
            for (dst, &pt) in o.iter_mut().zip(p.iter()) {
                *dst = morton::morton_encode_u64_unorm(pt);
            }
            black_box(&o);
        });

        #[cfg(feature = "with-batch")]
        let t_parry_batch = bench_fn(warmup, rounds, || {
            let p = black_box(&pts);
            let o = black_box(&mut out);
            morton::morton_encode_u64_unorm_batch(p, o);
            black_box(&o);
        });

        let t_rattle_base = bench_fn(warmup, rounds, || {
            let o = black_box(&mut out);
            unsafe {
                parry_morton_encode_u64_batch_base(
                    black_box(xs.as_ptr()), n,
                    black_box(ys.as_ptr()), n,
                    black_box(zs.as_ptr()), n,
                    o.as_mut_ptr(), n,
                );
            }
            black_box(&o);
        });

        let t_rattle_opt = bench_fn(warmup, rounds, || {
            let o = black_box(&mut out);
            unsafe {
                parry_morton_encode_u64_batch_opt(
                    black_box(xs.as_ptr()), n,
                    black_box(ys.as_ptr()), n,
                    black_box(zs.as_ptr()), n,
                    o.as_mut_ptr(), n,
                );
            }
            black_box(&o);
        });

        print!(
            "BENCH_MORTON n={} parry_scalar_ns={} rattle_base_ns={} rattle_opt_ns={}",
            n, t_parry_scalar, t_rattle_base, t_rattle_opt
        );
        #[cfg(feature = "with-batch")]
        print!(" parry_batch_ns={}", t_parry_batch);
        println!();
    }

    // End-to-end PLOC BVH build
    for &n in &[1024usize, 8192, 32768] {
        let aabbs = make_aabbs(n, 0x123456789abcdef0 ^ (n as u64));
        let t_ploc = bench_fn(3, 25, || {
            let bvh = Bvh::from_leaves(BvhBuildStrategy::Ploc, black_box(&aabbs));
            black_box(bvh);
        });
        println!("BENCH_PLOC_BVH n={} median_ns={}", n, t_ploc);
    }

    // End-to-end Voxels::new (uses BvhBuildStrategy::Ploc internally)
    for &n in &[16384usize, 65536] {
        let coords = make_voxel_coords(n, 0xfedcba9876543210 ^ (n as u64));
        let t_vox = bench_fn(3, 25, || {
            let v = Voxels::new(Vector::splat(0.25), black_box(&coords));
            black_box(v);
        });
        println!("BENCH_VOXELS_NEW n={} median_ns={}", n, t_vox);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let do_parity = args.iter().any(|a| a == "--parity") || args.len() == 1;
    let do_bench = args.iter().any(|a| a == "--bench") || args.len() == 1;
    if do_parity {
        run_parity();
    }
    if do_bench {
        run_bench();
    }
}
