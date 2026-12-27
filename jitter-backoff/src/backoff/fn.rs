use super::*;

/// Advances one 4-lane ARM64 NEON `xoshiro128++` generator bank and returns 4 uniform `u32` samples.
///
/// # Arguments
///
/// - `&mut uint32x4_t` - State vector 0.
/// - `&mut uint32x4_t` - State vector 1.
/// - `&mut uint32x4_t` - State vector 2.
/// - `&mut uint32x4_t` - State vector 3.
///
/// # Returns
///
/// - `uint32x4_t` - Four uniform 32-bit pseudo-random values.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn xoshiro128pp_step_neon(
    s0: &mut uint32x4_t,
    s1: &mut uint32x4_t,
    s2: &mut uint32x4_t,
    s3: &mut uint32x4_t,
) -> uint32x4_t {
    unsafe {
        let sum: uint32x4_t = vaddq_u32(*s0, *s3);
        let rot7: uint32x4_t = vsriq_n_u32::<25>(vshlq_n_u32::<7>(sum), sum);
        let out: uint32x4_t = vaddq_u32(rot7, *s0);
        let t: uint32x4_t = vshlq_n_u32::<9>(*s1);
        *s2 = veorq_u32(*s2, *s0);
        *s3 = veorq_u32(*s3, *s1);
        *s1 = veorq_u32(*s1, *s2);
        *s0 = veorq_u32(*s0, *s3);
        *s2 = veorq_u32(*s2, t);
        *s3 = vsriq_n_u32::<21>(vshlq_n_u32::<11>(*s3), *s3);
        out
    }
}

/// Fills `count` jittered delays in `half..(half + span)` on ARM64 NEON via dual 4-lane `xoshiro128++` and 32x32->64 Lemire multiply-high.
///
/// # Arguments
///
/// - `*mut u64` - Destination buffer with capacity `>= count`.
/// - `usize` - Number of samples to generate (`>= 1`).
/// - `u64` - Caller PRNG seed.
/// - `u64` - Additive base offset (`0` for `Full`, `base_ms >> 1` for `Equal`).
/// - `u32` - Exclusive range span (`<= u32::MAX`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn fill_jitter_neon_u32(
    dst: *mut u64,
    count: usize,
    seed: u64,
    half: u64,
    span: u32,
) {
    unsafe {
        let lo_v: uint32x4_t = vdupq_n_u32(seed as u32);
        let hi_v: uint32x4_t = vdupq_n_u32((seed >> 32) as u32);
        let one_v: uint32x4_t = vdupq_n_u32(1);
        let off_a: uint32x4_t = vld1q_u32(NEON_SEED_OFF_A.as_ptr());
        let salt_a: uint32x4_t = vld1q_u32(NEON_SEED_SALT_A.as_ptr());
        let a_base: uint32x4_t = vaddq_u32(lo_v, off_a);
        let a_hi: uint32x4_t = veorq_u32(hi_v, salt_a);
        let mut a0: uint32x4_t = vorrq_u32(a_base, one_v);
        let mut a1: uint32x4_t = a_hi;
        let mut a2: uint32x4_t = veorq_u32(a_base, vshrq_n_u32::<13>(a_hi));
        let mut a3: uint32x4_t = vaddq_u32(a_hi, vshlq_n_u32::<7>(a_base));
        let _: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
        let vspan_q: uint32x4_t = vdupq_n_u32(span);
        let vspan_lo: uint32x2_t = vget_low_u32(vspan_q);
        let vhalf: uint64x2_t = vdupq_n_u64(half);
        let mut idx: usize = 0;
        if count >= 8 {
            let off_b: uint32x4_t = vld1q_u32(NEON_SEED_OFF_B.as_ptr());
            let salt_b: uint32x4_t = vld1q_u32(NEON_SEED_SALT_B.as_ptr());
            let b_base: uint32x4_t = vaddq_u32(lo_v, off_b);
            let b_hi: uint32x4_t = veorq_u32(hi_v, salt_b);
            let mut b0: uint32x4_t = vorrq_u32(b_base, one_v);
            let mut b1: uint32x4_t = b_hi;
            let mut b2: uint32x4_t = veorq_u32(b_base, vshrq_n_u32::<13>(b_hi));
            let mut b3: uint32x4_t = vaddq_u32(b_hi, vshlq_n_u32::<7>(b_base));
            let _: uint32x4_t = xoshiro128pp_step_neon(&mut b0, &mut b1, &mut b2, &mut b3);
            while idx + 7 < count {
                let ra: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
                let rb: uint32x4_t = xoshiro128pp_step_neon(&mut b0, &mut b1, &mut b2, &mut b3);
                let oa0: uint64x2_t = vaddq_u64(
                    vhalf,
                    vshrq_n_u64::<32>(vmull_u32(vget_low_u32(ra), vspan_lo)),
                );
                let oa1: uint64x2_t =
                    vaddq_u64(vhalf, vshrq_n_u64::<32>(vmull_high_u32(ra, vspan_q)));
                let ob0: uint64x2_t = vaddq_u64(
                    vhalf,
                    vshrq_n_u64::<32>(vmull_u32(vget_low_u32(rb), vspan_lo)),
                );
                let ob1: uint64x2_t =
                    vaddq_u64(vhalf, vshrq_n_u64::<32>(vmull_high_u32(rb, vspan_q)));
                vst1q_u64(dst.add(idx), oa0);
                vst1q_u64(dst.add(idx + 2), oa1);
                vst1q_u64(dst.add(idx + 4), ob0);
                vst1q_u64(dst.add(idx + 6), ob1);
                idx += 8;
            }
        }
        while idx + 3 < count {
            let ra: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
            let oa0: uint64x2_t = vaddq_u64(
                vhalf,
                vshrq_n_u64::<32>(vmull_u32(vget_low_u32(ra), vspan_lo)),
            );
            let oa1: uint64x2_t = vaddq_u64(vhalf, vshrq_n_u64::<32>(vmull_high_u32(ra, vspan_q)));
            vst1q_u64(dst.add(idx), oa0);
            vst1q_u64(dst.add(idx + 2), oa1);
            idx += 4;
        }
        if idx < count {
            let mut tail: [u64; 4] = [0u64; 4];
            let ra: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
            let oa0: uint64x2_t = vaddq_u64(
                vhalf,
                vshrq_n_u64::<32>(vmull_u32(vget_low_u32(ra), vspan_lo)),
            );
            let oa1: uint64x2_t = vaddq_u64(vhalf, vshrq_n_u64::<32>(vmull_high_u32(ra, vspan_q)));
            vst1q_u64(tail.as_mut_ptr(), oa0);
            vst1q_u64(tail.as_mut_ptr().add(2), oa1);
            let mut k: usize = 0;
            while idx < count {
                dst.add(idx).write(*tail.get_unchecked(k));
                idx += 1;
                k += 1;
            }
        }
    }
}

/// Returns `true` when the active x86_64 CPU supports AVX2 instructions at runtime.
///
/// # Returns
///
/// - `bool` - Whether AVX2 jitter batch kernels may execute on this host.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn has_avx2() -> bool {
    is_x86_feature_detected!("avx2")
}

/// Fills `count` jittered delays in `half..(half + span)` on x86_64 AVX2 via 8-lane `xoshiro128++` and `_mm256_mul_epu32`.
///
/// # Arguments
///
/// - `*mut u64` - Destination buffer with capacity `>= count`.
/// - `usize` - Number of samples to generate (`>= 1`).
/// - `u64` - Caller PRNG seed.
/// - `u64` - Additive base offset (`0` for `Full`, `base_ms >> 1` for `Equal`).
/// - `u32` - Exclusive range span (`<= u32::MAX`).
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
pub(crate) unsafe fn fill_jitter_avx2_u32(
    dst: *mut u64,
    count: usize,
    seed: u64,
    half: u64,
    span: u32,
) {
    let lo_v: __m256i = _mm256_set1_epi32(seed as i32);
    let hi_v: __m256i = _mm256_set1_epi32((seed >> 32) as i32);
    let off_v: __m256i = _mm256_set_epi32(
        0xf1bb_cdc8u32 as i32,
        0x5384_540fu32 as i32,
        0xb54c_da56u32 as i32,
        0x1715_609du32 as i32,
        0x78dd_e6e4u32 as i32,
        0xdaa6_6d2bu32 as i32,
        0x3c6e_f372u32 as i32,
        0x9e37_79b9u32 as i32,
    );
    let salt_v: __m256i = _mm256_set_epi32(
        0xa0b4_28dbu32 as i32,
        0xe703_7ed1u32 as i32,
        0x07bb_0142u32 as i32,
        0x6c62_272eu32 as i32,
        0x2722_0a95u32 as i32,
        0x517c_c1b7u32 as i32,
        0x94d0_49bbu32 as i32,
        0xbf58_476du32 as i32,
    );
    let lane_mix: __m256i = _mm256_add_epi32(lo_v, off_v);
    let lane_hi: __m256i = _mm256_xor_si256(hi_v, salt_v);
    let mut s0: __m256i = _mm256_or_si256(lane_mix, _mm256_set1_epi32(1));
    let mut s1: __m256i = lane_hi;
    let mut s2: __m256i = _mm256_xor_si256(lane_mix, _mm256_srli_epi32::<13>(lane_hi));
    let mut s3: __m256i = _mm256_add_epi32(lane_hi, _mm256_slli_epi32::<7>(lane_mix));
    let warm_t: __m256i = _mm256_slli_epi32::<9>(s1);
    s2 = _mm256_xor_si256(s2, s0);
    s3 = _mm256_xor_si256(s3, s1);
    s1 = _mm256_xor_si256(s1, s2);
    s0 = _mm256_xor_si256(s0, s3);
    s2 = _mm256_xor_si256(s2, warm_t);
    s3 = _mm256_or_si256(_mm256_slli_epi32::<11>(s3), _mm256_srli_epi32::<21>(s3));
    let vspan: __m256i = _mm256_set1_epi64x(u64::from(span) as i64);
    let vhalf: __m256i = _mm256_set1_epi64x(half as i64);
    let mut idx: usize = 0;
    while idx + 7 < count {
        let sum: __m256i = _mm256_add_epi32(s0, s3);
        let rot7: __m256i =
            _mm256_or_si256(_mm256_slli_epi32::<7>(sum), _mm256_srli_epi32::<25>(sum));
        let r: __m256i = _mm256_add_epi32(rot7, s0);
        let t: __m256i = _mm256_slli_epi32::<9>(s1);
        s2 = _mm256_xor_si256(s2, s0);
        s3 = _mm256_xor_si256(s3, s1);
        s1 = _mm256_xor_si256(s1, s2);
        s0 = _mm256_xor_si256(s0, s3);
        s2 = _mm256_xor_si256(s2, t);
        s3 = _mm256_or_si256(_mm256_slli_epi32::<11>(s3), _mm256_srli_epi32::<21>(s3));
        let r_odd: __m256i = _mm256_srli_epi64::<32>(r);
        let out_even: __m256i =
            _mm256_add_epi64(vhalf, _mm256_srli_epi64::<32>(_mm256_mul_epu32(r, vspan)));
        let out_odd: __m256i = _mm256_add_epi64(
            vhalf,
            _mm256_srli_epi64::<32>(_mm256_mul_epu32(r_odd, vspan)),
        );
        unsafe {
            _mm256_storeu_si256(dst.add(idx).cast::<__m256i>(), out_even);
            _mm256_storeu_si256(dst.add(idx + 4).cast::<__m256i>(), out_odd);
        }
        idx += 8;
    }
    if idx < count {
        let mut tail: [u64; 8] = [0u64; 8];
        let sum: __m256i = _mm256_add_epi32(s0, s3);
        let rot7: __m256i =
            _mm256_or_si256(_mm256_slli_epi32::<7>(sum), _mm256_srli_epi32::<25>(sum));
        let r: __m256i = _mm256_add_epi32(rot7, s0);
        let r_odd: __m256i = _mm256_srli_epi64::<32>(r);
        let out_even: __m256i =
            _mm256_add_epi64(vhalf, _mm256_srli_epi64::<32>(_mm256_mul_epu32(r, vspan)));
        let out_odd: __m256i = _mm256_add_epi64(
            vhalf,
            _mm256_srli_epi64::<32>(_mm256_mul_epu32(r_odd, vspan)),
        );
        unsafe {
            _mm256_storeu_si256(tail.as_mut_ptr().cast::<__m256i>(), out_even);
            _mm256_storeu_si256(tail.as_mut_ptr().add(4).cast::<__m256i>(), out_odd);
            let mut k: usize = 0;
            while idx < count {
                dst.add(idx).write(*tail.get_unchecked(k));
                idx += 1;
                k += 1;
            }
        }
    }
}

/// Mixes a 64-bit Weyl counter state into uniform pseudo-random entropy using a single 64-bit multiply.
///
/// # Arguments
///
/// - `u64` - Weyl counter word.
///
/// # Returns
///
/// - `u64` - Mixed pseudo-random 64-bit word.
#[inline(always)]
pub(crate) fn splitmix_rand(s: u64) -> u64 {
    let mixed: u64 = (s ^ (s >> 30)).wrapping_mul(JITTER_MIX_M1);
    mixed ^ (mixed >> 29)
}

/// Computes a pseudo-random integer uniformly in `0..=max_inclusive`.
///
/// # Arguments
///
/// - `u64` - Random entropy word.
/// - `u64` - Inclusive upper bound.
///
/// # Returns
///
/// - `u64` - Random value in `0..=max_inclusive`.
#[inline(always)]
pub(crate) fn rand_inclusive(entropy: u64, max_inclusive: u64) -> u64 {
    if max_inclusive == u64::MAX {
        return entropy;
    }
    (((entropy as u128).wrapping_mul((max_inclusive + 1) as u128)) >> 64) as u64
}

/// Advances a backoff delay by one step for general `multiplier_tenths` without 128-bit division on the common path.
///
/// # Arguments
///
/// - `u64` - Current delay in milliseconds.
/// - `u64` - Multiplier expressed in tenths (`>= 10`).
/// - `u64` - Upper delay cap in milliseconds.
///
/// # Returns
///
/// - `u64` - Next delay in milliseconds clamped to `cap`.
#[inline(always)]
pub(crate) fn advance_delay_general_ms(cur: u64, mult: u64, cap: u64) -> u64 {
    let next: u64 = match cur.checked_mul(mult) {
        Some(prod) => prod / 10,
        None => ((u128::from(cur) * u128::from(mult)) / 10).min(u128::from(cap)) as u64,
    };
    next.min(cap)
}

/// Advances a backoff delay by one exponential step for any `multiplier_tenths` clamped to `cap`.
///
/// # Arguments
///
/// - `u64` - Current delay in milliseconds.
/// - `u32` - Multiplier expressed in tenths (`>= 10`).
/// - `u64` - Upper delay cap in milliseconds.
///
/// # Returns
///
/// - `u64` - Next delay in milliseconds clamped to `cap`.
#[inline(always)]
pub(crate) fn advance_delay_ms(cur: u64, multiplier_tenths: u32, cap: u64) -> u64 {
    if multiplier_tenths == 20 {
        return cur.saturating_add(cur).min(cap);
    }
    if multiplier_tenths == 15 {
        return cur.saturating_add(cur >> 1).min(cap);
    }
    if multiplier_tenths == 10 {
        return cur;
    }
    advance_delay_general_ms(cur, u64::from(multiplier_tenths), cap)
}

/// Checks whether adding `chosen_ms` to elapsed time since `start` reaches or exceeds `total_timeout_ms`.
///
/// # Arguments
///
/// - `Instant` - Operation start instant.
/// - `u64` - Proposed sleep delay in milliseconds.
/// - `u64` - Total deadline budget in milliseconds.
///
/// # Returns
///
/// - `bool` - `true` when the deadline would be exceeded.
#[cold]
#[inline(never)]
pub(crate) fn exceeds_timeout(start: Instant, chosen_ms: u64, total_timeout_ms: u64) -> bool {
    let elapsed_ms: u64 = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    elapsed_ms.saturating_add(chosen_ms) >= total_timeout_ms
}
