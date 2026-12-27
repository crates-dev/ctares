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

/// Initializes one 4-lane ARM64 NEON `xoshiro128++` bank from `(lo_v, hi_v, off, salt)` and warms it by one step.
///
/// # Arguments
///
/// - `uint32x4_t` - Broadcast low 32 bits of caller seed.
/// - `uint32x4_t` - Broadcast high 32 bits of caller seed.
/// - `uint32x4_t` - Broadcast `1` ensuring non-zero initial state.
/// - `&[u32; 4]` - Per-lane additive Weyl offsets.
/// - `&[u32; 4]` - Per-lane XOR salts.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t)` - Warmed 4-vector `xoshiro128++` state.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn init_xoshiro_bank_neon(
    lo_v: uint32x4_t,
    hi_v: uint32x4_t,
    one_v: uint32x4_t,
    off: &[u32; 4],
    salt: &[u32; 4],
) -> (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) {
    unsafe {
        let base: uint32x4_t = vaddq_u32(lo_v, vld1q_u32(off.as_ptr()));
        let hi: uint32x4_t = veorq_u32(hi_v, vld1q_u32(salt.as_ptr()));
        let mut s0: uint32x4_t = vorrq_u32(base, one_v);
        let mut s1: uint32x4_t = hi;
        let mut s2: uint32x4_t = veorq_u32(base, vshrq_n_u32::<13>(hi));
        let mut s3: uint32x4_t = vaddq_u32(hi, vshlq_n_u32::<7>(base));
        let _: uint32x4_t = xoshiro128pp_step_neon(&mut s0, &mut s1, &mut s2, &mut s3);
        (s0, s1, s2, s3)
    }
}

/// Scales 4 uniform `u32` lanes into `u64` delays in `half..(half + span)` and stores them to `dst`.
///
/// # Arguments
///
/// - `*mut u64` - Destination buffer for 4 `u64` delays.
/// - `uint32x4_t` - Four uniform `u32` pseudo-random values.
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
        let lo_scaled: uint64x2_t = vshrq_n_u64::<32>(vmull_u32(vget_low_u32(r), vspan_lo));
        let hi_scaled: uint64x2_t = vshrq_n_u64::<32>(vmull_high_u32(r, vspan_q));
        let o0: uint64x2_t = if ADD_HALF {
            vaddq_u64(vhalf, lo_scaled)
        } else {
            lo_scaled
        };
        let o1: uint64x2_t = if ADD_HALF {
            vaddq_u64(vhalf, hi_scaled)
        } else {
            hi_scaled
        };
        vst1q_u64(dst, o0);
        vst1q_u64(dst.add(2), o1);
    }
}

/// Fills `count` jittered delays in `half..(half + span)` on ARM64 NEON via 4-bank 16-lane `xoshiro128++`.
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
        let lo_v: uint32x4_t = vdupq_n_u32(seed as u32);
        let hi_v: uint32x4_t = vdupq_n_u32((seed >> 32) as u32);
        let one_v: uint32x4_t = vdupq_n_u32(1);
        let (mut a0, mut a1, mut a2, mut a3): (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) =
            init_xoshiro_bank_neon(lo_v, hi_v, one_v, &NEON_SEED_OFF_A, &NEON_SEED_SALT_A);
        let vspan_q: uint32x4_t = vdupq_n_u32(span);
        let vspan_lo: uint32x2_t = vget_low_u32(vspan_q);
        let vhalf: uint64x2_t = vdupq_n_u64(half);
        let mut idx: usize = 0;
        if count >= 16 {
            let (mut b0, mut b1, mut b2, mut b3): (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) =
                init_xoshiro_bank_neon(lo_v, hi_v, one_v, &NEON_SEED_OFF_B, &NEON_SEED_SALT_B);
            let (mut c0, mut c1, mut c2, mut c3): (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) =
                init_xoshiro_bank_neon(lo_v, hi_v, one_v, &NEON_SEED_OFF_C, &NEON_SEED_SALT_C);
            let (mut d0, mut d1, mut d2, mut d3): (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) =
                init_xoshiro_bank_neon(lo_v, hi_v, one_v, &NEON_SEED_OFF_D, &NEON_SEED_SALT_D);
            while idx + 15 < count {
                let ra: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
                let rb: uint32x4_t = xoshiro128pp_step_neon(&mut b0, &mut b1, &mut b2, &mut b3);
                let rc: uint32x4_t = xoshiro128pp_step_neon(&mut c0, &mut c1, &mut c2, &mut c3);
                let rd: uint32x4_t = xoshiro128pp_step_neon(&mut d0, &mut d1, &mut d2, &mut d3);
                store_scaled_neon::<ADD_HALF>(dst.add(idx), ra, vspan_lo, vspan_q, vhalf);
                store_scaled_neon::<ADD_HALF>(dst.add(idx + 4), rb, vspan_lo, vspan_q, vhalf);
                store_scaled_neon::<ADD_HALF>(dst.add(idx + 8), rc, vspan_lo, vspan_q, vhalf);
                store_scaled_neon::<ADD_HALF>(dst.add(idx + 12), rd, vspan_lo, vspan_q, vhalf);
                idx += 16;
            }
        }
        while idx + 3 < count {
            let ra: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
            store_scaled_neon::<ADD_HALF>(dst.add(idx), ra, vspan_lo, vspan_q, vhalf);
            idx += 4;
        }
        if idx < count {
            let mut tail: [u64; 4] = [0u64; 4];
            let ra: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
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

/// Fills `count` decorrelated jitter delays on ARM64 NEON using 4-lane `xoshiro128++` entropy and 32x32->64 Lemire scaling.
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
        let lo_v: uint32x4_t = vdupq_n_u32(seed as u32);
        let hi_v: uint32x4_t = vdupq_n_u32((seed >> 32) as u32);
        let one_v: uint32x4_t = vdupq_n_u32(1);
        let (mut a0, mut a1, mut a2, mut a3): (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) =
            init_xoshiro_bank_neon(lo_v, hi_v, one_v, &NEON_SEED_OFF_A, &NEON_SEED_SALT_A);
        let lo_m1: u64 = lo.wrapping_sub(1);
        let lo_q32: u64 = lo << 32;
        let cap_q32: u64 = cap << 32;
        let mut idx: usize = 0;
        if count >= 4 {
            let mut r_cur: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
            while idx + 7 < count {
                let r_next: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
                let r0: u64 = u64::from(vgetq_lane_u32::<0>(r_cur));
                let r1: u64 = u64::from(vgetq_lane_u32::<1>(r_cur));
                let r2: u64 = u64::from(vgetq_lane_u32::<2>(r_cur));
                let r3: u64 = u64::from(vgetq_lane_u32::<3>(r_cur));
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
            let r0: u64 = u64::from(vgetq_lane_u32::<0>(r_cur));
            let r1: u64 = u64::from(vgetq_lane_u32::<1>(r_cur));
            let r2: u64 = u64::from(vgetq_lane_u32::<2>(r_cur));
            let r3: u64 = u64::from(vgetq_lane_u32::<3>(r_cur));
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
            let r: uint32x4_t = xoshiro128pp_step_neon(&mut a0, &mut a1, &mut a2, &mut a3);
            let lanes: [u32; 4] = [
                vgetq_lane_u32::<0>(r),
                vgetq_lane_u32::<1>(r),
                vgetq_lane_u32::<2>(r),
                vgetq_lane_u32::<3>(r),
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
pub(crate) unsafe fn fill_jitter_avx2_u32<const ADD_HALF: bool>(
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
        let sum: __m256i = _mm256_add_epi32(s0, s3);
        let rot7: __m256i =
            _mm256_or_si256(_mm256_slli_epi32::<7>(sum), _mm256_srli_epi32::<25>(sum));
        let r: __m256i = _mm256_add_epi32(rot7, s0);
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

/// Fills `count` decorrelated jitter delays on x86_64 AVX2 using 8-lane `xoshiro128++` entropy.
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
    let lo_m1: u64 = lo.wrapping_sub(1);
    let lo_q32: u64 = lo << 32;
    let cap_q32: u64 = cap << 32;
    let mut buf: [u32; 8] = [0u32; 8];
    let mut idx: usize = 0;
    while idx < count {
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
