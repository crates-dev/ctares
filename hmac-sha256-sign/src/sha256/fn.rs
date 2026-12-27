use super::*;

/// Compresses one 64-byte message block in NEON registers using ARMv8 SHA-2 instructions.
///
/// # Arguments
///
/// - `uint32x4_t` - Current `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Current `[e, f, g, h]` state vector.
/// - `uint32x4_t` - Message schedule words `W[0..4]`.
/// - `uint32x4_t` - Message schedule words `W[4..8]`.
/// - `uint32x4_t` - Message schedule words `W[8..12]`.
/// - `uint32x4_t` - Message schedule words `W[12..16]`.
/// - `*const u32` - Pointer to the 64-word `SHA256_K` constant table.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Updated `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_regs_aarch64(
    abcd_init: uint32x4_t,
    efgh_init: uint32x4_t,
    mut m0: uint32x4_t,
    mut m1: uint32x4_t,
    mut m2: uint32x4_t,
    mut m3: uint32x4_t,
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut abcd: uint32x4_t = abcd_init;
        let mut efgh: uint32x4_t = efgh_init;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let wk0: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(round_group)));
            let t0: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk0);
            efgh = vsha256h2q_u32(efgh, t0, wk0);
            m0 = vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3);
            let wk1: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(round_group + 4)));
            let t1: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk1);
            efgh = vsha256h2q_u32(efgh, t1, wk1);
            m1 = vsha256su1q_u32(vsha256su0q_u32(m1, m2), m3, m0);
            let wk2: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(round_group + 8)));
            let t2: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk2);
            efgh = vsha256h2q_u32(efgh, t2, wk2);
            m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
            let wk3: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(round_group + 12)));
            let t3: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk3);
            efgh = vsha256h2q_u32(efgh, t3, wk3);
            m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
            round_group += 16;
        }
        let wk12: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(48)));
        let t12: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk12);
        efgh = vsha256h2q_u32(efgh, t12, wk12);
        let wk13: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(52)));
        let t13: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk13);
        efgh = vsha256h2q_u32(efgh, t13, wk13);
        let wk14: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(56)));
        let t14: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk14);
        efgh = vsha256h2q_u32(efgh, t14, wk14);
        let wk15: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(60)));
        let t15: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk15);
        efgh = vsha256h2q_u32(efgh, t15, wk15);
        (vaddq_u32(abcd, abcd_init), vaddq_u32(efgh, efgh_init))
    }
}

/// Compresses two independent 64-byte SHA-256 blocks simultaneously in NEON registers using interleaved ARMv8 SHA-2 pipelines.
///
/// Interleaving `ipad` and `opad` compression hides the 3-cycle `sha256h`/`sha256h2` state-dependency latency
/// and shares every `SHA256_K` constant load across both streams.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state vectors.
/// - `[uint32x4_t; 4]` - Message schedule words `W[0..16]` for stream A.
/// - `[uint32x4_t; 4]` - Message schedule words `W[0..16]` for stream B.
/// - `*const u32` - Pointer to the 64-word `SHA256_K` constant table.
///
/// # Returns
///
/// - `((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t))` - Updated `(stream_a, stream_b)` state pairs.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_dual_regs_aarch64(
    init: (uint32x4_t, uint32x4_t),
    a_words: [uint32x4_t; 4],
    b_words: [uint32x4_t; 4],
    k_ptr: *const u32,
) -> ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) {
    let (abcd_init, efgh_init): (uint32x4_t, uint32x4_t) = init;
    let [mut a0, mut a1, mut a2, mut a3]: [uint32x4_t; 4] = a_words;
    let [mut b0, mut b1, mut b2, mut b3]: [uint32x4_t; 4] = b_words;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = abcd_init;
        let mut a_efgh: uint32x4_t = efgh_init;
        let mut b_abcd: uint32x4_t = abcd_init;
        let mut b_efgh: uint32x4_t = efgh_init;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0: uint32x4_t = vaddq_u32(a0, k0);
            let wkb0: uint32x4_t = vaddq_u32(b0, k0);
            let ta0: uint32x4_t = a_abcd;
            let tb0: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
            a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
            b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1: uint32x4_t = vaddq_u32(a1, k1);
            let wkb1: uint32x4_t = vaddq_u32(b1, k1);
            let ta1: uint32x4_t = a_abcd;
            let tb1: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1);
            a_efgh = vsha256h2q_u32(a_efgh, ta1, wka1);
            b_efgh = vsha256h2q_u32(b_efgh, tb1, wkb1);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2: uint32x4_t = vaddq_u32(a2, k2);
            let wkb2: uint32x4_t = vaddq_u32(b2, k2);
            let ta2: uint32x4_t = a_abcd;
            let tb2: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2);
            a_efgh = vsha256h2q_u32(a_efgh, ta2, wka2);
            b_efgh = vsha256h2q_u32(b_efgh, tb2, wkb2);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3: uint32x4_t = vaddq_u32(a3, k3);
            let wkb3: uint32x4_t = vaddq_u32(b3, k3);
            let ta3: uint32x4_t = a_abcd;
            let tb3: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
            a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
            b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        (
            (vaddq_u32(a_abcd, abcd_init), vaddq_u32(a_efgh, efgh_init)),
            (vaddq_u32(b_abcd, abcd_init), vaddq_u32(b_efgh, efgh_init)),
        )
    }
}

/// Compresses two independent 64-byte SHA-256 blocks from distinct initial states simultaneously via interleaved ARMv8 SHA-2 pipelines.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Stream A initial `(abcd, efgh)` state.
/// - `(uint32x4_t, uint32x4_t)` - Stream B initial `(abcd, efgh)` state.
/// - `[uint32x4_t; 4]` - Stream A big-endian message words `[m0, m1, m2, m3]`.
/// - `[uint32x4_t; 4]` - Stream B big-endian message words `[m0, m1, m2, m3]`.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t))` - Updated `(stream_a, stream_b)` state pairs.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_dual_distinct_regs_aarch64(
    init_a: (uint32x4_t, uint32x4_t),
    init_b: (uint32x4_t, uint32x4_t),
    a_words: [uint32x4_t; 4],
    b_words: [uint32x4_t; 4],
    k_ptr: *const u32,
) -> ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) {
    let (a_abcd_init, a_efgh_init): (uint32x4_t, uint32x4_t) = init_a;
    let (b_abcd_init, b_efgh_init): (uint32x4_t, uint32x4_t) = init_b;
    let [mut a0, mut a1, mut a2, mut a3]: [uint32x4_t; 4] = a_words;
    let [mut b0, mut b1, mut b2, mut b3]: [uint32x4_t; 4] = b_words;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut a_abcd: uint32x4_t = a_abcd_init;
        let mut a_efgh: uint32x4_t = a_efgh_init;
        let mut b_abcd: uint32x4_t = b_abcd_init;
        let mut b_efgh: uint32x4_t = b_efgh_init;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0: uint32x4_t = vaddq_u32(a0, k0);
            let wkb0: uint32x4_t = vaddq_u32(b0, k0);
            let ta0: uint32x4_t = a_abcd;
            let tb0: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
            a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
            b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1: uint32x4_t = vaddq_u32(a1, k1);
            let wkb1: uint32x4_t = vaddq_u32(b1, k1);
            let ta1: uint32x4_t = a_abcd;
            let tb1: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1);
            a_efgh = vsha256h2q_u32(a_efgh, ta1, wka1);
            b_efgh = vsha256h2q_u32(b_efgh, tb1, wkb1);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2: uint32x4_t = vaddq_u32(a2, k2);
            let wkb2: uint32x4_t = vaddq_u32(b2, k2);
            let ta2: uint32x4_t = a_abcd;
            let tb2: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2);
            a_efgh = vsha256h2q_u32(a_efgh, ta2, wka2);
            b_efgh = vsha256h2q_u32(b_efgh, tb2, wkb2);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3: uint32x4_t = vaddq_u32(a3, k3);
            let wkb3: uint32x4_t = vaddq_u32(b3, k3);
            let ta3: uint32x4_t = a_abcd;
            let tb3: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3);
            a_efgh = vsha256h2q_u32(a_efgh, ta3, wka3);
            b_efgh = vsha256h2q_u32(b_efgh, tb3, wkb3);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        (
            (
                vaddq_u32(a_abcd, a_abcd_init),
                vaddq_u32(a_efgh, a_efgh_init),
            ),
            (
                vaddq_u32(b_abcd, b_abcd_init),
                vaddq_u32(b_efgh, b_efgh_init),
            ),
        )
    }
}

/// Compresses four independent 64-byte SHA-256 blocks starting from a shared initial state using 4-way interleaved ARMv8 SHA-2.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state.
/// - `[[uint32x4_t; 4]; 4]` - Four 16-word message blocks as big-endian `u32x4` arrays.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four updated `(abcd, efgh)` states.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_shared_regs_aarch64(
    init: (uint32x4_t, uint32x4_t),
    words: [[uint32x4_t; 4]; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (init_a, init_e): (uint32x4_t, uint32x4_t) = init;
    let (mut a0, mut e0): (uint32x4_t, uint32x4_t) = (init_a, init_e);
    let (mut a1, mut e1): (uint32x4_t, uint32x4_t) = (init_a, init_e);
    let (mut a2, mut e2): (uint32x4_t, uint32x4_t) = (init_a, init_e);
    let (mut a3, mut e3): (uint32x4_t, uint32x4_t) = (init_a, init_e);
    let [mut m00, mut m01, mut m02, mut m03]: [uint32x4_t; 4] = words[0];
    let [mut m10, mut m11, mut m12, mut m13]: [uint32x4_t; 4] = words[1];
    let [mut m20, mut m21, mut m22, mut m23]: [uint32x4_t; 4] = words[2];
    let [mut m30, mut m31, mut m32, mut m33]: [uint32x4_t; 4] = words[3];
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut round_group: usize = 0;
        while round_group < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let w0: uint32x4_t = vaddq_u32(m00, k0);
            let t: uint32x4_t = a0;
            a0 = vsha256hq_u32(a0, e0, w0);
            e0 = vsha256h2q_u32(e0, t, w0);
            m00 = vsha256su1q_u32(vsha256su0q_u32(m00, m01), m02, m03);
            let w1: uint32x4_t = vaddq_u32(m10, k0);
            let t: uint32x4_t = a1;
            a1 = vsha256hq_u32(a1, e1, w1);
            e1 = vsha256h2q_u32(e1, t, w1);
            m10 = vsha256su1q_u32(vsha256su0q_u32(m10, m11), m12, m13);
            let w2: uint32x4_t = vaddq_u32(m20, k0);
            let t: uint32x4_t = a2;
            a2 = vsha256hq_u32(a2, e2, w2);
            e2 = vsha256h2q_u32(e2, t, w2);
            m20 = vsha256su1q_u32(vsha256su0q_u32(m20, m21), m22, m23);
            let w3: uint32x4_t = vaddq_u32(m30, k0);
            let t: uint32x4_t = a3;
            a3 = vsha256hq_u32(a3, e3, w3);
            e3 = vsha256h2q_u32(e3, t, w3);
            m30 = vsha256su1q_u32(vsha256su0q_u32(m30, m31), m32, m33);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let w0: uint32x4_t = vaddq_u32(m01, k1);
            let t: uint32x4_t = a0;
            a0 = vsha256hq_u32(a0, e0, w0);
            e0 = vsha256h2q_u32(e0, t, w0);
            m01 = vsha256su1q_u32(vsha256su0q_u32(m01, m02), m03, m00);
            let w1: uint32x4_t = vaddq_u32(m11, k1);
            let t: uint32x4_t = a1;
            a1 = vsha256hq_u32(a1, e1, w1);
            e1 = vsha256h2q_u32(e1, t, w1);
            m11 = vsha256su1q_u32(vsha256su0q_u32(m11, m12), m13, m10);
            let w2: uint32x4_t = vaddq_u32(m21, k1);
            let t: uint32x4_t = a2;
            a2 = vsha256hq_u32(a2, e2, w2);
            e2 = vsha256h2q_u32(e2, t, w2);
            m21 = vsha256su1q_u32(vsha256su0q_u32(m21, m22), m23, m20);
            let w3: uint32x4_t = vaddq_u32(m31, k1);
            let t: uint32x4_t = a3;
            a3 = vsha256hq_u32(a3, e3, w3);
            e3 = vsha256h2q_u32(e3, t, w3);
            m31 = vsha256su1q_u32(vsha256su0q_u32(m31, m32), m33, m30);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let w0: uint32x4_t = vaddq_u32(m02, k2);
            let t: uint32x4_t = a0;
            a0 = vsha256hq_u32(a0, e0, w0);
            e0 = vsha256h2q_u32(e0, t, w0);
            m02 = vsha256su1q_u32(vsha256su0q_u32(m02, m03), m00, m01);
            let w1: uint32x4_t = vaddq_u32(m12, k2);
            let t: uint32x4_t = a1;
            a1 = vsha256hq_u32(a1, e1, w1);
            e1 = vsha256h2q_u32(e1, t, w1);
            m12 = vsha256su1q_u32(vsha256su0q_u32(m12, m13), m10, m11);
            let w2: uint32x4_t = vaddq_u32(m22, k2);
            let t: uint32x4_t = a2;
            a2 = vsha256hq_u32(a2, e2, w2);
            e2 = vsha256h2q_u32(e2, t, w2);
            m22 = vsha256su1q_u32(vsha256su0q_u32(m22, m23), m20, m21);
            let w3: uint32x4_t = vaddq_u32(m32, k2);
            let t: uint32x4_t = a3;
            a3 = vsha256hq_u32(a3, e3, w3);
            e3 = vsha256h2q_u32(e3, t, w3);
            m32 = vsha256su1q_u32(vsha256su0q_u32(m32, m33), m30, m31);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let w0: uint32x4_t = vaddq_u32(m03, k3);
            let t: uint32x4_t = a0;
            a0 = vsha256hq_u32(a0, e0, w0);
            e0 = vsha256h2q_u32(e0, t, w0);
            m03 = vsha256su1q_u32(vsha256su0q_u32(m03, m00), m01, m02);
            let w1: uint32x4_t = vaddq_u32(m13, k3);
            let t: uint32x4_t = a1;
            a1 = vsha256hq_u32(a1, e1, w1);
            e1 = vsha256h2q_u32(e1, t, w1);
            m13 = vsha256su1q_u32(vsha256su0q_u32(m13, m10), m11, m12);
            let w2: uint32x4_t = vaddq_u32(m23, k3);
            let t: uint32x4_t = a2;
            a2 = vsha256hq_u32(a2, e2, w2);
            e2 = vsha256h2q_u32(e2, t, w2);
            m23 = vsha256su1q_u32(vsha256su0q_u32(m23, m20), m21, m22);
            let w3: uint32x4_t = vaddq_u32(m33, k3);
            let t: uint32x4_t = a3;
            a3 = vsha256hq_u32(a3, e3, w3);
            e3 = vsha256h2q_u32(e3, t, w3);
            m33 = vsha256su1q_u32(vsha256su0q_u32(m33, m30), m31, m32);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let w0: uint32x4_t = vaddq_u32(m00, k12);
        let t: uint32x4_t = a0;
        a0 = vsha256hq_u32(a0, e0, w0);
        e0 = vsha256h2q_u32(e0, t, w0);
        let w1: uint32x4_t = vaddq_u32(m10, k12);
        let t: uint32x4_t = a1;
        a1 = vsha256hq_u32(a1, e1, w1);
        e1 = vsha256h2q_u32(e1, t, w1);
        let w2: uint32x4_t = vaddq_u32(m20, k12);
        let t: uint32x4_t = a2;
        a2 = vsha256hq_u32(a2, e2, w2);
        e2 = vsha256h2q_u32(e2, t, w2);
        let w3: uint32x4_t = vaddq_u32(m30, k12);
        let t: uint32x4_t = a3;
        a3 = vsha256hq_u32(a3, e3, w3);
        e3 = vsha256h2q_u32(e3, t, w3);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let w0: uint32x4_t = vaddq_u32(m01, k13);
        let t: uint32x4_t = a0;
        a0 = vsha256hq_u32(a0, e0, w0);
        e0 = vsha256h2q_u32(e0, t, w0);
        let w1: uint32x4_t = vaddq_u32(m11, k13);
        let t: uint32x4_t = a1;
        a1 = vsha256hq_u32(a1, e1, w1);
        e1 = vsha256h2q_u32(e1, t, w1);
        let w2: uint32x4_t = vaddq_u32(m21, k13);
        let t: uint32x4_t = a2;
        a2 = vsha256hq_u32(a2, e2, w2);
        e2 = vsha256h2q_u32(e2, t, w2);
        let w3: uint32x4_t = vaddq_u32(m31, k13);
        let t: uint32x4_t = a3;
        a3 = vsha256hq_u32(a3, e3, w3);
        e3 = vsha256h2q_u32(e3, t, w3);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let w0: uint32x4_t = vaddq_u32(m02, k14);
        let t: uint32x4_t = a0;
        a0 = vsha256hq_u32(a0, e0, w0);
        e0 = vsha256h2q_u32(e0, t, w0);
        let w1: uint32x4_t = vaddq_u32(m12, k14);
        let t: uint32x4_t = a1;
        a1 = vsha256hq_u32(a1, e1, w1);
        e1 = vsha256h2q_u32(e1, t, w1);
        let w2: uint32x4_t = vaddq_u32(m22, k14);
        let t: uint32x4_t = a2;
        a2 = vsha256hq_u32(a2, e2, w2);
        e2 = vsha256h2q_u32(e2, t, w2);
        let w3: uint32x4_t = vaddq_u32(m32, k14);
        let t: uint32x4_t = a3;
        a3 = vsha256hq_u32(a3, e3, w3);
        e3 = vsha256h2q_u32(e3, t, w3);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let w0: uint32x4_t = vaddq_u32(m03, k15);
        let t: uint32x4_t = a0;
        a0 = vsha256hq_u32(a0, e0, w0);
        e0 = vsha256h2q_u32(e0, t, w0);
        let w1: uint32x4_t = vaddq_u32(m13, k15);
        let t: uint32x4_t = a1;
        a1 = vsha256hq_u32(a1, e1, w1);
        e1 = vsha256h2q_u32(e1, t, w1);
        let w2: uint32x4_t = vaddq_u32(m23, k15);
        let t: uint32x4_t = a2;
        a2 = vsha256hq_u32(a2, e2, w2);
        e2 = vsha256h2q_u32(e2, t, w2);
        let w3: uint32x4_t = vaddq_u32(m33, k15);
        let t: uint32x4_t = a3;
        a3 = vsha256hq_u32(a3, e3, w3);
        e3 = vsha256h2q_u32(e3, t, w3);
        [
            (vaddq_u32(a0, init_a), vaddq_u32(e0, init_e)),
            (vaddq_u32(a1, init_a), vaddq_u32(e1, init_e)),
            (vaddq_u32(a2, init_a), vaddq_u32(e2, init_e)),
            (vaddq_u32(a3, init_a), vaddq_u32(e3, init_e)),
        ]
    }
}

/// Compresses four independent 64-byte SHA-256 blocks into four distinct states using 4-way interleaved ARMv8 SHA-2.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Four `(abcd, efgh)` states updated in place.
/// - `[[uint32x4_t; 4]; 4]` - Four 16-word message blocks as big-endian `u32x4` arrays.
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_distinct_regs_aarch64(
    states: &mut [(uint32x4_t, uint32x4_t); 4],
    words: [[uint32x4_t; 4]; 4],
    k_ptr: *const u32,
) {
    let (mut a0, mut e0): (uint32x4_t, uint32x4_t) = states[0];
    let (mut a1, mut e1): (uint32x4_t, uint32x4_t) = states[1];
    let (mut a2, mut e2): (uint32x4_t, uint32x4_t) = states[2];
    let (mut a3, mut e3): (uint32x4_t, uint32x4_t) = states[3];
    let [mut m00, mut m01, mut m02, mut m03]: [uint32x4_t; 4] = words[0];
    let [mut m10, mut m11, mut m12, mut m13]: [uint32x4_t; 4] = words[1];
    let [mut m20, mut m21, mut m22, mut m23]: [uint32x4_t; 4] = words[2];
    let [mut m30, mut m31, mut m32, mut m33]: [uint32x4_t; 4] = words[3];
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut round_group: usize = 0;
        while round_group < 48 {
            let k0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let w0: uint32x4_t = vaddq_u32(m00, k0);
            let t: uint32x4_t = a0;
            a0 = vsha256hq_u32(a0, e0, w0);
            e0 = vsha256h2q_u32(e0, t, w0);
            m00 = vsha256su1q_u32(vsha256su0q_u32(m00, m01), m02, m03);
            let w1: uint32x4_t = vaddq_u32(m10, k0);
            let t: uint32x4_t = a1;
            a1 = vsha256hq_u32(a1, e1, w1);
            e1 = vsha256h2q_u32(e1, t, w1);
            m10 = vsha256su1q_u32(vsha256su0q_u32(m10, m11), m12, m13);
            let w2: uint32x4_t = vaddq_u32(m20, k0);
            let t: uint32x4_t = a2;
            a2 = vsha256hq_u32(a2, e2, w2);
            e2 = vsha256h2q_u32(e2, t, w2);
            m20 = vsha256su1q_u32(vsha256su0q_u32(m20, m21), m22, m23);
            let w3: uint32x4_t = vaddq_u32(m30, k0);
            let t: uint32x4_t = a3;
            a3 = vsha256hq_u32(a3, e3, w3);
            e3 = vsha256h2q_u32(e3, t, w3);
            m30 = vsha256su1q_u32(vsha256su0q_u32(m30, m31), m32, m33);
            let k1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let w0: uint32x4_t = vaddq_u32(m01, k1);
            let t: uint32x4_t = a0;
            a0 = vsha256hq_u32(a0, e0, w0);
            e0 = vsha256h2q_u32(e0, t, w0);
            m01 = vsha256su1q_u32(vsha256su0q_u32(m01, m02), m03, m00);
            let w1: uint32x4_t = vaddq_u32(m11, k1);
            let t: uint32x4_t = a1;
            a1 = vsha256hq_u32(a1, e1, w1);
            e1 = vsha256h2q_u32(e1, t, w1);
            m11 = vsha256su1q_u32(vsha256su0q_u32(m11, m12), m13, m10);
            let w2: uint32x4_t = vaddq_u32(m21, k1);
            let t: uint32x4_t = a2;
            a2 = vsha256hq_u32(a2, e2, w2);
            e2 = vsha256h2q_u32(e2, t, w2);
            m21 = vsha256su1q_u32(vsha256su0q_u32(m21, m22), m23, m20);
            let w3: uint32x4_t = vaddq_u32(m31, k1);
            let t: uint32x4_t = a3;
            a3 = vsha256hq_u32(a3, e3, w3);
            e3 = vsha256h2q_u32(e3, t, w3);
            m31 = vsha256su1q_u32(vsha256su0q_u32(m31, m32), m33, m30);
            let k2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let w0: uint32x4_t = vaddq_u32(m02, k2);
            let t: uint32x4_t = a0;
            a0 = vsha256hq_u32(a0, e0, w0);
            e0 = vsha256h2q_u32(e0, t, w0);
            m02 = vsha256su1q_u32(vsha256su0q_u32(m02, m03), m00, m01);
            let w1: uint32x4_t = vaddq_u32(m12, k2);
            let t: uint32x4_t = a1;
            a1 = vsha256hq_u32(a1, e1, w1);
            e1 = vsha256h2q_u32(e1, t, w1);
            m12 = vsha256su1q_u32(vsha256su0q_u32(m12, m13), m10, m11);
            let w2: uint32x4_t = vaddq_u32(m22, k2);
            let t: uint32x4_t = a2;
            a2 = vsha256hq_u32(a2, e2, w2);
            e2 = vsha256h2q_u32(e2, t, w2);
            m22 = vsha256su1q_u32(vsha256su0q_u32(m22, m23), m20, m21);
            let w3: uint32x4_t = vaddq_u32(m32, k2);
            let t: uint32x4_t = a3;
            a3 = vsha256hq_u32(a3, e3, w3);
            e3 = vsha256h2q_u32(e3, t, w3);
            m32 = vsha256su1q_u32(vsha256su0q_u32(m32, m33), m30, m31);
            let k3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let w0: uint32x4_t = vaddq_u32(m03, k3);
            let t: uint32x4_t = a0;
            a0 = vsha256hq_u32(a0, e0, w0);
            e0 = vsha256h2q_u32(e0, t, w0);
            m03 = vsha256su1q_u32(vsha256su0q_u32(m03, m00), m01, m02);
            let w1: uint32x4_t = vaddq_u32(m13, k3);
            let t: uint32x4_t = a1;
            a1 = vsha256hq_u32(a1, e1, w1);
            e1 = vsha256h2q_u32(e1, t, w1);
            m13 = vsha256su1q_u32(vsha256su0q_u32(m13, m10), m11, m12);
            let w2: uint32x4_t = vaddq_u32(m23, k3);
            let t: uint32x4_t = a2;
            a2 = vsha256hq_u32(a2, e2, w2);
            e2 = vsha256h2q_u32(e2, t, w2);
            m23 = vsha256su1q_u32(vsha256su0q_u32(m23, m20), m21, m22);
            let w3: uint32x4_t = vaddq_u32(m33, k3);
            let t: uint32x4_t = a3;
            a3 = vsha256hq_u32(a3, e3, w3);
            e3 = vsha256h2q_u32(e3, t, w3);
            m33 = vsha256su1q_u32(vsha256su0q_u32(m33, m30), m31, m32);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let w0: uint32x4_t = vaddq_u32(m00, k12);
        let t: uint32x4_t = a0;
        a0 = vsha256hq_u32(a0, e0, w0);
        e0 = vsha256h2q_u32(e0, t, w0);
        let w1: uint32x4_t = vaddq_u32(m10, k12);
        let t: uint32x4_t = a1;
        a1 = vsha256hq_u32(a1, e1, w1);
        e1 = vsha256h2q_u32(e1, t, w1);
        let w2: uint32x4_t = vaddq_u32(m20, k12);
        let t: uint32x4_t = a2;
        a2 = vsha256hq_u32(a2, e2, w2);
        e2 = vsha256h2q_u32(e2, t, w2);
        let w3: uint32x4_t = vaddq_u32(m30, k12);
        let t: uint32x4_t = a3;
        a3 = vsha256hq_u32(a3, e3, w3);
        e3 = vsha256h2q_u32(e3, t, w3);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let w0: uint32x4_t = vaddq_u32(m01, k13);
        let t: uint32x4_t = a0;
        a0 = vsha256hq_u32(a0, e0, w0);
        e0 = vsha256h2q_u32(e0, t, w0);
        let w1: uint32x4_t = vaddq_u32(m11, k13);
        let t: uint32x4_t = a1;
        a1 = vsha256hq_u32(a1, e1, w1);
        e1 = vsha256h2q_u32(e1, t, w1);
        let w2: uint32x4_t = vaddq_u32(m21, k13);
        let t: uint32x4_t = a2;
        a2 = vsha256hq_u32(a2, e2, w2);
        e2 = vsha256h2q_u32(e2, t, w2);
        let w3: uint32x4_t = vaddq_u32(m31, k13);
        let t: uint32x4_t = a3;
        a3 = vsha256hq_u32(a3, e3, w3);
        e3 = vsha256h2q_u32(e3, t, w3);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let w0: uint32x4_t = vaddq_u32(m02, k14);
        let t: uint32x4_t = a0;
        a0 = vsha256hq_u32(a0, e0, w0);
        e0 = vsha256h2q_u32(e0, t, w0);
        let w1: uint32x4_t = vaddq_u32(m12, k14);
        let t: uint32x4_t = a1;
        a1 = vsha256hq_u32(a1, e1, w1);
        e1 = vsha256h2q_u32(e1, t, w1);
        let w2: uint32x4_t = vaddq_u32(m22, k14);
        let t: uint32x4_t = a2;
        a2 = vsha256hq_u32(a2, e2, w2);
        e2 = vsha256h2q_u32(e2, t, w2);
        let w3: uint32x4_t = vaddq_u32(m32, k14);
        let t: uint32x4_t = a3;
        a3 = vsha256hq_u32(a3, e3, w3);
        e3 = vsha256h2q_u32(e3, t, w3);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let w0: uint32x4_t = vaddq_u32(m03, k15);
        let t: uint32x4_t = a0;
        a0 = vsha256hq_u32(a0, e0, w0);
        e0 = vsha256h2q_u32(e0, t, w0);
        let w1: uint32x4_t = vaddq_u32(m13, k15);
        let t: uint32x4_t = a1;
        a1 = vsha256hq_u32(a1, e1, w1);
        e1 = vsha256h2q_u32(e1, t, w1);
        let w2: uint32x4_t = vaddq_u32(m23, k15);
        let t: uint32x4_t = a2;
        a2 = vsha256hq_u32(a2, e2, w2);
        e2 = vsha256h2q_u32(e2, t, w2);
        let w3: uint32x4_t = vaddq_u32(m33, k15);
        let t: uint32x4_t = a3;
        a3 = vsha256hq_u32(a3, e3, w3);
        e3 = vsha256h2q_u32(e3, t, w3);
        states[0] = (vaddq_u32(a0, states[0].0), vaddq_u32(e0, states[0].1));
        states[1] = (vaddq_u32(a1, states[1].0), vaddq_u32(e1, states[1].1));
        states[2] = (vaddq_u32(a2, states[2].0), vaddq_u32(e2, states[2].1));
        states[3] = (vaddq_u32(a3, states[3].0), vaddq_u32(e3, states[3].1));
    }
}

/// Compresses four distinct SHA-256 states against one shared 64-byte message block in ARMv8 SHA-2 registers.
///
/// Shares the entire message schedule (`vsha256su0q_u32`, `vsha256su1q_u32`, `vaddq_u32`) across
/// all four streams, eliminating 75% of schedule ops on equal-length 64-byte-aligned message tails.
///
/// # Arguments
///
/// - `&mut [(uint32x4_t, uint32x4_t); 4]` - Four `(abcd, efgh)` state pairs updated in place.
/// - `[uint32x4_t; 4]` - Shared 16-word big-endian message block.
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(all(target_feature = "sha2", not(debug_assertions)), inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[cfg_attr(any(not(target_feature = "sha2"), debug_assertions), inline)]
pub(crate) unsafe fn sha256_block_quad_shared_msg_aarch64(
    states: &mut [(uint32x4_t, uint32x4_t); 4],
    words: [uint32x4_t; 4],
    k_ptr: *const u32,
) {
    let mut a0: uint32x4_t = states[0].0;
    let mut e0: uint32x4_t = states[0].1;
    let mut a1: uint32x4_t = states[1].0;
    let mut e1: uint32x4_t = states[1].1;
    let mut a2: uint32x4_t = states[2].0;
    let mut e2: uint32x4_t = states[2].1;
    let mut a3: uint32x4_t = states[3].0;
    let mut e3: uint32x4_t = states[3].1;
    let [mut m0, mut m1, mut m2, mut m3]: [uint32x4_t; 4] = words;
    unsafe {
        let mut rg: usize = 0;
        while rg < 48 {
            let s0: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(rg)));
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s0);
            a1 = vsha256hq_u32(a1, e1, s0);
            e0 = vsha256h2q_u32(e0, t0, s0);
            e1 = vsha256h2q_u32(e1, t1, s0);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s0);
            a3 = vsha256hq_u32(a3, e3, s0);
            e2 = vsha256h2q_u32(e2, t2, s0);
            e3 = vsha256h2q_u32(e3, t3, s0);
            m0 = vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3);
            let s1: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(rg + 4)));
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s1);
            a1 = vsha256hq_u32(a1, e1, s1);
            e0 = vsha256h2q_u32(e0, t0, s1);
            e1 = vsha256h2q_u32(e1, t1, s1);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s1);
            a3 = vsha256hq_u32(a3, e3, s1);
            e2 = vsha256h2q_u32(e2, t2, s1);
            e3 = vsha256h2q_u32(e3, t3, s1);
            m1 = vsha256su1q_u32(vsha256su0q_u32(m1, m2), m3, m0);
            let s2: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(rg + 8)));
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s2);
            a1 = vsha256hq_u32(a1, e1, s2);
            e0 = vsha256h2q_u32(e0, t0, s2);
            e1 = vsha256h2q_u32(e1, t1, s2);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s2);
            a3 = vsha256hq_u32(a3, e3, s2);
            e2 = vsha256h2q_u32(e2, t2, s2);
            e3 = vsha256h2q_u32(e3, t3, s2);
            m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
            let s3: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(rg + 12)));
            let t0: uint32x4_t = a0;
            let t1: uint32x4_t = a1;
            a0 = vsha256hq_u32(a0, e0, s3);
            a1 = vsha256hq_u32(a1, e1, s3);
            e0 = vsha256h2q_u32(e0, t0, s3);
            e1 = vsha256h2q_u32(e1, t1, s3);
            let t2: uint32x4_t = a2;
            let t3: uint32x4_t = a3;
            a2 = vsha256hq_u32(a2, e2, s3);
            a3 = vsha256hq_u32(a3, e3, s3);
            e2 = vsha256h2q_u32(e2, t2, s3);
            e3 = vsha256h2q_u32(e3, t3, s3);
            m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
            rg += 16;
        }
        let s12: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(48)));
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s12);
        a1 = vsha256hq_u32(a1, e1, s12);
        e0 = vsha256h2q_u32(e0, t0, s12);
        e1 = vsha256h2q_u32(e1, t1, s12);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s12);
        a3 = vsha256hq_u32(a3, e3, s12);
        e2 = vsha256h2q_u32(e2, t2, s12);
        e3 = vsha256h2q_u32(e3, t3, s12);
        let s13: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(52)));
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s13);
        a1 = vsha256hq_u32(a1, e1, s13);
        e0 = vsha256h2q_u32(e0, t0, s13);
        e1 = vsha256h2q_u32(e1, t1, s13);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s13);
        a3 = vsha256hq_u32(a3, e3, s13);
        e2 = vsha256h2q_u32(e2, t2, s13);
        e3 = vsha256h2q_u32(e3, t3, s13);
        let s14: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(56)));
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s14);
        a1 = vsha256hq_u32(a1, e1, s14);
        e0 = vsha256h2q_u32(e0, t0, s14);
        e1 = vsha256h2q_u32(e1, t1, s14);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s14);
        a3 = vsha256hq_u32(a3, e3, s14);
        e2 = vsha256h2q_u32(e2, t2, s14);
        e3 = vsha256h2q_u32(e3, t3, s14);
        let s15: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(60)));
        let t0: uint32x4_t = a0;
        let t1: uint32x4_t = a1;
        a0 = vsha256hq_u32(a0, e0, s15);
        a1 = vsha256hq_u32(a1, e1, s15);
        e0 = vsha256h2q_u32(e0, t0, s15);
        e1 = vsha256h2q_u32(e1, t1, s15);
        let t2: uint32x4_t = a2;
        let t3: uint32x4_t = a3;
        a2 = vsha256hq_u32(a2, e2, s15);
        a3 = vsha256hq_u32(a3, e3, s15);
        e2 = vsha256h2q_u32(e2, t2, s15);
        e3 = vsha256h2q_u32(e3, t3, s15);
        states[0] = (vaddq_u32(a0, states[0].0), vaddq_u32(e0, states[0].1));
        states[1] = (vaddq_u32(a1, states[1].0), vaddq_u32(e1, states[1].1));
        states[2] = (vaddq_u32(a2, states[2].0), vaddq_u32(e2, states[2].1));
        states[3] = (vaddq_u32(a3, states[3].0), vaddq_u32(e3, states[3].1));
    }
}

/// Compresses four independent 64-byte SHA-256 blocks whose trailing 32 bytes are standard 32-byte padding (`0x8000_0000`, `768` bits).
///
/// Shares `pad2`, `pad3`, `wk2`, `wk3`, and `su0(pad2, pad3)` across all four streams and schedules `(a, b)` / `(c, d)` pairs
/// to keep all working state resident in NEON registers without stack spills. Serves both HMAC outer blocks and exact 32-byte inner blocks.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state.
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four `(m0, m1)` 32-byte big-endian word pairs.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four updated `(abcd, efgh)` states.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_outer_aarch64(
    init: (uint32x4_t, uint32x4_t),
    words01: [(uint32x4_t, uint32x4_t); 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (init_a, init_e): (uint32x4_t, uint32x4_t) = init;
    let [
        (mut a0, mut a1),
        (mut b0, mut b1),
        (mut c0, mut c1),
        (mut d0, mut d1),
    ]: [(uint32x4_t, uint32x4_t); 4] = words01;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let mut a_abcd: uint32x4_t = init_a;
        let mut a_efgh: uint32x4_t = init_e;
        let mut b_abcd: uint32x4_t = init_a;
        let mut b_efgh: uint32x4_t = init_e;
        let mut c_abcd: uint32x4_t = init_a;
        let mut c_efgh: uint32x4_t = init_e;
        let mut d_abcd: uint32x4_t = init_a;
        let mut d_efgh: uint32x4_t = init_e;
        let k0: uint32x4_t = vld1q_u32(k_ptr);
        let wka0: uint32x4_t = vaddq_u32(a0, k0);
        let wkb0: uint32x4_t = vaddq_u32(b0, k0);
        let ta0: uint32x4_t = a_abcd;
        let tb0: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
        a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
        b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
        let wkc0: uint32x4_t = vaddq_u32(c0, k0);
        let wkd0: uint32x4_t = vaddq_u32(d0, k0);
        let tc0: uint32x4_t = c_abcd;
        let td0: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0);
        c_efgh = vsha256h2q_u32(c_efgh, tc0, wkc0);
        d_efgh = vsha256h2q_u32(d_efgh, td0, wkd0);
        a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), pad2, pad3);
        b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), pad2, pad3);
        c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), pad2, pad3);
        d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), pad2, pad3);
        let k1: uint32x4_t = vld1q_u32(k_ptr.add(4));
        let wka1: uint32x4_t = vaddq_u32(a1, k1);
        let wkb1: uint32x4_t = vaddq_u32(b1, k1);
        let ta1: uint32x4_t = a_abcd;
        let tb1: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1);
        a_efgh = vsha256h2q_u32(a_efgh, ta1, wka1);
        b_efgh = vsha256h2q_u32(b_efgh, tb1, wkb1);
        let wkc1: uint32x4_t = vaddq_u32(c1, k1);
        let wkd1: uint32x4_t = vaddq_u32(d1, k1);
        let tc1: uint32x4_t = c_abcd;
        let td1: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1);
        c_efgh = vsha256h2q_u32(c_efgh, tc1, wkc1);
        d_efgh = vsha256h2q_u32(d_efgh, td1, wkd1);
        a1 = vsha256su1q_u32(vsha256su0q_u32(a1, pad2), pad3, a0);
        b1 = vsha256su1q_u32(vsha256su0q_u32(b1, pad2), pad3, b0);
        c1 = vsha256su1q_u32(vsha256su0q_u32(c1, pad2), pad3, c0);
        d1 = vsha256su1q_u32(vsha256su0q_u32(d1, pad2), pad3, d0);
        let wk2: uint32x4_t = vaddq_u32(pad2, vld1q_u32(k_ptr.add(8)));
        let ta2: uint32x4_t = a_abcd;
        let tb2: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk2);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk2);
        a_efgh = vsha256h2q_u32(a_efgh, ta2, wk2);
        b_efgh = vsha256h2q_u32(b_efgh, tb2, wk2);
        let tc2: uint32x4_t = c_abcd;
        let td2: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk2);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk2);
        c_efgh = vsha256h2q_u32(c_efgh, tc2, wk2);
        d_efgh = vsha256h2q_u32(d_efgh, td2, wk2);
        let su0_23: uint32x4_t = vsha256su0q_u32(pad2, pad3);
        let mut a2: uint32x4_t = vsha256su1q_u32(su0_23, a0, a1);
        let mut b2: uint32x4_t = vsha256su1q_u32(su0_23, b0, b1);
        let mut c2: uint32x4_t = vsha256su1q_u32(su0_23, c0, c1);
        let mut d2: uint32x4_t = vsha256su1q_u32(su0_23, d0, d1);
        let wk3: uint32x4_t = vaddq_u32(pad3, vld1q_u32(k_ptr.add(12)));
        let ta3: uint32x4_t = a_abcd;
        let tb3: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk3);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk3);
        a_efgh = vsha256h2q_u32(a_efgh, ta3, wk3);
        b_efgh = vsha256h2q_u32(b_efgh, tb3, wk3);
        let tc3: uint32x4_t = c_abcd;
        let td3: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk3);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk3);
        c_efgh = vsha256h2q_u32(c_efgh, tc3, wk3);
        d_efgh = vsha256h2q_u32(d_efgh, td3, wk3);
        let mut a3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(pad3, a0), a1, a2);
        let mut b3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(pad3, b0), b1, b2);
        let mut c3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(pad3, c0), c1, c2);
        let mut d3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(pad3, d0), d1, d2);
        let mut round_group: usize = 16;
        while round_group < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0r: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb0r: uint32x4_t = vaddq_u32(b0, kr0);
            let ta0r: uint32x4_t = a_abcd;
            let tb0r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0r);
            a_efgh = vsha256h2q_u32(a_efgh, ta0r, wka0r);
            b_efgh = vsha256h2q_u32(b_efgh, tb0r, wkb0r);
            let wkc0r: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd0r: uint32x4_t = vaddq_u32(d0, kr0);
            let tc0r: uint32x4_t = c_abcd;
            let td0r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0r);
            c_efgh = vsha256h2q_u32(c_efgh, tc0r, wkc0r);
            d_efgh = vsha256h2q_u32(d_efgh, td0r, wkd0r);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1r: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb1r: uint32x4_t = vaddq_u32(b1, kr1);
            let ta1r: uint32x4_t = a_abcd;
            let tb1r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1r);
            a_efgh = vsha256h2q_u32(a_efgh, ta1r, wka1r);
            b_efgh = vsha256h2q_u32(b_efgh, tb1r, wkb1r);
            let wkc1r: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd1r: uint32x4_t = vaddq_u32(d1, kr1);
            let tc1r: uint32x4_t = c_abcd;
            let td1r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1r);
            c_efgh = vsha256h2q_u32(c_efgh, tc1r, wkc1r);
            d_efgh = vsha256h2q_u32(d_efgh, td1r, wkd1r);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2r: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb2r: uint32x4_t = vaddq_u32(b2, kr2);
            let ta2r: uint32x4_t = a_abcd;
            let tb2r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2r);
            a_efgh = vsha256h2q_u32(a_efgh, ta2r, wka2r);
            b_efgh = vsha256h2q_u32(b_efgh, tb2r, wkb2r);
            let wkc2r: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd2r: uint32x4_t = vaddq_u32(d2, kr2);
            let tc2r: uint32x4_t = c_abcd;
            let td2r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2r);
            c_efgh = vsha256h2q_u32(c_efgh, tc2r, wkc2r);
            d_efgh = vsha256h2q_u32(d_efgh, td2r, wkd2r);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3r: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb3r: uint32x4_t = vaddq_u32(b3, kr3);
            let ta3r: uint32x4_t = a_abcd;
            let tb3r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3r);
            a_efgh = vsha256h2q_u32(a_efgh, ta3r, wka3r);
            b_efgh = vsha256h2q_u32(b_efgh, tb3r, wkb3r);
            let wkc3r: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd3r: uint32x4_t = vaddq_u32(d3, kr3);
            let tc3r: uint32x4_t = c_abcd;
            let td3r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3r);
            c_efgh = vsha256h2q_u32(c_efgh, tc3r, wkc3r);
            d_efgh = vsha256h2q_u32(d_efgh, td3r, wkd3r);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        [
            (vaddq_u32(a_abcd, init_a), vaddq_u32(a_efgh, init_e)),
            (vaddq_u32(b_abcd, init_a), vaddq_u32(b_efgh, init_e)),
            (vaddq_u32(c_abcd, init_a), vaddq_u32(c_efgh, init_e)),
            (vaddq_u32(d_abcd, init_a), vaddq_u32(d_efgh, init_e)),
        ]
    }
}

/// Compresses four independent short SHA-256 blocks where `m1` and `m2` are identical across all four lanes (e.g. `<= 16`-byte messages).
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Shared initial `(abcd, efgh)` state.
/// - `[uint32x4_t; 4]` - Four `m0` message vectors.
/// - `uint32x4_t` - Shared `m1` vector (`0` for `< 16` bytes, `[0x8000_0000, 0, 0, 0]` for `16` bytes).
/// - `uint32x4_t` - Shared `m3` vector (`[0, 0, 0, total_bits]`).
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Four updated `(abcd, efgh)` states.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_quad_short16_shared_aarch64(
    init: (uint32x4_t, uint32x4_t),
    m0s: [uint32x4_t; 4],
    shared_m1: uint32x4_t,
    shared_m3: uint32x4_t,
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    let (init_a, init_e): (uint32x4_t, uint32x4_t) = init;
    let [mut a0, mut b0, mut c0, mut d0]: [uint32x4_t; 4] = m0s;
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let mut a_abcd: uint32x4_t = init_a;
        let mut a_efgh: uint32x4_t = init_e;
        let mut b_abcd: uint32x4_t = init_a;
        let mut b_efgh: uint32x4_t = init_e;
        let mut c_abcd: uint32x4_t = init_a;
        let mut c_efgh: uint32x4_t = init_e;
        let mut d_abcd: uint32x4_t = init_a;
        let mut d_efgh: uint32x4_t = init_e;
        let k0: uint32x4_t = vld1q_u32(k_ptr);
        let wka0: uint32x4_t = vaddq_u32(a0, k0);
        let wkb0: uint32x4_t = vaddq_u32(b0, k0);
        let ta0: uint32x4_t = a_abcd;
        let tb0: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0);
        a_efgh = vsha256h2q_u32(a_efgh, ta0, wka0);
        b_efgh = vsha256h2q_u32(b_efgh, tb0, wkb0);
        let wkc0: uint32x4_t = vaddq_u32(c0, k0);
        let wkd0: uint32x4_t = vaddq_u32(d0, k0);
        let tc0: uint32x4_t = c_abcd;
        let td0: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0);
        c_efgh = vsha256h2q_u32(c_efgh, tc0, wkc0);
        d_efgh = vsha256h2q_u32(d_efgh, td0, wkd0);
        a0 = vsha256su1q_u32(vsha256su0q_u32(a0, shared_m1), zero, shared_m3);
        b0 = vsha256su1q_u32(vsha256su0q_u32(b0, shared_m1), zero, shared_m3);
        c0 = vsha256su1q_u32(vsha256su0q_u32(c0, shared_m1), zero, shared_m3);
        d0 = vsha256su1q_u32(vsha256su0q_u32(d0, shared_m1), zero, shared_m3);
        let wk1: uint32x4_t = vaddq_u32(shared_m1, vld1q_u32(k_ptr.add(4)));
        let ta1: uint32x4_t = a_abcd;
        let tb1: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk1);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk1);
        a_efgh = vsha256h2q_u32(a_efgh, ta1, wk1);
        b_efgh = vsha256h2q_u32(b_efgh, tb1, wk1);
        let tc1: uint32x4_t = c_abcd;
        let td1: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk1);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk1);
        c_efgh = vsha256h2q_u32(c_efgh, tc1, wk1);
        d_efgh = vsha256h2q_u32(d_efgh, td1, wk1);
        let su0_12: uint32x4_t = vsha256su0q_u32(shared_m1, zero);
        let mut a1: uint32x4_t = vsha256su1q_u32(su0_12, shared_m3, a0);
        let mut b1: uint32x4_t = vsha256su1q_u32(su0_12, shared_m3, b0);
        let mut c1: uint32x4_t = vsha256su1q_u32(su0_12, shared_m3, c0);
        let mut d1: uint32x4_t = vsha256su1q_u32(su0_12, shared_m3, d0);
        let k2: uint32x4_t = vld1q_u32(k_ptr.add(8));
        let ta2: uint32x4_t = a_abcd;
        let tb2: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, k2);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, k2);
        a_efgh = vsha256h2q_u32(a_efgh, ta2, k2);
        b_efgh = vsha256h2q_u32(b_efgh, tb2, k2);
        let tc2: uint32x4_t = c_abcd;
        let td2: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, k2);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, k2);
        c_efgh = vsha256h2q_u32(c_efgh, tc2, k2);
        d_efgh = vsha256h2q_u32(d_efgh, td2, k2);
        let su0_23: uint32x4_t = vsha256su0q_u32(zero, shared_m3);
        let mut a2: uint32x4_t = vsha256su1q_u32(su0_23, a0, a1);
        let mut b2: uint32x4_t = vsha256su1q_u32(su0_23, b0, b1);
        let mut c2: uint32x4_t = vsha256su1q_u32(su0_23, c0, c1);
        let mut d2: uint32x4_t = vsha256su1q_u32(su0_23, d0, d1);
        let wk3: uint32x4_t = vaddq_u32(shared_m3, vld1q_u32(k_ptr.add(12)));
        let ta3: uint32x4_t = a_abcd;
        let tb3: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wk3);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wk3);
        a_efgh = vsha256h2q_u32(a_efgh, ta3, wk3);
        b_efgh = vsha256h2q_u32(b_efgh, tb3, wk3);
        let tc3: uint32x4_t = c_abcd;
        let td3: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wk3);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wk3);
        c_efgh = vsha256h2q_u32(c_efgh, tc3, wk3);
        d_efgh = vsha256h2q_u32(d_efgh, td3, wk3);
        let mut a3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(shared_m3, a0), a1, a2);
        let mut b3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(shared_m3, b0), b1, b2);
        let mut c3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(shared_m3, c0), c1, c2);
        let mut d3: uint32x4_t = vsha256su1q_u32(vsha256su0q_u32(shared_m3, d0), d1, d2);
        let mut round_group: usize = 16;
        while round_group < 48 {
            let kr0: uint32x4_t = vld1q_u32(k_ptr.add(round_group));
            let wka0r: uint32x4_t = vaddq_u32(a0, kr0);
            let wkb0r: uint32x4_t = vaddq_u32(b0, kr0);
            let ta0r: uint32x4_t = a_abcd;
            let tb0r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka0r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb0r);
            a_efgh = vsha256h2q_u32(a_efgh, ta0r, wka0r);
            b_efgh = vsha256h2q_u32(b_efgh, tb0r, wkb0r);
            let wkc0r: uint32x4_t = vaddq_u32(c0, kr0);
            let wkd0r: uint32x4_t = vaddq_u32(d0, kr0);
            let tc0r: uint32x4_t = c_abcd;
            let td0r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc0r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd0r);
            c_efgh = vsha256h2q_u32(c_efgh, tc0r, wkc0r);
            d_efgh = vsha256h2q_u32(d_efgh, td0r, wkd0r);
            a0 = vsha256su1q_u32(vsha256su0q_u32(a0, a1), a2, a3);
            b0 = vsha256su1q_u32(vsha256su0q_u32(b0, b1), b2, b3);
            c0 = vsha256su1q_u32(vsha256su0q_u32(c0, c1), c2, c3);
            d0 = vsha256su1q_u32(vsha256su0q_u32(d0, d1), d2, d3);
            let kr1: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 4));
            let wka1r: uint32x4_t = vaddq_u32(a1, kr1);
            let wkb1r: uint32x4_t = vaddq_u32(b1, kr1);
            let ta1r: uint32x4_t = a_abcd;
            let tb1r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka1r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb1r);
            a_efgh = vsha256h2q_u32(a_efgh, ta1r, wka1r);
            b_efgh = vsha256h2q_u32(b_efgh, tb1r, wkb1r);
            let wkc1r: uint32x4_t = vaddq_u32(c1, kr1);
            let wkd1r: uint32x4_t = vaddq_u32(d1, kr1);
            let tc1r: uint32x4_t = c_abcd;
            let td1r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc1r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd1r);
            c_efgh = vsha256h2q_u32(c_efgh, tc1r, wkc1r);
            d_efgh = vsha256h2q_u32(d_efgh, td1r, wkd1r);
            a1 = vsha256su1q_u32(vsha256su0q_u32(a1, a2), a3, a0);
            b1 = vsha256su1q_u32(vsha256su0q_u32(b1, b2), b3, b0);
            c1 = vsha256su1q_u32(vsha256su0q_u32(c1, c2), c3, c0);
            d1 = vsha256su1q_u32(vsha256su0q_u32(d1, d2), d3, d0);
            let kr2: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 8));
            let wka2r: uint32x4_t = vaddq_u32(a2, kr2);
            let wkb2r: uint32x4_t = vaddq_u32(b2, kr2);
            let ta2r: uint32x4_t = a_abcd;
            let tb2r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka2r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb2r);
            a_efgh = vsha256h2q_u32(a_efgh, ta2r, wka2r);
            b_efgh = vsha256h2q_u32(b_efgh, tb2r, wkb2r);
            let wkc2r: uint32x4_t = vaddq_u32(c2, kr2);
            let wkd2r: uint32x4_t = vaddq_u32(d2, kr2);
            let tc2r: uint32x4_t = c_abcd;
            let td2r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc2r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd2r);
            c_efgh = vsha256h2q_u32(c_efgh, tc2r, wkc2r);
            d_efgh = vsha256h2q_u32(d_efgh, td2r, wkd2r);
            a2 = vsha256su1q_u32(vsha256su0q_u32(a2, a3), a0, a1);
            b2 = vsha256su1q_u32(vsha256su0q_u32(b2, b3), b0, b1);
            c2 = vsha256su1q_u32(vsha256su0q_u32(c2, c3), c0, c1);
            d2 = vsha256su1q_u32(vsha256su0q_u32(d2, d3), d0, d1);
            let kr3: uint32x4_t = vld1q_u32(k_ptr.add(round_group + 12));
            let wka3r: uint32x4_t = vaddq_u32(a3, kr3);
            let wkb3r: uint32x4_t = vaddq_u32(b3, kr3);
            let ta3r: uint32x4_t = a_abcd;
            let tb3r: uint32x4_t = b_abcd;
            a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka3r);
            b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb3r);
            a_efgh = vsha256h2q_u32(a_efgh, ta3r, wka3r);
            b_efgh = vsha256h2q_u32(b_efgh, tb3r, wkb3r);
            let wkc3r: uint32x4_t = vaddq_u32(c3, kr3);
            let wkd3r: uint32x4_t = vaddq_u32(d3, kr3);
            let tc3r: uint32x4_t = c_abcd;
            let td3r: uint32x4_t = d_abcd;
            c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc3r);
            d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd3r);
            c_efgh = vsha256h2q_u32(c_efgh, tc3r, wkc3r);
            d_efgh = vsha256h2q_u32(d_efgh, td3r, wkd3r);
            a3 = vsha256su1q_u32(vsha256su0q_u32(a3, a0), a1, a2);
            b3 = vsha256su1q_u32(vsha256su0q_u32(b3, b0), b1, b2);
            c3 = vsha256su1q_u32(vsha256su0q_u32(c3, c0), c1, c2);
            d3 = vsha256su1q_u32(vsha256su0q_u32(d3, d0), d1, d2);
            round_group += 16;
        }
        let k12: uint32x4_t = vld1q_u32(k_ptr.add(48));
        let wka12: uint32x4_t = vaddq_u32(a0, k12);
        let wkb12: uint32x4_t = vaddq_u32(b0, k12);
        let ta12: uint32x4_t = a_abcd;
        let tb12: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka12);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb12);
        a_efgh = vsha256h2q_u32(a_efgh, ta12, wka12);
        b_efgh = vsha256h2q_u32(b_efgh, tb12, wkb12);
        let wkc12: uint32x4_t = vaddq_u32(c0, k12);
        let wkd12: uint32x4_t = vaddq_u32(d0, k12);
        let tc12: uint32x4_t = c_abcd;
        let td12: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc12);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd12);
        c_efgh = vsha256h2q_u32(c_efgh, tc12, wkc12);
        d_efgh = vsha256h2q_u32(d_efgh, td12, wkd12);
        let k13: uint32x4_t = vld1q_u32(k_ptr.add(52));
        let wka13: uint32x4_t = vaddq_u32(a1, k13);
        let wkb13: uint32x4_t = vaddq_u32(b1, k13);
        let ta13: uint32x4_t = a_abcd;
        let tb13: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka13);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb13);
        a_efgh = vsha256h2q_u32(a_efgh, ta13, wka13);
        b_efgh = vsha256h2q_u32(b_efgh, tb13, wkb13);
        let wkc13: uint32x4_t = vaddq_u32(c1, k13);
        let wkd13: uint32x4_t = vaddq_u32(d1, k13);
        let tc13: uint32x4_t = c_abcd;
        let td13: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc13);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd13);
        c_efgh = vsha256h2q_u32(c_efgh, tc13, wkc13);
        d_efgh = vsha256h2q_u32(d_efgh, td13, wkd13);
        let k14: uint32x4_t = vld1q_u32(k_ptr.add(56));
        let wka14: uint32x4_t = vaddq_u32(a2, k14);
        let wkb14: uint32x4_t = vaddq_u32(b2, k14);
        let ta14: uint32x4_t = a_abcd;
        let tb14: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka14);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb14);
        a_efgh = vsha256h2q_u32(a_efgh, ta14, wka14);
        b_efgh = vsha256h2q_u32(b_efgh, tb14, wkb14);
        let wkc14: uint32x4_t = vaddq_u32(c2, k14);
        let wkd14: uint32x4_t = vaddq_u32(d2, k14);
        let tc14: uint32x4_t = c_abcd;
        let td14: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc14);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd14);
        c_efgh = vsha256h2q_u32(c_efgh, tc14, wkc14);
        d_efgh = vsha256h2q_u32(d_efgh, td14, wkd14);
        let k15: uint32x4_t = vld1q_u32(k_ptr.add(60));
        let wka15: uint32x4_t = vaddq_u32(a3, k15);
        let wkb15: uint32x4_t = vaddq_u32(b3, k15);
        let ta15: uint32x4_t = a_abcd;
        let tb15: uint32x4_t = b_abcd;
        a_abcd = vsha256hq_u32(a_abcd, a_efgh, wka15);
        b_abcd = vsha256hq_u32(b_abcd, b_efgh, wkb15);
        a_efgh = vsha256h2q_u32(a_efgh, ta15, wka15);
        b_efgh = vsha256h2q_u32(b_efgh, tb15, wkb15);
        let wkc15: uint32x4_t = vaddq_u32(c3, k15);
        let wkd15: uint32x4_t = vaddq_u32(d3, k15);
        let tc15: uint32x4_t = c_abcd;
        let td15: uint32x4_t = d_abcd;
        c_abcd = vsha256hq_u32(c_abcd, c_efgh, wkc15);
        d_abcd = vsha256hq_u32(d_abcd, d_efgh, wkd15);
        c_efgh = vsha256h2q_u32(c_efgh, tc15, wkc15);
        d_efgh = vsha256h2q_u32(d_efgh, td15, wkd15);
        [
            (vaddq_u32(a_abcd, init_a), vaddq_u32(a_efgh, init_e)),
            (vaddq_u32(b_abcd, init_a), vaddq_u32(b_efgh, init_e)),
            (vaddq_u32(c_abcd, init_a), vaddq_u32(c_efgh, init_e)),
            (vaddq_u32(d_abcd, init_a), vaddq_u32(d_efgh, init_e)),
        ]
    }
}

/// Loads one 64-byte big-endian block into 4 NEON word vectors and compresses it into `(abcd, efgh)`.
///
/// # Arguments
///
/// - `uint32x4_t` - Current `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Current `[e, f, g, h]` state vector.
/// - `*const u8` - Pointer to 64 readable input bytes.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Updated `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_ptr_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
    ptr: *const u8,
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and 64 readable bytes at `ptr`.
    unsafe {
        let m0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
        let m1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
        let m2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32))));
        let m3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48))));
        sha256_block_regs_aarch64(abcd, efgh, m0, m1, m2, m3, k_ptr)
    }
}

/// Copies `len <= 64` bytes inline without calling libc `memcpy` so NEON registers stay live.
///
/// # Arguments
///
/// - `*const u8` - Source byte pointer.
/// - `*mut u8` - Non-overlapping destination byte pointer.
/// - `usize` - Byte count in `0..=64`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn copy_short_le64_aarch64(src: *const u8, dst: *mut u8, len: usize) {
    // SAFETY: Caller guarantees `len <= 64`, `src` is readable for `len`, and `dst` is writable for `len`.
    unsafe {
        if len >= 32 {
            vst1q_u8(dst, vld1q_u8(src));
            vst1q_u8(dst.add(16), vld1q_u8(src.add(16)));
            vst1q_u8(dst.add(len - 32), vld1q_u8(src.add(len - 32)));
            vst1q_u8(dst.add(len - 16), vld1q_u8(src.add(len - 16)));
        } else if len >= 16 {
            vst1q_u8(dst, vld1q_u8(src));
            vst1q_u8(dst.add(len - 16), vld1q_u8(src.add(len - 16)));
        } else if len >= 8 {
            write_unaligned(dst.cast::<u64>(), read_unaligned(src.cast::<u64>()));
            write_unaligned(
                dst.add(len - 8).cast::<u64>(),
                read_unaligned(src.add(len - 8).cast::<u64>()),
            );
        } else if len >= 4 {
            write_unaligned(dst.cast::<u32>(), read_unaligned(src.cast::<u32>()));
            write_unaligned(
                dst.add(len - 4).cast::<u32>(),
                read_unaligned(src.add(len - 4).cast::<u32>()),
            );
        } else if len > 0 {
            *dst = *src;
            *dst.add(len >> 1) = *src.add(len >> 1);
            *dst.add(len - 1) = *src.add(len - 1);
        }
    }
}

/// Absorbs `data` and applies SHA-256 final padding directly in NEON registers.
///
/// # Arguments
///
/// - `uint32x4_t` - Starting `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Starting `[e, f, g, h]` state vector.
/// - `u64` - Bytes already absorbed into the state (multiple of 64).
/// - `&[u8]` - Input slice to absorb and finalize.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Finalized `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_absorb_final_aarch64(
    mut abcd: uint32x4_t,
    mut efgh: uint32x4_t,
    prefix_bytes: u64,
    data: &[u8],
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let total_bytes: u64 = prefix_bytes.wrapping_add(data.len() as u64);
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            data.as_chunks::<SHA256_BLOCK_LEN>();
        for block in chunks {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, block.as_ptr(), k_ptr);
        }
        if rem.is_empty() {
            let zero: uint32x4_t = vdupq_n_u32(0);
            let p0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
            let p3: uint32x4_t = vsetq_lane_u32(
                bit_len as u32,
                vsetq_lane_u32((bit_len >> 32) as u32, zero, 2),
                3,
            );
            return sha256_block_regs_aarch64(abcd, efgh, p0, zero, zero, p3, k_ptr);
        }
        if rem.len() == 32 {
            let ptr: *const u8 = rem.as_ptr();
            let zero: uint32x4_t = vdupq_n_u32(0);
            let m0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
            let m1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
            let m2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
            let m3: uint32x4_t = vsetq_lane_u32(
                bit_len as u32,
                vsetq_lane_u32((bit_len >> 32) as u32, zero, 2),
                3,
            );
            return sha256_block_regs_aarch64(abcd, efgh, m0, m1, m2, m3, k_ptr);
        }
        if rem.len() == 16 {
            let zero: uint32x4_t = vdupq_n_u32(0);
            let m0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(rem.as_ptr())));
            let m1: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
            let m3: uint32x4_t = vsetq_lane_u32(
                bit_len as u32,
                vsetq_lane_u32((bit_len >> 32) as u32, zero, 2),
                3,
            );
            return sha256_block_regs_aarch64(abcd, efgh, m0, m1, zero, m3, k_ptr);
        }
        if rem.len() == 8 {
            let ptr: *const u8 = rem.as_ptr();
            let zero: uint32x4_t = vdupq_n_u32(0);
            let w0: u32 = u32::from_be(read_unaligned(ptr.cast::<u32>()));
            let w1: u32 = u32::from_be(read_unaligned(ptr.add(4).cast::<u32>()));
            let m0: uint32x4_t = vsetq_lane_u32(
                0x8000_0000,
                vsetq_lane_u32(w1, vsetq_lane_u32(w0, zero, 0), 1),
                2,
            );
            let m3: uint32x4_t = vsetq_lane_u32(
                bit_len as u32,
                vsetq_lane_u32((bit_len >> 32) as u32, zero, 2),
                3,
            );
            return sha256_block_regs_aarch64(abcd, efgh, m0, zero, zero, m3, k_ptr);
        }
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        copy_short_le64_aarch64(rem.as_ptr(), buf.as_mut_ptr(), rem.len());
        buf[rem.len()] = 0x80;
        if rem.len() >= 56 {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), k_ptr);
            buf = [0u8; SHA256_BLOCK_LEN];
        }
        buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), k_ptr)
    }
}

/// Converts finalized NEON `(abcd, efgh)` state vectors to a 32-byte big-endian digest.
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian digest.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn sha256_regs_to_bytes_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
) -> [u8; SHA256_DIGEST_LEN] {
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    // SAFETY: `out` is 32 writable bytes and NEON is baseline on aarch64.
    unsafe {
        vst1q_u8(out.as_mut_ptr(), vrev32q_u8(vreinterpretq_u8_u32(abcd)));
        vst1q_u8(
            out.as_mut_ptr().add(16),
            vrev32q_u8(vreinterpretq_u8_u32(efgh)),
        );
    }
    out
}

/// Compresses one 64-byte block using ARMv8 SHA-2 hardware instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input message block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
unsafe fn sha256_compress_aarch64(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; `state` has 8 `u32` words and `block` has 64 bytes.
    unsafe {
        let abcd0: uint32x4_t = vld1q_u32(state.as_ptr());
        let efgh0: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            sha256_block_ptr_aarch64(abcd0, efgh0, block.as_ptr(), SHA256_K.as_ptr());
        vst1q_u32(state.as_mut_ptr(), abcd);
        vst1q_u32(state.as_mut_ptr().add(4), efgh);
    }
}

/// Compresses multiple contiguous 64-byte blocks keeping SHA-256 state resident in ARMv8 NEON registers.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[[u8; SHA256_BLOCK_LEN]]` - Contiguous slice of 64-byte message blocks.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
unsafe fn sha256_compress_blocks_aarch64(state: &mut [u32; 8], blocks: &[[u8; SHA256_BLOCK_LEN]]) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; `state` has 8 `u32` words and each block has 64 bytes.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let mut abcd: uint32x4_t = vld1q_u32(state.as_ptr());
        let mut efgh: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        for block in blocks {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, block.as_ptr(), k_ptr);
        }
        vst1q_u32(state.as_mut_ptr(), abcd);
        vst1q_u32(state.as_mut_ptr().add(4), efgh);
    }
}

/// Finalizes a streaming SHA-256 state directly in ARMv8 NEON registers without intermediate stack copies.
///
/// # Arguments
///
/// - `&[u32; 8]` - Current block-aligned SHA-256 state vector.
/// - `u64` - Bytes already absorbed into `state` (multiple of 64).
/// - `&[u8]` - Remaining buffered bytes (`0..64`).
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - Final 32-byte big-endian SHA-256 digest.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
pub(crate) unsafe fn sha256_finalize_aarch64(
    state: &[u32; 8],
    prefix_bytes: u64,
    rem: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `state` has 8 `u32` words.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let abcd0: uint32x4_t = vld1q_u32(state.as_ptr());
        let efgh0: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(abcd0, efgh0, prefix_bytes, rem, k_ptr);
        sha256_regs_to_bytes_aarch64(abcd, efgh)
    }
}

/// Computes one-shot SHA-256 from a block-aligned state using ARMv8 SHA-2 without state roundtrips.
///
/// # Arguments
///
/// - `[u32; 8]` - Initial or precomputed SHA-256 state vector.
/// - `u64` - Bytes already compressed into `state`.
/// - `&[u8]` - Input message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian SHA-256 digest.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_oneshot_aarch64(
    state: [u32; 8],
    prefix_bytes: u64,
    data: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; `state` has 8 `u32` words.
    unsafe {
        let abcd0: uint32x4_t = vld1q_u32(state.as_ptr());
        let efgh0: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(abcd0, efgh0, prefix_bytes, data, SHA256_K.as_ptr());
        sha256_regs_to_bytes_aarch64(abcd, efgh)
    }
}

/// Returns whether runtime CPU detection confirms ARMv8 SHA-2 instruction support.
///
/// # Returns
///
/// - `bool` - `true` when ARMv8 `sha2` instructions are supported.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_aarch64_sha2() -> bool {
    is_aarch64_feature_detected!("sha2")
}

/// Returns whether runtime CPU detection confirms x86_64 SHA-NI support (which implies SSSE3 + SSE4.1).
///
/// # Returns
///
/// - `bool` - `true` when `sha` instructions are supported.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_x86_sha() -> bool {
    is_x86_feature_detected!("sha")
}

/// Returns whether runtime CPU detection confirms x86_64 AVX-512F support.
///
/// # Returns
///
/// - `bool` - `true` when `avx512f` instructions are supported.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(not(target_feature = "avx512f"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_x86_avx512f() -> bool {
    is_x86_feature_detected!("avx512f")
}

/// Compresses sixteen independent 64-byte SHA-256 blocks simultaneously using 16-lane transposed x86_64 AVX-512F.
///
/// Uses native `_mm512_ror_epi32` rotations and `_mm512_ternarylogic_epi32` (`Ch`, `Maj`, triple-XOR)
/// to minimize round latency across all 16 lanes.
///
/// # Arguments
///
/// - `&mut [__m512i; 8]` - Eight transposed state vectors `[a, b, c, d, e, f, g, h]` updated in place.
/// - `&mut [__m512i; 16]` - Sixteen transposed big-endian message schedule vectors `W[0..16]`.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
#[target_feature(enable = "avx512f")]
pub(crate) unsafe fn sha256_block_16way_avx512(state: &mut [__m512i; 8], w: &mut [__m512i; 16]) {
    let mut a: __m512i = state[0];
    let mut b: __m512i = state[1];
    let mut c: __m512i = state[2];
    let mut d: __m512i = state[3];
    let mut e: __m512i = state[4];
    let mut f: __m512i = state[5];
    let mut g: __m512i = state[6];
    let mut h: __m512i = state[7];
    let mut round: usize = 0;
    while round < 64 {
        let w_cur: __m512i = if round < 16 {
            w[round]
        } else {
            let idx: usize = round & 15;
            let w15: __m512i = w[(round - 15) & 15];
            let w2: __m512i = w[(round - 2) & 15];
            let s0: __m512i = _mm512_ternarylogic_epi32::<0x96>(
                _mm512_ror_epi32::<7>(w15),
                _mm512_ror_epi32::<18>(w15),
                _mm512_srli_epi32::<3>(w15),
            );
            let s1: __m512i = _mm512_ternarylogic_epi32::<0x96>(
                _mm512_ror_epi32::<17>(w2),
                _mm512_ror_epi32::<19>(w2),
                _mm512_srli_epi32::<10>(w2),
            );
            let next_w: __m512i = _mm512_add_epi32(
                _mm512_add_epi32(w[idx], s0),
                _mm512_add_epi32(w[(round - 7) & 15], s1),
            );
            w[idx] = next_w;
            next_w
        };
        let k_vec: __m512i = _mm512_set1_epi32(SHA256_K[round] as i32);
        let s1: __m512i = _mm512_ternarylogic_epi32::<0x96>(
            _mm512_ror_epi32::<6>(e),
            _mm512_ror_epi32::<11>(e),
            _mm512_ror_epi32::<25>(e),
        );
        let ch: __m512i = _mm512_ternarylogic_epi32::<0xCA>(e, f, g);
        let t1: __m512i = _mm512_add_epi32(
            _mm512_add_epi32(h, s1),
            _mm512_add_epi32(ch, _mm512_add_epi32(k_vec, w_cur)),
        );
        let s0: __m512i = _mm512_ternarylogic_epi32::<0x96>(
            _mm512_ror_epi32::<2>(a),
            _mm512_ror_epi32::<13>(a),
            _mm512_ror_epi32::<22>(a),
        );
        let maj: __m512i = _mm512_ternarylogic_epi32::<0xE8>(a, b, c);
        let t2: __m512i = _mm512_add_epi32(s0, maj);
        h = g;
        g = f;
        f = e;
        e = _mm512_add_epi32(d, t1);
        d = c;
        c = b;
        b = a;
        a = _mm512_add_epi32(t1, t2);
        round += 1;
    }
    state[0] = _mm512_add_epi32(state[0], a);
    state[1] = _mm512_add_epi32(state[1], b);
    state[2] = _mm512_add_epi32(state[2], c);
    state[3] = _mm512_add_epi32(state[3], d);
    state[4] = _mm512_add_epi32(state[4], e);
    state[5] = _mm512_add_epi32(state[5], f);
    state[6] = _mm512_add_epi32(state[6], g);
    state[7] = _mm512_add_epi32(state[7], h);
}

/// Returns whether runtime CPU detection confirms x86_64 AVX2 support.
///
/// # Returns
///
/// - `bool` - `true` when `avx2` instructions are supported.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_x86_avx2() -> bool {
    is_x86_feature_detected!("avx2")
}

/// Rotates eight 32-bit lanes right by `R` bits (with `L = 32 - R`) using x86_64 AVX2 shifts.
///
/// # Arguments
///
/// - `__m256i` - 8-lane `u32` vector.
///
/// # Returns
///
/// - `__m256i` - Lane-wise right-rotated vector.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn rotr32_avx2<const R: i32, const L: i32>(x: __m256i) -> __m256i {
    _mm256_or_si256(_mm256_srli_epi32::<R>(x), _mm256_slli_epi32::<L>(x))
}

/// Compresses eight independent 64-byte SHA-256 blocks simultaneously using 8-lane transposed x86_64 AVX2.
///
/// # Arguments
///
/// - `&mut [__m256i; 8]` - Eight transposed state vectors `[a, b, c, d, e, f, g, h]` updated in place.
/// - `&mut [__m256i; 16]` - Sixteen transposed big-endian message schedule vectors `W[0..16]`.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
pub(crate) unsafe fn sha256_block_8way_avx2(state: &mut [__m256i; 8], w: &mut [__m256i; 16]) {
    let mut a: __m256i = state[0];
    let mut b: __m256i = state[1];
    let mut c: __m256i = state[2];
    let mut d: __m256i = state[3];
    let mut e: __m256i = state[4];
    let mut f: __m256i = state[5];
    let mut g: __m256i = state[6];
    let mut h: __m256i = state[7];
    let mut round: usize = 0;
    while round < 64 {
        let w_cur: __m256i = if round < 16 {
            w[round]
        } else {
            let idx: usize = round & 15;
            let w15: __m256i = w[(round - 15) & 15];
            let w2: __m256i = w[(round - 2) & 15];
            let (s0, s1): (__m256i, __m256i) = unsafe {
                (
                    _mm256_xor_si256(
                        _mm256_xor_si256(rotr32_avx2::<7, 25>(w15), rotr32_avx2::<18, 14>(w15)),
                        _mm256_srli_epi32::<3>(w15),
                    ),
                    _mm256_xor_si256(
                        _mm256_xor_si256(rotr32_avx2::<17, 15>(w2), rotr32_avx2::<19, 13>(w2)),
                        _mm256_srli_epi32::<10>(w2),
                    ),
                )
            };
            let next_w: __m256i = _mm256_add_epi32(
                _mm256_add_epi32(w[idx], s0),
                _mm256_add_epi32(w[(round - 7) & 15], s1),
            );
            w[idx] = next_w;
            next_w
        };
        let k_vec: __m256i = _mm256_set1_epi32(SHA256_K[round] as i32);
        let (s1, s0): (__m256i, __m256i) = unsafe {
            (
                _mm256_xor_si256(
                    _mm256_xor_si256(rotr32_avx2::<6, 26>(e), rotr32_avx2::<11, 21>(e)),
                    rotr32_avx2::<25, 7>(e),
                ),
                _mm256_xor_si256(
                    _mm256_xor_si256(rotr32_avx2::<2, 30>(a), rotr32_avx2::<13, 19>(a)),
                    rotr32_avx2::<22, 10>(a),
                ),
            )
        };
        let ch: __m256i = _mm256_xor_si256(_mm256_and_si256(e, f), _mm256_andnot_si256(e, g));
        let t1: __m256i = _mm256_add_epi32(
            _mm256_add_epi32(h, s1),
            _mm256_add_epi32(ch, _mm256_add_epi32(k_vec, w_cur)),
        );
        let maj: __m256i = _mm256_xor_si256(
            _mm256_xor_si256(_mm256_and_si256(a, b), _mm256_and_si256(a, c)),
            _mm256_and_si256(b, c),
        );
        let t2: __m256i = _mm256_add_epi32(s0, maj);
        h = g;
        g = f;
        f = e;
        e = _mm256_add_epi32(d, t1);
        d = c;
        c = b;
        b = a;
        a = _mm256_add_epi32(t1, t2);
        round += 1;
    }
    state[0] = _mm256_add_epi32(state[0], a);
    state[1] = _mm256_add_epi32(state[1], b);
    state[2] = _mm256_add_epi32(state[2], c);
    state[3] = _mm256_add_epi32(state[3], d);
    state[4] = _mm256_add_epi32(state[4], e);
    state[5] = _mm256_add_epi32(state[5], f);
    state[6] = _mm256_add_epi32(state[6], g);
    state[7] = _mm256_add_epi32(state[7], h);
}

/// Loads an 8-word SHA-256 state into Intel SHA-NI `(abef, cdgh)` XMM register layout.
///
/// # Arguments
///
/// - `&[u32; 8]` - Source SHA-256 state vector.
///
/// # Returns
///
/// - `(__m128i, __m128i)` - SHA-NI `(st0 = abef, st1 = cdgh)` register pair.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn sha256_load_state_x86_sha(state: &[u32; 8]) -> (__m128i, __m128i) {
    unsafe {
        let state_ptr: *const __m128i = state.as_ptr().cast::<__m128i>();
        let tmp_load: __m128i = _mm_loadu_si128(state_ptr);
        let st1_load: __m128i = _mm_loadu_si128(state_ptr.add(1));
        let tmp_shuf: __m128i = _mm_shuffle_epi32(tmp_load, 0xB1);
        let st1_shuf: __m128i = _mm_shuffle_epi32(st1_load, 0x1B);
        let abef: __m128i = _mm_alignr_epi8(tmp_shuf, st1_shuf, 8);
        let cdgh: __m128i = _mm_blend_epi16(st1_shuf, tmp_shuf, 0xF0);
        (abef, cdgh)
    }
}

/// Stores Intel SHA-NI `(abef, cdgh)` XMM registers back into a standard 8-word SHA-256 state array.
///
/// # Arguments
///
/// - `__m128i` - SHA-NI `abef` register.
/// - `__m128i` - SHA-NI `cdgh` register.
/// - `&mut [u32; 8]` - Destination SHA-256 state vector.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn sha256_store_state_x86_sha(st0: __m128i, st1: __m128i, state: &mut [u32; 8]) {
    unsafe {
        let out_tmp: __m128i = _mm_shuffle_epi32(st0, 0x1B);
        let out_st1: __m128i = _mm_shuffle_epi32(st1, 0xB1);
        let out_ptr: *mut __m128i = state.as_mut_ptr().cast::<__m128i>();
        _mm_storeu_si128(out_ptr, _mm_blend_epi16(out_tmp, out_st1, 0xF0));
        _mm_storeu_si128(out_ptr.add(1), _mm_alignr_epi8(out_st1, out_tmp, 8));
    }
}

/// Compresses four pre-loaded big-endian XMM word vectors directly in Intel SHA-NI registers without memory roundtrips.
///
/// # Arguments
///
/// - `__m128i` - Current `abef` register.
/// - `__m128i` - Current `cdgh` register.
/// - `[__m128i; 4]` - Four big-endian 32-bit word vectors `[m0, m1, m2, m3]`.
/// - `*const __m128i` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(__m128i, __m128i)` - Updated `(abef, cdgh)` XMM register pair.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn sha256_block_words_x86_sha(
    abef_save: __m128i,
    cdgh_save: __m128i,
    words: [__m128i; 4],
    k_ptr: *const __m128i,
) -> (__m128i, __m128i) {
    let [mut m0, mut m1, mut m2, mut m3]: [__m128i; 4] = words;
    unsafe {
        let mut st0: __m128i = abef_save;
        let mut st1: __m128i = cdgh_save;
        let mut round_group: usize = 0;
        while round_group < 12 {
            let mut msg: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(round_group)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg);
            msg = _mm_shuffle_epi32(msg, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg);
            m0 = _mm_sha256msg1_epu32(m0, m1);
            m0 = _mm_sha256msg2_epu32(_mm_add_epi32(m0, _mm_alignr_epi8(m3, m2, 4)), m3);
            let mut msg1: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(round_group + 1)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg1);
            msg1 = _mm_shuffle_epi32(msg1, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg1);
            m1 = _mm_sha256msg1_epu32(m1, m2);
            m1 = _mm_sha256msg2_epu32(_mm_add_epi32(m1, _mm_alignr_epi8(m0, m3, 4)), m0);
            let mut msg2: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(round_group + 2)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg2);
            msg2 = _mm_shuffle_epi32(msg2, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg2);
            m2 = _mm_sha256msg1_epu32(m2, m3);
            m2 = _mm_sha256msg2_epu32(_mm_add_epi32(m2, _mm_alignr_epi8(m1, m0, 4)), m1);
            let mut msg3: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(round_group + 3)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg3);
            msg3 = _mm_shuffle_epi32(msg3, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg3);
            m3 = _mm_sha256msg1_epu32(m3, m0);
            m3 = _mm_sha256msg2_epu32(_mm_add_epi32(m3, _mm_alignr_epi8(m2, m1, 4)), m2);
            round_group += 4;
        }
        let mut msg12: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(12)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg12);
        msg12 = _mm_shuffle_epi32(msg12, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg12);
        let mut msg13: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(13)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg13);
        msg13 = _mm_shuffle_epi32(msg13, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg13);
        let mut msg14: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(14)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg14);
        msg14 = _mm_shuffle_epi32(msg14, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg14);
        let mut msg15: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(15)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg15);
        msg15 = _mm_shuffle_epi32(msg15, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg15);
        (_mm_add_epi32(st0, abef_save), _mm_add_epi32(st1, cdgh_save))
    }
}

/// Compresses two independent 16-word SHA-256 blocks in parallel using dual-stream x86_64 Intel SHA-NI.
///
/// # Arguments
///
/// - `(__m128i, __m128i)` - First stream `(abef, cdgh)` state.
/// - `(__m128i, __m128i)` - Second stream `(abef, cdgh)` state.
/// - `[__m128i; 4]` - First stream 16 big-endian words.
/// - `[__m128i; 4]` - Second stream 16 big-endian words.
/// - `*const __m128i` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `((__m128i, __m128i), (__m128i, __m128i))` - Updated `(abef, cdgh)` pairs for both streams.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn sha256_block_dual_words_x86_sha(
    init_a: (__m128i, __m128i),
    init_b: (__m128i, __m128i),
    words_a: [__m128i; 4],
    words_b: [__m128i; 4],
    k_ptr: *const __m128i,
) -> ((__m128i, __m128i), (__m128i, __m128i)) {
    let (a0_save, a1_save): (__m128i, __m128i) = init_a;
    let (b0_save, b1_save): (__m128i, __m128i) = init_b;
    let [mut ma0, mut ma1, mut ma2, mut ma3]: [__m128i; 4] = words_a;
    let [mut mb0, mut mb1, mut mb2, mut mb3]: [__m128i; 4] = words_b;
    unsafe {
        let mut sa0: __m128i = a0_save;
        let mut sa1: __m128i = a1_save;
        let mut sb0: __m128i = b0_save;
        let mut sb1: __m128i = b1_save;
        let mut rg: usize = 0;
        while rg < 12 {
            let k0: __m128i = _mm_loadu_si128(k_ptr.add(rg));
            let mut msga0: __m128i = _mm_add_epi32(ma0, k0);
            let mut msgb0: __m128i = _mm_add_epi32(mb0, k0);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga0);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb0);
            msga0 = _mm_shuffle_epi32(msga0, 0x0E);
            msgb0 = _mm_shuffle_epi32(msgb0, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga0);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb0);
            ma0 = _mm_sha256msg1_epu32(ma0, ma1);
            mb0 = _mm_sha256msg1_epu32(mb0, mb1);
            ma0 = _mm_sha256msg2_epu32(_mm_add_epi32(ma0, _mm_alignr_epi8(ma3, ma2, 4)), ma3);
            mb0 = _mm_sha256msg2_epu32(_mm_add_epi32(mb0, _mm_alignr_epi8(mb3, mb2, 4)), mb3);
            let k1: __m128i = _mm_loadu_si128(k_ptr.add(rg + 1));
            let mut msga1: __m128i = _mm_add_epi32(ma1, k1);
            let mut msgb1: __m128i = _mm_add_epi32(mb1, k1);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga1);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb1);
            msga1 = _mm_shuffle_epi32(msga1, 0x0E);
            msgb1 = _mm_shuffle_epi32(msgb1, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga1);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb1);
            ma1 = _mm_sha256msg1_epu32(ma1, ma2);
            mb1 = _mm_sha256msg1_epu32(mb1, mb2);
            ma1 = _mm_sha256msg2_epu32(_mm_add_epi32(ma1, _mm_alignr_epi8(ma0, ma3, 4)), ma0);
            mb1 = _mm_sha256msg2_epu32(_mm_add_epi32(mb1, _mm_alignr_epi8(mb0, mb3, 4)), mb0);
            let k2: __m128i = _mm_loadu_si128(k_ptr.add(rg + 2));
            let mut msga2: __m128i = _mm_add_epi32(ma2, k2);
            let mut msgb2: __m128i = _mm_add_epi32(mb2, k2);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga2);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb2);
            msga2 = _mm_shuffle_epi32(msga2, 0x0E);
            msgb2 = _mm_shuffle_epi32(msgb2, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga2);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb2);
            ma2 = _mm_sha256msg1_epu32(ma2, ma3);
            mb2 = _mm_sha256msg1_epu32(mb2, mb3);
            ma2 = _mm_sha256msg2_epu32(_mm_add_epi32(ma2, _mm_alignr_epi8(ma1, ma0, 4)), ma1);
            mb2 = _mm_sha256msg2_epu32(_mm_add_epi32(mb2, _mm_alignr_epi8(mb1, mb0, 4)), mb1);
            let k3: __m128i = _mm_loadu_si128(k_ptr.add(rg + 3));
            let mut msga3: __m128i = _mm_add_epi32(ma3, k3);
            let mut msgb3: __m128i = _mm_add_epi32(mb3, k3);
            sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga3);
            sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb3);
            msga3 = _mm_shuffle_epi32(msga3, 0x0E);
            msgb3 = _mm_shuffle_epi32(msgb3, 0x0E);
            sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga3);
            sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb3);
            ma3 = _mm_sha256msg1_epu32(ma3, ma0);
            mb3 = _mm_sha256msg1_epu32(mb3, mb0);
            ma3 = _mm_sha256msg2_epu32(_mm_add_epi32(ma3, _mm_alignr_epi8(ma2, ma1, 4)), ma2);
            mb3 = _mm_sha256msg2_epu32(_mm_add_epi32(mb3, _mm_alignr_epi8(mb2, mb1, 4)), mb2);
            rg += 4;
        }
        let k12: __m128i = _mm_loadu_si128(k_ptr.add(12));
        let mut msga12: __m128i = _mm_add_epi32(ma0, k12);
        let mut msgb12: __m128i = _mm_add_epi32(mb0, k12);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga12);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb12);
        msga12 = _mm_shuffle_epi32(msga12, 0x0E);
        msgb12 = _mm_shuffle_epi32(msgb12, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga12);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb12);
        let k13: __m128i = _mm_loadu_si128(k_ptr.add(13));
        let mut msga13: __m128i = _mm_add_epi32(ma1, k13);
        let mut msgb13: __m128i = _mm_add_epi32(mb1, k13);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga13);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb13);
        msga13 = _mm_shuffle_epi32(msga13, 0x0E);
        msgb13 = _mm_shuffle_epi32(msgb13, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga13);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb13);
        let k14: __m128i = _mm_loadu_si128(k_ptr.add(14));
        let mut msga14: __m128i = _mm_add_epi32(ma2, k14);
        let mut msgb14: __m128i = _mm_add_epi32(mb2, k14);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga14);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb14);
        msga14 = _mm_shuffle_epi32(msga14, 0x0E);
        msgb14 = _mm_shuffle_epi32(msgb14, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga14);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb14);
        let k15: __m128i = _mm_loadu_si128(k_ptr.add(15));
        let mut msga15: __m128i = _mm_add_epi32(ma3, k15);
        let mut msgb15: __m128i = _mm_add_epi32(mb3, k15);
        sa1 = _mm_sha256rnds2_epu32(sa1, sa0, msga15);
        sb1 = _mm_sha256rnds2_epu32(sb1, sb0, msgb15);
        msga15 = _mm_shuffle_epi32(msga15, 0x0E);
        msgb15 = _mm_shuffle_epi32(msgb15, 0x0E);
        sa0 = _mm_sha256rnds2_epu32(sa0, sa1, msga15);
        sb0 = _mm_sha256rnds2_epu32(sb0, sb1, msgb15);
        (
            (_mm_add_epi32(sa0, a0_save), _mm_add_epi32(sa1, a1_save)),
            (_mm_add_epi32(sb0, b0_save), _mm_add_epi32(sb1, b1_save)),
        )
    }
}

/// Absorbs `data` and applies final SHA-256 padding keeping `(st0, st1)` resident in Intel SHA-NI XMM registers.
///
/// # Arguments
///
/// - `__m128i` - Starting `abef` register.
/// - `__m128i` - Starting `cdgh` register.
/// - `u64` - Bytes already absorbed into the state.
/// - `&[u8]` - Input message bytes.
/// - `*const __m128i` - Pointer to `SHA256_K`.
/// - `__m128i` - Byte-swap shuffle mask for big-endian `u32` words.
///
/// # Returns
///
/// - `(__m128i, __m128i)` - Finalized `(abef, cdgh)` XMM register pair.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn sha256_absorb_final_x86_sha(
    mut st0: __m128i,
    mut st1: __m128i,
    prefix_bytes: u64,
    data: &[u8],
    k_ptr: *const __m128i,
    shuf_mask: __m128i,
) -> (__m128i, __m128i) {
    let total_bytes: u64 = prefix_bytes.wrapping_add(data.len() as u64);
    let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = data.as_chunks::<SHA256_BLOCK_LEN>();
    unsafe {
        for block in chunks {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, block.as_ptr(), k_ptr, shuf_mask);
        }
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        buf[..rem.len()].copy_from_slice(rem);
        buf[rem.len()] = 0x80;
        if rem.len() >= 56 {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
            buf = [0u8; SHA256_BLOCK_LEN];
        }
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask)
    }
}

/// Compresses one 64-byte block directly in Intel SHA-NI XMM registers without state memory roundtrips.
///
/// # Arguments
///
/// - `__m128i` - Current `abef` register.
/// - `__m128i` - Current `cdgh` register.
/// - `*const u8` - Pointer to 64 readable input bytes.
/// - `*const __m128i` - Pointer to `SHA256_K`.
/// - `__m128i` - Byte-swap shuffle mask for big-endian `u32` words.
///
/// # Returns
///
/// - `(__m128i, __m128i)` - Updated `(abef, cdgh)` XMM register pair.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn sha256_block_regs_x86_sha(
    abef_save: __m128i,
    cdgh_save: __m128i,
    blk_raw: *const u8,
    k_ptr: *const __m128i,
    shuf_mask: __m128i,
) -> (__m128i, __m128i) {
    unsafe {
        let mut st0: __m128i = abef_save;
        let mut st1: __m128i = cdgh_save;
        let blk_ptr: *const __m128i = blk_raw.cast::<__m128i>();
        let mut m0: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr), shuf_mask);
        let mut m1: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(1)), shuf_mask);
        let mut m2: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(2)), shuf_mask);
        let mut m3: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(3)), shuf_mask);
        let mut round_group: usize = 0;
        while round_group < 12 {
            let mut msg: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(round_group)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg);
            msg = _mm_shuffle_epi32(msg, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg);
            m0 = _mm_sha256msg1_epu32(m0, m1);
            m0 = _mm_sha256msg2_epu32(_mm_add_epi32(m0, _mm_alignr_epi8(m3, m2, 4)), m3);
            let mut msg1: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(round_group + 1)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg1);
            msg1 = _mm_shuffle_epi32(msg1, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg1);
            m1 = _mm_sha256msg1_epu32(m1, m2);
            m1 = _mm_sha256msg2_epu32(_mm_add_epi32(m1, _mm_alignr_epi8(m0, m3, 4)), m0);
            let mut msg2: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(round_group + 2)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg2);
            msg2 = _mm_shuffle_epi32(msg2, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg2);
            m2 = _mm_sha256msg1_epu32(m2, m3);
            m2 = _mm_sha256msg2_epu32(_mm_add_epi32(m2, _mm_alignr_epi8(m1, m0, 4)), m1);
            let mut msg3: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(round_group + 3)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg3);
            msg3 = _mm_shuffle_epi32(msg3, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg3);
            m3 = _mm_sha256msg1_epu32(m3, m0);
            m3 = _mm_sha256msg2_epu32(_mm_add_epi32(m3, _mm_alignr_epi8(m2, m1, 4)), m2);
            round_group += 4;
        }
        let mut msg12: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(12)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg12);
        msg12 = _mm_shuffle_epi32(msg12, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg12);
        let mut msg13: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(13)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg13);
        msg13 = _mm_shuffle_epi32(msg13, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg13);
        let mut msg14: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(14)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg14);
        msg14 = _mm_shuffle_epi32(msg14, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg14);
        let mut msg15: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(15)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg15);
        msg15 = _mm_shuffle_epi32(msg15, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg15);
        (_mm_add_epi32(st0, abef_save), _mm_add_epi32(st1, cdgh_save))
    }
}

/// Compresses one 64-byte block using x86_64 Intel SHA-NI and SSE4.1 instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input 64-byte message block.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_compress_x86_sha(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    // SAFETY: Caller verified `sha` and `sse4.1` CPU support; pointers cover valid `[u32; 8]` and `[u8; 64]`.
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (st0, st1): (__m128i, __m128i) = sha256_load_state_x86_sha(state);
        let (out0, out1): (__m128i, __m128i) =
            sha256_block_regs_x86_sha(st0, st1, block.as_ptr(), k_ptr, shuf_mask);
        sha256_store_state_x86_sha(out0, out1, state);
    }
}

/// Compresses multiple contiguous 64-byte blocks keeping SHA-256 state resident in x86_64 XMM registers.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[[u8; SHA256_BLOCK_LEN]]` - Contiguous slice of 64-byte message blocks.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_compress_blocks_x86_sha(state: &mut [u32; 8], blocks: &[[u8; SHA256_BLOCK_LEN]]) {
    // SAFETY: Caller verified `sha` and `sse4.1` CPU support; pointers cover valid `[u32; 8]` and `[u8; 64]` slices.
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (mut st0, mut st1): (__m128i, __m128i) = sha256_load_state_x86_sha(state);
        for block in blocks {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, block.as_ptr(), k_ptr, shuf_mask);
        }
        sha256_store_state_x86_sha(st0, st1, state);
    }
}

/// Computes one-shot SHA-256 on x86_64 keeping `(st0, st1)` resident in XMM registers across all blocks.
///
/// # Arguments
///
/// - `[u32; 8]` - Initial or precomputed SHA-256 state vector.
/// - `u64` - Bytes already absorbed into `state`.
/// - `&[u8]` - Input message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - Final 32-byte big-endian SHA-256 digest.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn sha256_oneshot_x86_sha(
    mut state: [u32; 8],
    prefix_bytes: u64,
    data: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    let total_bytes: u64 = prefix_bytes.wrapping_add(data.len() as u64);
    let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = data.as_chunks::<SHA256_BLOCK_LEN>();
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (mut st0, mut st1): (__m128i, __m128i) = sha256_load_state_x86_sha(&state);
        for block in chunks {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, block.as_ptr(), k_ptr, shuf_mask);
        }
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        buf[..rem.len()].copy_from_slice(rem);
        buf[rem.len()] = 0x80;
        if rem.len() >= 56 {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
            buf = [0u8; SHA256_BLOCK_LEN];
        }
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
        sha256_store_state_x86_sha(st0, st1, &mut state);
    }
    sha256_state_to_bytes(&state)
}

/// Executes one scalar SHA-256 compression round rotating the 8 working state words in place.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Working variables `[a, b, c, d, e, f, g, h]`.
/// - `u32` - Sum `SHA256_K[i].wrapping_add(w[i])`.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
#[inline(always)]
fn sha256_round_scalar(v: &mut [u32; 8], kw: u32) {
    let s1: u32 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
    let ch: u32 = (v[4] & v[5]) ^ ((!v[4]) & v[6]);
    let t1: u32 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(kw);
    let s0: u32 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
    let maj: u32 = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
    let t2: u32 = s0.wrapping_add(maj);
    let next_e: u32 = v[3].wrapping_add(t1);
    let next_a: u32 = t1.wrapping_add(t2);
    v[7] = v[6];
    v[6] = v[5];
    v[5] = v[4];
    v[4] = next_e;
    v[3] = v[2];
    v[2] = v[1];
    v[1] = v[0];
    v[0] = next_a;
}

/// Compresses one 64-byte block using a rolling 16-word schedule scalar fallback.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input message block.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
#[inline(always)]
fn sha256_compress_scalar(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    let mut w: [u32; 16] = [0u32; 16];
    let mut i: usize = 0;
    while i < 16 {
        let j: usize = i * 4;
        w[i] = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        i += 1;
    }
    let mut v: [u32; 8] = *state;
    let mut base: usize = 0;
    while base < 64 {
        if base > 0 {
            let mut k: usize = 0;
            while k < 16 {
                let w15: u32 = w[(k + 1) & 15];
                let w2: u32 = w[(k + 14) & 15];
                let s0: u32 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
                let s1: u32 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
                w[k] = w[k]
                    .wrapping_add(s0)
                    .wrapping_add(w[(k + 9) & 15])
                    .wrapping_add(s1);
                k += 1;
            }
        }
        let mut r: usize = 0;
        while r < 16 {
            let idx: usize = base + r;
            sha256_round_scalar(&mut v, SHA256_K[idx].wrapping_add(w[r]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 1].wrapping_add(w[r + 1]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 2].wrapping_add(w[r + 2]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 3].wrapping_add(w[r + 3]));
            r += 4;
        }
        base += 16;
    }
    let mut s: usize = 0;
    while s < 8 {
        state[s] = state[s].wrapping_add(v[s]);
        s += 1;
    }
}

/// Compresses one 64-byte block into the 8-word SHA-256 state.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input message block.
#[inline(always)]
pub(crate) fn sha256_compress(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed by `target_feature = "sha2"` or Apple Silicon macOS.
        unsafe {
            sha256_compress_aarch64(state, block);
        }
    }
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
    #[cfg(not(debug_assertions))]
    {
        if has_aarch64_sha2() {
            // SAFETY: Runtime feature check confirmed ARMv8 `sha2` support.
            unsafe {
                sha256_compress_aarch64(state, block);
            }
            return;
        }
        sha256_compress_scalar(state, block);
    }
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
    #[cfg(debug_assertions)]
    {
        sha256_compress_scalar(state, block);
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(target_feature = "sha")]
    {
        // SAFETY: Compile-time `sha` target feature implies `sse4.1` support.
        unsafe {
            sha256_compress_x86_sha(state, block);
        }
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "sha"))]
    #[cfg(not(debug_assertions))]
    {
        if has_x86_sha() {
            // SAFETY: Runtime feature detection confirmed `sha` support.
            unsafe {
                sha256_compress_x86_sha(state, block);
            }
            return;
        }
        sha256_compress_scalar(state, block);
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "sha"))]
    #[cfg(debug_assertions)]
    {
        sha256_compress_scalar(state, block);
    }
    #[cfg(not(target_arch = "x86_64"))]
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        sha256_compress_scalar(state, block);
    }
}

/// Compresses multiple contiguous 64-byte blocks into the 8-word SHA-256 state with hoisted hardware state.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[[u8; SHA256_BLOCK_LEN]]` - Non-empty slice of 64-byte input message blocks.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn sha256_compress_blocks(state: &mut [u32; 8], blocks: &[[u8; SHA256_BLOCK_LEN]]) {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed by `target_feature = "sha2"` or Apple Silicon macOS.
        unsafe {
            sha256_compress_blocks_aarch64(state, blocks);
        }
    }
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
    #[cfg(not(debug_assertions))]
    {
        if has_aarch64_sha2() {
            // SAFETY: Runtime feature check confirmed ARMv8 `sha2` support.
            unsafe {
                sha256_compress_blocks_aarch64(state, blocks);
            }
            return;
        }
        for block in blocks {
            sha256_compress_scalar(state, block);
        }
    }
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
    #[cfg(debug_assertions)]
    {
        for block in blocks {
            sha256_compress_scalar(state, block);
        }
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(target_feature = "sha")]
    {
        // SAFETY: Compile-time `sha` target feature implies `sse4.1` support.
        unsafe {
            sha256_compress_blocks_x86_sha(state, blocks);
        }
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "sha"))]
    #[cfg(not(debug_assertions))]
    {
        if has_x86_sha() {
            // SAFETY: Runtime feature detection confirmed `sha` support.
            unsafe {
                sha256_compress_blocks_x86_sha(state, blocks);
            }
            return;
        }
        for block in blocks {
            sha256_compress_scalar(state, block);
        }
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "sha"))]
    #[cfg(debug_assertions)]
    {
        for block in blocks {
            sha256_compress_scalar(state, block);
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        for block in blocks {
            sha256_compress_scalar(state, block);
        }
    }
}

/// Serializes an 8-word SHA-256 state vector into a 32-byte big-endian digest array.
///
/// # Arguments
///
/// - `&[u32; 8]` - Final SHA-256 state vector.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian digest.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline(always)]
pub(crate) fn sha256_state_to_bytes(state: &[u32; 8]) -> [u8; SHA256_DIGEST_LEN] {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: `state` holds 8 `u32` words and NEON is baseline on aarch64.
        unsafe {
            let abcd: uint32x4_t = vld1q_u32(state.as_ptr());
            let efgh: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
            sha256_regs_to_bytes_aarch64(abcd, efgh)
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
        let mut i: usize = 0;
        while i < 8 {
            let b: [u8; 4] = state[i].to_be_bytes();
            let off: usize = i * 4;
            out[off] = b[0];
            out[off + 1] = b[1];
            out[off + 2] = b[2];
            out[off + 3] = b[3];
            i += 1;
        }
        out
    }
}

/// Computes SHA-256 over `data` starting from `state` with `prefix_bytes` already hashed.
///
/// # Arguments
///
/// - `[u32; 8]` - Initial or precomputed SHA-256 state vector.
/// - `u64` - Number of bytes already compressed into `state` (multiple of 64).
/// - `&[u8]` - Input byte slice to absorb and finalize.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte SHA-256 digest.
#[inline]
pub(crate) fn sha256_oneshot_from_state(
    state: [u32; 8],
    prefix_bytes: u64,
    data: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        unsafe { sha256_oneshot_aarch64(state, prefix_bytes, data) }
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(target_feature = "sha")]
    {
        // SAFETY: Compile-time `sha` target feature implies `sse4.1` support.
        unsafe { sha256_oneshot_x86_sha(state, prefix_bytes, data) }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
            return unsafe { sha256_oneshot_aarch64(state, prefix_bytes, data) };
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(not(debug_assertions))]
        if has_x86_sha() {
            // SAFETY: Runtime detection confirmed x86_64 `sha` (and `sse4.1`) support.
            return unsafe { sha256_oneshot_x86_sha(state, prefix_bytes, data) };
        }
        let mut running: [u32; 8] = state;
        let total_bytes: u64 = prefix_bytes.wrapping_add(data.len() as u64);
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            data.as_chunks::<SHA256_BLOCK_LEN>();
        for block in chunks {
            sha256_compress(&mut running, block);
        }
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        buf[..rem.len()].copy_from_slice(rem);
        buf[rem.len()] = 0x80;
        if rem.len() >= 56 {
            sha256_compress(&mut running, &buf);
            buf = [0u8; SHA256_BLOCK_LEN];
        }
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        sha256_compress(&mut running, &buf);
        sha256_state_to_bytes(&running)
    }
}
