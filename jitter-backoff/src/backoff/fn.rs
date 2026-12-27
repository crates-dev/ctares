use super::*;

/// Folds a 64-bit caller seed into a well-mixed 32-bit base state for ARM64 NEON Weyl-Murmur3 banks.
///
/// # Arguments
///
/// - `u64` - Caller 64-bit PRNG seed.
///
/// # Returns
///
/// - `u32` - Mixed 32-bit seed word incorporating both 32-bit halves of `seed`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn mix_seed_u32(seed: u64) -> u32 {
    let lo: u32 = seed as u32;
    let hi: u32 = (seed >> 32) as u32;
    lo ^ hi.wrapping_mul(SIMD_WEYL_STEP_U32)
}

/// Mixes a 4-lane ARM64 NEON Weyl counter into uniform `u32` samples via Murmur3 fmix32 multiply.
///
/// # Arguments
///
/// - `uint32x4_t` - Four lane Weyl counter states.
/// - `uint32x4_t` - Broadcast `SIMD_MIX_MUL_U32` avalanche constant.
///
/// # Returns
///
/// - `uint32x4_t` - Four uniform 32-bit pseudo-random values.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn weyl_mix_neon(w: uint32x4_t, mul: uint32x4_t) -> uint32x4_t {
    unsafe {
        let x: uint32x4_t = veorq_u32(w, vshrq_n_u32::<16>(w));
        let m: uint32x4_t = vmulq_u32(x, mul);
        veorq_u32(m, vshrq_n_u32::<13>(m))
    }
}

/// Scales 4 uniform `u32` lanes into `u64` delays in `half..(half + span)` and stores them to `dst`.
///
/// # Arguments
///
/// - `*mut u64` - Destination buffer for 4 `u64` delays.
/// - `uint32x4_t` - Four uniform 32-bit pseudo-random values.
/// - `uint32x2_t` - Low 2-lane broadcast `span`.
/// - `uint32x4_t` - 4-lane broadcast `span`.
/// - `uint64x2_t` - Broadcast additive `half` offset (elided when `ADD_HALF == false`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn store_scaled_neon<const ADD_HALF: bool>(
    dst: *mut u64,
    r: uint32x4_t,
    vspan_lo: uint32x2_t,
    vspan_q: uint32x4_t,
    vhalf: uint64x2_t,
) {
    unsafe {
        let lo_prod: uint64x2_t = vmull_u32(vget_low_u32(r), vspan_lo);
        let hi_prod: uint64x2_t = vmull_high_u32(r, vspan_q);
        let o0: uint64x2_t = if ADD_HALF {
            vsraq_n_u64::<32>(vhalf, lo_prod)
        } else {
            vshrq_n_u64::<32>(lo_prod)
        };
        let o1: uint64x2_t = if ADD_HALF {
            vsraq_n_u64::<32>(vhalf, hi_prod)
        } else {
            vshrq_n_u64::<32>(hi_prod)
        };
        vst1q_u64(dst, o0);
        vst1q_u64(dst.add(2), o1);
    }
}

/// Fills `count` jittered delays in `half..(half + span)` on ARM64 NEON via 4-bank 16-lane Weyl-Murmur3.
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
pub(crate) unsafe fn fill_jitter_neon_u32<const ADD_HALF: bool>(
    dst: *mut u64,
    count: usize,
    seed: u64,
    half: u64,
    span: u32,
) {
    unsafe {
        let base_v: uint32x4_t = vdupq_n_u32(mix_seed_u32(seed));
        let mul_v: uint32x4_t = vdupq_n_u32(SIMD_MIX_MUL_U32);
        let vspan_q: uint32x4_t = vdupq_n_u32(span);
        let vspan_lo: uint32x2_t = vget_low_u32(vspan_q);
        let vhalf: uint64x2_t = vdupq_n_u64(half);
        let mut wa: uint32x4_t = vaddq_u32(base_v, vld1q_u32(NEON_SEED_OFF_A.as_ptr()));
        let mut idx: usize = 0;
        if count >= 16 {
            let mut wb: uint32x4_t = vaddq_u32(base_v, vld1q_u32(NEON_SEED_OFF_B.as_ptr()));
            let mut wc: uint32x4_t = vaddq_u32(base_v, vld1q_u32(NEON_SEED_OFF_C.as_ptr()));
            let mut wd: uint32x4_t = vaddq_u32(base_v, vld1q_u32(NEON_SEED_OFF_D.as_ptr()));
            let step16: uint32x4_t = vdupq_n_u32(SIMD_WEYL_STEP_U32.wrapping_mul(16));
            while idx + 15 < count {
                let ra: uint32x4_t = weyl_mix_neon(wa, mul_v);
                let rb: uint32x4_t = weyl_mix_neon(wb, mul_v);
                let rc: uint32x4_t = weyl_mix_neon(wc, mul_v);
                let rd: uint32x4_t = weyl_mix_neon(wd, mul_v);
                wa = vaddq_u32(wa, step16);
                wb = vaddq_u32(wb, step16);
                wc = vaddq_u32(wc, step16);
                wd = vaddq_u32(wd, step16);
                store_scaled_neon::<ADD_HALF>(dst.add(idx), ra, vspan_lo, vspan_q, vhalf);
                store_scaled_neon::<ADD_HALF>(dst.add(idx + 4), rb, vspan_lo, vspan_q, vhalf);
                store_scaled_neon::<ADD_HALF>(dst.add(idx + 8), rc, vspan_lo, vspan_q, vhalf);
                store_scaled_neon::<ADD_HALF>(dst.add(idx + 12), rd, vspan_lo, vspan_q, vhalf);
                idx += 16;
            }
        }
        let step4: uint32x4_t = vdupq_n_u32(SIMD_WEYL_STEP_U32.wrapping_mul(4));
        while idx + 3 < count {
            let ra: uint32x4_t = weyl_mix_neon(wa, mul_v);
            wa = vaddq_u32(wa, step4);
            store_scaled_neon::<ADD_HALF>(dst.add(idx), ra, vspan_lo, vspan_q, vhalf);
            idx += 4;
        }
        if idx < count {
            let mut tail: [u64; 4] = [0u64; 4];
            let ra: uint32x4_t = weyl_mix_neon(wa, mul_v);
            store_scaled_neon::<ADD_HALF>(tail.as_mut_ptr(), ra, vspan_lo, vspan_q, vhalf);
            let mut k: usize = 0;
            while idx < count {
                dst.add(idx).write(*tail.get_unchecked(k));
                idx += 1;
                k += 1;
            }
        }
    }
}

/// Fills `count` decorrelated jitter delays on ARM64 NEON using 4-lane Weyl-Murmur3 entropy and compressed FMA recurrence.
///
/// # Arguments
///
/// - `*mut u64` - Destination buffer with capacity `>= count`.
/// - `usize` - Number of samples to generate (`>= 1`).
/// - `u64` - Caller PRNG seed.
/// - `u64` - Lower delay bound (`initial_delay_ms <= cap`).
/// - `u64` - Upper delay cap (`cap <= DECORR_FAST_MAX_CAP`).
/// - `u64` - Initial previous delay (`base_ms`, clamped to `<= cap`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn fill_decorrelated_neon_u32(
    dst: *mut u64,
    count: usize,
    seed: u64,
    lo: u64,
    cap: u64,
    mut prev: u64,
) {
    unsafe {
        let base_v: uint32x4_t = vdupq_n_u32(mix_seed_u32(seed));
        let mul_v: uint32x4_t = vdupq_n_u32(SIMD_MIX_MUL_U32);
        let step4: uint32x4_t = vdupq_n_u32(SIMD_WEYL_STEP_U32.wrapping_mul(4));
        let mut wa: uint32x4_t = vaddq_u32(base_v, vld1q_u32(NEON_SEED_OFF_A.as_ptr()));
        let lo_m1: u64 = lo.wrapping_sub(1);
        let lo_q32: u64 = lo << 32;
        let cap_q32: u64 = cap << 32;
        let mut idx: usize = 0;
        if count >= 4 {
            let mut r_cur: uint32x4_t = weyl_mix_neon(wa, mul_v);
            wa = vaddq_u32(wa, step4);
            while idx + 7 < count {
                let r_next: uint32x4_t = weyl_mix_neon(wa, mul_v);
                wa = vaddq_u32(wa, step4);
                let r_lo: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u32(r_cur));
                let r_hi: u64 = vgetq_lane_u64::<1>(vreinterpretq_u64_u32(r_cur));
                let r0: u64 = r_lo & 0xffff_ffff;
                let r1: u64 = r_lo >> 32;
                let r2: u64 = r_hi & 0xffff_ffff;
                let r3: u64 = r_hi >> 32;
                let k0: u64 = r0 + (r0 << 1);
                let k1: u64 = r1 + (r1 << 1);
                let k2: u64 = r2 + (r2 << 1);
                let k3: u64 = r3 + (r3 << 1);
                let b0: u64 = lo_q32.wrapping_sub(r0.wrapping_mul(lo_m1));
                let b1: u64 = lo_q32.wrapping_sub(r1.wrapping_mul(lo_m1));
                let b2: u64 = lo_q32.wrapping_sub(r2.wrapping_mul(lo_m1));
                let b3: u64 = lo_q32.wrapping_sub(r3.wrapping_mul(lo_m1));
                let t0: u64 = k0.wrapping_mul(prev).wrapping_add(b0);
                let v0: u64 = t0 >> 32;
                prev = if t0 < cap_q32 { v0 } else { cap };
                dst.add(idx).write(prev);
                let t1: u64 = k1.wrapping_mul(prev).wrapping_add(b1);
                let v1: u64 = t1 >> 32;
                prev = if t1 < cap_q32 { v1 } else { cap };
                dst.add(idx + 1).write(prev);
                let t2: u64 = k2.wrapping_mul(prev).wrapping_add(b2);
                let v2: u64 = t2 >> 32;
                prev = if t2 < cap_q32 { v2 } else { cap };
                dst.add(idx + 2).write(prev);
                let t3: u64 = k3.wrapping_mul(prev).wrapping_add(b3);
                let v3: u64 = t3 >> 32;
                prev = if t3 < cap_q32 { v3 } else { cap };
                dst.add(idx + 3).write(prev);
                r_cur = r_next;
                idx += 4;
            }
            let r_lo: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u32(r_cur));
            let r_hi: u64 = vgetq_lane_u64::<1>(vreinterpretq_u64_u32(r_cur));
            let r0: u64 = r_lo & 0xffff_ffff;
            let r1: u64 = r_lo >> 32;
            let r2: u64 = r_hi & 0xffff_ffff;
            let r3: u64 = r_hi >> 32;
            let k0: u64 = r0 + (r0 << 1);
            let k1: u64 = r1 + (r1 << 1);
            let k2: u64 = r2 + (r2 << 1);
            let k3: u64 = r3 + (r3 << 1);
            let b0: u64 = lo_q32.wrapping_sub(r0.wrapping_mul(lo_m1));
            let b1: u64 = lo_q32.wrapping_sub(r1.wrapping_mul(lo_m1));
            let b2: u64 = lo_q32.wrapping_sub(r2.wrapping_mul(lo_m1));
            let b3: u64 = lo_q32.wrapping_sub(r3.wrapping_mul(lo_m1));
            let t0: u64 = k0.wrapping_mul(prev).wrapping_add(b0);
            let v0: u64 = t0 >> 32;
            prev = if t0 < cap_q32 { v0 } else { cap };
            dst.add(idx).write(prev);
            let t1: u64 = k1.wrapping_mul(prev).wrapping_add(b1);
            let v1: u64 = t1 >> 32;
            prev = if t1 < cap_q32 { v1 } else { cap };
            dst.add(idx + 1).write(prev);
            let t2: u64 = k2.wrapping_mul(prev).wrapping_add(b2);
            let v2: u64 = t2 >> 32;
            prev = if t2 < cap_q32 { v2 } else { cap };
            dst.add(idx + 2).write(prev);
            let t3: u64 = k3.wrapping_mul(prev).wrapping_add(b3);
            let v3: u64 = t3 >> 32;
            prev = if t3 < cap_q32 { v3 } else { cap };
            dst.add(idx + 3).write(prev);
            idx += 4;
        }
        if idx < count {
            let r: uint32x4_t = weyl_mix_neon(wa, mul_v);
            let r_lo: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u32(r));
            let r_hi: u64 = vgetq_lane_u64::<1>(vreinterpretq_u64_u32(r));
            let lanes: [u32; 4] = [
                r_lo as u32,
                (r_lo >> 32) as u32,
                r_hi as u32,
                (r_hi >> 32) as u32,
            ];
            let mut k: usize = 0;
            while idx < count {
                let rv: u64 = u64::from(*lanes.get_unchecked(k));
                let kv: u64 = rv + (rv << 1);
                let bv: u64 = lo_q32.wrapping_sub(rv.wrapping_mul(lo_m1));
                let tv: u64 = kv.wrapping_mul(prev).wrapping_add(bv);
                let vv: u64 = tv >> 32;
                prev = if tv < cap_q32 { vv } else { cap };
                dst.add(idx).write(prev);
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

/// Fills `count` jittered delays in `half..(half + span)` on x86_64 AVX2 via 8-lane Weyl-Murmur3 and `_mm256_mul_epu32`.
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
pub(crate) unsafe fn fill_jitter_avx2_u32<const ADD_HALF: bool>(
    dst: *mut u64,
    count: usize,
    seed: u64,
    half: u64,
    span: u32,
) {
    let seed32: u32 = (seed as u32) ^ ((seed >> 32) as u32).wrapping_mul(SIMD_WEYL_STEP_U32);
    let base_v: __m256i = _mm256_set1_epi32(seed32 as i32);
    let mul_v: __m256i = _mm256_set1_epi32(SIMD_MIX_MUL_U32 as i32);
    let step8: __m256i = _mm256_set1_epi32(SIMD_WEYL_STEP_U32.wrapping_mul(8) as i32);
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
    let mut w: __m256i = _mm256_add_epi32(base_v, off_v);
    let vspan: __m256i = _mm256_set1_epi64x(u64::from(span) as i64);
    let vhalf: __m256i = _mm256_set1_epi64x(half as i64);
    let mut idx: usize = 0;
    while idx + 7 < count {
        let x: __m256i = _mm256_xor_si256(w, _mm256_srli_epi32::<16>(w));
        let m: __m256i = _mm256_mullo_epi32(x, mul_v);
        let r: __m256i = _mm256_xor_si256(m, _mm256_srli_epi32::<13>(m));
        w = _mm256_add_epi32(w, step8);
        let r_odd: __m256i = _mm256_srli_epi64::<32>(r);
        let ev_scaled: __m256i = _mm256_srli_epi64::<32>(_mm256_mul_epu32(r, vspan));
        let od_scaled: __m256i = _mm256_srli_epi64::<32>(_mm256_mul_epu32(r_odd, vspan));
        let out_even: __m256i = if ADD_HALF {
            _mm256_add_epi64(vhalf, ev_scaled)
        } else {
            ev_scaled
        };
        let out_odd: __m256i = if ADD_HALF {
            _mm256_add_epi64(vhalf, od_scaled)
        } else {
            od_scaled
        };
        unsafe {
            _mm256_storeu_si256(dst.add(idx).cast::<__m256i>(), out_even);
            _mm256_storeu_si256(dst.add(idx + 4).cast::<__m256i>(), out_odd);
        }
        idx += 8;
    }
    if idx < count {
        let mut tail: [u64; 8] = [0u64; 8];
        let x: __m256i = _mm256_xor_si256(w, _mm256_srli_epi32::<16>(w));
        let m: __m256i = _mm256_mullo_epi32(x, mul_v);
        let r: __m256i = _mm256_xor_si256(m, _mm256_srli_epi32::<13>(m));
        let r_odd: __m256i = _mm256_srli_epi64::<32>(r);
        let ev_scaled: __m256i = _mm256_srli_epi64::<32>(_mm256_mul_epu32(r, vspan));
        let od_scaled: __m256i = _mm256_srli_epi64::<32>(_mm256_mul_epu32(r_odd, vspan));
        let out_even: __m256i = if ADD_HALF {
            _mm256_add_epi64(vhalf, ev_scaled)
        } else {
            ev_scaled
        };
        let out_odd: __m256i = if ADD_HALF {
            _mm256_add_epi64(vhalf, od_scaled)
        } else {
            od_scaled
        };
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

/// Fills `count` decorrelated jitter delays on x86_64 AVX2 using 8-lane Weyl-Murmur3 entropy.
///
/// # Arguments
///
/// - `*mut u64` - Destination buffer with capacity `>= count`.
/// - `usize` - Number of samples to generate (`>= 1`).
/// - `u64` - Caller PRNG seed.
/// - `u64` - Lower delay bound (`initial_delay_ms <= cap`).
/// - `u64` - Upper delay cap (`cap <= DECORR_FAST_MAX_CAP`).
/// - `u64` - Initial previous delay (`base_ms <= cap`).
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
pub(crate) unsafe fn fill_decorrelated_avx2_u32(
    dst: *mut u64,
    count: usize,
    seed: u64,
    lo: u64,
    cap: u64,
    mut prev: u64,
) {
    let seed32: u32 = (seed as u32) ^ ((seed >> 32) as u32).wrapping_mul(SIMD_WEYL_STEP_U32);
    let base_v: __m256i = _mm256_set1_epi32(seed32 as i32);
    let mul_v: __m256i = _mm256_set1_epi32(SIMD_MIX_MUL_U32 as i32);
    let step8: __m256i = _mm256_set1_epi32(SIMD_WEYL_STEP_U32.wrapping_mul(8) as i32);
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
    let mut w: __m256i = _mm256_add_epi32(base_v, off_v);
    let lo_m1: u64 = lo.wrapping_sub(1);
    let lo_q32: u64 = lo << 32;
    let cap_q32: u64 = cap << 32;
    let mut buf: [u32; 8] = [0u32; 8];
    let mut idx: usize = 0;
    while idx < count {
        let x: __m256i = _mm256_xor_si256(w, _mm256_srli_epi32::<16>(w));
        let m: __m256i = _mm256_mullo_epi32(x, mul_v);
        let r: __m256i = _mm256_xor_si256(m, _mm256_srli_epi32::<13>(m));
        w = _mm256_add_epi32(w, step8);
        unsafe {
            _mm256_storeu_si256(buf.as_mut_ptr().cast::<__m256i>(), r);
        }
        let take: usize = (count - idx).min(8);
        let mut k: usize = 0;
        while k < take {
            let rv: u64 = u64::from(unsafe { *buf.get_unchecked(k) });
            let kv: u64 = rv + (rv << 1);
            let bv: u64 = lo_q32.wrapping_sub(rv.wrapping_mul(lo_m1));
            let tv: u64 = kv.wrapping_mul(prev).wrapping_add(bv);
            prev = if tv < cap_q32 { tv >> 32 } else { cap };
            unsafe {
                dst.add(idx + k).write(prev);
            }
            k += 1;
        }
        idx += take;
    }
}

/// Computes NEON `(secs_u32x4, nanos_u32x4)` vectors for four millisecond delays (`<= i32::MAX`) via `vqdmulhq_s32`.
///
/// # Arguments
///
/// - `(u64, u64, u64, u64)` - Four millisecond delays each in `0..=i32::MAX`.
/// - `(int32x4_t, uint32x4_t, uint32x4_t)` - Broadcast `(NEON_DIV_1000_MAGIC, 1000, 1_000_000)` vectors.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Pair of 4-lane `(seconds, subsec_nanos)` NEON vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn compute_durations_ms_quad_neon(
    ms: (u64, u64, u64, u64),
    consts: (int32x4_t, uint32x4_t, uint32x4_t),
) -> (uint32x4_t, uint32x4_t) {
    let (m0, m1, m2, m3): (u64, u64, u64, u64) = ms;
    let (m1000_v, v1000_v, v1m_v): (int32x4_t, uint32x4_t, uint32x4_t) = consts;
    unsafe {
        let ms_v: uint32x4_t = vreinterpretq_u32_u64(vcombine_u64(
            vcreate_u64(m0 | (m1 << 32)),
            vcreate_u64(m2 | (m3 << 32)),
        ));
        let secs_v: uint32x4_t = vshrq_n_u32::<9>(vreinterpretq_u32_s32(vqdmulhq_s32(
            vreinterpretq_s32_u32(ms_v),
            m1000_v,
        )));
        let rem_v: uint32x4_t = vmlsq_u32(ms_v, secs_v, v1000_v);
        let nanos_v: uint32x4_t = vmulq_u32(rem_v, v1m_v);
        (secs_v, nanos_v)
    }
}

/// Writes four `Duration`s constructed from precomputed NEON `(secs_v, nanos_v)` vectors into `dst`.
///
/// # Arguments
///
/// - `*mut Duration` - Destination buffer for 4 `Duration` values.
/// - `uint32x4_t` - Four whole-second lanes.
/// - `uint32x4_t` - Four sub-second nanosecond lanes guaranteed `< 1_000_000_000`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn write_durations_quad_neon(
    dst: *mut Duration,
    secs_v: uint32x4_t,
    nanos_v: uint32x4_t,
) {
    unsafe {
        let secs_lo: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u32(secs_v));
        let secs_hi: u64 = vgetq_lane_u64::<1>(vreinterpretq_u64_u32(secs_v));
        let nanos_lo: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u32(nanos_v));
        let nanos_hi: u64 = vgetq_lane_u64::<1>(vreinterpretq_u64_u32(nanos_v));
        let n0: u32 = nanos_lo as u32;
        let n1: u32 = (nanos_lo >> 32) as u32;
        let n2: u32 = nanos_hi as u32;
        let n3: u32 = (nanos_hi >> 32) as u32;
        assert_unchecked(n0 < NANOS_PER_SEC_U32);
        assert_unchecked(n1 < NANOS_PER_SEC_U32);
        assert_unchecked(n2 < NANOS_PER_SEC_U32);
        assert_unchecked(n3 < NANOS_PER_SEC_U32);
        dst.write(Duration::new(secs_lo & 0xffff_ffff, n0));
        dst.add(1).write(Duration::new(secs_lo >> 32, n1));
        dst.add(2).write(Duration::new(secs_hi & 0xffff_ffff, n2));
        dst.add(3).write(Duration::new(secs_hi >> 32, n3));
    }
}

/// Computes and writes four `Duration`s from millisecond delays (`<= u32::MAX`) using scalar reciprocal multiply.
///
/// # Arguments
///
/// - `*mut Duration` - Destination buffer for 4 `Duration` values.
/// - `(u64, u64, u64, u64)` - Four millisecond delays each in `0..=u32::MAX`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn write_durations_ms_quad_scalar(dst: *mut Duration, ms: (u64, u64, u64, u64)) {
    let (m0, m1, m2, m3): (u64, u64, u64, u64) = ms;
    let s0: u64 = (m0.wrapping_mul(274_877_907u64)) >> 38;
    let s1: u64 = (m1.wrapping_mul(274_877_907u64)) >> 38;
    let s2: u64 = (m2.wrapping_mul(274_877_907u64)) >> 38;
    let s3: u64 = (m3.wrapping_mul(274_877_907u64)) >> 38;
    let n0: u32 = ((m0 - s0 * 1_000) as u32).wrapping_mul(NANOS_PER_MILLI_U32);
    let n1: u32 = ((m1 - s1 * 1_000) as u32).wrapping_mul(NANOS_PER_MILLI_U32);
    let n2: u32 = ((m2 - s2 * 1_000) as u32).wrapping_mul(NANOS_PER_MILLI_U32);
    let n3: u32 = ((m3 - s3 * 1_000) as u32).wrapping_mul(NANOS_PER_MILLI_U32);
    unsafe {
        assert_unchecked(n0 < NANOS_PER_SEC_U32);
        assert_unchecked(n1 < NANOS_PER_SEC_U32);
        assert_unchecked(n2 < NANOS_PER_SEC_U32);
        assert_unchecked(n3 < NANOS_PER_SEC_U32);
        dst.write(Duration::new(s0, n0));
        dst.add(1).write(Duration::new(s1, n1));
        dst.add(2).write(Duration::new(s2, n2));
        dst.add(3).write(Duration::new(s3, n3));
    }
}

/// Computes and writes four `Duration`s from millisecond delays (`<= i32::MAX`) on x86_64 SSE2 via `_mm_mul_epu32`.
///
/// # Arguments
///
/// - `*mut Duration` - Destination buffer for 4 `Duration` values.
/// - `(u64, u64, u64, u64)` - Four millisecond delays each in `0..=i32::MAX`.
/// - `(__m128i, __m128i, __m128i)` - Broadcast `(SSE2_DIV_1000_MAGIC, 1000, 1_000_000)` vectors.
#[cfg(all(target_arch = "x86_64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn write_durations_ms_quad_sse2(
    dst: *mut Duration,
    ms: (u64, u64, u64, u64),
    consts: (__m128i, __m128i, __m128i),
) {
    let (m0, m1, m2, m3): (u64, u64, u64, u64) = ms;
    let (magic_v, v1000_v, v1m_v): (__m128i, __m128i, __m128i) = consts;
    unsafe {
        let v_ev: __m128i = _mm_set_epi32(0, m2 as i32, 0, m0 as i32);
        let v_od: __m128i = _mm_set_epi32(0, m3 as i32, 0, m1 as i32);
        let s_ev: __m128i = _mm_srli_epi64::<38>(_mm_mul_epu32(v_ev, magic_v));
        let s_od: __m128i = _mm_srli_epi64::<38>(_mm_mul_epu32(v_od, magic_v));
        let r_ev: __m128i = _mm_sub_epi64(v_ev, _mm_mul_epu32(s_ev, v1000_v));
        let r_od: __m128i = _mm_sub_epi64(v_od, _mm_mul_epu32(s_od, v1000_v));
        let n_ev: __m128i = _mm_mul_epu32(r_ev, v1m_v);
        let n_od: __m128i = _mm_mul_epu32(r_od, v1m_v);
        let s0: u64 = _mm_cvtsi128_si64(s_ev) as u64;
        let s2: u64 = _mm_cvtsi128_si64(_mm_srli_si128::<8>(s_ev)) as u64;
        let s1: u64 = _mm_cvtsi128_si64(s_od) as u64;
        let s3: u64 = _mm_cvtsi128_si64(_mm_srli_si128::<8>(s_od)) as u64;
        let n0: u32 = _mm_cvtsi128_si64(n_ev) as u32;
        let n2: u32 = _mm_cvtsi128_si64(_mm_srli_si128::<8>(n_ev)) as u32;
        let n1: u32 = _mm_cvtsi128_si64(n_od) as u32;
        let n3: u32 = _mm_cvtsi128_si64(_mm_srli_si128::<8>(n_od)) as u32;
        assert_unchecked(n0 < NANOS_PER_SEC_U32);
        assert_unchecked(n1 < NANOS_PER_SEC_U32);
        assert_unchecked(n2 < NANOS_PER_SEC_U32);
        assert_unchecked(n3 < NANOS_PER_SEC_U32);
        dst.write(Duration::new(s0, n0));
        dst.add(1).write(Duration::new(s1, n1));
        dst.add(2).write(Duration::new(s2, n2));
        dst.add(3).write(Duration::new(s3, n3));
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

/// Out-of-line 4-way SIMD ramp-up for `JitterMode::Full` with `multiplier_tenths == 15` (`1.5x`).
///
/// # Arguments
///
/// - `*mut Duration` - Destination buffer with capacity `>= limit`.
/// - `usize` - Total batch limit.
/// - `u64` - Upper delay cap (`<= i32::MAX as u64`).
/// - `&mut u32` - Attempt counter updated in place.
/// - `&mut u64` - Base delay updated in place.
/// - `&mut u64` - Weyl PRNG state updated in place.
///
/// # Returns
///
/// - `usize` - Number of ramp-up delays written starting at index `0`.
#[inline(never)]
pub(crate) unsafe fn fill_full_ramp_15x_simd(
    dst: *mut Duration,
    limit: usize,
    cap: u64,
    attempt: &mut u32,
    base_ms: &mut u64,
    st: &mut u64,
) -> usize {
    let mut idx: usize = 0;
    let mut att: u32 = *attempt;
    let mut cur: u64 = *base_ms;
    let mut rng: u64 = *st;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        let neon_consts: (int32x4_t, uint32x4_t, uint32x4_t) = unsafe {
            (
                vdupq_n_s32(NEON_DIV_1000_MAGIC),
                vdupq_n_u32(MILLIS_PER_SEC_U32),
                vdupq_n_u32(NANOS_PER_MILLI_U32),
            )
        };
        while idx + 3 < limit && att + 4 <= 31 && cur < cap {
            let b0: u64 = cur;
            let b1: u64 = b0.saturating_add(b0 >> 1).min(cap);
            let b2: u64 = b1.saturating_add(b1 >> 1).min(cap);
            let b3: u64 = b2.saturating_add(b2 >> 1).min(cap);
            cur = b3.saturating_add(b3 >> 1).min(cap);
            att += 4;
            let s0: u64 = rng.wrapping_add(JITTER_MIX_INC);
            let s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
            let s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
            let s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
            rng = s3;
            let m0: u64 =
                (u128::from(splitmix_rand(s0)).wrapping_mul(u128::from(b0 + 1)) >> 64) as u64;
            let m1: u64 =
                (u128::from(splitmix_rand(s1)).wrapping_mul(u128::from(b1 + 1)) >> 64) as u64;
            let m2: u64 =
                (u128::from(splitmix_rand(s2)).wrapping_mul(u128::from(b2 + 1)) >> 64) as u64;
            let m3: u64 =
                (u128::from(splitmix_rand(s3)).wrapping_mul(u128::from(b3 + 1)) >> 64) as u64;
            unsafe {
                let (sa, na): (uint32x4_t, uint32x4_t) =
                    compute_durations_ms_quad_neon((m0, m1, m2, m3), neon_consts);
                write_durations_quad_neon(dst.add(idx), sa, na);
            }
            idx += 4;
        }
    }
    #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
    {
        let sse2_consts: (__m128i, __m128i, __m128i) = unsafe {
            (
                _mm_set1_epi32(SSE2_DIV_1000_MAGIC as i32),
                _mm_set1_epi32(MILLIS_PER_SEC_U32 as i32),
                _mm_set1_epi32(NANOS_PER_MILLI_U32 as i32),
            )
        };
        while idx + 3 < limit && att + 4 <= 31 && cur < cap {
            let b0: u64 = cur;
            let b1: u64 = b0.saturating_add(b0 >> 1).min(cap);
            let b2: u64 = b1.saturating_add(b1 >> 1).min(cap);
            let b3: u64 = b2.saturating_add(b2 >> 1).min(cap);
            cur = b3.saturating_add(b3 >> 1).min(cap);
            att += 4;
            let s0: u64 = rng.wrapping_add(JITTER_MIX_INC);
            let s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
            let s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
            let s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
            rng = s3;
            let m0: u64 =
                (u128::from(splitmix_rand(s0)).wrapping_mul(u128::from(b0 + 1)) >> 64) as u64;
            let m1: u64 =
                (u128::from(splitmix_rand(s1)).wrapping_mul(u128::from(b1 + 1)) >> 64) as u64;
            let m2: u64 =
                (u128::from(splitmix_rand(s2)).wrapping_mul(u128::from(b2 + 1)) >> 64) as u64;
            let m3: u64 =
                (u128::from(splitmix_rand(s3)).wrapping_mul(u128::from(b3 + 1)) >> 64) as u64;
            unsafe {
                write_durations_ms_quad_sse2(dst.add(idx), (m0, m1, m2, m3), sse2_consts);
            }
            idx += 4;
        }
    }
    while idx < limit && att < 31 && cur < cap {
        let cur_base: u64 = cur;
        cur = cur_base.saturating_add(cur_base >> 1).min(cap);
        att += 1;
        rng = rng.wrapping_add(JITTER_MIX_INC);
        let ms: u64 =
            (u128::from(splitmix_rand(rng)).wrapping_mul(u128::from(cur_base + 1)) >> 64) as u64;
        unsafe {
            dst.add(idx).write(Duration::from_millis(ms));
        }
        idx += 1;
    }
    *attempt = att;
    *base_ms = cur;
    *st = rng;
    idx
}

/// Initializes the calling thread's odd Weyl seed counter once from wall-clock entropy and atomic salt.
///
/// # Returns
///
/// - `u64` - Non-zero odd initial thread-local Weyl state.
#[cold]
#[inline(never)]
fn init_thread_seed() -> u64 {
    let now_nanos: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let salt: u64 = NEXT_SEED_SALT.fetch_add(1, Ordering::Relaxed);
    let stack_addr: u64 = (&now_nanos as *const u64) as usize as u64;
    let mixed: u64 =
        splitmix_rand(now_nanos ^ stack_addr.rotate_left(17) ^ salt.wrapping_mul(JITTER_MIX_INC));
    mixed | 1
}

/// Returns a fresh pseudo-random 64-bit seed from the calling thread's Weyl counter without syscalls.
///
/// # Returns
///
/// - `u64` - Mixed 64-bit seed word.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn next_thread_seed() -> u64 {
    THREAD_SEED_STATE.with(|cell: &Cell<u64>| {
        let mut state: u64 = cell.get();
        if state == 0 {
            state = init_thread_seed();
        }
        let next: u64 = state.wrapping_add(JITTER_MIX_INC.wrapping_shl(1));
        cell.set(next);
        splitmix_rand(next)
    })
}

/// Out-of-line 4-way SIMD ramp-up for `JitterMode::Equal` with `multiplier_tenths == 15` (`1.5x`).
///
/// # Arguments
///
/// - `*mut Duration` - Destination buffer with capacity `>= limit`.
/// - `usize` - Total batch limit.
/// - `u64` - Upper delay cap (`<= i32::MAX as u64`).
/// - `&mut u32` - Attempt counter updated in place.
/// - `&mut u64` - Base delay updated in place.
/// - `&mut u64` - Weyl PRNG state updated in place.
///
/// # Returns
///
/// - `usize` - Number of ramp-up delays written starting at index `0`.
#[inline(never)]
pub(crate) unsafe fn fill_equal_ramp_15x_simd(
    dst: *mut Duration,
    limit: usize,
    cap: u64,
    attempt: &mut u32,
    base_ms: &mut u64,
    st: &mut u64,
) -> usize {
    let mut idx: usize = 0;
    let mut att: u32 = *attempt;
    let mut cur: u64 = *base_ms;
    let mut rng: u64 = *st;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        let neon_consts: (int32x4_t, uint32x4_t, uint32x4_t) = unsafe {
            (
                vdupq_n_s32(NEON_DIV_1000_MAGIC),
                vdupq_n_u32(MILLIS_PER_SEC_U32),
                vdupq_n_u32(NANOS_PER_MILLI_U32),
            )
        };
        while idx + 3 < limit && att + 4 <= 31 && cur < cap {
            let b0: u64 = cur;
            let b1: u64 = b0.saturating_add(b0 >> 1).min(cap);
            let b2: u64 = b1.saturating_add(b1 >> 1).min(cap);
            let b3: u64 = b2.saturating_add(b2 >> 1).min(cap);
            cur = b3.saturating_add(b3 >> 1).min(cap);
            att += 4;
            let s0: u64 = rng.wrapping_add(JITTER_MIX_INC);
            let s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
            let s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
            let s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
            rng = s3;
            let h0: u64 = b0 >> 1;
            let h1: u64 = b1 >> 1;
            let h2: u64 = b2 >> 1;
            let h3: u64 = b3 >> 1;
            let m0: u64 = h0
                + (u128::from(splitmix_rand(s0)).wrapping_mul(u128::from((b0 - h0) + 1)) >> 64)
                    as u64;
            let m1: u64 = h1
                + (u128::from(splitmix_rand(s1)).wrapping_mul(u128::from((b1 - h1) + 1)) >> 64)
                    as u64;
            let m2: u64 = h2
                + (u128::from(splitmix_rand(s2)).wrapping_mul(u128::from((b2 - h2) + 1)) >> 64)
                    as u64;
            let m3: u64 = h3
                + (u128::from(splitmix_rand(s3)).wrapping_mul(u128::from((b3 - h3) + 1)) >> 64)
                    as u64;
            unsafe {
                let (sa, na): (uint32x4_t, uint32x4_t) =
                    compute_durations_ms_quad_neon((m0, m1, m2, m3), neon_consts);
                write_durations_quad_neon(dst.add(idx), sa, na);
            }
            idx += 4;
        }
    }
    #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
    {
        let sse2_consts: (__m128i, __m128i, __m128i) = unsafe {
            (
                _mm_set1_epi32(SSE2_DIV_1000_MAGIC as i32),
                _mm_set1_epi32(MILLIS_PER_SEC_U32 as i32),
                _mm_set1_epi32(NANOS_PER_MILLI_U32 as i32),
            )
        };
        while idx + 3 < limit && att + 4 <= 31 && cur < cap {
            let b0: u64 = cur;
            let b1: u64 = b0.saturating_add(b0 >> 1).min(cap);
            let b2: u64 = b1.saturating_add(b1 >> 1).min(cap);
            let b3: u64 = b2.saturating_add(b2 >> 1).min(cap);
            cur = b3.saturating_add(b3 >> 1).min(cap);
            att += 4;
            let s0: u64 = rng.wrapping_add(JITTER_MIX_INC);
            let s1: u64 = s0.wrapping_add(JITTER_MIX_INC);
            let s2: u64 = s1.wrapping_add(JITTER_MIX_INC);
            let s3: u64 = s2.wrapping_add(JITTER_MIX_INC);
            rng = s3;
            let h0: u64 = b0 >> 1;
            let h1: u64 = b1 >> 1;
            let h2: u64 = b2 >> 1;
            let h3: u64 = b3 >> 1;
            let m0: u64 = h0
                + (u128::from(splitmix_rand(s0)).wrapping_mul(u128::from((b0 - h0) + 1)) >> 64)
                    as u64;
            let m1: u64 = h1
                + (u128::from(splitmix_rand(s1)).wrapping_mul(u128::from((b1 - h1) + 1)) >> 64)
                    as u64;
            let m2: u64 = h2
                + (u128::from(splitmix_rand(s2)).wrapping_mul(u128::from((b2 - h2) + 1)) >> 64)
                    as u64;
            let m3: u64 = h3
                + (u128::from(splitmix_rand(s3)).wrapping_mul(u128::from((b3 - h3) + 1)) >> 64)
                    as u64;
            unsafe {
                write_durations_ms_quad_sse2(dst.add(idx), (m0, m1, m2, m3), sse2_consts);
            }
            idx += 4;
        }
    }
    while idx < limit && att < 31 && cur < cap {
        let cur_base: u64 = cur;
        cur = cur_base.saturating_add(cur_base >> 1).min(cap);
        att += 1;
        rng = rng.wrapping_add(JITTER_MIX_INC);
        let half: u64 = cur_base >> 1;
        let ms: u64 = half
            + (u128::from(splitmix_rand(rng)).wrapping_mul(u128::from((cur_base - half) + 1)) >> 64)
                as u64;
        unsafe {
            dst.add(idx).write(Duration::from_millis(ms));
        }
        idx += 1;
    }
    *attempt = att;
    *base_ms = cur;
    *st = rng;
    idx
}

/// Out-of-line 4-way SIMD ramp-up for `JitterMode::None` with `multiplier_tenths == 15` (`1.5x`).
///
/// # Arguments
///
/// - `*mut Duration` - Destination buffer with capacity `>= limit`.
/// - `usize` - Total batch limit.
/// - `u64` - Upper delay cap (`<= i32::MAX as u64`).
/// - `&mut u32` - Attempt counter updated in place.
/// - `&mut u64` - Base delay updated in place.
///
/// # Returns
///
/// - `usize` - Number of ramp-up delays written starting at index `0`.
#[inline(never)]
pub(crate) unsafe fn fill_none_ramp_15x_simd(
    dst: *mut Duration,
    limit: usize,
    cap: u64,
    attempt: &mut u32,
    base_ms: &mut u64,
) -> usize {
    let mut idx: usize = 0;
    let mut att: u32 = *attempt;
    let mut cur: u64 = *base_ms;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        let neon_consts: (int32x4_t, uint32x4_t, uint32x4_t) = unsafe {
            (
                vdupq_n_s32(NEON_DIV_1000_MAGIC),
                vdupq_n_u32(MILLIS_PER_SEC_U32),
                vdupq_n_u32(NANOS_PER_MILLI_U32),
            )
        };
        while idx + 3 < limit && att + 4 <= 31 && cur < cap {
            let b0: u64 = cur;
            let b1: u64 = b0.saturating_add(b0 >> 1).min(cap);
            let b2: u64 = b1.saturating_add(b1 >> 1).min(cap);
            let b3: u64 = b2.saturating_add(b2 >> 1).min(cap);
            cur = b3.saturating_add(b3 >> 1).min(cap);
            att += 4;
            unsafe {
                let (sa, na): (uint32x4_t, uint32x4_t) =
                    compute_durations_ms_quad_neon((b0, b1, b2, b3), neon_consts);
                write_durations_quad_neon(dst.add(idx), sa, na);
            }
            idx += 4;
        }
    }
    #[cfg(all(target_arch = "x86_64", target_endian = "little"))]
    {
        let sse2_consts: (__m128i, __m128i, __m128i) = unsafe {
            (
                _mm_set1_epi32(SSE2_DIV_1000_MAGIC as i32),
                _mm_set1_epi32(MILLIS_PER_SEC_U32 as i32),
                _mm_set1_epi32(NANOS_PER_MILLI_U32 as i32),
            )
        };
        while idx + 3 < limit && att + 4 <= 31 && cur < cap {
            let b0: u64 = cur;
            let b1: u64 = b0.saturating_add(b0 >> 1).min(cap);
            let b2: u64 = b1.saturating_add(b1 >> 1).min(cap);
            let b3: u64 = b2.saturating_add(b2 >> 1).min(cap);
            cur = b3.saturating_add(b3 >> 1).min(cap);
            att += 4;
            unsafe {
                write_durations_ms_quad_sse2(dst.add(idx), (b0, b1, b2, b3), sse2_consts);
            }
            idx += 4;
        }
    }
    while idx < limit && att < 31 && cur < cap {
        let cur_base: u64 = cur;
        cur = cur_base.saturating_add(cur_base >> 1).min(cap);
        att += 1;
        unsafe {
            dst.add(idx).write(Duration::from_millis(cur_base));
        }
        idx += 1;
    }
    *attempt = att;
    *base_ms = cur;
    idx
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
