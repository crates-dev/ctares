use super::*;

/// Implements lifetime-erased `TypeId` lookup for `PhantomData<T>`.
impl<T: ?Sized> NonStaticTypeId for PhantomData<T> {
    /// Returns the compiler `TypeId` for `T` once lifetimes are erased to `'static`.
    ///
    /// # Returns
    ///
    /// - `TypeId` - Underlying type identifier.
    #[inline(always)]
    fn non_static_type_id(&self) -> TypeId
    where
        Self: 'static,
    {
        TypeId::of::<T>()
    }
}

/// Formats [`ChineseIdInfo`] with named demographic fields matching its logical structure.
impl Debug for ChineseIdInfo {
    /// Writes a structured debug representation of [`ChineseIdInfo`].
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `Result` - Formatting result.
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.debug_struct("ChineseIdInfo")
            .field("region_code", &self.region_code())
            .field("birth_year", &self.birth_year())
            .field("birth_month", &self.birth_month())
            .field("birth_day", &self.birth_day())
            .field("is_male", &self.is_male())
            .finish()
    }
}

/// Accessor methods for [`ChineseIdInfo`].
impl ChineseIdInfo {
    /// Packs validated demographic fields into a non-zero 64-bit representation.
    ///
    /// # Arguments
    ///
    /// - `u32` - 6-digit region code.
    /// - `u16` - 4-digit birth year (`1900..=2100`, guaranteed non-zero).
    /// - `u8` - Birth month (`1..=12`).
    /// - `u8` - Birth day (`1..=31`).
    /// - `bool` - Whether the holder is male.
    ///
    /// # Returns
    ///
    /// - `Self` - Packed demographic metadata.
    #[inline(always)]
    pub(crate) const fn new_packed(
        region_code: u32,
        birth_year: u16,
        birth_month: u8,
        birth_day: u8,
        is_male: bool,
    ) -> Self {
        let day_gender: u8 = birth_day | ((is_male as u8) << 7);
        let raw: u64 = (region_code as u64)
            | ((birth_year as u64) << 32)
            | ((birth_month as u64) << 48)
            | ((day_gender as u64) << 56);
        Self {
            packed: unsafe { NonZeroU64::new_unchecked(raw) },
        }
    }

    /// Returns the 6-digit administrative region code.
    ///
    /// # Returns
    ///
    /// - `u32` - Region code (`0..=999_999`).
    #[inline(always)]
    pub const fn region_code(&self) -> u32 {
        let Self { packed } = self;
        packed.get() as u32
    }

    /// Returns the 4-digit birth year.
    ///
    /// # Returns
    ///
    /// - `u16` - Birth year (`1900..=2100`).
    #[inline(always)]
    pub const fn birth_year(&self) -> u16 {
        let Self { packed } = self;
        (packed.get() >> 32) as u16
    }

    /// Returns the birth month (`1..=12`).
    ///
    /// # Returns
    ///
    /// - `u8` - Birth month.
    #[inline(always)]
    pub const fn birth_month(&self) -> u8 {
        let Self { packed } = self;
        (packed.get() >> 48) as u8
    }

    /// Returns the birth day (`1..=31`).
    ///
    /// # Returns
    ///
    /// - `u8` - Birth day.
    #[inline(always)]
    pub const fn birth_day(&self) -> u8 {
        let Self { packed } = self;
        ((packed.get() >> 56) as u8) & 0x7F
    }

    /// Returns whether the holder's gender digit denotes male.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for male (odd 17th digit), `false` for female.
    #[inline(always)]
    pub const fn is_male(&self) -> bool {
        let Self { packed } = self;
        (packed.get() >> 63) != 0
    }
}

/// Provides validation methods for Chinese ID card numbers.
impl ChineseIdCard {
    /// Parses two validated ASCII decimal digits at `ptr` in two instructions without looping.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 2 validated ASCII decimal digits.
    ///
    /// # Returns
    ///
    /// - `u8` - Parsed two-digit decimal integer (`0..=99`).
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[inline(always)]
    unsafe fn parse_2_digits(ptr: *const u8) -> u8 {
        unsafe { (*ptr - ASCII_ZERO) * 10 + (*ptr.add(1) - ASCII_ZERO) }
    }

    /// Parses four validated ASCII decimal digits at `ptr` using 32-bit SWAR multiplication.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 4 validated ASCII decimal digits.
    ///
    /// # Returns
    ///
    /// - `u16` - Parsed four-digit decimal integer (`0..=9999`).
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[inline(always)]
    unsafe fn parse_4_digits(ptr: *const u8) -> u16 {
        let mut v: u32 = u32::from_le(unsafe { read_unaligned(ptr.cast::<u32>()) });
        v = v.wrapping_sub(0x3030_3030);
        v = ((v * 10) + (v >> 8)) & 0x00FF_00FF;
        (((v * 100) + (v >> 16)) & 0x0000_FFFF) as u16
    }

    /// Parses six validated ASCII decimal digits at `ptr` using SWAR 4-digit + 2-digit folding.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 6 validated ASCII decimal digits.
    ///
    /// # Returns
    ///
    /// - `u32` - Parsed six-digit decimal integer (`0..=999_999`).
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[inline(always)]
    unsafe fn parse_6_digits(ptr: *const u8) -> u32 {
        let hi4: u32 = u32::from(unsafe { Self::parse_4_digits(ptr) });
        let lo2: u32 = u32::from(unsafe { Self::parse_2_digits(ptr.add(4)) });
        hi4 * 100 + lo2
    }
    /// Computes the lifetime-erased `TypeId` of `T` for compile-time monomorphized specialization.
    ///
    /// # Returns
    ///
    /// - `TypeId` - Lifetime-erased type identifier of `T`.
    #[inline(always)]
    fn erased_type_id<T: ?Sized>() -> TypeId {
        let marker: PhantomData<T> = PhantomData;
        let dyn_ref: &dyn NonStaticTypeId = &marker;
        // SAFETY: `NonStaticTypeId::non_static_type_id` does not inspect any data or lifetimes;
        // erasing the trait-object lifetime solely queries rustc's structural `TypeId`.
        let static_ref: &(dyn NonStaticTypeId + 'static) = unsafe { transmute(dyn_ref) };
        static_ref.non_static_type_id()
    }

    /// Checks in SWAR whether all 8 bytes in a native `u64` word are ASCII digits `'0'..='9'`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed 8-byte ASCII word.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every byte is in `b'0'..=b'9'`.
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    #[inline(always)]
    fn is_eight_ascii_digits(word: u64) -> bool {
        let non_ascii: u64 = word & 0x8080_8080_8080_8080;
        let lt_zero: u64 = word.wrapping_sub(0x3030_3030_3030_3030);
        let gt_nine: u64 = word.wrapping_add(0x4646_4646_4646_4646);
        let lo_hi: u64 = non_ascii | lt_zero;
        ((lo_hi | gt_nine) & 0x8080_8080_8080_8080) == 0
    }

    /// Computes the GB 11643-1999 check byte for a 17-byte ID body using NEON `vmulq_u8` + `vaddlvq_u8`.
    ///
    /// Since every valid digit is `<= 9` and every weight in `WEIGHTS[0..16]` is `<= 10`, each
    /// lane product is at most `90 <= 255` and the 16-lane sum is at most `882 <= 65535`, so
    /// 8-bit vector multiply plus widening horizontal sum computes the exact dot product in 2 ops.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 17 bytes of candidate ASCII digits.
    ///
    /// # Returns
    ///
    /// - `Option<u8>` - Expected check byte (`b'0'..=b'9'` or `b'X'`), or `None` if any digit is invalid.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn check_byte_from_body_ptr(ptr: *const u8) -> Option<u8> {
        let d16: u8 = unsafe { *ptr.add(16) }.wrapping_sub(ASCII_ZERO);
        let (max_digit, sum16): (u8, u32) = unsafe {
            let raw: uint8x16_t = vld1q_u8(ptr);
            let digits: uint8x16_t = vsubq_u8(raw, vdupq_n_u8(ASCII_ZERO));
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            let max_d: u8 = vmaxvq_u8(digits);
            let prod: uint8x16_t = vmulq_u8(digits, weights);
            (max_d, u32::from(vaddlvq_u8(prod)))
        };
        if max_digit.max(d16) > 9 {
            return None;
        }
        let sum: u32 = sum16 + (u32::from(d16) << 1);
        let q: u32 = (sum * 2979) >> 15;
        let rem: usize = (sum - q * 11) as usize;
        Some(unsafe { *CHECK_CODES.get_unchecked(rem) })
    }

    /// Validates a single 18-byte candidate using hoisted NEON `v_zero` and `weights` vectors.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to 18 candidate ASCII bytes.
    /// - `uint8x16_t` - Broadcast `b'0'` vector.
    /// - `uint8x16_t` - Loaded 16-byte `WEIGHTS[0..16]` vector.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when all 17 body digits are ASCII digits and byte 17 matches the checksum.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn validate_18_neon_hoisted(
        ptr: *const u8,
        v_zero: uint8x16_t,
        weights: uint8x16_t,
    ) -> bool {
        unsafe {
            let raw: uint8x16_t = vld1q_u8(ptr);
            let d16: u8 = (*ptr.add(16)).wrapping_sub(ASCII_ZERO);
            let chk: u8 = *ptr.add(ID_BODY_LEN);
            let digits: uint8x16_t = vsubq_u8(raw, v_zero);
            let max_d: u8 = vmaxvq_u8(digits);
            let sum16: u32 = u32::from(vaddlvq_u8(vmulq_u8(digits, weights)));
            if max_d.max(d16) > 9 {
                return false;
            }
            let sum: u32 = sum16 + (u32::from(d16) << 1);
            let q: u32 = (sum * 2979) >> 15;
            let rem: usize = (sum - q * 11) as usize;
            *CHECK_CODES.get_unchecked(rem) == chk
        }
    }

    /// Computes weighted sums, digit-max accumulator, and packed 2-byte tails for 8 IDs in NEON.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 8]` - Eight pointers each referencing 18 candidate ASCII bytes.
    /// - `uint8x16_t` - Broadcast `b'0'` vector.
    /// - `uint8x16_t` - Loaded 16-byte `WEIGHTS[0..16]` vector.
    ///
    /// # Returns
    ///
    /// - `(uint16x8_t, uint8x16_t, uint8x16_t)` - `(sums16, max_body, packed_tails_16)`.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn sum_8_neon_core(
        ptrs: [*const u8; 8],
        v_zero: uint8x16_t,
        weights: uint8x16_t,
    ) -> (uint16x8_t, uint8x16_t, uint8x16_t) {
        unsafe {
            let d0: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[0]), v_zero);
            let d1: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[1]), v_zero);
            let m01: uint8x16_t = vmaxq_u8(d0, d1);
            let p01: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d0, weights), vmulq_u8(d1, weights)));
            let d2: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[2]), v_zero);
            let d3: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[3]), v_zero);
            let m03: uint8x16_t = vmaxq_u8(m01, vmaxq_u8(d2, d3));
            let p23: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d2, weights), vmulq_u8(d3, weights)));
            let q03: uint16x8_t = vpaddq_u16(p01, p23);
            let d4: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[4]), v_zero);
            let d5: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[5]), v_zero);
            let m45: uint8x16_t = vmaxq_u8(d4, d5);
            let p45: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d4, weights), vmulq_u8(d5, weights)));
            let d6: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[6]), v_zero);
            let d7: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[7]), v_zero);
            let m_body: uint8x16_t = vmaxq_u8(m03, vmaxq_u8(m45, vmaxq_u8(d6, d7)));
            let p67: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d6, weights), vmulq_u8(d7, weights)));
            let t0123: u64 = u64::from(read_unaligned(ptrs[0].add(16).cast::<u16>()))
                | (u64::from(read_unaligned(ptrs[1].add(16).cast::<u16>())) << 16)
                | (u64::from(read_unaligned(ptrs[2].add(16).cast::<u16>())) << 32)
                | (u64::from(read_unaligned(ptrs[3].add(16).cast::<u16>())) << 48);
            let t4567: u64 = u64::from(read_unaligned(ptrs[4].add(16).cast::<u16>()))
                | (u64::from(read_unaligned(ptrs[5].add(16).cast::<u16>())) << 16)
                | (u64::from(read_unaligned(ptrs[6].add(16).cast::<u16>())) << 32)
                | (u64::from(read_unaligned(ptrs[7].add(16).cast::<u16>())) << 48);
            let tl: uint8x16_t =
                vreinterpretq_u8_u64(vsetq_lane_u64::<1>(t4567, vdupq_n_u64(t0123)));
            (vpaddq_u16(q03, vpaddq_u16(p45, p67)), m_body, tl)
        }
    }

    /// Validates sixteen 18-byte Chinese ID candidates simultaneously using full 128-bit NEON
    /// tail extraction, single `vmaxvq_u8` digit gate, single `vqtbl1q_u8` check lookup, and one 16B store.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 16]` - Sixteen pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut bool` - Destination pointer with room for 16 `bool` values.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(v_zero, weights, check_tbl)` vectors.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn validate_16_neon_hoisted(
        ptrs: [*const u8; 16],
        dst: *mut bool,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t),
    ) {
        let (v_zero, weights, check_tbl): (uint8x16_t, uint8x16_t, uint8x16_t) = consts;
        unsafe {
            let (sums_lo, m_lo, tl_lo): (uint16x8_t, uint8x16_t, uint8x16_t) =
                Self::sum_8_neon_core(
                    [
                        ptrs[0], ptrs[1], ptrs[2], ptrs[3], ptrs[4], ptrs[5], ptrs[6], ptrs[7],
                    ],
                    v_zero,
                    weights,
                );
            let (sums_hi, m_hi, tl_hi): (uint16x8_t, uint8x16_t, uint8x16_t) =
                Self::sum_8_neon_core(
                    [
                        ptrs[8], ptrs[9], ptrs[10], ptrs[11], ptrs[12], ptrs[13], ptrs[14],
                        ptrs[15],
                    ],
                    v_zero,
                    weights,
                );
            let d16_16: uint8x16_t = vsubq_u8(vuzp1q_u8(tl_lo, tl_hi), v_zero);
            let actual_16: uint8x16_t = vuzp2q_u8(tl_lo, tl_hi);
            if vmaxvq_u8(vmaxq_u8(vmaxq_u8(m_lo, m_hi), d16_16)) > 9 {
                let mut k: usize = 0;
                while k < 16 {
                    *dst.add(k) = Self::validate_18_neon_hoisted(ptrs[k], v_zero, weights);
                    k += 1;
                }
                return;
            }
            let s_lo: uint16x8_t =
                vaddq_u16(sums_lo, vshlq_n_u16::<1>(vmovl_u8(vget_low_u8(d16_16))));
            let s_hi: uint16x8_t =
                vaddq_u16(sums_hi, vshlq_n_u16::<1>(vmovl_u8(vget_high_u8(d16_16))));
            let q_lo: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(s_lo), 2979));
            let q_hi: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(s_hi), 2979));
            let rem_lo: uint16x8_t = vmlsq_n_u16(s_lo, q_lo, 11);
            let rem_hi: uint16x8_t = vmlsq_n_u16(s_hi, q_hi, 11);
            let rem_16: uint8x16_t = vcombine_u8(vmovn_u16(rem_lo), vmovn_u16(rem_hi));
            let expected: uint8x16_t = vqtbl1q_u8(check_tbl, rem_16);
            let ok: uint8x16_t = vandq_u8(vceqq_u8(expected, actual_16), vdupq_n_u8(1));
            vst1q_u8(dst.cast::<u8>(), ok);
        }
    }

    /// Computes weighted sums, transposed 2-digit pair columns, max body digit, and packed tails for 8 IDs.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 8]` - Eight pointers each referencing 18 candidate ASCII bytes.
    /// - `uint8x16_t` - Broadcast `b'0'` vector.
    /// - `uint8x16_t` - Loaded 16-byte `WEIGHTS[0..16]` vector.
    /// - `uint8x16_t` - Loaded 16-byte `PAIR_WEIGHTS_16` vector.
    ///
    /// # Returns
    ///
    /// - `(uint16x8_t, uint8x16_t, uint8x16_t, [uint8x16_t; 4])` - `(sums16, max_body, tails_16, [r01_23, r45_y01, y23_mon, day_seq])`.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn parse_8_neon_stage(
        ptrs: [*const u8; 8],
        v_zero: uint8x16_t,
        weights: uint8x16_t,
        pair_w: uint8x16_t,
    ) -> (uint16x8_t, uint8x16_t, uint8x16_t, [uint8x16_t; 4]) {
        unsafe {
            let d0: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[0]), v_zero);
            let d1: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[1]), v_zero);
            let m01: uint8x16_t = vmaxq_u8(d0, d1);
            let p01: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d0, weights), vmulq_u8(d1, weights)));
            let u01: uint8x16_t = vpaddq_u8(vmulq_u8(d0, pair_w), vmulq_u8(d1, pair_w));
            let d2: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[2]), v_zero);
            let d3: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[3]), v_zero);
            let m03: uint8x16_t = vmaxq_u8(m01, vmaxq_u8(d2, d3));
            let p23: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d2, weights), vmulq_u8(d3, weights)));
            let u23: uint8x16_t = vpaddq_u8(vmulq_u8(d2, pair_w), vmulq_u8(d3, pair_w));
            let q03: uint16x8_t = vpaddq_u16(p01, p23);
            let d4: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[4]), v_zero);
            let d5: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[5]), v_zero);
            let m45: uint8x16_t = vmaxq_u8(d4, d5);
            let p45: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d4, weights), vmulq_u8(d5, weights)));
            let u45: uint8x16_t = vpaddq_u8(vmulq_u8(d4, pair_w), vmulq_u8(d5, pair_w));
            let d6: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[6]), v_zero);
            let d7: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[7]), v_zero);
            let m_body: uint8x16_t = vmaxq_u8(m03, vmaxq_u8(m45, vmaxq_u8(d6, d7)));
            let p67: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d6, weights), vmulq_u8(d7, weights)));
            let u67: uint8x16_t = vpaddq_u8(vmulq_u8(d6, pair_w), vmulq_u8(d7, pair_w));
            let t0123: u64 = u64::from(read_unaligned(ptrs[0].add(16).cast::<u16>()))
                | (u64::from(read_unaligned(ptrs[1].add(16).cast::<u16>())) << 16)
                | (u64::from(read_unaligned(ptrs[2].add(16).cast::<u16>())) << 32)
                | (u64::from(read_unaligned(ptrs[3].add(16).cast::<u16>())) << 48);
            let t4567: u64 = u64::from(read_unaligned(ptrs[4].add(16).cast::<u16>()))
                | (u64::from(read_unaligned(ptrs[5].add(16).cast::<u16>())) << 16)
                | (u64::from(read_unaligned(ptrs[6].add(16).cast::<u16>())) << 32)
                | (u64::from(read_unaligned(ptrs[7].add(16).cast::<u16>())) << 48);
            let tl: uint8x16_t =
                vreinterpretq_u8_u64(vsetq_lane_u64::<1>(t4567, vdupq_n_u64(t0123)));
            let a0: uint8x16_t = vzip1q_u8(u01, u23);
            let a1: uint8x16_t = vzip2q_u8(u01, u23);
            let a2: uint8x16_t = vzip1q_u8(u45, u67);
            let a3: uint8x16_t = vzip2q_u8(u45, u67);
            let b0: uint32x4_t = vreinterpretq_u32_u8(vzip1q_u8(a0, a1));
            let b1: uint32x4_t = vreinterpretq_u32_u8(vzip2q_u8(a0, a1));
            let b2: uint32x4_t = vreinterpretq_u32_u8(vzip1q_u8(a2, a3));
            let b3: uint32x4_t = vreinterpretq_u32_u8(vzip2q_u8(a2, a3));
            let cols: [uint8x16_t; 4] = [
                vreinterpretq_u8_u32(vzip1q_u32(b0, b2)),
                vreinterpretq_u8_u32(vzip2q_u32(b0, b2)),
                vreinterpretq_u8_u32(vzip1q_u32(b1, b3)),
                vreinterpretq_u8_u32(vzip2q_u32(b1, b3)),
            ];
            (vpaddq_u16(q03, vpaddq_u16(p45, p67)), m_body, tl, cols)
        }
    }

    /// Parses sixteen 18-byte Chinese ID candidates simultaneously in full 128-bit NEON,
    /// executing all calendar-date, leap-year, check-code, and validity reductions across 16 lanes at once.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 16]` - Sixteen pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut Option<ChineseIdInfo>` - Destination pointer with room for 16 `Option<ChineseIdInfo>` values.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(v_zero, weights, check_tbl, pair_w, dim_tbl)` vectors.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn parse_16_neon_hoisted(
        ptrs: [*const u8; 16],
        dst: *mut Option<ChineseIdInfo>,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
    ) {
        let (v_zero, weights, check_tbl, pair_w, dim_tbl): (
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
        ) = consts;
        unsafe {
            let (sums_lo, m_lo, tl_lo, cols_lo): (
                uint16x8_t,
                uint8x16_t,
                uint8x16_t,
                [uint8x16_t; 4],
            ) = Self::parse_8_neon_stage(
                [
                    ptrs[0], ptrs[1], ptrs[2], ptrs[3], ptrs[4], ptrs[5], ptrs[6], ptrs[7],
                ],
                v_zero,
                weights,
                pair_w,
            );
            let (sums_hi, m_hi, tl_hi, cols_hi): (
                uint16x8_t,
                uint8x16_t,
                uint8x16_t,
                [uint8x16_t; 4],
            ) = Self::parse_8_neon_stage(
                [
                    ptrs[8], ptrs[9], ptrs[10], ptrs[11], ptrs[12], ptrs[13], ptrs[14], ptrs[15],
                ],
                v_zero,
                weights,
                pair_w,
            );
            let d16_16: uint8x16_t = vsubq_u8(vuzp1q_u8(tl_lo, tl_hi), v_zero);
            let actual_16: uint8x16_t = vuzp2q_u8(tl_lo, tl_hi);
            if vmaxvq_u8(vmaxq_u8(vmaxq_u8(m_lo, m_hi), d16_16)) > 9 {
                Self::parse_8_neon_slow(
                    [
                        ptrs[0], ptrs[1], ptrs[2], ptrs[3], ptrs[4], ptrs[5], ptrs[6], ptrs[7],
                    ],
                    dst,
                );
                Self::parse_8_neon_slow(
                    [
                        ptrs[8], ptrs[9], ptrs[10], ptrs[11], ptrs[12], ptrs[13], ptrs[14],
                        ptrs[15],
                    ],
                    dst.add(8),
                );
                return;
            }
            let s_lo: uint16x8_t =
                vaddq_u16(sums_lo, vshlq_n_u16::<1>(vmovl_u8(vget_low_u8(d16_16))));
            let s_hi: uint16x8_t =
                vaddq_u16(sums_hi, vshlq_n_u16::<1>(vmovl_u8(vget_high_u8(d16_16))));
            let q_lo: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(s_lo), 2979));
            let q_hi: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(s_hi), 2979));
            let rem_lo: uint16x8_t = vmlsq_n_u16(s_lo, q_lo, 11);
            let rem_hi: uint16x8_t = vmlsq_n_u16(s_hi, q_hi, 11);
            let rem_16: uint8x16_t = vcombine_u8(vmovn_u16(rem_lo), vmovn_u16(rem_hi));
            let chk_eq: uint8x16_t = vceqq_u8(vqtbl1q_u8(check_tbl, rem_16), actual_16);
            let y01_lo: uint8x8_t = vget_high_u8(cols_lo[1]);
            let y01_hi: uint8x8_t = vget_high_u8(cols_hi[1]);
            let y23_lo: uint8x8_t = vget_low_u8(cols_lo[2]);
            let y23_hi: uint8x8_t = vget_low_u8(cols_hi[2]);
            let y01_16: uint8x16_t = vcombine_u8(y01_lo, y01_hi);
            let y23_16: uint8x16_t = vcombine_u8(y23_lo, y23_hi);
            let months_16: uint8x16_t =
                vcombine_u8(vget_high_u8(cols_lo[2]), vget_high_u8(cols_hi[2]));
            let days_16: uint8x16_t = vcombine_u8(vget_low_u8(cols_lo[3]), vget_low_u8(cols_hi[3]));
            let years_lo: uint16x8_t = vmlaq_n_u16(vmovl_u8(y23_lo), vmovl_u8(y01_lo), 100);
            let years_hi: uint16x8_t = vmlaq_n_u16(vmovl_u8(y23_hi), vmovl_u8(y01_hi), 100);
            let min_y: uint16x8_t = vdupq_n_u16(MIN_BIRTH_YEAR);
            let span_y: uint16x8_t = vdupq_n_u16(MAX_BIRTH_YEAR - MIN_BIRTH_YEAR);
            let yr_ok: uint8x16_t = vcombine_u8(
                vmovn_u16(vcleq_u16(vsubq_u16(years_lo, min_y), span_y)),
                vmovn_u16(vcleq_u16(vsubq_u16(years_hi, min_y), span_y)),
            );
            let base_max: uint8x16_t = vqtbl1q_u8(dim_tbl, vsubq_u8(months_16, vdupq_n_u8(1)));
            let is_div4: uint8x16_t = vceqq_u8(vandq_u8(y23_16, vdupq_n_u8(3)), vdupq_n_u8(0));
            let is_feb: uint8x16_t = vceqq_u8(months_16, vdupq_n_u8(2));
            let is_nonleap_century: uint8x16_t = vandq_u8(
                vceqq_u8(y23_16, vdupq_n_u8(0)),
                vtstq_u8(y01_16, vdupq_n_u8(1)),
            );
            let leap_u8: uint8x16_t = vbicq_u8(vandq_u8(is_div4, is_feb), is_nonleap_century);
            let max_days: uint8x16_t = vsubq_u8(base_max, leap_u8);
            let day_ok: uint8x16_t = vandq_u8(
                vcgtq_u8(days_16, vdupq_n_u8(0)),
                vcleq_u8(days_16, max_days),
            );
            let all_ok: uint8x16_t = vandq_u8(vandq_u8(chk_eq, day_ok), yr_ok);
            let r0123_lo: uint16x8_t = vmlaq_n_u16(
                vmovl_u8(vget_high_u8(cols_lo[0])),
                vmovl_u8(vget_low_u8(cols_lo[0])),
                100,
            );
            let r45_lo: uint16x8_t = vmovl_u8(vget_low_u8(cols_lo[1]));
            let reg0: uint32x4_t =
                vmlal_n_u16(vmovl_u16(vget_low_u16(r45_lo)), vget_low_u16(r0123_lo), 100);
            let reg1: uint32x4_t = vmlal_n_u16(
                vmovl_u16(vget_high_u16(r45_lo)),
                vget_high_u16(r0123_lo),
                100,
            );
            let r0123_hi: uint16x8_t = vmlaq_n_u16(
                vmovl_u8(vget_high_u8(cols_hi[0])),
                vmovl_u8(vget_low_u8(cols_hi[0])),
                100,
            );
            let r45_hi: uint16x8_t = vmovl_u8(vget_low_u8(cols_hi[1]));
            let reg2: uint32x4_t =
                vmlal_n_u16(vmovl_u16(vget_low_u16(r45_hi)), vget_low_u16(r0123_hi), 100);
            let reg3: uint32x4_t = vmlal_n_u16(
                vmovl_u16(vget_high_u16(r45_hi)),
                vget_high_u16(r0123_hi),
                100,
            );
            #[cfg(target_endian = "little")]
            {
                const _: () = assert!(
                    size_of::<Option<ChineseIdInfo>>() == size_of::<u64>()
                        && align_of::<Option<ChineseIdInfo>>() == align_of::<u64>()
                );
                let day_gender_16: uint8x16_t = vorrq_u8(days_16, vshlq_n_u8::<7>(d16_16));
                let md_lo: uint16x8_t = vreinterpretq_u16_u8(vzip1q_u8(months_16, day_gender_16));
                let md_hi: uint16x8_t = vreinterpretq_u16_u8(vzip2q_u8(months_16, day_gender_16));
                let hi0: uint32x4_t = vreinterpretq_u32_u16(vzip1q_u16(years_lo, md_lo));
                let hi1: uint32x4_t = vreinterpretq_u32_u16(vzip2q_u16(years_lo, md_lo));
                let hi2: uint32x4_t = vreinterpretq_u32_u16(vzip1q_u16(years_hi, md_hi));
                let hi3: uint32x4_t = vreinterpretq_u32_u16(vzip2q_u16(years_hi, md_hi));
                let out01: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(reg0, hi0));
                let out23: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(reg0, hi0));
                let out45: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(reg1, hi1));
                let out67: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(reg1, hi1));
                let out89: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(reg2, hi2));
                let outab: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(reg2, hi2));
                let outcd: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(reg3, hi3));
                let outef: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(reg3, hi3));
                let dst_u8: *mut u8 = dst.cast::<u8>();
                if vminvq_u8(all_ok) != 0 {
                    vst1q_u8(dst_u8, out01);
                    vst1q_u8(dst_u8.add(16), out23);
                    vst1q_u8(dst_u8.add(32), out45);
                    vst1q_u8(dst_u8.add(48), out67);
                    vst1q_u8(dst_u8.add(64), out89);
                    vst1q_u8(dst_u8.add(80), outab);
                    vst1q_u8(dst_u8.add(96), outcd);
                    vst1q_u8(dst_u8.add(112), outef);
                } else {
                    let m2_lo: uint16x8_t = vreinterpretq_u16_u8(vzip1q_u8(all_ok, all_ok));
                    let m2_hi: uint16x8_t = vreinterpretq_u16_u8(vzip2q_u8(all_ok, all_ok));
                    let m4_0: uint32x4_t = vreinterpretq_u32_u16(vzip1q_u16(m2_lo, m2_lo));
                    let m4_1: uint32x4_t = vreinterpretq_u32_u16(vzip2q_u16(m2_lo, m2_lo));
                    let m4_2: uint32x4_t = vreinterpretq_u32_u16(vzip1q_u16(m2_hi, m2_hi));
                    let m4_3: uint32x4_t = vreinterpretq_u32_u16(vzip2q_u16(m2_hi, m2_hi));
                    vst1q_u8(
                        dst_u8,
                        vandq_u8(out01, vreinterpretq_u8_u32(vzip1q_u32(m4_0, m4_0))),
                    );
                    vst1q_u8(
                        dst_u8.add(16),
                        vandq_u8(out23, vreinterpretq_u8_u32(vzip2q_u32(m4_0, m4_0))),
                    );
                    vst1q_u8(
                        dst_u8.add(32),
                        vandq_u8(out45, vreinterpretq_u8_u32(vzip1q_u32(m4_1, m4_1))),
                    );
                    vst1q_u8(
                        dst_u8.add(48),
                        vandq_u8(out67, vreinterpretq_u8_u32(vzip2q_u32(m4_1, m4_1))),
                    );
                    vst1q_u8(
                        dst_u8.add(64),
                        vandq_u8(out89, vreinterpretq_u8_u32(vzip1q_u32(m4_2, m4_2))),
                    );
                    vst1q_u8(
                        dst_u8.add(80),
                        vandq_u8(outab, vreinterpretq_u8_u32(vzip2q_u32(m4_2, m4_2))),
                    );
                    vst1q_u8(
                        dst_u8.add(96),
                        vandq_u8(outcd, vreinterpretq_u8_u32(vzip1q_u32(m4_3, m4_3))),
                    );
                    vst1q_u8(
                        dst_u8.add(112),
                        vandq_u8(outef, vreinterpretq_u8_u32(vzip2q_u32(m4_3, m4_3))),
                    );
                }
            }
        }
    }

    /// Validates eight 18-byte Chinese ID candidates simultaneously using fused 8-way NEON.
    ///
    /// Uses 8-bit `vpaddq_u8` first-stage reduction (max pairwise product sum `144 <= 255`) before
    /// widening via `vpaddlq_u8`, cutting NEON reduction ops from 15 to 11 per 8-ID wave.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 8]` - Eight pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut bool` - Destination pointer with room for 8 `bool` values.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(v_zero, weights, check_tbl)` vectors.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn validate_8_neon_hoisted(
        ptrs: [*const u8; 8],
        dst: *mut bool,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t),
    ) {
        let (v_zero, weights, check_tbl): (uint8x16_t, uint8x16_t, uint8x16_t) = consts;
        unsafe {
            let d0: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[0]), v_zero);
            let d1: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[1]), v_zero);
            let m01: uint8x16_t = vmaxq_u8(d0, d1);
            let p01: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d0, weights), vmulq_u8(d1, weights)));
            let d2: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[2]), v_zero);
            let d3: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[3]), v_zero);
            let m03: uint8x16_t = vmaxq_u8(m01, vmaxq_u8(d2, d3));
            let p23: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d2, weights), vmulq_u8(d3, weights)));
            let q03: uint16x8_t = vpaddq_u16(p01, p23);
            let d4: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[4]), v_zero);
            let d5: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[5]), v_zero);
            let m45: uint8x16_t = vmaxq_u8(d4, d5);
            let p45: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d4, weights), vmulq_u8(d5, weights)));
            let d6: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[6]), v_zero);
            let d7: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[7]), v_zero);
            let m_body: uint8x16_t = vmaxq_u8(m03, vmaxq_u8(m45, vmaxq_u8(d6, d7)));
            let p67: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d6, weights), vmulq_u8(d7, weights)));
            let t0123: u64 = u64::from(read_unaligned(ptrs[0].add(16).cast::<u16>()))
                | (u64::from(read_unaligned(ptrs[1].add(16).cast::<u16>())) << 16)
                | (u64::from(read_unaligned(ptrs[2].add(16).cast::<u16>())) << 32)
                | (u64::from(read_unaligned(ptrs[3].add(16).cast::<u16>())) << 48);
            let t4567: u64 = u64::from(read_unaligned(ptrs[4].add(16).cast::<u16>()))
                | (u64::from(read_unaligned(ptrs[5].add(16).cast::<u16>())) << 16)
                | (u64::from(read_unaligned(ptrs[6].add(16).cast::<u16>())) << 32)
                | (u64::from(read_unaligned(ptrs[7].add(16).cast::<u16>())) << 48);
            let tl_lo: uint8x8_t = vreinterpret_u8_u64(vdup_n_u64(t0123));
            let tl_hi: uint8x8_t = vreinterpret_u8_u64(vdup_n_u64(t4567));
            let d16_u8: uint8x8_t = vsub_u8(vuzp1_u8(tl_lo, tl_hi), vget_low_u8(v_zero));
            let actual: uint8x8_t = vuzp2_u8(tl_lo, tl_hi);
            if vmaxvq_u8(vmaxq_u8(m_body, vcombine_u8(d16_u8, d16_u8))) > 9 {
                let mut k: usize = 0;
                while k < 8 {
                    *dst.add(k) = Self::validate_18_neon_hoisted(ptrs[k], v_zero, weights);
                    k += 1;
                }
                return;
            }
            let sums16: uint16x8_t = vpaddq_u16(q03, vpaddq_u16(p45, p67));
            let sums: uint16x8_t = vaddq_u16(sums16, vshlq_n_u16::<1>(vmovl_u8(d16_u8)));
            let q: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(sums), 2979));
            let rem: uint16x8_t = vmlsq_n_u16(sums, q, 11);
            let expected: uint8x8_t = vqtbl1_u8(check_tbl, vmovn_u16(rem));
            let ok: uint8x8_t = vand_u8(vceq_u8(expected, actual), vdup_n_u8(1));
            write_unaligned(
                dst.cast::<u64>(),
                vget_lane_u64::<0>(vreinterpret_u64_u8(ok)),
            );
        }
    }

    /// Masks 8 18-byte Chinese ID candidates via `vbslq_u8` and computes their weighted sums, max body digit, and packed tail vector.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 8]` - Eight pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut [u8; 18]` - Destination pointer with room for 8 masked 18-byte arrays.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(v_zero, weights, mask_v, v_star)` vectors.
    ///
    /// # Returns
    ///
    /// - `(uint16x8_t, uint8x16_t, uint8x16_t)` - `(body_sums, max_body_digits, packed_tails)`.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn mask_8_neon_stage(
        ptrs: [*const u8; 8],
        masked_dst: *mut [u8; 18],
        consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
    ) -> (uint16x8_t, uint8x16_t, uint8x16_t) {
        let (v_zero, weights, mask_v, v_star): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
            consts;
        unsafe {
            let r0: uint8x16_t = vld1q_u8(ptrs[0]);
            let r1: uint8x16_t = vld1q_u8(ptrs[1]);
            vst1q_u8(masked_dst.cast::<u8>(), vbslq_u8(mask_v, v_star, r0));
            vst1q_u8(masked_dst.add(1).cast::<u8>(), vbslq_u8(mask_v, v_star, r1));
            let d0: uint8x16_t = vsubq_u8(r0, v_zero);
            let d1: uint8x16_t = vsubq_u8(r1, v_zero);
            let m01: uint8x16_t = vmaxq_u8(d0, d1);
            let p01: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d0, weights), vmulq_u8(d1, weights)));
            let w0: u16 = read_unaligned(ptrs[0].add(16).cast::<u16>());
            let w1: u16 = read_unaligned(ptrs[1].add(16).cast::<u16>());
            write_unaligned(masked_dst.cast::<u8>().add(16).cast::<u16>(), w0);
            write_unaligned(masked_dst.add(1).cast::<u8>().add(16).cast::<u16>(), w1);
            let r2: uint8x16_t = vld1q_u8(ptrs[2]);
            let r3: uint8x16_t = vld1q_u8(ptrs[3]);
            vst1q_u8(masked_dst.add(2).cast::<u8>(), vbslq_u8(mask_v, v_star, r2));
            vst1q_u8(masked_dst.add(3).cast::<u8>(), vbslq_u8(mask_v, v_star, r3));
            let d2: uint8x16_t = vsubq_u8(r2, v_zero);
            let d3: uint8x16_t = vsubq_u8(r3, v_zero);
            let m03: uint8x16_t = vmaxq_u8(m01, vmaxq_u8(d2, d3));
            let p23: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d2, weights), vmulq_u8(d3, weights)));
            let q03: uint16x8_t = vpaddq_u16(p01, p23);
            let w2: u16 = read_unaligned(ptrs[2].add(16).cast::<u16>());
            let w3: u16 = read_unaligned(ptrs[3].add(16).cast::<u16>());
            write_unaligned(masked_dst.add(2).cast::<u8>().add(16).cast::<u16>(), w2);
            write_unaligned(masked_dst.add(3).cast::<u8>().add(16).cast::<u16>(), w3);
            let r4: uint8x16_t = vld1q_u8(ptrs[4]);
            let r5: uint8x16_t = vld1q_u8(ptrs[5]);
            vst1q_u8(masked_dst.add(4).cast::<u8>(), vbslq_u8(mask_v, v_star, r4));
            vst1q_u8(masked_dst.add(5).cast::<u8>(), vbslq_u8(mask_v, v_star, r5));
            let d4: uint8x16_t = vsubq_u8(r4, v_zero);
            let d5: uint8x16_t = vsubq_u8(r5, v_zero);
            let m45: uint8x16_t = vmaxq_u8(d4, d5);
            let p45: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d4, weights), vmulq_u8(d5, weights)));
            let w4: u16 = read_unaligned(ptrs[4].add(16).cast::<u16>());
            let w5: u16 = read_unaligned(ptrs[5].add(16).cast::<u16>());
            write_unaligned(masked_dst.add(4).cast::<u8>().add(16).cast::<u16>(), w4);
            write_unaligned(masked_dst.add(5).cast::<u8>().add(16).cast::<u16>(), w5);
            let r6: uint8x16_t = vld1q_u8(ptrs[6]);
            let r7: uint8x16_t = vld1q_u8(ptrs[7]);
            vst1q_u8(masked_dst.add(6).cast::<u8>(), vbslq_u8(mask_v, v_star, r6));
            vst1q_u8(masked_dst.add(7).cast::<u8>(), vbslq_u8(mask_v, v_star, r7));
            let d6: uint8x16_t = vsubq_u8(r6, v_zero);
            let d7: uint8x16_t = vsubq_u8(r7, v_zero);
            let m_body: uint8x16_t = vmaxq_u8(m03, vmaxq_u8(m45, vmaxq_u8(d6, d7)));
            let p67: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d6, weights), vmulq_u8(d7, weights)));
            let w6: u16 = read_unaligned(ptrs[6].add(16).cast::<u16>());
            let w7: u16 = read_unaligned(ptrs[7].add(16).cast::<u16>());
            write_unaligned(masked_dst.add(6).cast::<u8>().add(16).cast::<u16>(), w6);
            write_unaligned(masked_dst.add(7).cast::<u8>().add(16).cast::<u16>(), w7);
            let t0123: u64 = u64::from(w0)
                | (u64::from(w1) << 16)
                | (u64::from(w2) << 32)
                | (u64::from(w3) << 48);
            let t4567: u64 = u64::from(w4)
                | (u64::from(w5) << 16)
                | (u64::from(w6) << 32)
                | (u64::from(w7) << 48);
            let tl: uint8x16_t =
                vreinterpretq_u8_u64(vsetq_lane_u64::<1>(t4567, vdupq_n_u64(t0123)));
            (vpaddq_u16(q03, vpaddq_u16(p45, p67)), m_body, tl)
        }
    }

    /// Validates and masks sixteen 18-byte Chinese ID candidates simultaneously in NEON using a single
    /// `vmaxvq_u8` digit gate, single `vqtbl1q_u8` check lookup, and one 16-byte `vst1q_u8` validity store.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 16]` - Sixteen pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut [u8; 18]` - Destination pointer with room for 16 masked 18-byte arrays.
    /// - `*mut bool` - Destination pointer with room for 16 validity booleans.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(v_zero, weights, check_tbl, mask_v, v_star)` vectors.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn mask_16_neon_hoisted(
        ptrs: [*const u8; 16],
        masked_dst: *mut [u8; 18],
        valid_dst: *mut bool,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
    ) {
        let (v_zero, weights, check_tbl, mask_v, v_star): (
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
        ) = consts;
        unsafe {
            let stage_consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
                (v_zero, weights, mask_v, v_star);
            let (sums_lo, m_lo, tl_lo): (uint16x8_t, uint8x16_t, uint8x16_t) =
                Self::mask_8_neon_stage(
                    [
                        ptrs[0], ptrs[1], ptrs[2], ptrs[3], ptrs[4], ptrs[5], ptrs[6], ptrs[7],
                    ],
                    masked_dst,
                    stage_consts,
                );
            let (sums_hi, m_hi, tl_hi): (uint16x8_t, uint8x16_t, uint8x16_t) =
                Self::mask_8_neon_stage(
                    [
                        ptrs[8], ptrs[9], ptrs[10], ptrs[11], ptrs[12], ptrs[13], ptrs[14],
                        ptrs[15],
                    ],
                    masked_dst.add(8),
                    stage_consts,
                );
            let d16_16: uint8x16_t = vsubq_u8(vuzp1q_u8(tl_lo, tl_hi), v_zero);
            let actual_16: uint8x16_t = vuzp2q_u8(tl_lo, tl_hi);
            if vmaxvq_u8(vmaxq_u8(vmaxq_u8(m_lo, m_hi), d16_16)) > 9 {
                let mut k: usize = 0;
                while k < 16 {
                    *valid_dst.add(k) = Self::validate_18_neon_hoisted(ptrs[k], v_zero, weights);
                    k += 1;
                }
                return;
            }
            let s_lo: uint16x8_t =
                vaddq_u16(sums_lo, vshlq_n_u16::<1>(vmovl_u8(vget_low_u8(d16_16))));
            let s_hi: uint16x8_t =
                vaddq_u16(sums_hi, vshlq_n_u16::<1>(vmovl_u8(vget_high_u8(d16_16))));
            let q_lo: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(s_lo), 2979));
            let q_hi: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(s_hi), 2979));
            let rem_lo: uint16x8_t = vmlsq_n_u16(s_lo, q_lo, 11);
            let rem_hi: uint16x8_t = vmlsq_n_u16(s_hi, q_hi, 11);
            let rem_16: uint8x16_t = vcombine_u8(vmovn_u16(rem_lo), vmovn_u16(rem_hi));
            let expected: uint8x16_t = vqtbl1q_u8(check_tbl, rem_16);
            let ok: uint8x16_t = vandq_u8(vceqq_u8(expected, actual_16), vdupq_n_u8(1));
            vst1q_u8(valid_dst.cast::<u8>(), ok);
        }
    }

    /// Fuses 8-way NEON validation with single-instruction `vbslq_u8` masking using 8-bit `vpaddq_u8` reduction.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 8]` - Eight pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut [u8; 18]` - Destination pointer with room for 8 masked 18-byte arrays.
    /// - `*mut bool` - Destination pointer with room for 8 validity booleans.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(v_zero, weights, check_tbl, mask_v, v_star)` vectors.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn mask_8_neon_hoisted(
        ptrs: [*const u8; 8],
        masked_dst: *mut [u8; 18],
        valid_dst: *mut bool,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
    ) {
        let (v_zero, weights, check_tbl, mask_v, v_star): (
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
        ) = consts;
        unsafe {
            let (sums16, m_body, tl): (uint16x8_t, uint8x16_t, uint8x16_t) =
                Self::mask_8_neon_stage(ptrs, masked_dst, (v_zero, weights, mask_v, v_star));
            let tl_lo: uint8x8_t = vget_low_u8(tl);
            let tl_hi: uint8x8_t = vget_high_u8(tl);
            let d16_u8: uint8x8_t = vsub_u8(vuzp1_u8(tl_lo, tl_hi), vget_low_u8(v_zero));
            let actual: uint8x8_t = vuzp2_u8(tl_lo, tl_hi);
            if vmaxvq_u8(vmaxq_u8(m_body, vcombine_u8(d16_u8, d16_u8))) > 9 {
                let mut k: usize = 0;
                while k < 8 {
                    *valid_dst.add(k) = Self::validate_18_neon_hoisted(ptrs[k], v_zero, weights);
                    k += 1;
                }
                return;
            }
            let sums: uint16x8_t = vaddq_u16(sums16, vshlq_n_u16::<1>(vmovl_u8(d16_u8)));
            let q: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(sums), 2979));
            let rem: uint16x8_t = vmlsq_n_u16(sums, q, 11);
            let expected: uint8x8_t = vqtbl1_u8(check_tbl, vmovn_u16(rem));
            let ok: uint8x8_t = vand_u8(vceq_u8(expected, actual), vdup_n_u8(1));
            write_unaligned(
                valid_dst.cast::<u64>(),
                vget_lane_u64::<0>(vreinterpret_u64_u8(ok)),
            );
        }
    }

    /// Validates four 18-byte Chinese ID candidates simultaneously in NEON using pairwise `vpaddlq_u8`
    /// reduction, `vqdmulhq_n_s16` magic mod-11, and `vqtbl1_u8` check-code lookup, emitting 4 packed
    /// `bool` bytes in a single unaligned `u32` store.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 4]` - Four pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut bool` - Destination pointer with room for 4 `bool` values.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(v_zero, weights, check_tbl)` vectors.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn validate_4_neon_hoisted(
        ptrs: [*const u8; 4],
        dst: *mut bool,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t),
    ) {
        let (v_zero, weights, check_tbl): (uint8x16_t, uint8x16_t, uint8x16_t) = consts;
        unsafe {
            let p0: *const u8 = ptrs[0];
            let p1: *const u8 = ptrs[1];
            let p2: *const u8 = ptrs[2];
            let p3: *const u8 = ptrs[3];
            let d0: uint8x16_t = vsubq_u8(vld1q_u8(p0), v_zero);
            let d1: uint8x16_t = vsubq_u8(vld1q_u8(p1), v_zero);
            let d2: uint8x16_t = vsubq_u8(vld1q_u8(p2), v_zero);
            let d3: uint8x16_t = vsubq_u8(vld1q_u8(p3), v_zero);
            let max_16: u8 = vmaxvq_u8(vmaxq_u8(vmaxq_u8(d0, d1), vmaxq_u8(d2, d3)));
            let tail0: u16 = read_unaligned(p0.add(16).cast::<u16>());
            let tail1: u16 = read_unaligned(p1.add(16).cast::<u16>());
            let tail2: u16 = read_unaligned(p2.add(16).cast::<u16>());
            let tail3: u16 = read_unaligned(p3.add(16).cast::<u16>());
            let t0: u8 = (tail0 as u8).wrapping_sub(ASCII_ZERO);
            let t1: u8 = (tail1 as u8).wrapping_sub(ASCII_ZERO);
            let t2: u8 = (tail2 as u8).wrapping_sub(ASCII_ZERO);
            let t3: u8 = (tail3 as u8).wrapping_sub(ASCII_ZERO);
            if max_16.max(t0.max(t1).max(t2.max(t3))) > 9 {
                *dst = Self::validate_18_neon_hoisted(p0, v_zero, weights);
                *dst.add(1) = Self::validate_18_neon_hoisted(p1, v_zero, weights);
                *dst.add(2) = Self::validate_18_neon_hoisted(p2, v_zero, weights);
                *dst.add(3) = Self::validate_18_neon_hoisted(p3, v_zero, weights);
                return;
            }
            let s0: uint16x8_t = vpaddlq_u8(vmulq_u8(d0, weights));
            let s1: uint16x8_t = vpaddlq_u8(vmulq_u8(d1, weights));
            let s2: uint16x8_t = vpaddlq_u8(vmulq_u8(d2, weights));
            let s3: uint16x8_t = vpaddlq_u8(vmulq_u8(d3, weights));
            let s0123: uint16x8_t = vpaddq_u16(vpaddq_u16(s0, s1), vpaddq_u16(s2, s3));
            let sums16: uint16x8_t = vpaddq_u16(s0123, s0123);
            let d16_packed: u64 = u64::from(t0)
                | (u64::from(t1) << 16)
                | (u64::from(t2) << 32)
                | (u64::from(t3) << 48);
            let d16_v: uint16x8_t = vreinterpretq_u16_u64(vdupq_n_u64(d16_packed));
            let sums: uint16x8_t = vaddq_u16(sums16, vshlq_n_u16::<1>(d16_v));
            let q: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(sums), 2979));
            let rem: uint16x8_t = vmlsq_n_u16(sums, q, 11);
            let expected: uint8x8_t = vqtbl1_u8(check_tbl, vmovn_u16(rem));
            let chk_u32: u32 = u32::from_le_bytes([
                (tail0 >> 8) as u8,
                (tail1 >> 8) as u8,
                (tail2 >> 8) as u8,
                (tail3 >> 8) as u8,
            ]);
            let actual: uint8x8_t = vreinterpret_u8_u32(vdup_n_u32(chk_u32));
            let eq: uint8x8_t = vand_u8(vceq_u8(expected, actual), vdup_n_u8(1));
            let packed: u32 = vget_lane_u32::<0>(vreinterpret_u32_u8(eq));
            write_unaligned(dst.cast::<u32>(), packed);
        }
    }

    /// Extracts `ChineseIdInfo` from a validated 18-byte ASCII ID pointer using two 64-bit SWAR loads
    /// and branchless leap-year day clamping, executing on scalar ALUs in parallel with NEON validation.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to 18 validated ASCII bytes.
    /// - `u8` - Validated 17th digit (`0..=9`) determining gender parity.
    ///
    /// # Returns
    ///
    /// - `Option<ChineseIdInfo>` - Parsed ID info when birth year, month, and calendar day are valid.
    #[inline(always)]
    unsafe fn parse_validated_18_swar(ptr: *const u8, d16: u8) -> Option<ChineseIdInfo> {
        let reg_w: u64 = u64::from_le(unsafe { read_unaligned(ptr.cast::<u64>()) })
            .wrapping_sub(0x3030_3030_3030_3030);
        let date_w: u64 = u64::from_le(unsafe { read_unaligned(ptr.add(6).cast::<u64>()) })
            .wrapping_sub(0x3030_3030_3030_3030);
        let dp: u64 =
            ((date_w & 0x00FF_00FF_00FF_00FF) * 10) + ((date_w >> 8) & 0x00FF_00FF_00FF_00FF);
        let y01: u16 = (dp & 0xFF) as u16;
        let y23: u16 = ((dp >> 16) & 0xFF) as u16;
        let birth_month: u8 = ((dp >> 32) & 0xFF) as u8;
        let birth_day: u8 = ((dp >> 48) & 0xFF) as u8;
        let birth_year: u16 = y01 * 100 + y23;
        if (birth_year.wrapping_sub(MIN_BIRTH_YEAR) > (MAX_BIRTH_YEAR - MIN_BIRTH_YEAR))
            | (birth_month.wrapping_sub(1) >= 12)
        {
            return None;
        }
        let is_leap_feb: u8 = u8::from(
            (birth_month == 2)
                & ((birth_year & 3) == 0)
                & (birth_year != 1900)
                & (birth_year != 2100),
        );
        let max_day: u8 =
            unsafe { *DAYS_IN_MONTH.get_unchecked((birth_month - 1) as usize) } + is_leap_feb;
        if (birth_day == 0) | (birth_day > max_day) {
            return None;
        }
        let rp: u64 = ((reg_w & 0x00FF_00FF_00FF) * 10) + ((reg_w >> 8) & 0x00FF_00FF_00FF);
        let region_code: u32 = ((rp & 0xFF) as u32 * 100 + ((rp >> 16) & 0xFF) as u32) * 100
            + ((rp >> 32) & 0xFF) as u32;
        Some(ChineseIdInfo::new_packed(
            region_code,
            birth_year,
            birth_month,
            birth_day,
            (d16 & 1) == 1,
        ))
    }

    /// Cold fallback for 8-way NEON batch parsing when any of the eight IDs contains a non-digit byte.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 8]` - Eight pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut Option<ChineseIdInfo>` - Destination pointer with room for 8 `Option<ChineseIdInfo>` values.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    unsafe fn parse_8_neon_slow(ptrs: [*const u8; 8], dst: *mut Option<ChineseIdInfo>) {
        unsafe {
            let v_zero: uint8x16_t = vdupq_n_u8(ASCII_ZERO);
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            let mut k: usize = 0;
            while k < 8 {
                dst.add(k)
                    .write(Self::parse_18_neon_hoisted(ptrs[k], v_zero, weights));
                k += 1;
            }
        }
    }

    /// Parses eight 18-byte Chinese ID candidates simultaneously in a fused 8-wide NEON pipeline.
    ///
    /// Amortizes `vmaxvq_u8` across 8 IDs, packs all 8 checksums into one full `uint16x8_t`,
    /// transposes all 8 2-digit pair vectors via `vqtbl4q_u8`, validates all 8 calendar dates and
    /// leap years in full 8-lane `uint8x8_t` / `uint16x8_t` vectors, and writes 64 bytes of packed
    /// `Option<ChineseIdInfo>` (`NonZeroU64`) slots directly to `dst`.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 8]` - Eight pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut Option<ChineseIdInfo>` - Destination pointer with room for 8 `Option<ChineseIdInfo>` values.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(v_zero, weights, check_tbl, pair_w, dim_tbl)` vectors.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn parse_8_neon_hoisted(
        ptrs: [*const u8; 8],
        dst: *mut Option<ChineseIdInfo>,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
    ) {
        let (v_zero, weights, check_tbl, pair_w, dim_tbl): (
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
        ) = consts;
        unsafe {
            let d0: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[0]), v_zero);
            let d1: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[1]), v_zero);
            let m01: uint8x16_t = vmaxq_u8(d0, d1);
            let p01: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d0, weights), vmulq_u8(d1, weights)));
            let u01: uint8x16_t = vpaddq_u8(vmulq_u8(d0, pair_w), vmulq_u8(d1, pair_w));
            let d2: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[2]), v_zero);
            let d3: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[3]), v_zero);
            let m03: uint8x16_t = vmaxq_u8(m01, vmaxq_u8(d2, d3));
            let p23: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d2, weights), vmulq_u8(d3, weights)));
            let u23: uint8x16_t = vpaddq_u8(vmulq_u8(d2, pair_w), vmulq_u8(d3, pair_w));
            let q03: uint16x8_t = vpaddq_u16(p01, p23);
            let d4: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[4]), v_zero);
            let d5: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[5]), v_zero);
            let m45: uint8x16_t = vmaxq_u8(d4, d5);
            let p45: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d4, weights), vmulq_u8(d5, weights)));
            let u45: uint8x16_t = vpaddq_u8(vmulq_u8(d4, pair_w), vmulq_u8(d5, pair_w));
            let d6: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[6]), v_zero);
            let d7: uint8x16_t = vsubq_u8(vld1q_u8(ptrs[7]), v_zero);
            let m_body: uint8x16_t = vmaxq_u8(m03, vmaxq_u8(m45, vmaxq_u8(d6, d7)));
            let p67: uint16x8_t =
                vpaddlq_u8(vpaddq_u8(vmulq_u8(d6, weights), vmulq_u8(d7, weights)));
            let u67: uint8x16_t = vpaddq_u8(vmulq_u8(d6, pair_w), vmulq_u8(d7, pair_w));
            let t0123: u64 = u64::from(read_unaligned(ptrs[0].add(16).cast::<u16>()))
                | (u64::from(read_unaligned(ptrs[1].add(16).cast::<u16>())) << 16)
                | (u64::from(read_unaligned(ptrs[2].add(16).cast::<u16>())) << 32)
                | (u64::from(read_unaligned(ptrs[3].add(16).cast::<u16>())) << 48);
            let t4567: u64 = u64::from(read_unaligned(ptrs[4].add(16).cast::<u16>()))
                | (u64::from(read_unaligned(ptrs[5].add(16).cast::<u16>())) << 16)
                | (u64::from(read_unaligned(ptrs[6].add(16).cast::<u16>())) << 32)
                | (u64::from(read_unaligned(ptrs[7].add(16).cast::<u16>())) << 48);
            let tl_lo: uint8x8_t = vreinterpret_u8_u64(vdup_n_u64(t0123));
            let tl_hi: uint8x8_t = vreinterpret_u8_u64(vdup_n_u64(t4567));
            let d16_u8: uint8x8_t = vsub_u8(vuzp1_u8(tl_lo, tl_hi), vget_low_u8(v_zero));
            let actual: uint8x8_t = vuzp2_u8(tl_lo, tl_hi);
            let max_all: u8 = vmaxvq_u8(vmaxq_u8(m_body, vcombine_u8(d16_u8, d16_u8)));
            if max_all > 9 {
                Self::parse_8_neon_slow(ptrs, dst);
                return;
            }
            let sums16: uint16x8_t = vpaddq_u16(q03, vpaddq_u16(p45, p67));
            let sums: uint16x8_t = vaddq_u16(sums16, vshlq_n_u16::<1>(vmovl_u8(d16_u8)));
            let q: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(sums), 2979));
            let rem: uint16x8_t = vmlsq_n_u16(sums, q, 11);
            let expected: uint8x8_t = vqtbl1_u8(check_tbl, vmovn_u16(rem));
            let chk_eq: uint8x8_t = vceq_u8(expected, actual);
            let a0: uint8x16_t = vzip1q_u8(u01, u23);
            let a1: uint8x16_t = vzip2q_u8(u01, u23);
            let a2: uint8x16_t = vzip1q_u8(u45, u67);
            let a3: uint8x16_t = vzip2q_u8(u45, u67);
            let b0: uint32x4_t = vreinterpretq_u32_u8(vzip1q_u8(a0, a1));
            let b1: uint32x4_t = vreinterpretq_u32_u8(vzip2q_u8(a0, a1));
            let b2: uint32x4_t = vreinterpretq_u32_u8(vzip1q_u8(a2, a3));
            let b3: uint32x4_t = vreinterpretq_u32_u8(vzip2q_u8(a2, a3));
            let r01_23: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(b0, b2));
            let r45_y01: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(b0, b2));
            let y23_mon: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(b1, b3));
            let day_seq: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(b1, b3));
            let r45_u8: uint8x8_t = vget_low_u8(r45_y01);
            let y01: uint8x8_t = vget_high_u8(r45_y01);
            let y23: uint8x8_t = vget_low_u8(y23_mon);
            let months: uint8x8_t = vget_high_u8(y23_mon);
            let days: uint8x8_t = vget_low_u8(day_seq);
            let years: uint16x8_t = vmlaq_n_u16(vmovl_u8(y23), vmovl_u8(y01), 100);
            let year_ok: uint16x8_t = vcleq_u16(
                vsubq_u16(years, vdupq_n_u16(MIN_BIRTH_YEAR)),
                vdupq_n_u16(MAX_BIRTH_YEAR - MIN_BIRTH_YEAR),
            );
            let base_max: uint8x8_t = vqtbl1_u8(dim_tbl, vsub_u8(months, vdup_n_u8(1)));
            let is_div4: uint8x8_t = vceq_u8(vand_u8(y23, vdup_n_u8(3)), vdup_n_u8(0));
            let is_feb: uint8x8_t = vceq_u8(months, vdup_n_u8(2));
            let is_nonleap_century: uint8x8_t =
                vand_u8(vceq_u8(y23, vdup_n_u8(0)), vtst_u8(y01, vdup_n_u8(1)));
            let leap_u8: uint8x8_t = vbic_u8(vand_u8(is_div4, is_feb), is_nonleap_century);
            let max_days: uint8x8_t = vsub_u8(base_max, leap_u8);
            let day_ok: uint8x8_t = vand_u8(vcgt_u8(days, vdup_n_u8(0)), vcle_u8(days, max_days));
            let all_ok: uint8x8_t = vand_u8(vand_u8(chk_eq, day_ok), vmovn_u16(year_ok));
            let r0123: uint16x8_t = vmlaq_n_u16(
                vmovl_u8(vget_high_u8(r01_23)),
                vmovl_u8(vget_low_u8(r01_23)),
                100,
            );
            let r45_16: uint16x8_t = vmovl_u8(r45_u8);
            let reg_lo: uint32x4_t =
                vmlal_n_u16(vmovl_u16(vget_low_u16(r45_16)), vget_low_u16(r0123), 100);
            let reg_hi: uint32x4_t =
                vmlal_n_u16(vmovl_u16(vget_high_u16(r45_16)), vget_high_u16(r0123), 100);
            #[cfg(target_endian = "little")]
            {
                const _: () = assert!(
                    size_of::<Option<ChineseIdInfo>>() == size_of::<u64>()
                        && align_of::<Option<ChineseIdInfo>>() == align_of::<u64>()
                );
                let day_gender: uint8x8_t = vorr_u8(days, vshl_n_u8::<7>(d16_u8));
                let md_u16: uint16x8_t = vreinterpretq_u16_u8(vcombine_u8(
                    vzip1_u8(months, day_gender),
                    vzip2_u8(months, day_gender),
                ));
                let hi_lo: uint32x4_t = vreinterpretq_u32_u16(vzip1q_u16(years, md_u16));
                let hi_hi: uint32x4_t = vreinterpretq_u32_u16(vzip2q_u16(years, md_u16));
                let out01: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(reg_lo, hi_lo));
                let out23: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(reg_lo, hi_lo));
                let out45: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(reg_hi, hi_hi));
                let out67: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(reg_hi, hi_hi));
                let dst_u8: *mut u8 = dst.cast::<u8>();
                if vminv_u8(all_ok) != 0 {
                    vst1q_u8(dst_u8, out01);
                    vst1q_u8(dst_u8.add(16), out23);
                    vst1q_u8(dst_u8.add(32), out45);
                    vst1q_u8(dst_u8.add(48), out67);
                } else {
                    let ok16: uint8x16_t = vcombine_u8(all_ok, all_ok);
                    let m2: uint16x8_t = vreinterpretq_u16_u8(vzip1q_u8(ok16, ok16));
                    let m4_lo: uint32x4_t = vreinterpretq_u32_u16(vzip1q_u16(m2, m2));
                    let m4_hi: uint32x4_t = vreinterpretq_u32_u16(vzip2q_u16(m2, m2));
                    let mask01: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(m4_lo, m4_lo));
                    let mask23: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(m4_lo, m4_lo));
                    let mask45: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(m4_hi, m4_hi));
                    let mask67: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(m4_hi, m4_hi));
                    vst1q_u8(dst_u8, vandq_u8(out01, mask01));
                    vst1q_u8(dst_u8.add(16), vandq_u8(out23, mask23));
                    vst1q_u8(dst_u8.add(32), vandq_u8(out45, mask45));
                    vst1q_u8(dst_u8.add(48), vandq_u8(out67, mask67));
                }
            }
        }
    }

    /// Cold fallback for 4-way NEON batch parsing when any of the four IDs contains a non-digit byte.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - First 18-byte candidate pointer.
    /// - `*const u8` - Second 18-byte candidate pointer.
    /// - `*const u8` - Third 18-byte candidate pointer.
    /// - `*const u8` - Fourth 18-byte candidate pointer.
    /// - `*mut Option<ChineseIdInfo>` - Destination pointer with room for 4 `Option<ChineseIdInfo>` values.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    unsafe fn parse_4_neon_slow(
        p0: *const u8,
        p1: *const u8,
        p2: *const u8,
        p3: *const u8,
        dst: *mut Option<ChineseIdInfo>,
    ) {
        unsafe {
            let v_zero: uint8x16_t = vdupq_n_u8(ASCII_ZERO);
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            dst.write(Self::parse_18_neon_hoisted(p0, v_zero, weights));
            dst.add(1)
                .write(Self::parse_18_neon_hoisted(p1, v_zero, weights));
            dst.add(2)
                .write(Self::parse_18_neon_hoisted(p2, v_zero, weights));
            dst.add(3)
                .write(Self::parse_18_neon_hoisted(p3, v_zero, weights));
        }
    }

    /// Parses one 18-byte candidate using hoisted NEON checksum validation plus SWAR date/region extraction.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to 18 candidate ASCII bytes.
    /// - `uint8x16_t` - Broadcast `b'0'` vector.
    /// - `uint8x16_t` - Loaded 16-byte `WEIGHTS[0..16]` vector.
    ///
    /// # Returns
    ///
    /// - `Option<ChineseIdInfo>` - Parsed ID info when digits, checksum, and calendar date are valid.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn parse_18_neon_hoisted(
        ptr: *const u8,
        v_zero: uint8x16_t,
        weights: uint8x16_t,
    ) -> Option<ChineseIdInfo> {
        if unsafe { Self::validate_18_neon_hoisted(ptr, v_zero, weights) } {
            let d16: u8 = unsafe { *ptr.add(16) }.wrapping_sub(ASCII_ZERO);
            unsafe { Self::parse_validated_18_swar(ptr, d16) }
        } else {
            None
        }
    }

    /// Parses four 18-byte Chinese ID candidates simultaneously by overlapping 4-way NEON checksum
    /// verification with zero-crossing 64-bit SWAR date and region extraction on scalar ALU ports.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 4]` - Four pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut Option<ChineseIdInfo>` - Destination pointer with room for 4 `Option<ChineseIdInfo>` values.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(v_zero, weights, check_tbl)` vectors.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn parse_4_neon_hoisted(
        ptrs: [*const u8; 4],
        dst: *mut Option<ChineseIdInfo>,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t),
    ) {
        let (v_zero, weights, check_tbl): (uint8x16_t, uint8x16_t, uint8x16_t) = consts;
        unsafe {
            let p0: *const u8 = ptrs[0];
            let p1: *const u8 = ptrs[1];
            let p2: *const u8 = ptrs[2];
            let p3: *const u8 = ptrs[3];
            let d0: uint8x16_t = vsubq_u8(vld1q_u8(p0), v_zero);
            let d1: uint8x16_t = vsubq_u8(vld1q_u8(p1), v_zero);
            let d2: uint8x16_t = vsubq_u8(vld1q_u8(p2), v_zero);
            let d3: uint8x16_t = vsubq_u8(vld1q_u8(p3), v_zero);
            let max_16: u8 = vmaxvq_u8(vmaxq_u8(vmaxq_u8(d0, d1), vmaxq_u8(d2, d3)));
            let tail0: u16 = read_unaligned(p0.add(16).cast::<u16>());
            let tail1: u16 = read_unaligned(p1.add(16).cast::<u16>());
            let tail2: u16 = read_unaligned(p2.add(16).cast::<u16>());
            let tail3: u16 = read_unaligned(p3.add(16).cast::<u16>());
            let t0: u8 = (tail0 as u8).wrapping_sub(ASCII_ZERO);
            let t1: u8 = (tail1 as u8).wrapping_sub(ASCII_ZERO);
            let t2: u8 = (tail2 as u8).wrapping_sub(ASCII_ZERO);
            let t3: u8 = (tail3 as u8).wrapping_sub(ASCII_ZERO);
            if max_16.max(t0.max(t1).max(t2.max(t3))) > 9 {
                Self::parse_4_neon_slow(p0, p1, p2, p3, dst);
                return;
            }
            let s0: uint16x8_t = vpaddlq_u8(vmulq_u8(d0, weights));
            let s1: uint16x8_t = vpaddlq_u8(vmulq_u8(d1, weights));
            let s2: uint16x8_t = vpaddlq_u8(vmulq_u8(d2, weights));
            let s3: uint16x8_t = vpaddlq_u8(vmulq_u8(d3, weights));
            let s0123: uint16x8_t = vpaddq_u16(vpaddq_u16(s0, s1), vpaddq_u16(s2, s3));
            let sums16: uint16x8_t = vpaddq_u16(s0123, s0123);
            let d16_packed: u64 = u64::from(t0)
                | (u64::from(t1) << 16)
                | (u64::from(t2) << 32)
                | (u64::from(t3) << 48);
            let d16_v: uint16x8_t = vreinterpretq_u16_u64(vdupq_n_u64(d16_packed));
            let sums: uint16x8_t = vaddq_u16(sums16, vshlq_n_u16::<1>(d16_v));
            let q: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_n_s16(vreinterpretq_s16_u16(sums), 2979));
            let rem: uint16x8_t = vmlsq_n_u16(sums, q, 11);
            let expected: uint8x8_t = vqtbl1_u8(check_tbl, vmovn_u16(rem));
            let chk_u32: u32 = u32::from_le_bytes([
                (tail0 >> 8) as u8,
                (tail1 >> 8) as u8,
                (tail2 >> 8) as u8,
                (tail3 >> 8) as u8,
            ]);
            let actual: uint8x8_t = vreinterpret_u8_u32(vdup_n_u32(chk_u32));
            let chk_eq: uint8x8_t = vceq_u8(expected, actual);
            let pair_w: uint8x16_t = vld1q_u8(PAIR_WEIGHTS_16.as_ptr());
            let pair0: uint16x8_t = vpaddlq_u8(vmulq_u8(d0, pair_w));
            let pair1: uint16x8_t = vpaddlq_u8(vmulq_u8(d1, pair_w));
            let pair2: uint16x8_t = vpaddlq_u8(vmulq_u8(d2, pair_w));
            let pair3: uint16x8_t = vpaddlq_u8(vmulq_u8(d3, pair_w));
            let p01: uint8x16_t =
                vuzp1q_u8(vreinterpretq_u8_u16(pair0), vreinterpretq_u8_u16(pair1));
            let p23: uint8x16_t =
                vuzp1q_u8(vreinterpretq_u8_u16(pair2), vreinterpretq_u8_u16(pair3));
            let p_tbl: uint8x16x2_t = uint8x16x2_t(p01, p23);
            let r_cols: uint8x16_t = vqtbl2q_u8(p_tbl, vld1q_u8(IDX_REGION_16.as_ptr()));
            let d_cols: uint8x16_t = vqtbl2q_u8(p_tbl, vld1q_u8(IDX_DATE_16.as_ptr()));
            let y01_y23_u8: uint8x8_t = vget_low_u8(d_cols);
            let y01_23: uint16x8_t = vmovl_u8(y01_y23_u8);
            let years: uint16x4_t = vmla_n_u16(vget_high_u16(y01_23), vget_low_u16(y01_23), 100);
            let year_ok: uint16x4_t = vcle_u16(
                vsub_u16(years, vdup_n_u16(MIN_BIRTH_YEAR)),
                vdup_n_u16(MAX_BIRTH_YEAR - MIN_BIRTH_YEAR),
            );
            let mon_day: uint8x8_t = vget_high_u8(d_cols);
            let mon_m1: uint8x8_t = vsub_u8(mon_day, vdup_n_u8(1));
            let base_max: uint8x8_t = vqtbl1_u8(vld1q_u8(DAYS_IN_MONTH_16.as_ptr()), mon_m1);
            let y23_u8: uint8x8_t = vext_u8::<4>(y01_y23_u8, y01_y23_u8);
            let is_div4: uint8x8_t = vceq_u8(vand_u8(y23_u8, vdup_n_u8(3)), vdup_n_u8(0));
            let is_feb: uint8x8_t = vceq_u8(mon_day, vdup_n_u8(2));
            let is_nonleap_century: uint8x8_t = vand_u8(
                vceq_u8(y23_u8, vdup_n_u8(0)),
                vtst_u8(y01_y23_u8, vdup_n_u8(1)),
            );
            let leap_u8: uint8x8_t = vbic_u8(vand_u8(is_div4, is_feb), is_nonleap_century);
            let max_days: uint8x8_t = vsub_u8(base_max, leap_u8);
            let days: uint8x8_t = vext_u8::<4>(mon_day, mon_day);
            let day_ok: uint8x8_t = vand_u8(vcgt_u8(days, vdup_n_u8(0)), vcle_u8(days, max_days));
            let yr_ok_u8: uint8x8_t =
                vuzp1_u8(vreinterpret_u8_u16(year_ok), vreinterpret_u8_u16(year_ok));
            let all_ok: uint8x8_t = vand_u8(vand_u8(chk_eq, day_ok), yr_ok_u8);
            let r01_23: uint16x8_t = vmovl_u8(vget_low_u8(r_cols));
            let r45: uint16x4_t = vreinterpret_u16_u8(vget_high_u8(r_cols));
            let r0123: uint16x4_t = vmla_n_u16(vget_high_u16(r01_23), vget_low_u16(r01_23), 100);
            let regions: uint32x4_t = vmlal_n_u16(vmovl_u16(r45), r0123, 100);
            #[cfg(target_endian = "little")]
            {
                const _: () = assert!(
                    size_of::<Option<ChineseIdInfo>>() == size_of::<u64>()
                        && align_of::<Option<ChineseIdInfo>>() == align_of::<u64>()
                );
                let gender_u8: uint8x8_t = vshl_n_u8::<7>(vmovn_u16(d16_v));
                let day_gender: uint8x8_t = vorr_u8(days, gender_u8);
                let md_u16: uint16x4_t = vreinterpret_u16_u8(vzip1_u8(mon_day, day_gender));
                let hi01: uint16x4_t = vzip1_u16(years, md_u16);
                let hi23: uint16x4_t = vzip2_u16(years, md_u16);
                let hi_words: uint32x4_t = vreinterpretq_u32_u16(vcombine_u16(hi01, hi23));
                let out01: uint8x16_t = vreinterpretq_u8_u32(vzip1q_u32(regions, hi_words));
                let out23: uint8x16_t = vreinterpretq_u8_u32(vzip2q_u32(regions, hi_words));
                let ok16: uint8x16_t = vcombine_u8(all_ok, all_ok);
                let mask01: uint8x16_t = vqtbl1q_u8(ok16, vld1q_u8(MASK_EXPAND_01.as_ptr()));
                let mask23: uint8x16_t = vqtbl1q_u8(ok16, vld1q_u8(MASK_EXPAND_23.as_ptr()));
                let dst_u8: *mut u8 = dst.cast::<u8>();
                vst1q_u8(dst_u8, vandq_u8(out01, mask01));
                vst1q_u8(dst_u8.add(16), vandq_u8(out23, mask23));
            }
        }
    }

    /// Returns whether runtime CPU detection confirms x86_64 AVX2 support.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when AVX2 is available.
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "avx2"))]
    #[cfg(not(debug_assertions))]
    #[inline(always)]
    fn has_x86_avx2() -> bool {
        is_x86_feature_detected!("avx2")
    }

    /// Returns whether runtime CPU detection confirms x86_64 AVX-512F and AVX-512BW support.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both AVX-512F and AVX-512BW are available.
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "avx512bw"))]
    #[cfg(not(debug_assertions))]
    #[inline(always)]
    fn has_x86_avx512bw() -> bool {
        is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("avx512bw")
    }

    /// Packs four 16-byte ID prefixes into one 512-bit AVX-512 register.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to ID 0 (at least 16 readable bytes).
    /// - `*const u8` - Pointer to ID 1 (at least 16 readable bytes).
    /// - `*const u8` - Pointer to ID 2 (at least 16 readable bytes).
    /// - `*const u8` - Pointer to ID 3 (at least 16 readable bytes).
    ///
    /// # Returns
    ///
    /// - `__m512i` - 512-bit register holding `[id0, id1, id2, id3]` in 128-bit lanes `0..4`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512bw", not(debug_assertions)))]
    #[target_feature(enable = "avx512f,avx512bw")]
    #[inline]
    unsafe fn load_4_ids_512(
        p0: *const u8,
        p1: *const u8,
        p2: *const u8,
        p3: *const u8,
    ) -> __m512i {
        unsafe {
            let v: __m512i = _mm512_setzero_si512();
            let v: __m512i = _mm512_inserti32x4::<0>(v, _mm_loadu_si128(p0.cast::<__m128i>()));
            let v: __m512i = _mm512_inserti32x4::<1>(v, _mm_loadu_si128(p1.cast::<__m128i>()));
            let v: __m512i = _mm512_inserti32x4::<2>(v, _mm_loadu_si128(p2.cast::<__m128i>()));
            _mm512_inserti32x4::<3>(v, _mm_loadu_si128(p3.cast::<__m128i>()))
        }
    }

    /// Reduces four weighted 16-byte IDs in `d` into four `i32` lane sums packed in `__m128i`.
    ///
    /// # Arguments
    ///
    /// - `__m512i` - Four 16-byte digit vectors (`0..=9`).
    /// - `__m512i` - Four repeated copies of `WEIGHTS[0..16]`.
    /// - `__m512i` - All-ones `i16` broadcast vector.
    /// - `__m512i` - Permutation indices `[0, 4, 8, 12, ...]`.
    ///
    /// # Returns
    ///
    /// - `__m128i` - `[sum0, sum1, sum2, sum3]` as four `i32` lanes.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512bw", not(debug_assertions)))]
    #[target_feature(enable = "avx512f,avx512bw")]
    #[inline]
    unsafe fn weighted_sums_4_avx512(
        d: __m512i,
        w512: __m512i,
        ones16: __m512i,
        idx4: __m512i,
    ) -> __m128i {
        let m: __m512i = _mm512_madd_epi16(_mm512_maddubs_epi16(d, w512), ones16);
        let s1: __m512i = _mm512_add_epi32(m, _mm512_shuffle_epi32::<0b01_00_11_10>(m));
        let s2: __m512i = _mm512_add_epi32(s1, _mm512_shuffle_epi32::<0b10_11_00_01>(s1));
        _mm512_castsi512_si128(_mm512_permutexvar_epi32(idx4, s2))
    }

    /// Validates sixteen 18-byte Chinese ID candidates simultaneously using x86_64 AVX-512 BW.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 16]` - Sixteen pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut bool` - Destination pointer with room for 16 `bool` values.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512bw", not(debug_assertions)))]
    #[target_feature(enable = "avx512f,avx512bw")]
    unsafe fn validate_16_avx512(ptrs: [*const u8; 16], dst: *mut bool) {
        unsafe {
            let v_zero: __m512i = _mm512_set1_epi8(ASCII_ZERO as i8);
            let v_nine: __m512i = _mm512_set1_epi8(9);
            let w128: __m128i = _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>());
            let w512: __m512i = Self::load_4_ids_512(
                WEIGHTS.as_ptr(),
                WEIGHTS.as_ptr(),
                WEIGHTS.as_ptr(),
                WEIGHTS.as_ptr(),
            );
            let d03: __m512i = _mm512_sub_epi8(
                Self::load_4_ids_512(ptrs[0], ptrs[1], ptrs[2], ptrs[3]),
                v_zero,
            );
            let d47: __m512i = _mm512_sub_epi8(
                Self::load_4_ids_512(ptrs[4], ptrs[5], ptrs[6], ptrs[7]),
                v_zero,
            );
            let d8b: __m512i = _mm512_sub_epi8(
                Self::load_4_ids_512(ptrs[8], ptrs[9], ptrs[10], ptrs[11]),
                v_zero,
            );
            let dcf: __m512i = _mm512_sub_epi8(
                Self::load_4_ids_512(ptrs[12], ptrs[13], ptrs[14], ptrs[15]),
                v_zero,
            );
            let bad03: u64 = _mm512_cmpgt_epu8_mask(d03, v_nine);
            let bad47: u64 = _mm512_cmpgt_epu8_mask(d47, v_nine);
            let bad8b: u64 = _mm512_cmpgt_epu8_mask(d8b, v_nine);
            let badcf: u64 = _mm512_cmpgt_epu8_mask(dcf, v_nine);
            let bad_mask: u64 = (bad03 | bad47) | (bad8b | badcf);
            let mut t16: [i16; 16] = [0i16; 16];
            let mut max_t: u8 = 0;
            let mut k: usize = 0;
            while k < 16 {
                let d: u8 = (*ptrs[k].add(16)).wrapping_sub(ASCII_ZERO);
                t16[k] = i16::from(d);
                if d > max_t {
                    max_t = d;
                }
                k += 1;
            }
            if bad_mask != 0 || max_t > 9 {
                let consts: (__m128i, __m128i, __m128i, __m128i) = (
                    _mm_setzero_si128(),
                    _mm_set1_epi8(ASCII_ZERO as i8),
                    _mm_set1_epi8(9),
                    w128,
                );
                let mut j: usize = 0;
                while j < 16 {
                    *dst.add(j) = Self::validate_18_x86_hoisted(ptrs[j], consts);
                    j += 1;
                }
                return;
            }
            let ones16: __m512i = _mm512_set1_epi16(1);
            let idx4: __m512i = _mm512_setr_epi32(0, 4, 8, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
            let s03: __m128i = Self::weighted_sums_4_avx512(d03, w512, ones16, idx4);
            let s47: __m128i = Self::weighted_sums_4_avx512(d47, w512, ones16, idx4);
            let s8b: __m128i = Self::weighted_sums_4_avx512(d8b, w512, ones16, idx4);
            let scf: __m128i = Self::weighted_sums_4_avx512(dcf, w512, ones16, idx4);
            let all_s32: __m512i = _mm512_inserti32x4::<3>(
                _mm512_inserti32x4::<2>(
                    _mm512_inserti32x4::<1>(
                        _mm512_inserti32x4::<0>(_mm512_setzero_si512(), s03),
                        s47,
                    ),
                    s8b,
                ),
                scf,
            );
            let s16: __m256i = _mm512_cvtepi32_epi16(all_s32);
            let d16_v: __m256i = _mm256_setr_epi16(
                t16[0], t16[1], t16[2], t16[3], t16[4], t16[5], t16[6], t16[7], t16[8], t16[9],
                t16[10], t16[11], t16[12], t16[13], t16[14], t16[15],
            );
            let sums: __m256i = _mm256_add_epi16(s16, _mm256_slli_epi16::<1>(d16_v));
            let q: __m256i = _mm256_mulhi_epi16(sums, _mm256_set1_epi16(5958));
            let rem: __m256i = _mm256_sub_epi16(sums, _mm256_mullo_epi16(q, _mm256_set1_epi16(11)));
            let rem_u8: __m128i = _mm_packus_epi16(
                _mm256_castsi256_si128(rem),
                _mm256_extracti128_si256::<1>(rem),
            );
            let chk_tbl: __m128i = _mm_loadu_si128(CHECK_CODES_16.as_ptr().cast::<__m128i>());
            let expected: __m128i = _mm_shuffle_epi8(chk_tbl, rem_u8);
            let actual_arr: [u8; 16] = [
                *ptrs[0].add(ID_BODY_LEN),
                *ptrs[1].add(ID_BODY_LEN),
                *ptrs[2].add(ID_BODY_LEN),
                *ptrs[3].add(ID_BODY_LEN),
                *ptrs[4].add(ID_BODY_LEN),
                *ptrs[5].add(ID_BODY_LEN),
                *ptrs[6].add(ID_BODY_LEN),
                *ptrs[7].add(ID_BODY_LEN),
                *ptrs[8].add(ID_BODY_LEN),
                *ptrs[9].add(ID_BODY_LEN),
                *ptrs[10].add(ID_BODY_LEN),
                *ptrs[11].add(ID_BODY_LEN),
                *ptrs[12].add(ID_BODY_LEN),
                *ptrs[13].add(ID_BODY_LEN),
                *ptrs[14].add(ID_BODY_LEN),
                *ptrs[15].add(ID_BODY_LEN),
            ];
            let actual: __m128i = _mm_loadu_si128(actual_arr.as_ptr().cast::<__m128i>());
            let eq: __m128i = _mm_and_si128(_mm_cmpeq_epi8(expected, actual), _mm_set1_epi8(1));
            _mm_storeu_si128(dst.cast::<__m128i>(), eq);
        }
    }

    /// Parses sixteen 18-byte Chinese ID candidates simultaneously using x86_64 AVX-512 BW,
    /// writing packed `Option<ChineseIdInfo>` (`NonZeroU64`) slots directly to `dst`.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 16]` - Sixteen pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut Option<ChineseIdInfo>` - Destination pointer with room for 16 `Option<ChineseIdInfo>` values.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512bw", not(debug_assertions)))]
    #[target_feature(enable = "avx512f,avx512bw")]
    unsafe fn parse_16_avx512(ptrs: [*const u8; 16], dst: *mut Option<ChineseIdInfo>) {
        const _: () = assert!(
            size_of::<Option<ChineseIdInfo>>() == size_of::<u64>()
                && align_of::<Option<ChineseIdInfo>>() == align_of::<u64>()
        );
        unsafe {
            let v_zero: __m512i = _mm512_set1_epi8(ASCII_ZERO as i8);
            let v_nine: __m512i = _mm512_set1_epi8(9);
            let w128: __m128i = _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>());
            let w512: __m512i = Self::load_4_ids_512(
                WEIGHTS.as_ptr(),
                WEIGHTS.as_ptr(),
                WEIGHTS.as_ptr(),
                WEIGHTS.as_ptr(),
            );
            let d03: __m512i = _mm512_sub_epi8(
                Self::load_4_ids_512(ptrs[0], ptrs[1], ptrs[2], ptrs[3]),
                v_zero,
            );
            let d47: __m512i = _mm512_sub_epi8(
                Self::load_4_ids_512(ptrs[4], ptrs[5], ptrs[6], ptrs[7]),
                v_zero,
            );
            let d8b: __m512i = _mm512_sub_epi8(
                Self::load_4_ids_512(ptrs[8], ptrs[9], ptrs[10], ptrs[11]),
                v_zero,
            );
            let dcf: __m512i = _mm512_sub_epi8(
                Self::load_4_ids_512(ptrs[12], ptrs[13], ptrs[14], ptrs[15]),
                v_zero,
            );
            let bad03: u64 = _mm512_cmpgt_epu8_mask(d03, v_nine);
            let bad47: u64 = _mm512_cmpgt_epu8_mask(d47, v_nine);
            let bad8b: u64 = _mm512_cmpgt_epu8_mask(d8b, v_nine);
            let badcf: u64 = _mm512_cmpgt_epu8_mask(dcf, v_nine);
            let bad_mask: u64 = (bad03 | bad47) | (bad8b | badcf);
            let mut t16: [i16; 16] = [0i16; 16];
            let mut max_t: u8 = 0;
            let mut k: usize = 0;
            while k < 16 {
                let d: u8 = (*ptrs[k].add(16)).wrapping_sub(ASCII_ZERO);
                t16[k] = i16::from(d);
                if d > max_t {
                    max_t = d;
                }
                k += 1;
            }
            if bad_mask != 0 || max_t > 9 {
                let consts: (__m128i, __m128i, __m128i, __m128i) = (
                    _mm_setzero_si128(),
                    _mm_set1_epi8(ASCII_ZERO as i8),
                    _mm_set1_epi8(9),
                    w128,
                );
                let mut j: usize = 0;
                while j < 16 {
                    let p: *const u8 = ptrs[j];
                    dst.add(j)
                        .write(if Self::validate_18_x86_hoisted(p, consts) {
                            let d16: u8 = (*p.add(16)).wrapping_sub(ASCII_ZERO);
                            Self::parse_validated_18_swar(p, d16)
                        } else {
                            None
                        });
                    j += 1;
                }
                return;
            }
            let ones16: __m512i = _mm512_set1_epi16(1);
            let idx4: __m512i = _mm512_setr_epi32(0, 4, 8, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
            let s03: __m128i = Self::weighted_sums_4_avx512(d03, w512, ones16, idx4);
            let s47: __m128i = Self::weighted_sums_4_avx512(d47, w512, ones16, idx4);
            let s8b: __m128i = Self::weighted_sums_4_avx512(d8b, w512, ones16, idx4);
            let scf: __m128i = Self::weighted_sums_4_avx512(dcf, w512, ones16, idx4);
            let all_s32: __m512i = _mm512_inserti32x4::<3>(
                _mm512_inserti32x4::<2>(
                    _mm512_inserti32x4::<1>(
                        _mm512_inserti32x4::<0>(_mm512_setzero_si512(), s03),
                        s47,
                    ),
                    s8b,
                ),
                scf,
            );
            let s16: __m256i = _mm512_cvtepi32_epi16(all_s32);
            let d16_v: __m256i = _mm256_setr_epi16(
                t16[0], t16[1], t16[2], t16[3], t16[4], t16[5], t16[6], t16[7], t16[8], t16[9],
                t16[10], t16[11], t16[12], t16[13], t16[14], t16[15],
            );
            let sums: __m256i = _mm256_add_epi16(s16, _mm256_slli_epi16::<1>(d16_v));
            let q: __m256i = _mm256_mulhi_epi16(sums, _mm256_set1_epi16(5958));
            let rem: __m256i = _mm256_sub_epi16(sums, _mm256_mullo_epi16(q, _mm256_set1_epi16(11)));
            let rem_u8: __m128i = _mm_packus_epi16(
                _mm256_castsi256_si128(rem),
                _mm256_extracti128_si256::<1>(rem),
            );
            let chk_tbl: __m128i = _mm_loadu_si128(CHECK_CODES_16.as_ptr().cast::<__m128i>());
            let expected: __m128i = _mm_shuffle_epi8(chk_tbl, rem_u8);
            let actual_arr: [u8; 16] = [
                *ptrs[0].add(ID_BODY_LEN),
                *ptrs[1].add(ID_BODY_LEN),
                *ptrs[2].add(ID_BODY_LEN),
                *ptrs[3].add(ID_BODY_LEN),
                *ptrs[4].add(ID_BODY_LEN),
                *ptrs[5].add(ID_BODY_LEN),
                *ptrs[6].add(ID_BODY_LEN),
                *ptrs[7].add(ID_BODY_LEN),
                *ptrs[8].add(ID_BODY_LEN),
                *ptrs[9].add(ID_BODY_LEN),
                *ptrs[10].add(ID_BODY_LEN),
                *ptrs[11].add(ID_BODY_LEN),
                *ptrs[12].add(ID_BODY_LEN),
                *ptrs[13].add(ID_BODY_LEN),
                *ptrs[14].add(ID_BODY_LEN),
                *ptrs[15].add(ID_BODY_LEN),
            ];
            let actual: __m128i = _mm_loadu_si128(actual_arr.as_ptr().cast::<__m128i>());
            let chk_eq: __m128i = _mm_cmpeq_epi8(expected, actual);
            let pw512: __m512i = Self::load_4_ids_512(
                PAIR_WEIGHTS_16.as_ptr(),
                PAIR_WEIGHTS_16.as_ptr(),
                PAIR_WEIGHTS_16.as_ptr(),
                PAIR_WEIGHTS_16.as_ptr(),
            );
            let mut pairs: [[u8; 8]; 16] = [[0u8; 8]; 16];
            let p_ptr: *mut __m256i = pairs.as_mut_ptr().cast::<__m256i>();
            _mm256_storeu_si256(
                p_ptr,
                _mm512_cvtepi16_epi8(_mm512_maddubs_epi16(d03, pw512)),
            );
            _mm256_storeu_si256(
                p_ptr.add(1),
                _mm512_cvtepi16_epi8(_mm512_maddubs_epi16(d47, pw512)),
            );
            _mm256_storeu_si256(
                p_ptr.add(2),
                _mm512_cvtepi16_epi8(_mm512_maddubs_epi16(d8b, pw512)),
            );
            _mm256_storeu_si256(
                p_ptr.add(3),
                _mm512_cvtepi16_epi8(_mm512_maddubs_epi16(dcf, pw512)),
            );
            let mut y01_arr: [u8; 16] = [0u8; 16];
            let mut y23_arr: [u8; 16] = [0u8; 16];
            let mut mon_arr: [u8; 16] = [0u8; 16];
            let mut day_arr: [u8; 16] = [0u8; 16];
            let mut m: usize = 0;
            while m < 16 {
                y01_arr[m] = pairs[m][3];
                y23_arr[m] = pairs[m][4];
                mon_arr[m] = pairs[m][5];
                day_arr[m] = pairs[m][6];
                m += 1;
            }
            let y01_v: __m256i = _mm256_setr_epi16(
                i16::from(y01_arr[0]),
                i16::from(y01_arr[1]),
                i16::from(y01_arr[2]),
                i16::from(y01_arr[3]),
                i16::from(y01_arr[4]),
                i16::from(y01_arr[5]),
                i16::from(y01_arr[6]),
                i16::from(y01_arr[7]),
                i16::from(y01_arr[8]),
                i16::from(y01_arr[9]),
                i16::from(y01_arr[10]),
                i16::from(y01_arr[11]),
                i16::from(y01_arr[12]),
                i16::from(y01_arr[13]),
                i16::from(y01_arr[14]),
                i16::from(y01_arr[15]),
            );
            let y23_v: __m256i = _mm256_setr_epi16(
                i16::from(y23_arr[0]),
                i16::from(y23_arr[1]),
                i16::from(y23_arr[2]),
                i16::from(y23_arr[3]),
                i16::from(y23_arr[4]),
                i16::from(y23_arr[5]),
                i16::from(y23_arr[6]),
                i16::from(y23_arr[7]),
                i16::from(y23_arr[8]),
                i16::from(y23_arr[9]),
                i16::from(y23_arr[10]),
                i16::from(y23_arr[11]),
                i16::from(y23_arr[12]),
                i16::from(y23_arr[13]),
                i16::from(y23_arr[14]),
                i16::from(y23_arr[15]),
            );
            let years: __m256i =
                _mm256_add_epi16(_mm256_mullo_epi16(y01_v, _mm256_set1_epi16(100)), y23_v);
            let yr_ok: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi16(years, _mm256_set1_epi16((MIN_BIRTH_YEAR - 1) as i16)),
                _mm256_cmpgt_epi16(_mm256_set1_epi16((MAX_BIRTH_YEAR + 1) as i16), years),
            );
            let yr_ok_b: __m128i = _mm_packs_epi16(
                _mm256_castsi256_si128(yr_ok),
                _mm256_extracti128_si256::<1>(yr_ok),
            );
            let zero128: __m128i = _mm_setzero_si128();
            let months: __m128i = _mm_loadu_si128(mon_arr.as_ptr().cast::<__m128i>());
            let days: __m128i = _mm_loadu_si128(day_arr.as_ptr().cast::<__m128i>());
            let y23_b: __m128i = _mm_loadu_si128(y23_arr.as_ptr().cast::<__m128i>());
            let y01_b: __m128i = _mm_loadu_si128(y01_arr.as_ptr().cast::<__m128i>());
            let mon_m1: __m128i = _mm_sub_epi8(months, _mm_set1_epi8(1));
            let mon_valid_idx: __m128i =
                _mm_or_si128(mon_m1, _mm_cmpgt_epi8(mon_m1, _mm_set1_epi8(11)));
            let dim_tbl: __m128i = _mm_loadu_si128(DAYS_IN_MONTH_16.as_ptr().cast::<__m128i>());
            let base_max: __m128i = _mm_shuffle_epi8(dim_tbl, mon_valid_idx);
            let is_div4: __m128i = _mm_cmpeq_epi8(_mm_and_si128(y23_b, _mm_set1_epi8(3)), zero128);
            let is_feb: __m128i = _mm_cmpeq_epi8(months, _mm_set1_epi8(2));
            let is_nonleap_century: __m128i = _mm_and_si128(
                _mm_cmpeq_epi8(y23_b, zero128),
                _mm_cmpeq_epi8(_mm_and_si128(y01_b, _mm_set1_epi8(1)), _mm_set1_epi8(1)),
            );
            let leap_u8: __m128i =
                _mm_andnot_si128(is_nonleap_century, _mm_and_si128(is_div4, is_feb));
            let max_days: __m128i = _mm_sub_epi8(base_max, leap_u8);
            let day_ok: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(days, zero128),
                _mm_cmpgt_epi8(max_days, _mm_sub_epi8(days, _mm_set1_epi8(1))),
            );
            let all_ok: __m128i = _mm_and_si128(_mm_and_si128(chk_eq, day_ok), yr_ok_b);
            let ok_mask: u32 = _mm_movemask_epi8(all_ok) as u32;
            let dst_u64: *mut u64 = dst.cast::<u64>();
            let mut lane: usize = 0;
            while lane < 16 {
                let reg: u64 = (u64::from(pairs[lane][0]) * 100 + u64::from(pairs[lane][1])) * 100
                    + u64::from(pairs[lane][2]);
                let yr: u64 = u64::from(y01_arr[lane]) * 100 + u64::from(y23_arr[lane]);
                let day_g: u64 = u64::from(day_arr[lane]) | (u64::from((t16[lane] as u8) & 1) << 7);
                let packed: u64 =
                    reg | (yr << 32) | (u64::from(mon_arr[lane]) << 48) | (day_g << 56);
                let keep: u64 = 0u64.wrapping_sub(u64::from((ok_mask >> lane) & 1));
                dst_u64.add(lane).write(packed & keep);
                lane += 1;
            }
        }
    }

    /// Validates eight 18-byte Chinese ID candidates simultaneously using x86_64 AVX2 `_mm256_maddubs_epi16`.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 8]` - Eight pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut bool` - Destination pointer with room for 8 `bool` values.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn validate_8_avx2(ptrs: [*const u8; 8], dst: *mut bool) {
        unsafe {
            let zero256: __m256i = _mm256_setzero_si256();
            let v_zero256: __m256i = _mm256_set1_epi8(ASCII_ZERO as i8);
            let v_nine256: __m256i = _mm256_set1_epi8(9);
            let w128: __m128i = _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>());
            let w256: __m256i = _mm256_set_m128i(w128, w128);
            let d01: __m256i = _mm256_sub_epi8(
                _mm256_set_m128i(
                    _mm_loadu_si128(ptrs[1].cast::<__m128i>()),
                    _mm_loadu_si128(ptrs[0].cast::<__m128i>()),
                ),
                v_zero256,
            );
            let d23: __m256i = _mm256_sub_epi8(
                _mm256_set_m128i(
                    _mm_loadu_si128(ptrs[3].cast::<__m128i>()),
                    _mm_loadu_si128(ptrs[2].cast::<__m128i>()),
                ),
                v_zero256,
            );
            let d45: __m256i = _mm256_sub_epi8(
                _mm256_set_m128i(
                    _mm_loadu_si128(ptrs[5].cast::<__m128i>()),
                    _mm_loadu_si128(ptrs[4].cast::<__m128i>()),
                ),
                v_zero256,
            );
            let d67: __m256i = _mm256_sub_epi8(
                _mm256_set_m128i(
                    _mm_loadu_si128(ptrs[7].cast::<__m128i>()),
                    _mm_loadu_si128(ptrs[6].cast::<__m128i>()),
                ),
                v_zero256,
            );
            let bad01: __m256i = _mm256_or_si256(
                _mm256_cmpgt_epi8(zero256, d01),
                _mm256_cmpgt_epi8(d01, v_nine256),
            );
            let bad23: __m256i = _mm256_or_si256(
                _mm256_cmpgt_epi8(zero256, d23),
                _mm256_cmpgt_epi8(d23, v_nine256),
            );
            let bad45: __m256i = _mm256_or_si256(
                _mm256_cmpgt_epi8(zero256, d45),
                _mm256_cmpgt_epi8(d45, v_nine256),
            );
            let bad67: __m256i = _mm256_or_si256(
                _mm256_cmpgt_epi8(zero256, d67),
                _mm256_cmpgt_epi8(d67, v_nine256),
            );
            let invalid_mask: i32 = _mm256_movemask_epi8(_mm256_or_si256(
                _mm256_or_si256(bad01, bad23),
                _mm256_or_si256(bad45, bad67),
            ));
            let t0: u8 = (*ptrs[0].add(16)).wrapping_sub(ASCII_ZERO);
            let t1: u8 = (*ptrs[1].add(16)).wrapping_sub(ASCII_ZERO);
            let t2: u8 = (*ptrs[2].add(16)).wrapping_sub(ASCII_ZERO);
            let t3: u8 = (*ptrs[3].add(16)).wrapping_sub(ASCII_ZERO);
            let t4: u8 = (*ptrs[4].add(16)).wrapping_sub(ASCII_ZERO);
            let t5: u8 = (*ptrs[5].add(16)).wrapping_sub(ASCII_ZERO);
            let t6: u8 = (*ptrs[6].add(16)).wrapping_sub(ASCII_ZERO);
            let t7: u8 = (*ptrs[7].add(16)).wrapping_sub(ASCII_ZERO);
            let max_t: u8 = t0.max(t1).max(t2.max(t3)).max(t4.max(t5).max(t6.max(t7)));
            if invalid_mask != 0 || max_t > 9 {
                let consts: (__m128i, __m128i, __m128i, __m128i) = (
                    _mm_setzero_si128(),
                    _mm_set1_epi8(ASCII_ZERO as i8),
                    _mm_set1_epi8(9),
                    w128,
                );
                let mut k: usize = 0;
                while k < 8 {
                    *dst.add(k) = Self::validate_18_x86_hoisted(ptrs[k], consts);
                    k += 1;
                }
                return;
            }
            let m01: __m256i = _mm256_maddubs_epi16(d01, w256);
            let m23: __m256i = _mm256_maddubs_epi16(d23, w256);
            let m45: __m256i = _mm256_maddubs_epi16(d45, w256);
            let m67: __m256i = _mm256_maddubs_epi16(d67, w256);
            let h0: __m256i = _mm256_hadd_epi16(m01, m23);
            let h1: __m256i = _mm256_hadd_epi16(m45, m67);
            let h2: __m256i = _mm256_hadd_epi16(h0, h1);
            let h3: __m256i = _mm256_hadd_epi16(h2, h2);
            let s0_7: __m128i = _mm_unpacklo_epi16(
                _mm256_castsi256_si128(h3),
                _mm256_extracti128_si256::<1>(h3),
            );
            let d16_v: __m128i = _mm_set_epi16(
                i16::from(t7),
                i16::from(t6),
                i16::from(t5),
                i16::from(t4),
                i16::from(t3),
                i16::from(t2),
                i16::from(t1),
                i16::from(t0),
            );
            let sums: __m128i = _mm_add_epi16(s0_7, _mm_slli_epi16::<1>(d16_v));
            let q: __m128i = _mm_mulhi_epi16(sums, _mm_set1_epi16(5958));
            let rem: __m128i = _mm_sub_epi16(sums, _mm_mullo_epi16(q, _mm_set1_epi16(11)));
            let rem_u8: __m128i = _mm_packus_epi16(rem, _mm_setzero_si128());
            let chk_tbl: __m128i = _mm_loadu_si128(CHECK_CODES_16.as_ptr().cast::<__m128i>());
            let expected: __m128i = _mm_shuffle_epi8(chk_tbl, rem_u8);
            let chk_u64: u64 = u64::from_le_bytes([
                *ptrs[0].add(ID_BODY_LEN),
                *ptrs[1].add(ID_BODY_LEN),
                *ptrs[2].add(ID_BODY_LEN),
                *ptrs[3].add(ID_BODY_LEN),
                *ptrs[4].add(ID_BODY_LEN),
                *ptrs[5].add(ID_BODY_LEN),
                *ptrs[6].add(ID_BODY_LEN),
                *ptrs[7].add(ID_BODY_LEN),
            ]);
            let actual: __m128i = _mm_set_epi64x(0, chk_u64 as i64);
            let eq: __m128i = _mm_and_si128(_mm_cmpeq_epi8(expected, actual), _mm_set1_epi8(1));
            write_unaligned(dst.cast::<u64>(), _mm_cvtsi128_si64(eq) as u64);
        }
    }

    /// Parses eight 18-byte Chinese ID candidates simultaneously using x86_64 AVX2, writing packed
    /// `Option<ChineseIdInfo>` (`NonZeroU64`) slots directly to `dst`.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 8]` - Eight pointers each referencing 18 candidate ASCII bytes.
    /// - `*mut Option<ChineseIdInfo>` - Destination pointer with room for 8 `Option<ChineseIdInfo>` values.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn parse_8_avx2(ptrs: [*const u8; 8], dst: *mut Option<ChineseIdInfo>) {
        const _: () = assert!(
            size_of::<Option<ChineseIdInfo>>() == size_of::<u64>()
                && align_of::<Option<ChineseIdInfo>>() == align_of::<u64>()
        );
        unsafe {
            let zero256: __m256i = _mm256_setzero_si256();
            let v_zero256: __m256i = _mm256_set1_epi8(ASCII_ZERO as i8);
            let v_nine256: __m256i = _mm256_set1_epi8(9);
            let w128: __m128i = _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>());
            let w256: __m256i = _mm256_set_m128i(w128, w128);
            let d01: __m256i = _mm256_sub_epi8(
                _mm256_set_m128i(
                    _mm_loadu_si128(ptrs[1].cast::<__m128i>()),
                    _mm_loadu_si128(ptrs[0].cast::<__m128i>()),
                ),
                v_zero256,
            );
            let d23: __m256i = _mm256_sub_epi8(
                _mm256_set_m128i(
                    _mm_loadu_si128(ptrs[3].cast::<__m128i>()),
                    _mm_loadu_si128(ptrs[2].cast::<__m128i>()),
                ),
                v_zero256,
            );
            let d45: __m256i = _mm256_sub_epi8(
                _mm256_set_m128i(
                    _mm_loadu_si128(ptrs[5].cast::<__m128i>()),
                    _mm_loadu_si128(ptrs[4].cast::<__m128i>()),
                ),
                v_zero256,
            );
            let d67: __m256i = _mm256_sub_epi8(
                _mm256_set_m128i(
                    _mm_loadu_si128(ptrs[7].cast::<__m128i>()),
                    _mm_loadu_si128(ptrs[6].cast::<__m128i>()),
                ),
                v_zero256,
            );
            let bad01: __m256i = _mm256_or_si256(
                _mm256_cmpgt_epi8(zero256, d01),
                _mm256_cmpgt_epi8(d01, v_nine256),
            );
            let bad23: __m256i = _mm256_or_si256(
                _mm256_cmpgt_epi8(zero256, d23),
                _mm256_cmpgt_epi8(d23, v_nine256),
            );
            let bad45: __m256i = _mm256_or_si256(
                _mm256_cmpgt_epi8(zero256, d45),
                _mm256_cmpgt_epi8(d45, v_nine256),
            );
            let bad67: __m256i = _mm256_or_si256(
                _mm256_cmpgt_epi8(zero256, d67),
                _mm256_cmpgt_epi8(d67, v_nine256),
            );
            let invalid_mask: i32 = _mm256_movemask_epi8(_mm256_or_si256(
                _mm256_or_si256(bad01, bad23),
                _mm256_or_si256(bad45, bad67),
            ));
            let t0: u8 = (*ptrs[0].add(16)).wrapping_sub(ASCII_ZERO);
            let t1: u8 = (*ptrs[1].add(16)).wrapping_sub(ASCII_ZERO);
            let t2: u8 = (*ptrs[2].add(16)).wrapping_sub(ASCII_ZERO);
            let t3: u8 = (*ptrs[3].add(16)).wrapping_sub(ASCII_ZERO);
            let t4: u8 = (*ptrs[4].add(16)).wrapping_sub(ASCII_ZERO);
            let t5: u8 = (*ptrs[5].add(16)).wrapping_sub(ASCII_ZERO);
            let t6: u8 = (*ptrs[6].add(16)).wrapping_sub(ASCII_ZERO);
            let t7: u8 = (*ptrs[7].add(16)).wrapping_sub(ASCII_ZERO);
            let max_t: u8 = t0.max(t1).max(t2.max(t3)).max(t4.max(t5).max(t6.max(t7)));
            if invalid_mask != 0 || max_t > 9 {
                let consts: (__m128i, __m128i, __m128i, __m128i) = (
                    _mm_setzero_si128(),
                    _mm_set1_epi8(ASCII_ZERO as i8),
                    _mm_set1_epi8(9),
                    w128,
                );
                let mut k: usize = 0;
                while k < 8 {
                    let p: *const u8 = ptrs[k];
                    dst.add(k)
                        .write(if Self::validate_18_x86_hoisted(p, consts) {
                            let d16: u8 = (*p.add(16)).wrapping_sub(ASCII_ZERO);
                            Self::parse_validated_18_swar(p, d16)
                        } else {
                            None
                        });
                    k += 1;
                }
                return;
            }
            let m01: __m256i = _mm256_maddubs_epi16(d01, w256);
            let m23: __m256i = _mm256_maddubs_epi16(d23, w256);
            let m45: __m256i = _mm256_maddubs_epi16(d45, w256);
            let m67: __m256i = _mm256_maddubs_epi16(d67, w256);
            let h0: __m256i = _mm256_hadd_epi16(m01, m23);
            let h1: __m256i = _mm256_hadd_epi16(m45, m67);
            let h2: __m256i = _mm256_hadd_epi16(h0, h1);
            let h3: __m256i = _mm256_hadd_epi16(h2, h2);
            let s0_7: __m128i = _mm_unpacklo_epi16(
                _mm256_castsi256_si128(h3),
                _mm256_extracti128_si256::<1>(h3),
            );
            let d16_v: __m128i = _mm_set_epi16(
                i16::from(t7),
                i16::from(t6),
                i16::from(t5),
                i16::from(t4),
                i16::from(t3),
                i16::from(t2),
                i16::from(t1),
                i16::from(t0),
            );
            let sums: __m128i = _mm_add_epi16(s0_7, _mm_slli_epi16::<1>(d16_v));
            let q: __m128i = _mm_mulhi_epi16(sums, _mm_set1_epi16(5958));
            let rem: __m128i = _mm_sub_epi16(sums, _mm_mullo_epi16(q, _mm_set1_epi16(11)));
            let zero128: __m128i = _mm_setzero_si128();
            let rem_u8: __m128i = _mm_packus_epi16(rem, zero128);
            let chk_tbl: __m128i = _mm_loadu_si128(CHECK_CODES_16.as_ptr().cast::<__m128i>());
            let expected: __m128i = _mm_shuffle_epi8(chk_tbl, rem_u8);
            let chk_u64: u64 = u64::from_le_bytes([
                *ptrs[0].add(ID_BODY_LEN),
                *ptrs[1].add(ID_BODY_LEN),
                *ptrs[2].add(ID_BODY_LEN),
                *ptrs[3].add(ID_BODY_LEN),
                *ptrs[4].add(ID_BODY_LEN),
                *ptrs[5].add(ID_BODY_LEN),
                *ptrs[6].add(ID_BODY_LEN),
                *ptrs[7].add(ID_BODY_LEN),
            ]);
            let chk_eq: __m128i = _mm_cmpeq_epi8(expected, _mm_set_epi64x(0, chk_u64 as i64));
            let pw128: __m128i = _mm_loadu_si128(PAIR_WEIGHTS_16.as_ptr().cast::<__m128i>());
            let pw256: __m256i = _mm256_set_m128i(pw128, pw128);
            let p0123: __m256i = _mm256_packus_epi16(
                _mm256_maddubs_epi16(d01, pw256),
                _mm256_maddubs_epi16(d23, pw256),
            );
            let p4567: __m256i = _mm256_packus_epi16(
                _mm256_maddubs_epi16(d45, pw256),
                _mm256_maddubs_epi16(d67, pw256),
            );
            let id02: __m128i = _mm256_castsi256_si128(p0123);
            let id13: __m128i = _mm256_extracti128_si256::<1>(p0123);
            let id46: __m128i = _mm256_castsi256_si128(p4567);
            let id57: __m128i = _mm256_extracti128_si256::<1>(p4567);
            let mut pairs: [[u8; 8]; 8] = [[0u8; 8]; 8];
            let p_ptr: *mut u8 = pairs.as_mut_ptr().cast::<u8>();
            let row01: __m128i = _mm_unpacklo_epi64(id02, id13);
            let row23: __m128i = _mm_unpackhi_epi64(id02, id13);
            let row45: __m128i = _mm_unpacklo_epi64(id46, id57);
            let row67: __m128i = _mm_unpackhi_epi64(id46, id57);
            _mm_storeu_si128(p_ptr.cast::<__m128i>(), row01);
            _mm_storeu_si128(p_ptr.add(16).cast::<__m128i>(), row23);
            _mm_storeu_si128(p_ptr.add(32).cast::<__m128i>(), row45);
            _mm_storeu_si128(p_ptr.add(48).cast::<__m128i>(), row67);
            let chk_bits: u64 = _mm_cvtsi128_si64(chk_eq) as u64;
            let y01_v: __m128i = _mm_set_epi16(
                i16::from(pairs[7][3]),
                i16::from(pairs[6][3]),
                i16::from(pairs[5][3]),
                i16::from(pairs[4][3]),
                i16::from(pairs[3][3]),
                i16::from(pairs[2][3]),
                i16::from(pairs[1][3]),
                i16::from(pairs[0][3]),
            );
            let y23_v: __m128i = _mm_set_epi16(
                i16::from(pairs[7][4]),
                i16::from(pairs[6][4]),
                i16::from(pairs[5][4]),
                i16::from(pairs[4][4]),
                i16::from(pairs[3][4]),
                i16::from(pairs[2][4]),
                i16::from(pairs[1][4]),
                i16::from(pairs[0][4]),
            );
            let years: __m128i = _mm_add_epi16(_mm_mullo_epi16(y01_v, _mm_set1_epi16(100)), y23_v);
            let yr_ok: __m128i = _mm_and_si128(
                _mm_cmpgt_epi16(years, _mm_set1_epi16((MIN_BIRTH_YEAR - 1) as i16)),
                _mm_cmpgt_epi16(_mm_set1_epi16((MAX_BIRTH_YEAR + 1) as i16), years),
            );
            let mon_u64: u64 = u64::from_le_bytes([
                pairs[0][5],
                pairs[1][5],
                pairs[2][5],
                pairs[3][5],
                pairs[4][5],
                pairs[5][5],
                pairs[6][5],
                pairs[7][5],
            ]);
            let day_u64: u64 = u64::from_le_bytes([
                pairs[0][6],
                pairs[1][6],
                pairs[2][6],
                pairs[3][6],
                pairs[4][6],
                pairs[5][6],
                pairs[6][6],
                pairs[7][6],
            ]);
            let y23_u64: u64 = u64::from_le_bytes([
                pairs[0][4],
                pairs[1][4],
                pairs[2][4],
                pairs[3][4],
                pairs[4][4],
                pairs[5][4],
                pairs[6][4],
                pairs[7][4],
            ]);
            let y01_u64: u64 = u64::from_le_bytes([
                pairs[0][3],
                pairs[1][3],
                pairs[2][3],
                pairs[3][3],
                pairs[4][3],
                pairs[5][3],
                pairs[6][3],
                pairs[7][3],
            ]);
            let months: __m128i = _mm_set_epi64x(0, mon_u64 as i64);
            let days: __m128i = _mm_set_epi64x(0, day_u64 as i64);
            let y23_b: __m128i = _mm_set_epi64x(0, y23_u64 as i64);
            let y01_b: __m128i = _mm_set_epi64x(0, y01_u64 as i64);
            let mon_m1: __m128i = _mm_sub_epi8(months, _mm_set1_epi8(1));
            let mon_valid_idx: __m128i =
                _mm_or_si128(mon_m1, _mm_cmpgt_epi8(mon_m1, _mm_set1_epi8(11)));
            let dim_tbl: __m128i = _mm_loadu_si128(DAYS_IN_MONTH_16.as_ptr().cast::<__m128i>());
            let base_max: __m128i = _mm_shuffle_epi8(dim_tbl, mon_valid_idx);
            let is_div4: __m128i = _mm_cmpeq_epi8(_mm_and_si128(y23_b, _mm_set1_epi8(3)), zero128);
            let is_feb: __m128i = _mm_cmpeq_epi8(months, _mm_set1_epi8(2));
            let is_nonleap_century: __m128i = _mm_and_si128(
                _mm_cmpeq_epi8(y23_b, zero128),
                _mm_cmpeq_epi8(_mm_and_si128(y01_b, _mm_set1_epi8(1)), _mm_set1_epi8(1)),
            );
            let leap_u8: __m128i =
                _mm_andnot_si128(is_nonleap_century, _mm_and_si128(is_div4, is_feb));
            let max_days: __m128i = _mm_sub_epi8(base_max, leap_u8);
            let day_ok: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(days, zero128),
                _mm_cmpgt_epi8(max_days, _mm_sub_epi8(days, _mm_set1_epi8(1))),
            );
            let yr_ok_b: __m128i = _mm_packs_epi16(yr_ok, zero128);
            let all_ok: __m128i = _mm_and_si128(_mm_and_si128(chk_eq, day_ok), yr_ok_b);
            let ok_bits: u64 = (_mm_cvtsi128_si64(all_ok) as u64) & chk_bits;
            let d16_u8: __m128i = _mm_packus_epi16(d16_v, zero128);
            let gender_bit: __m128i =
                _mm_and_si128(_mm_slli_epi16::<7>(d16_u8), _mm_set1_epi8(0x80u8 as i8));
            let day_gender: __m128i = _mm_or_si128(days, gender_bit);
            let md_u16: __m128i = _mm_unpacklo_epi8(months, day_gender);
            let hi_lo: __m128i = _mm_unpacklo_epi16(years, md_u16);
            let hi_hi: __m128i = _mm_unpackhi_epi16(years, md_u16);
            let r0: u32 = (u32::from(pairs[0][0]) * 100 + u32::from(pairs[0][1])) * 100
                + u32::from(pairs[0][2]);
            let r1: u32 = (u32::from(pairs[1][0]) * 100 + u32::from(pairs[1][1])) * 100
                + u32::from(pairs[1][2]);
            let r2: u32 = (u32::from(pairs[2][0]) * 100 + u32::from(pairs[2][1])) * 100
                + u32::from(pairs[2][2]);
            let r3: u32 = (u32::from(pairs[3][0]) * 100 + u32::from(pairs[3][1])) * 100
                + u32::from(pairs[3][2]);
            let r4: u32 = (u32::from(pairs[4][0]) * 100 + u32::from(pairs[4][1])) * 100
                + u32::from(pairs[4][2]);
            let r5: u32 = (u32::from(pairs[5][0]) * 100 + u32::from(pairs[5][1])) * 100
                + u32::from(pairs[5][2]);
            let r6: u32 = (u32::from(pairs[6][0]) * 100 + u32::from(pairs[6][1])) * 100
                + u32::from(pairs[6][2]);
            let r7: u32 = (u32::from(pairs[7][0]) * 100 + u32::from(pairs[7][1])) * 100
                + u32::from(pairs[7][2]);
            let reg_lo: __m128i = _mm_set_epi64x(
                ((u64::from(r3) << 32) | u64::from(r2)) as i64,
                ((u64::from(r1) << 32) | u64::from(r0)) as i64,
            );
            let reg_hi: __m128i = _mm_set_epi64x(
                ((u64::from(r7) << 32) | u64::from(r6)) as i64,
                ((u64::from(r5) << 32) | u64::from(r4)) as i64,
            );
            let out01: __m128i = _mm_unpacklo_epi32(reg_lo, hi_lo);
            let out23: __m128i = _mm_unpackhi_epi32(reg_lo, hi_lo);
            let out45: __m128i = _mm_unpacklo_epi32(reg_hi, hi_hi);
            let out67: __m128i = _mm_unpackhi_epi32(reg_hi, hi_hi);
            let ok_v: __m128i = _mm_set_epi64x(0, ok_bits as i64);
            let m2: __m128i = _mm_unpacklo_epi8(ok_v, ok_v);
            let m4_lo: __m128i = _mm_unpacklo_epi16(m2, m2);
            let m4_hi: __m128i = _mm_unpackhi_epi16(m2, m2);
            let mask01: __m128i = _mm_unpacklo_epi32(m4_lo, m4_lo);
            let mask23: __m128i = _mm_unpackhi_epi32(m4_lo, m4_lo);
            let mask45: __m128i = _mm_unpacklo_epi32(m4_hi, m4_hi);
            let mask67: __m128i = _mm_unpackhi_epi32(m4_hi, m4_hi);
            let dst_v: *mut __m128i = dst.cast::<__m128i>();
            _mm_storeu_si128(dst_v, _mm_and_si128(out01, mask01));
            _mm_storeu_si128(dst_v.add(1), _mm_and_si128(out23, mask23));
            _mm_storeu_si128(dst_v.add(2), _mm_and_si128(out45, mask45));
            _mm_storeu_si128(dst_v.add(3), _mm_and_si128(out67, mask67));
        }
    }

    /// Computes the GB 11643-1999 check byte for a 17-byte ID body using x86_64 SSSE3/SSE2 and magic mod-11.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 17 bytes of candidate ASCII digits.
    ///
    /// # Returns
    ///
    /// - `Option<u8>` - Expected check byte (`b'0'..=b'9'` or `b'X'`), or `None` if any digit is invalid.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn check_byte_from_body_ptr(ptr: *const u8) -> Option<u8> {
        let d16: u8 = unsafe { *ptr.add(16) }.wrapping_sub(ASCII_ZERO);
        let (invalid_mask, sum16): (i32, u32) = unsafe {
            let zero: __m128i = _mm_setzero_si128();
            let raw: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
            let digits: __m128i = _mm_sub_epi8(raw, _mm_set1_epi8(ASCII_ZERO as i8));
            let lt_zero: __m128i = _mm_cmpgt_epi8(zero, digits);
            let gt_nine: __m128i = _mm_cmpgt_epi8(digits, _mm_set1_epi8(9));
            let invalid: i32 = _mm_movemask_epi8(_mm_or_si128(lt_zero, gt_nine));
            let weights: __m128i = _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>());
            #[cfg(target_feature = "ssse3")]
            let s4: __m128i = _mm_madd_epi16(_mm_maddubs_epi16(digits, weights), _mm_set1_epi16(1));
            #[cfg(not(target_feature = "ssse3"))]
            let s4: __m128i = {
                let d_lo: __m128i = _mm_unpacklo_epi8(digits, zero);
                let w_lo: __m128i = _mm_unpacklo_epi8(weights, zero);
                let d_hi: __m128i = _mm_unpackhi_epi8(digits, zero);
                let w_hi: __m128i = _mm_unpackhi_epi8(weights, zero);
                _mm_add_epi32(_mm_madd_epi16(d_lo, w_lo), _mm_madd_epi16(d_hi, w_hi))
            };
            let s2: __m128i = _mm_add_epi32(s4, _mm_srli_si128::<8>(s4));
            let s1: __m128i = _mm_add_epi32(s2, _mm_srli_si128::<4>(s2));
            (invalid, _mm_cvtsi128_si32(s1) as u32)
        };
        if invalid_mask != 0 || d16 > 9 {
            return None;
        }
        let sum: u32 = sum16 + (u32::from(d16) << 1);
        let q: u32 = (sum * 2979) >> 15;
        let rem: usize = (sum - q * 11) as usize;
        Some(unsafe { *CHECK_CODES.get_unchecked(rem) })
    }

    /// Validates a single 18-byte candidate using hoisted SSE2/SSSE3 constants.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to 18 candidate ASCII bytes.
    /// - `(__m128i, __m128i, __m128i, __m128i)` - `(zero, ascii_zero, nine, weights)` vectors.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when all 17 body digits are ASCII digits and byte 17 matches the checksum.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn validate_18_x86_hoisted(
        ptr: *const u8,
        consts: (__m128i, __m128i, __m128i, __m128i),
    ) -> bool {
        let (zero, v_zero, v_nine, weights): (__m128i, __m128i, __m128i, __m128i) = consts;
        unsafe {
            let raw: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
            let d16: u8 = (*ptr.add(16)).wrapping_sub(ASCII_ZERO);
            let chk: u8 = *ptr.add(ID_BODY_LEN);
            let digits: __m128i = _mm_sub_epi8(raw, v_zero);
            let invalid: i32 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpgt_epi8(zero, digits),
                _mm_cmpgt_epi8(digits, v_nine),
            ));
            #[cfg(target_feature = "ssse3")]
            let s4: __m128i = _mm_madd_epi16(_mm_maddubs_epi16(digits, weights), _mm_set1_epi16(1));
            #[cfg(not(target_feature = "ssse3"))]
            let s4: __m128i = {
                let d_lo: __m128i = _mm_unpacklo_epi8(digits, zero);
                let w_lo: __m128i = _mm_unpacklo_epi8(weights, zero);
                let d_hi: __m128i = _mm_unpackhi_epi8(digits, zero);
                let w_hi: __m128i = _mm_unpackhi_epi8(weights, zero);
                _mm_add_epi32(_mm_madd_epi16(d_lo, w_lo), _mm_madd_epi16(d_hi, w_hi))
            };
            let s2: __m128i = _mm_add_epi32(s4, _mm_srli_si128::<8>(s4));
            let s1: __m128i = _mm_add_epi32(s2, _mm_srli_si128::<4>(s2));
            if invalid != 0 || d16 > 9 {
                return false;
            }
            let sum: u32 = (_mm_cvtsi128_si32(s1) as u32) + (u32::from(d16) << 1);
            let q: u32 = (sum * 2979) >> 15;
            let rem: usize = (sum - q * 11) as usize;
            *CHECK_CODES.get_unchecked(rem) == chk
        }
    }

    /// Computes the GB 11643-1999 check byte for a 17-byte ID body using SWAR digit validation and magic mod-11.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 17 bytes of candidate ASCII digits.
    ///
    /// # Returns
    ///
    /// - `Option<u8>` - Expected check byte (`b'0'..=b'9'` or `b'X'`), or `None` if any digit is invalid.
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    #[inline(always)]
    unsafe fn check_byte_from_body_ptr(ptr: *const u8) -> Option<u8> {
        let w0: u64 = unsafe { ptr.cast::<u64>().read_unaligned() };
        let w1: u64 = unsafe { ptr.add(8).cast::<u64>().read_unaligned() };
        let d16: u8 = unsafe { *ptr.add(16) }.wrapping_sub(ASCII_ZERO);
        if !Self::is_eight_ascii_digits(w0) || !Self::is_eight_ascii_digits(w1) || d16 > 9 {
            return None;
        }
        let sum: u32 = unsafe {
            u32::from(*ptr - ASCII_ZERO) * 7
                + u32::from(*ptr.add(1) - ASCII_ZERO) * 9
                + u32::from(*ptr.add(2) - ASCII_ZERO) * 10
                + u32::from(*ptr.add(3) - ASCII_ZERO) * 5
                + u32::from(*ptr.add(4) - ASCII_ZERO) * 8
                + u32::from(*ptr.add(5) - ASCII_ZERO) * 4
                + u32::from(*ptr.add(6) - ASCII_ZERO) * 2
                + u32::from(*ptr.add(7) - ASCII_ZERO)
                + u32::from(*ptr.add(8) - ASCII_ZERO) * 6
                + u32::from(*ptr.add(9) - ASCII_ZERO) * 3
                + u32::from(*ptr.add(10) - ASCII_ZERO) * 7
                + u32::from(*ptr.add(11) - ASCII_ZERO) * 9
                + u32::from(*ptr.add(12) - ASCII_ZERO) * 10
                + u32::from(*ptr.add(13) - ASCII_ZERO) * 5
                + u32::from(*ptr.add(14) - ASCII_ZERO) * 8
                + u32::from(*ptr.add(15) - ASCII_ZERO) * 4
                + u32::from(d16) * 2
        };
        let q: u32 = (sum * 2979) >> 15;
        let rem: usize = (sum - q * 11) as usize;
        let _: [u8; 17] = WEIGHTS;
        Some(CHECK_CODES[rem])
    }

    /// Validates a Chinese ID card number directly from its raw ASCII bytes.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate ID card number bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - Validation result.
    #[inline(always)]
    fn is_valid_id_bytes(bytes: &[u8]) -> bool {
        if bytes.len() != ID_CARD_LEN {
            return false;
        }
        let ptr: *const u8 = bytes.as_ptr();
        match unsafe { Self::check_byte_from_body_ptr(ptr) } {
            Some(expected) => expected == unsafe { *ptr.add(ID_BODY_LEN) },
            None => false,
        }
    }

    /// Converts an erased reference back to `String` via `T::to_string`.
    ///
    /// # Arguments
    ///
    /// - `*const ()` - Erased pointer to the `T` instance.
    ///
    /// # Returns
    ///
    /// - `String` - Formatted string representation.
    #[inline(always)]
    fn to_string_erased<T>(ptr: *const ()) -> String
    where
        T: ToString,
    {
        unsafe { &*ptr.cast::<T>() }.to_string()
    }

    /// Dispatches known string-like types without heap allocation before falling back to `ToString`.
    ///
    /// # Arguments
    ///
    /// - `TypeId` - Lifetime-erased type identifier of the caller argument.
    /// - `*const ()` - Erased pointer to the caller argument.
    /// - `ToStringErasedFn` - Fallback conversion function for arbitrary `ToString` types.
    ///
    /// # Returns
    ///
    /// - `bool` - Validation result.
    #[inline(always)]
    fn is_valid_id_erased(tid: TypeId, ptr: *const (), to_string_fn: ToStringErasedFn) -> bool {
        if tid == TypeId::of::<&'static str>() {
            let slice: &str = unsafe { *ptr.cast::<&str>() };
            return Self::is_valid_id_bytes(slice.as_bytes());
        }
        if tid == TypeId::of::<&'static String>() {
            let string_ref: &String = unsafe { *ptr.cast::<&String>() };
            return Self::is_valid_id_bytes(string_ref.as_bytes());
        }
        if tid == TypeId::of::<String>() {
            let owned_ref: &String = unsafe { &*ptr.cast::<String>() };
            return Self::is_valid_id_bytes(owned_ref.as_bytes());
        }
        if tid == TypeId::of::<Cow<'static, str>>() {
            let cow_ref: &Cow<'_, str> = unsafe { &*ptr.cast::<Cow<'_, str>>() };
            return Self::is_valid_id_bytes(cow_ref.as_bytes());
        }
        let id_number_string: String = to_string_fn(ptr);
        Self::is_valid_id_bytes(id_number_string.as_bytes())
    }

    /// Validates whether a given string represents a valid Chinese ID card number.
    ///
    /// # Arguments
    ///
    /// - `T` - Type implementing ToString trait.
    ///
    /// # Returns
    ///
    /// - `bool` - Validation result.
    #[inline(always)]
    pub fn is_valid_id_number<T>(id_number: T) -> bool
    where
        T: ToString,
    {
        Self::is_valid_id_erased(
            Self::erased_type_id::<T>(),
            (&raw const id_number).cast::<()>(),
            Self::to_string_erased::<T>,
        )
    }

    /// Checks whether a given string represents an invalid Chinese ID card number.
    ///
    /// # Arguments
    ///
    /// - `T` - Type implementing ToString trait.
    ///
    /// # Returns
    ///
    /// - `bool` - Validation result.
    #[inline(always)]
    pub fn is_invalid_id_number<T>(id_number: T) -> bool
    where
        T: ToString,
    {
        !Self::is_valid_id_number(id_number)
    }

    /// Computes the GB 11643-1999 check character (`'0'..='9'` or `'X'`) for a 17-digit ID body.
    ///
    /// # Arguments
    ///
    /// - `&str` - First 17 ASCII digits of an ID card number.
    ///
    /// # Returns
    ///
    /// - `Option<char>` - Computed 18th check character, or `None` if length or digits are invalid.
    #[inline(always)]
    pub fn compute_check_char(prefix17: &str) -> Option<char> {
        let bytes: &[u8] = prefix17.as_bytes();
        if bytes.len() != ID_BODY_LEN {
            return None;
        }
        unsafe { Self::check_byte_from_body_ptr(bytes.as_ptr()) }.map(char::from)
    }

    /// Validates a batch of candidate ID strings into a reusable `Vec<bool>` using 4-way pipelined SIMD.
    ///
    /// Clears `out` and reuses its heap capacity to eliminate per-batch allocations while hoisting
    /// SIMD constants outside the inner loop.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Slice of candidate Chinese ID card strings.
    /// - `&mut Vec<bool>` - Reusable destination vector populated with per-ID validation booleans.
    #[inline]
    pub fn validate_batch_into(ids: &[&str], out: &mut Vec<bool>) {
        out.clear();
        let len: usize = ids.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        let mut i: usize = 0;
        #[cfg(target_arch = "aarch64")]
        unsafe {
            let v_zero: uint8x16_t = vdupq_n_u8(ASCII_ZERO);
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            let check_tbl: uint8x16_t = vld1q_u8(CHECK_CODES_16.as_ptr());
            let consts: (uint8x16_t, uint8x16_t, uint8x16_t) = (v_zero, weights, check_tbl);
            while i + 8 <= len {
                let b0: &[u8] = ids.get_unchecked(i).as_bytes();
                let b1: &[u8] = ids.get_unchecked(i + 1).as_bytes();
                let b2: &[u8] = ids.get_unchecked(i + 2).as_bytes();
                let b3: &[u8] = ids.get_unchecked(i + 3).as_bytes();
                let b4: &[u8] = ids.get_unchecked(i + 4).as_bytes();
                let b5: &[u8] = ids.get_unchecked(i + 5).as_bytes();
                let b6: &[u8] = ids.get_unchecked(i + 6).as_bytes();
                let b7: &[u8] = ids.get_unchecked(i + 7).as_bytes();
                if (b0.len() == ID_CARD_LEN)
                    & (b1.len() == ID_CARD_LEN)
                    & (b2.len() == ID_CARD_LEN)
                    & (b3.len() == ID_CARD_LEN)
                    & (b4.len() == ID_CARD_LEN)
                    & (b5.len() == ID_CARD_LEN)
                    & (b6.len() == ID_CARD_LEN)
                    & (b7.len() == ID_CARD_LEN)
                {
                    Self::validate_8_neon_hoisted(
                        [
                            b0.as_ptr(),
                            b1.as_ptr(),
                            b2.as_ptr(),
                            b3.as_ptr(),
                            b4.as_ptr(),
                            b5.as_ptr(),
                            b6.as_ptr(),
                            b7.as_ptr(),
                        ],
                        dst.add(i),
                        consts,
                    );
                } else {
                    *dst.add(i) = Self::is_valid_id_bytes(b0);
                    *dst.add(i + 1) = Self::is_valid_id_bytes(b1);
                    *dst.add(i + 2) = Self::is_valid_id_bytes(b2);
                    *dst.add(i + 3) = Self::is_valid_id_bytes(b3);
                    *dst.add(i + 4) = Self::is_valid_id_bytes(b4);
                    *dst.add(i + 5) = Self::is_valid_id_bytes(b5);
                    *dst.add(i + 6) = Self::is_valid_id_bytes(b6);
                    *dst.add(i + 7) = Self::is_valid_id_bytes(b7);
                }
                i += 8;
            }
            if i + 4 <= len {
                let b0: &[u8] = ids.get_unchecked(i).as_bytes();
                let b1: &[u8] = ids.get_unchecked(i + 1).as_bytes();
                let b2: &[u8] = ids.get_unchecked(i + 2).as_bytes();
                let b3: &[u8] = ids.get_unchecked(i + 3).as_bytes();
                if (b0.len() == ID_CARD_LEN)
                    & (b1.len() == ID_CARD_LEN)
                    & (b2.len() == ID_CARD_LEN)
                    & (b3.len() == ID_CARD_LEN)
                {
                    Self::validate_4_neon_hoisted(
                        [b0.as_ptr(), b1.as_ptr(), b2.as_ptr(), b3.as_ptr()],
                        dst.add(i),
                        consts,
                    );
                } else {
                    *dst.add(i) = Self::is_valid_id_bytes(b0);
                    *dst.add(i + 1) = Self::is_valid_id_bytes(b1);
                    *dst.add(i + 2) = Self::is_valid_id_bytes(b2);
                    *dst.add(i + 3) = Self::is_valid_id_bytes(b3);
                }
                i += 4;
            }
            while i < len {
                let b: &[u8] = ids.get_unchecked(i).as_bytes();
                *dst.add(i) = b.len() == ID_CARD_LEN
                    && Self::validate_18_neon_hoisted(b.as_ptr(), v_zero, weights);
                i += 1;
            }
            out.set_len(len);
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            #[cfg(any(target_feature = "avx512bw", not(debug_assertions)))]
            if len >= 16 {
                let use_avx512: bool = {
                    #[cfg(target_feature = "avx512bw")]
                    {
                        true
                    }
                    #[cfg(not(target_feature = "avx512bw"))]
                    {
                        Self::has_x86_avx512bw()
                    }
                };
                if use_avx512 {
                    while i + 16 <= len {
                        let mut all_18: bool = true;
                        let mut ptrs: [*const u8; 16] = [ids.get_unchecked(i).as_ptr(); 16];
                        let mut k: usize = 0;
                        while k < 16 {
                            let bk: &[u8] = ids.get_unchecked(i + k).as_bytes();
                            ptrs[k] = bk.as_ptr();
                            all_18 &= bk.len() == ID_CARD_LEN;
                            k += 1;
                        }
                        if all_18 {
                            Self::validate_16_avx512(ptrs, dst.add(i));
                        } else {
                            let mut j: usize = 0;
                            while j < 16 {
                                *dst.add(i + j) =
                                    Self::is_valid_id_bytes(ids.get_unchecked(i + j).as_bytes());
                                j += 1;
                            }
                        }
                        i += 16;
                    }
                }
            }
            #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
            if len - i >= 8 {
                let use_avx2: bool = {
                    #[cfg(target_feature = "avx2")]
                    {
                        true
                    }
                    #[cfg(not(target_feature = "avx2"))]
                    {
                        Self::has_x86_avx2()
                    }
                };
                if use_avx2 {
                    while i + 8 <= len {
                        let b0: &[u8] = ids.get_unchecked(i).as_bytes();
                        let b1: &[u8] = ids.get_unchecked(i + 1).as_bytes();
                        let b2: &[u8] = ids.get_unchecked(i + 2).as_bytes();
                        let b3: &[u8] = ids.get_unchecked(i + 3).as_bytes();
                        let b4: &[u8] = ids.get_unchecked(i + 4).as_bytes();
                        let b5: &[u8] = ids.get_unchecked(i + 5).as_bytes();
                        let b6: &[u8] = ids.get_unchecked(i + 6).as_bytes();
                        let b7: &[u8] = ids.get_unchecked(i + 7).as_bytes();
                        if (b0.len() == ID_CARD_LEN)
                            & (b1.len() == ID_CARD_LEN)
                            & (b2.len() == ID_CARD_LEN)
                            & (b3.len() == ID_CARD_LEN)
                            & (b4.len() == ID_CARD_LEN)
                            & (b5.len() == ID_CARD_LEN)
                            & (b6.len() == ID_CARD_LEN)
                            & (b7.len() == ID_CARD_LEN)
                        {
                            Self::validate_8_avx2(
                                [
                                    b0.as_ptr(),
                                    b1.as_ptr(),
                                    b2.as_ptr(),
                                    b3.as_ptr(),
                                    b4.as_ptr(),
                                    b5.as_ptr(),
                                    b6.as_ptr(),
                                    b7.as_ptr(),
                                ],
                                dst.add(i),
                            );
                        } else {
                            *dst.add(i) = Self::is_valid_id_bytes(b0);
                            *dst.add(i + 1) = Self::is_valid_id_bytes(b1);
                            *dst.add(i + 2) = Self::is_valid_id_bytes(b2);
                            *dst.add(i + 3) = Self::is_valid_id_bytes(b3);
                            *dst.add(i + 4) = Self::is_valid_id_bytes(b4);
                            *dst.add(i + 5) = Self::is_valid_id_bytes(b5);
                            *dst.add(i + 6) = Self::is_valid_id_bytes(b6);
                            *dst.add(i + 7) = Self::is_valid_id_bytes(b7);
                        }
                        i += 8;
                    }
                }
            }
            let consts: (__m128i, __m128i, __m128i, __m128i) = (
                _mm_setzero_si128(),
                _mm_set1_epi8(ASCII_ZERO as i8),
                _mm_set1_epi8(9),
                _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>()),
            );
            while i + 4 <= len {
                let b0: &[u8] = ids.get_unchecked(i).as_bytes();
                let b1: &[u8] = ids.get_unchecked(i + 1).as_bytes();
                let b2: &[u8] = ids.get_unchecked(i + 2).as_bytes();
                let b3: &[u8] = ids.get_unchecked(i + 3).as_bytes();
                if (b0.len() == ID_CARD_LEN)
                    & (b1.len() == ID_CARD_LEN)
                    & (b2.len() == ID_CARD_LEN)
                    & (b3.len() == ID_CARD_LEN)
                {
                    *dst.add(i) = Self::validate_18_x86_hoisted(b0.as_ptr(), consts);
                    *dst.add(i + 1) = Self::validate_18_x86_hoisted(b1.as_ptr(), consts);
                    *dst.add(i + 2) = Self::validate_18_x86_hoisted(b2.as_ptr(), consts);
                    *dst.add(i + 3) = Self::validate_18_x86_hoisted(b3.as_ptr(), consts);
                } else {
                    *dst.add(i) = Self::is_valid_id_bytes(b0);
                    *dst.add(i + 1) = Self::is_valid_id_bytes(b1);
                    *dst.add(i + 2) = Self::is_valid_id_bytes(b2);
                    *dst.add(i + 3) = Self::is_valid_id_bytes(b3);
                }
                i += 4;
            }
            while i < len {
                let b: &[u8] = ids.get_unchecked(i).as_bytes();
                *dst.add(i) =
                    b.len() == ID_CARD_LEN && Self::validate_18_x86_hoisted(b.as_ptr(), consts);
                i += 1;
            }
            out.set_len(len);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        unsafe {
            while i < len {
                *dst.add(i) = Self::is_valid_id_bytes(ids.get_unchecked(i).as_bytes());
                i += 1;
            }
            out.set_len(len);
        }
    }

    /// Validates a contiguous slice of fixed 18-byte candidate IDs into a reusable `Vec<bool>`.
    ///
    /// Eliminates per-element length checks and pointer indirection by streaming 4-way pipelined
    /// SIMD directly over the contiguous `[u8; 18]` array.
    ///
    /// # Arguments
    ///
    /// - `&[[u8; 18]]` - Contiguous slice of fixed 18-byte candidate ID card numbers.
    /// - `&mut Vec<bool>` - Reusable destination vector populated with per-ID validation booleans.
    #[inline]
    pub fn validate_fixed_batch_into(ids: &[[u8; 18]], out: &mut Vec<bool>) {
        out.clear();
        let len: usize = ids.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        let mut i: usize = 0;
        #[cfg(target_arch = "aarch64")]
        unsafe {
            let v_zero: uint8x16_t = vdupq_n_u8(ASCII_ZERO);
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            let check_tbl: uint8x16_t = vld1q_u8(CHECK_CODES_16.as_ptr());
            let consts: (uint8x16_t, uint8x16_t, uint8x16_t) = (v_zero, weights, check_tbl);
            while i + 16 <= len {
                Self::validate_16_neon_hoisted(
                    [
                        ids.get_unchecked(i).as_ptr(),
                        ids.get_unchecked(i + 1).as_ptr(),
                        ids.get_unchecked(i + 2).as_ptr(),
                        ids.get_unchecked(i + 3).as_ptr(),
                        ids.get_unchecked(i + 4).as_ptr(),
                        ids.get_unchecked(i + 5).as_ptr(),
                        ids.get_unchecked(i + 6).as_ptr(),
                        ids.get_unchecked(i + 7).as_ptr(),
                        ids.get_unchecked(i + 8).as_ptr(),
                        ids.get_unchecked(i + 9).as_ptr(),
                        ids.get_unchecked(i + 10).as_ptr(),
                        ids.get_unchecked(i + 11).as_ptr(),
                        ids.get_unchecked(i + 12).as_ptr(),
                        ids.get_unchecked(i + 13).as_ptr(),
                        ids.get_unchecked(i + 14).as_ptr(),
                        ids.get_unchecked(i + 15).as_ptr(),
                    ],
                    dst.add(i),
                    consts,
                );
                i += 16;
            }
            if i + 8 <= len {
                Self::validate_8_neon_hoisted(
                    [
                        ids.get_unchecked(i).as_ptr(),
                        ids.get_unchecked(i + 1).as_ptr(),
                        ids.get_unchecked(i + 2).as_ptr(),
                        ids.get_unchecked(i + 3).as_ptr(),
                        ids.get_unchecked(i + 4).as_ptr(),
                        ids.get_unchecked(i + 5).as_ptr(),
                        ids.get_unchecked(i + 6).as_ptr(),
                        ids.get_unchecked(i + 7).as_ptr(),
                    ],
                    dst.add(i),
                    consts,
                );
                i += 8;
            }
            if i + 4 <= len {
                Self::validate_4_neon_hoisted(
                    [
                        ids.get_unchecked(i).as_ptr(),
                        ids.get_unchecked(i + 1).as_ptr(),
                        ids.get_unchecked(i + 2).as_ptr(),
                        ids.get_unchecked(i + 3).as_ptr(),
                    ],
                    dst.add(i),
                    consts,
                );
                i += 4;
            }
            while i < len {
                *dst.add(i) =
                    Self::validate_18_neon_hoisted(ids.get_unchecked(i).as_ptr(), v_zero, weights);
                i += 1;
            }
            out.set_len(len);
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            #[cfg(any(target_feature = "avx512bw", not(debug_assertions)))]
            if len >= 16 {
                let use_avx512: bool = {
                    #[cfg(target_feature = "avx512bw")]
                    {
                        true
                    }
                    #[cfg(not(target_feature = "avx512bw"))]
                    {
                        Self::has_x86_avx512bw()
                    }
                };
                if use_avx512 {
                    while i + 16 <= len {
                        Self::validate_16_avx512(
                            [
                                ids.get_unchecked(i).as_ptr(),
                                ids.get_unchecked(i + 1).as_ptr(),
                                ids.get_unchecked(i + 2).as_ptr(),
                                ids.get_unchecked(i + 3).as_ptr(),
                                ids.get_unchecked(i + 4).as_ptr(),
                                ids.get_unchecked(i + 5).as_ptr(),
                                ids.get_unchecked(i + 6).as_ptr(),
                                ids.get_unchecked(i + 7).as_ptr(),
                                ids.get_unchecked(i + 8).as_ptr(),
                                ids.get_unchecked(i + 9).as_ptr(),
                                ids.get_unchecked(i + 10).as_ptr(),
                                ids.get_unchecked(i + 11).as_ptr(),
                                ids.get_unchecked(i + 12).as_ptr(),
                                ids.get_unchecked(i + 13).as_ptr(),
                                ids.get_unchecked(i + 14).as_ptr(),
                                ids.get_unchecked(i + 15).as_ptr(),
                            ],
                            dst.add(i),
                        );
                        i += 16;
                    }
                }
            }
            #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
            if len - i >= 8 {
                let use_avx2: bool = {
                    #[cfg(target_feature = "avx2")]
                    {
                        true
                    }
                    #[cfg(not(target_feature = "avx2"))]
                    {
                        Self::has_x86_avx2()
                    }
                };
                if use_avx2 {
                    while i + 8 <= len {
                        Self::validate_8_avx2(
                            [
                                ids.get_unchecked(i).as_ptr(),
                                ids.get_unchecked(i + 1).as_ptr(),
                                ids.get_unchecked(i + 2).as_ptr(),
                                ids.get_unchecked(i + 3).as_ptr(),
                                ids.get_unchecked(i + 4).as_ptr(),
                                ids.get_unchecked(i + 5).as_ptr(),
                                ids.get_unchecked(i + 6).as_ptr(),
                                ids.get_unchecked(i + 7).as_ptr(),
                            ],
                            dst.add(i),
                        );
                        i += 8;
                    }
                }
            }
            let consts: (__m128i, __m128i, __m128i, __m128i) = (
                _mm_setzero_si128(),
                _mm_set1_epi8(ASCII_ZERO as i8),
                _mm_set1_epi8(9),
                _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>()),
            );
            while i + 4 <= len {
                *dst.add(i) = Self::validate_18_x86_hoisted(ids.get_unchecked(i).as_ptr(), consts);
                *dst.add(i + 1) =
                    Self::validate_18_x86_hoisted(ids.get_unchecked(i + 1).as_ptr(), consts);
                *dst.add(i + 2) =
                    Self::validate_18_x86_hoisted(ids.get_unchecked(i + 2).as_ptr(), consts);
                *dst.add(i + 3) =
                    Self::validate_18_x86_hoisted(ids.get_unchecked(i + 3).as_ptr(), consts);
                i += 4;
            }
            while i < len {
                *dst.add(i) = Self::validate_18_x86_hoisted(ids.get_unchecked(i).as_ptr(), consts);
                i += 1;
            }
            out.set_len(len);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        unsafe {
            while i < len {
                *dst.add(i) = Self::is_valid_id_bytes(ids.get_unchecked(i));
                i += 1;
            }
            out.set_len(len);
        }
    }

    /// Validates checksum and calendar date, extracting structured [`ChineseIdInfo`].
    ///
    /// # Arguments
    ///
    /// - `&str` - 18-character Chinese ID card number.
    ///
    /// # Returns
    ///
    /// - `Option<ChineseIdInfo>` - Parsed metadata when checksum and calendar date are valid.
    #[inline]
    pub fn parse(id_number: &str) -> Option<ChineseIdInfo> {
        let bytes: &[u8] = id_number.as_bytes();
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            if bytes.len() != ID_CARD_LEN {
                return None;
            }
            let ptr: *const u8 = bytes.as_ptr();
            let (region_code, birth_year, birth_month, birth_day, is_male): (
                u32,
                u16,
                u8,
                u8,
                bool,
            ) = unsafe {
                let raw: uint8x16_t = vld1q_u8(ptr);
                let tail16: u16 = read_unaligned(ptr.add(16).cast::<u16>());
                let d16: u8 = (tail16 as u8).wrapping_sub(ASCII_ZERO);
                let chk: u8 = (tail16 >> 8) as u8;
                let digits: uint8x16_t = vsubq_u8(raw, vdupq_n_u8(ASCII_ZERO));
                let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
                let max_d: u8 = vmaxvq_u8(digits);
                let sum16: u32 = u32::from(vaddlvq_u8(vmulq_u8(digits, weights)));
                if max_d.max(d16) > 9 {
                    return None;
                }
                let sum: u32 = sum16 + (u32::from(d16) << 1);
                let q: u32 = (sum * 2979) >> 15;
                let rem: usize = (sum - q * 11) as usize;
                if *CHECK_CODES.get_unchecked(rem) != chk {
                    return None;
                }
                let lo: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(digits));
                let hi: u64 = vgetq_lane_u64::<1>(vreinterpretq_u64_u8(digits));
                let p_lo: u64 =
                    ((lo & 0x00FF_00FF_00FF_00FF) * 10) + ((lo >> 8) & 0x00FF_00FF_00FF_00FF);
                let p_hi: u64 =
                    ((hi & 0x00FF_00FF_00FF_00FF) * 10) + ((hi >> 8) & 0x00FF_00FF_00FF_00FF);
                let reg: u32 = (((p_lo & 0xFFFF) * 10_000)
                    + (((p_lo >> 16) & 0xFFFF) * 100)
                    + ((p_lo >> 32) & 0xFFFF)) as u32;
                let year: u16 = ((p_lo >> 48) * 100 + (p_hi & 0xFFFF)) as u16;
                let month: u8 = ((p_hi >> 16) & 0xFF) as u8;
                let day: u8 = ((p_hi >> 32) & 0xFF) as u8;
                (reg, year, month, day, (d16 & 1) == 1)
            };
            if !(MIN_BIRTH_YEAR..=MAX_BIRTH_YEAR).contains(&birth_year)
                || !(1..=12).contains(&birth_month)
            {
                return None;
            }
            let is_leap: bool = (birth_year & 3) == 0 && birth_year != 1900 && birth_year != 2100;
            let max_day: u8 = if birth_month == 2 && is_leap {
                29
            } else {
                unsafe { *DAYS_IN_MONTH.get_unchecked((birth_month - 1) as usize) }
            };
            if birth_day == 0 || birth_day > max_day {
                return None;
            }
            Some(ChineseIdInfo::new_packed(
                region_code,
                birth_year,
                birth_month,
                birth_day,
                is_male,
            ))
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            if !Self::is_valid_id_bytes(bytes) {
                return None;
            }
            let ptr: *const u8 = bytes.as_ptr();
            let region_code: u32 = unsafe { Self::parse_6_digits(ptr) };
            let birth_year: u16 = unsafe { Self::parse_4_digits(ptr.add(6)) };
            let birth_month: u8 = unsafe { Self::parse_2_digits(ptr.add(10)) };
            let birth_day: u8 = unsafe { Self::parse_2_digits(ptr.add(12)) };
            if !(MIN_BIRTH_YEAR..=MAX_BIRTH_YEAR).contains(&birth_year)
                || !(1..=12).contains(&birth_month)
            {
                return None;
            }
            let is_leap: bool = (birth_year & 3) == 0 && birth_year != 1900 && birth_year != 2100;
            let max_day: u8 = if birth_month == 2 && is_leap {
                29
            } else {
                unsafe { *DAYS_IN_MONTH.get_unchecked((birth_month - 1) as usize) }
            };
            if birth_day == 0 || birth_day > max_day {
                return None;
            }
            let is_male: bool = ((unsafe { *ptr.add(16) } - ASCII_ZERO) & 1) == 1;
            Some(ChineseIdInfo::new_packed(
                region_code,
                birth_year,
                birth_month,
                birth_day,
                is_male,
            ))
        }
    }

    /// Validates checksums and calendar dates for a batch of candidate ID strings into reusable `out`.
    ///
    /// Reuses the 4-way SIMD digit unpack and check-digit pipeline to extract [`ChineseIdInfo`]
    /// with zero per-call heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Slice of candidate Chinese ID card strings.
    /// - `&mut Vec<Option<ChineseIdInfo>>` - Reusable destination vector cleared and populated in order.
    #[inline]
    pub fn parse_batch_into(ids: &[&str], out: &mut Vec<Option<ChineseIdInfo>>) {
        out.clear();
        let len: usize = ids.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut Option<ChineseIdInfo> = out.as_mut_ptr();
        let mut i: usize = 0;
        #[cfg(target_arch = "aarch64")]
        unsafe {
            let v_zero: uint8x16_t = vdupq_n_u8(ASCII_ZERO);
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            let check_tbl: uint8x16_t = vld1q_u8(CHECK_CODES_16.as_ptr());
            let pair_w: uint8x16_t = vld1q_u8(PAIR_WEIGHTS_16.as_ptr());
            let dim_tbl: uint8x16_t = vld1q_u8(DAYS_IN_MONTH_16.as_ptr());
            let consts8: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
                (v_zero, weights, check_tbl, pair_w, dim_tbl);
            let consts4: (uint8x16_t, uint8x16_t, uint8x16_t) = (v_zero, weights, check_tbl);
            while i + 16 <= len {
                let b0: &[u8] = ids.get_unchecked(i).as_bytes();
                let b1: &[u8] = ids.get_unchecked(i + 1).as_bytes();
                let b2: &[u8] = ids.get_unchecked(i + 2).as_bytes();
                let b3: &[u8] = ids.get_unchecked(i + 3).as_bytes();
                let b4: &[u8] = ids.get_unchecked(i + 4).as_bytes();
                let b5: &[u8] = ids.get_unchecked(i + 5).as_bytes();
                let b6: &[u8] = ids.get_unchecked(i + 6).as_bytes();
                let b7: &[u8] = ids.get_unchecked(i + 7).as_bytes();
                let b8: &[u8] = ids.get_unchecked(i + 8).as_bytes();
                let b9: &[u8] = ids.get_unchecked(i + 9).as_bytes();
                let b10: &[u8] = ids.get_unchecked(i + 10).as_bytes();
                let b11: &[u8] = ids.get_unchecked(i + 11).as_bytes();
                let b12: &[u8] = ids.get_unchecked(i + 12).as_bytes();
                let b13: &[u8] = ids.get_unchecked(i + 13).as_bytes();
                let b14: &[u8] = ids.get_unchecked(i + 14).as_bytes();
                let b15: &[u8] = ids.get_unchecked(i + 15).as_bytes();
                let ok0: bool = (b0.len() == ID_CARD_LEN)
                    & (b1.len() == ID_CARD_LEN)
                    & (b2.len() == ID_CARD_LEN)
                    & (b3.len() == ID_CARD_LEN);
                let ok1: bool = (b4.len() == ID_CARD_LEN)
                    & (b5.len() == ID_CARD_LEN)
                    & (b6.len() == ID_CARD_LEN)
                    & (b7.len() == ID_CARD_LEN);
                let ok2: bool = (b8.len() == ID_CARD_LEN)
                    & (b9.len() == ID_CARD_LEN)
                    & (b10.len() == ID_CARD_LEN)
                    & (b11.len() == ID_CARD_LEN);
                let ok3: bool = (b12.len() == ID_CARD_LEN)
                    & (b13.len() == ID_CARD_LEN)
                    & (b14.len() == ID_CARD_LEN)
                    & (b15.len() == ID_CARD_LEN);
                if (ok0 & ok1) & (ok2 & ok3) {
                    Self::parse_16_neon_hoisted(
                        [
                            b0.as_ptr(),
                            b1.as_ptr(),
                            b2.as_ptr(),
                            b3.as_ptr(),
                            b4.as_ptr(),
                            b5.as_ptr(),
                            b6.as_ptr(),
                            b7.as_ptr(),
                            b8.as_ptr(),
                            b9.as_ptr(),
                            b10.as_ptr(),
                            b11.as_ptr(),
                            b12.as_ptr(),
                            b13.as_ptr(),
                            b14.as_ptr(),
                            b15.as_ptr(),
                        ],
                        dst.add(i),
                        consts8,
                    );
                } else {
                    let grp: [&[u8]; 16] = [
                        b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15,
                    ];
                    let mut m: usize = 0;
                    while m < 16 {
                        let bm: &[u8] = grp[m];
                        dst.add(i + m).write(if bm.len() == ID_CARD_LEN {
                            Self::parse_18_neon_hoisted(bm.as_ptr(), v_zero, weights)
                        } else {
                            None
                        });
                        m += 1;
                    }
                }
                i += 16;
            }
            if i + 8 <= len {
                let b0: &[u8] = ids.get_unchecked(i).as_bytes();
                let b1: &[u8] = ids.get_unchecked(i + 1).as_bytes();
                let b2: &[u8] = ids.get_unchecked(i + 2).as_bytes();
                let b3: &[u8] = ids.get_unchecked(i + 3).as_bytes();
                let b4: &[u8] = ids.get_unchecked(i + 4).as_bytes();
                let b5: &[u8] = ids.get_unchecked(i + 5).as_bytes();
                let b6: &[u8] = ids.get_unchecked(i + 6).as_bytes();
                let b7: &[u8] = ids.get_unchecked(i + 7).as_bytes();
                if (b0.len() == ID_CARD_LEN)
                    & (b1.len() == ID_CARD_LEN)
                    & (b2.len() == ID_CARD_LEN)
                    & (b3.len() == ID_CARD_LEN)
                    & (b4.len() == ID_CARD_LEN)
                    & (b5.len() == ID_CARD_LEN)
                    & (b6.len() == ID_CARD_LEN)
                    & (b7.len() == ID_CARD_LEN)
                {
                    Self::parse_8_neon_hoisted(
                        [
                            b0.as_ptr(),
                            b1.as_ptr(),
                            b2.as_ptr(),
                            b3.as_ptr(),
                            b4.as_ptr(),
                            b5.as_ptr(),
                            b6.as_ptr(),
                            b7.as_ptr(),
                        ],
                        dst.add(i),
                        consts8,
                    );
                } else {
                    let grp: [&[u8]; 8] = [b0, b1, b2, b3, b4, b5, b6, b7];
                    let mut k: usize = 0;
                    while k < 8 {
                        let bk: &[u8] = grp[k];
                        dst.add(i + k).write(if bk.len() == ID_CARD_LEN {
                            Self::parse_18_neon_hoisted(bk.as_ptr(), v_zero, weights)
                        } else {
                            None
                        });
                        k += 1;
                    }
                }
                i += 8;
            }
            if i + 4 <= len {
                let b0: &[u8] = ids.get_unchecked(i).as_bytes();
                let b1: &[u8] = ids.get_unchecked(i + 1).as_bytes();
                let b2: &[u8] = ids.get_unchecked(i + 2).as_bytes();
                let b3: &[u8] = ids.get_unchecked(i + 3).as_bytes();
                if (b0.len() == ID_CARD_LEN)
                    & (b1.len() == ID_CARD_LEN)
                    & (b2.len() == ID_CARD_LEN)
                    & (b3.len() == ID_CARD_LEN)
                {
                    Self::parse_4_neon_hoisted(
                        [b0.as_ptr(), b1.as_ptr(), b2.as_ptr(), b3.as_ptr()],
                        dst.add(i),
                        consts4,
                    );
                } else {
                    let grp: [&[u8]; 4] = [b0, b1, b2, b3];
                    let mut k: usize = 0;
                    while k < 4 {
                        let bk: &[u8] = grp[k];
                        dst.add(i + k).write(if bk.len() == ID_CARD_LEN {
                            Self::parse_18_neon_hoisted(bk.as_ptr(), v_zero, weights)
                        } else {
                            None
                        });
                        k += 1;
                    }
                }
                i += 4;
            }
            while i < len {
                let b: &[u8] = ids.get_unchecked(i).as_bytes();
                dst.add(i).write(if b.len() == ID_CARD_LEN {
                    Self::parse_18_neon_hoisted(b.as_ptr(), v_zero, weights)
                } else {
                    None
                });
                i += 1;
            }
            out.set_len(len);
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            #[cfg(any(target_feature = "avx512bw", not(debug_assertions)))]
            if len >= 16 {
                let use_avx512: bool = {
                    #[cfg(target_feature = "avx512bw")]
                    {
                        true
                    }
                    #[cfg(not(target_feature = "avx512bw"))]
                    {
                        Self::has_x86_avx512bw()
                    }
                };
                if use_avx512 {
                    while i + 16 <= len {
                        let mut all_18: bool = true;
                        let mut ptrs: [*const u8; 16] = [ids.get_unchecked(i).as_ptr(); 16];
                        let mut k: usize = 0;
                        while k < 16 {
                            let bk: &[u8] = ids.get_unchecked(i + k).as_bytes();
                            ptrs[k] = bk.as_ptr();
                            all_18 &= bk.len() == ID_CARD_LEN;
                            k += 1;
                        }
                        if all_18 {
                            Self::parse_16_avx512(ptrs, dst.add(i));
                        } else {
                            let consts_fb: (__m128i, __m128i, __m128i, __m128i) = (
                                _mm_setzero_si128(),
                                _mm_set1_epi8(ASCII_ZERO as i8),
                                _mm_set1_epi8(9),
                                _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>()),
                            );
                            let mut j: usize = 0;
                            while j < 16 {
                                let bj: &[u8] = ids.get_unchecked(i + j).as_bytes();
                                dst.add(i + j).write(
                                    if bj.len() == ID_CARD_LEN
                                        && Self::validate_18_x86_hoisted(bj.as_ptr(), consts_fb)
                                    {
                                        let d16: u8 =
                                            (*bj.as_ptr().add(16)).wrapping_sub(ASCII_ZERO);
                                        Self::parse_validated_18_swar(bj.as_ptr(), d16)
                                    } else {
                                        None
                                    },
                                );
                                j += 1;
                            }
                        }
                        i += 16;
                    }
                }
            }
            #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
            if len - i >= 8 {
                let use_avx2: bool = {
                    #[cfg(target_feature = "avx2")]
                    {
                        true
                    }
                    #[cfg(not(target_feature = "avx2"))]
                    {
                        Self::has_x86_avx2()
                    }
                };
                if use_avx2 {
                    while i + 8 <= len {
                        let b0: &[u8] = ids.get_unchecked(i).as_bytes();
                        let b1: &[u8] = ids.get_unchecked(i + 1).as_bytes();
                        let b2: &[u8] = ids.get_unchecked(i + 2).as_bytes();
                        let b3: &[u8] = ids.get_unchecked(i + 3).as_bytes();
                        let b4: &[u8] = ids.get_unchecked(i + 4).as_bytes();
                        let b5: &[u8] = ids.get_unchecked(i + 5).as_bytes();
                        let b6: &[u8] = ids.get_unchecked(i + 6).as_bytes();
                        let b7: &[u8] = ids.get_unchecked(i + 7).as_bytes();
                        if (b0.len() == ID_CARD_LEN)
                            & (b1.len() == ID_CARD_LEN)
                            & (b2.len() == ID_CARD_LEN)
                            & (b3.len() == ID_CARD_LEN)
                            & (b4.len() == ID_CARD_LEN)
                            & (b5.len() == ID_CARD_LEN)
                            & (b6.len() == ID_CARD_LEN)
                            & (b7.len() == ID_CARD_LEN)
                        {
                            Self::parse_8_avx2(
                                [
                                    b0.as_ptr(),
                                    b1.as_ptr(),
                                    b2.as_ptr(),
                                    b3.as_ptr(),
                                    b4.as_ptr(),
                                    b5.as_ptr(),
                                    b6.as_ptr(),
                                    b7.as_ptr(),
                                ],
                                dst.add(i),
                            );
                        } else {
                            let consts_fb: (__m128i, __m128i, __m128i, __m128i) = (
                                _mm_setzero_si128(),
                                _mm_set1_epi8(ASCII_ZERO as i8),
                                _mm_set1_epi8(9),
                                _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>()),
                            );
                            let grp: [&[u8]; 8] = [b0, b1, b2, b3, b4, b5, b6, b7];
                            let mut k: usize = 0;
                            while k < 8 {
                                let bk: &[u8] = grp[k];
                                dst.add(i + k).write(
                                    if bk.len() == ID_CARD_LEN
                                        && Self::validate_18_x86_hoisted(bk.as_ptr(), consts_fb)
                                    {
                                        let d16: u8 =
                                            (*bk.as_ptr().add(16)).wrapping_sub(ASCII_ZERO);
                                        Self::parse_validated_18_swar(bk.as_ptr(), d16)
                                    } else {
                                        None
                                    },
                                );
                                k += 1;
                            }
                        }
                        i += 8;
                    }
                }
            }
            let consts: (__m128i, __m128i, __m128i, __m128i) = (
                _mm_setzero_si128(),
                _mm_set1_epi8(ASCII_ZERO as i8),
                _mm_set1_epi8(9),
                _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>()),
            );
            while i < len {
                let b: &[u8] = ids.get_unchecked(i).as_bytes();
                dst.add(i).write(
                    if b.len() == ID_CARD_LEN && Self::validate_18_x86_hoisted(b.as_ptr(), consts) {
                        let d16: u8 = (*b.as_ptr().add(16)).wrapping_sub(ASCII_ZERO);
                        Self::parse_validated_18_swar(b.as_ptr(), d16)
                    } else {
                        None
                    },
                );
                i += 1;
            }
            out.set_len(len);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        unsafe {
            while i < len {
                let b: &[u8] = ids.get_unchecked(i).as_bytes();
                dst.add(i).write(if Self::is_valid_id_bytes(b) {
                    let d16: u8 = (*b.as_ptr().add(16)).wrapping_sub(ASCII_ZERO);
                    Self::parse_validated_18_swar(b.as_ptr(), d16)
                } else {
                    None
                });
                i += 1;
            }
            out.set_len(len);
        }
    }

    /// Validates checksums and calendar dates for a contiguous slice of fixed 18-byte IDs into reusable `out`.
    ///
    /// Eliminates per-element length checks and pointer indirection while streaming 4-way pipelined
    /// SIMD digit unpack, check-digit verification, and 64-bit SWAR field extraction.
    ///
    /// # Arguments
    ///
    /// - `&[[u8; 18]]` - Contiguous slice of fixed 18-byte candidate ID card numbers.
    /// - `&mut Vec<Option<ChineseIdInfo>>` - Reusable destination vector cleared and populated in order.
    #[inline]
    pub fn parse_fixed_batch_into(ids: &[[u8; 18]], out: &mut Vec<Option<ChineseIdInfo>>) {
        const _: () = assert!(
            size_of::<Option<ChineseIdInfo>>() == size_of::<u64>()
                && align_of::<Option<ChineseIdInfo>>() == align_of::<u64>()
        );
        out.clear();
        let len: usize = ids.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut Option<ChineseIdInfo> = out.as_mut_ptr();
        let mut i: usize = 0;
        #[cfg(target_arch = "aarch64")]
        unsafe {
            let v_zero: uint8x16_t = vdupq_n_u8(ASCII_ZERO);
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            let check_tbl: uint8x16_t = vld1q_u8(CHECK_CODES_16.as_ptr());
            let pair_w: uint8x16_t = vld1q_u8(PAIR_WEIGHTS_16.as_ptr());
            let dim_tbl: uint8x16_t = vld1q_u8(DAYS_IN_MONTH_16.as_ptr());
            let consts8: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
                (v_zero, weights, check_tbl, pair_w, dim_tbl);
            let consts4: (uint8x16_t, uint8x16_t, uint8x16_t) = (v_zero, weights, check_tbl);
            while i + 16 <= len {
                Self::parse_16_neon_hoisted(
                    [
                        ids.get_unchecked(i).as_ptr(),
                        ids.get_unchecked(i + 1).as_ptr(),
                        ids.get_unchecked(i + 2).as_ptr(),
                        ids.get_unchecked(i + 3).as_ptr(),
                        ids.get_unchecked(i + 4).as_ptr(),
                        ids.get_unchecked(i + 5).as_ptr(),
                        ids.get_unchecked(i + 6).as_ptr(),
                        ids.get_unchecked(i + 7).as_ptr(),
                        ids.get_unchecked(i + 8).as_ptr(),
                        ids.get_unchecked(i + 9).as_ptr(),
                        ids.get_unchecked(i + 10).as_ptr(),
                        ids.get_unchecked(i + 11).as_ptr(),
                        ids.get_unchecked(i + 12).as_ptr(),
                        ids.get_unchecked(i + 13).as_ptr(),
                        ids.get_unchecked(i + 14).as_ptr(),
                        ids.get_unchecked(i + 15).as_ptr(),
                    ],
                    dst.add(i),
                    consts8,
                );
                i += 16;
            }
            if i + 8 <= len {
                Self::parse_8_neon_hoisted(
                    [
                        ids.get_unchecked(i).as_ptr(),
                        ids.get_unchecked(i + 1).as_ptr(),
                        ids.get_unchecked(i + 2).as_ptr(),
                        ids.get_unchecked(i + 3).as_ptr(),
                        ids.get_unchecked(i + 4).as_ptr(),
                        ids.get_unchecked(i + 5).as_ptr(),
                        ids.get_unchecked(i + 6).as_ptr(),
                        ids.get_unchecked(i + 7).as_ptr(),
                    ],
                    dst.add(i),
                    consts8,
                );
                i += 8;
            }
            if i + 4 <= len {
                Self::parse_4_neon_hoisted(
                    [
                        ids.get_unchecked(i).as_ptr(),
                        ids.get_unchecked(i + 1).as_ptr(),
                        ids.get_unchecked(i + 2).as_ptr(),
                        ids.get_unchecked(i + 3).as_ptr(),
                    ],
                    dst.add(i),
                    consts4,
                );
                i += 4;
            }
            while i < len {
                dst.add(i).write(Self::parse_18_neon_hoisted(
                    ids.get_unchecked(i).as_ptr(),
                    v_zero,
                    weights,
                ));
                i += 1;
            }
            out.set_len(len);
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            #[cfg(any(target_feature = "avx512bw", not(debug_assertions)))]
            if len >= 16 {
                let use_avx512: bool = {
                    #[cfg(target_feature = "avx512bw")]
                    {
                        true
                    }
                    #[cfg(not(target_feature = "avx512bw"))]
                    {
                        Self::has_x86_avx512bw()
                    }
                };
                if use_avx512 {
                    while i + 16 <= len {
                        Self::parse_16_avx512(
                            [
                                ids.get_unchecked(i).as_ptr(),
                                ids.get_unchecked(i + 1).as_ptr(),
                                ids.get_unchecked(i + 2).as_ptr(),
                                ids.get_unchecked(i + 3).as_ptr(),
                                ids.get_unchecked(i + 4).as_ptr(),
                                ids.get_unchecked(i + 5).as_ptr(),
                                ids.get_unchecked(i + 6).as_ptr(),
                                ids.get_unchecked(i + 7).as_ptr(),
                                ids.get_unchecked(i + 8).as_ptr(),
                                ids.get_unchecked(i + 9).as_ptr(),
                                ids.get_unchecked(i + 10).as_ptr(),
                                ids.get_unchecked(i + 11).as_ptr(),
                                ids.get_unchecked(i + 12).as_ptr(),
                                ids.get_unchecked(i + 13).as_ptr(),
                                ids.get_unchecked(i + 14).as_ptr(),
                                ids.get_unchecked(i + 15).as_ptr(),
                            ],
                            dst.add(i),
                        );
                        i += 16;
                    }
                }
            }
            #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
            if len - i >= 8 {
                let use_avx2: bool = {
                    #[cfg(target_feature = "avx2")]
                    {
                        true
                    }
                    #[cfg(not(target_feature = "avx2"))]
                    {
                        Self::has_x86_avx2()
                    }
                };
                if use_avx2 {
                    while i + 8 <= len {
                        Self::parse_8_avx2(
                            [
                                ids.get_unchecked(i).as_ptr(),
                                ids.get_unchecked(i + 1).as_ptr(),
                                ids.get_unchecked(i + 2).as_ptr(),
                                ids.get_unchecked(i + 3).as_ptr(),
                                ids.get_unchecked(i + 4).as_ptr(),
                                ids.get_unchecked(i + 5).as_ptr(),
                                ids.get_unchecked(i + 6).as_ptr(),
                                ids.get_unchecked(i + 7).as_ptr(),
                            ],
                            dst.add(i),
                        );
                        i += 8;
                    }
                }
            }
            let consts: (__m128i, __m128i, __m128i, __m128i) = (
                _mm_setzero_si128(),
                _mm_set1_epi8(ASCII_ZERO as i8),
                _mm_set1_epi8(9),
                _mm_loadu_si128(WEIGHTS.as_ptr().cast::<__m128i>()),
            );
            while i < len {
                let ptr: *const u8 = ids.get_unchecked(i).as_ptr();
                dst.add(i)
                    .write(if Self::validate_18_x86_hoisted(ptr, consts) {
                        let d16: u8 = (*ptr.add(16)).wrapping_sub(ASCII_ZERO);
                        Self::parse_validated_18_swar(ptr, d16)
                    } else {
                        None
                    });
                i += 1;
            }
            out.set_len(len);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        unsafe {
            while i < len {
                let b: &[u8; 18] = ids.get_unchecked(i);
                dst.add(i).write(if Self::is_valid_id_bytes(b) {
                    let d16: u8 = (*b.as_ptr().add(16)).wrapping_sub(ASCII_ZERO);
                    Self::parse_validated_18_swar(b.as_ptr(), d16)
                } else {
                    None
                });
                i += 1;
            }
            out.set_len(len);
        }
    }

    /// Validates a single 18-byte candidate and writes its birth-date-redacted 18 bytes at `dst` in one NEON load.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to 18 candidate ASCII bytes.
    /// - `*mut u8` - Destination pointer with capacity for 18 bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when valid (and `dst[..18]` has been populated), `false` otherwise.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn validate_and_mask_18_neon(src: *const u8, dst: *mut u8) -> bool {
        unsafe {
            let raw: uint8x16_t = vld1q_u8(src);
            let tail16: u16 = read_unaligned(src.add(16).cast::<u16>());
            let d16: u8 = (tail16 as u8).wrapping_sub(ASCII_ZERO);
            let chk: u8 = (tail16 >> 8) as u8;
            let digits: uint8x16_t = vsubq_u8(raw, vdupq_n_u8(ASCII_ZERO));
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            let max_d: u8 = vmaxvq_u8(digits);
            let sum16: u32 = u32::from(vaddlvq_u8(vmulq_u8(digits, weights)));
            if max_d.max(d16) > 9 {
                return false;
            }
            let sum: u32 = sum16 + (u32::from(d16) << 1);
            let q: u32 = (sum * 2979) >> 15;
            let rem: usize = (sum - q * 11) as usize;
            if *CHECK_CODES.get_unchecked(rem) != chk {
                return false;
            }
            let mask_v: uint8x16_t = vld1q_u8(MASK_NEON_SELECT.as_ptr());
            vst1q_u8(dst, vbslq_u8(mask_v, vdupq_n_u8(MASK_BYTE), raw));
            write_unaligned(dst.add(16).cast::<u16>(), tail16);
            true
        }
    }

    /// Validates `id_number` and writes its birth-date-redacted form (`6..14` replaced with `'*'`) into `out`.
    ///
    /// Clears `out` and reuses its heap capacity to avoid per-call allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - 18-character Chinese ID card number.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `id_number` is valid and masked into `out`, `false` otherwise.
    #[inline]
    pub fn mask_into(id_number: &str, out_str: &mut String) -> bool {
        out_str.clear();
        let bytes: &[u8] = id_number.as_bytes();
        #[cfg(target_arch = "aarch64")]
        {
            if bytes.len() != ID_CARD_LEN {
                return false;
            }
            let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
            if out.capacity() < ID_CARD_LEN {
                out.reserve_exact(ID_CARD_LEN);
            }
            unsafe {
                if !Self::validate_and_mask_18_neon(bytes.as_ptr(), out.as_mut_ptr()) {
                    return false;
                }
                out.set_len(ID_CARD_LEN);
            }
            true
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            if !Self::is_valid_id_bytes(bytes) {
                return false;
            }
            let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
            if out.capacity() < ID_CARD_LEN {
                out.reserve_exact(ID_CARD_LEN);
            }
            let src: *const u8 = bytes.as_ptr();
            let dst: *mut u8 = out.as_mut_ptr();
            let stars: u64 = u64::from_ne_bytes([MASK_BYTE; MASK_END - MASK_START]);
            // SAFETY: `out` has capacity `>= ID_CARD_LEN` (18) and `bytes` has validated ASCII length 18.
            unsafe {
                write_unaligned(dst.cast::<u64>(), read_unaligned(src.cast::<u64>()));
                write_unaligned(dst.add(MASK_START).cast::<u64>(), stars);
                write_unaligned(
                    dst.add(MASK_END).cast::<u32>(),
                    read_unaligned(src.add(MASK_END).cast::<u32>()),
                );
                out.set_len(ID_CARD_LEN);
            }
            true
        }
    }

    /// Validates `id_number` and redacts its 8 birth-date digits (`6..14`) with `'*'`.
    ///
    /// # Arguments
    ///
    /// - `&str` - 18-character Chinese ID card number.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Masked ID string (e.g. `"110101********2176"`), or `None` if invalid.
    #[inline]
    pub fn mask(id_number: &str) -> Option<String> {
        let bytes: &[u8] = id_number.as_bytes();
        #[cfg(target_arch = "aarch64")]
        {
            if bytes.len() != ID_CARD_LEN {
                return None;
            }
            let src: *const u8 = bytes.as_ptr();
            unsafe {
                let raw: uint8x16_t = vld1q_u8(src);
                let tail16: u16 = read_unaligned(src.add(16).cast::<u16>());
                let d16: u8 = (tail16 as u8).wrapping_sub(ASCII_ZERO);
                let chk: u8 = (tail16 >> 8) as u8;
                let digits: uint8x16_t = vsubq_u8(raw, vdupq_n_u8(ASCII_ZERO));
                let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
                let max_d: u8 = vmaxvq_u8(digits);
                let sum16: u32 = u32::from(vaddlvq_u8(vmulq_u8(digits, weights)));
                if max_d.max(d16) > 9 {
                    return None;
                }
                let sum: u32 = sum16 + (u32::from(d16) << 1);
                let q: u32 = (sum * 2979) >> 15;
                let rem: usize = (sum - q * 11) as usize;
                if *CHECK_CODES.get_unchecked(rem) != chk {
                    return None;
                }
                let mask_v: uint8x16_t = vld1q_u8(MASK_NEON_SELECT.as_ptr());
                let masked: uint8x16_t = vbslq_u8(mask_v, vdupq_n_u8(MASK_BYTE), raw);
                let mut out: Vec<u8> = Vec::with_capacity(ID_CARD_LEN);
                let dst: *mut u8 = out.as_mut_ptr();
                vst1q_u8(dst, masked);
                write_unaligned(dst.add(16).cast::<u16>(), tail16);
                out.set_len(ID_CARD_LEN);
                Some(String::from_utf8_unchecked(out))
            }
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            if !Self::is_valid_id_bytes(bytes) {
                return None;
            }
            let mut out: Vec<u8> = Vec::with_capacity(ID_CARD_LEN);
            let src: *const u8 = bytes.as_ptr();
            let dst: *mut u8 = out.as_mut_ptr();
            let stars: u64 = u64::from_ne_bytes([MASK_BYTE; MASK_END - MASK_START]);
            // SAFETY: `out` has capacity `ID_CARD_LEN` (18) and `bytes` has validated ASCII length 18.
            unsafe {
                write_unaligned(dst.cast::<u64>(), read_unaligned(src.cast::<u64>()));
                write_unaligned(dst.add(MASK_START).cast::<u64>(), stars);
                write_unaligned(
                    dst.add(MASK_END).cast::<u32>(),
                    read_unaligned(src.add(MASK_END).cast::<u32>()),
                );
                out.set_len(ID_CARD_LEN);
                Some(String::from_utf8_unchecked(out))
            }
        }
    }

    /// Writes a birth-date-redacted copy of `src` (`6..14` replaced with `'*'`) into `dst`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to 18 readable source ASCII bytes.
    /// - `*mut [u8; 18]` - Pointer to writable 18-byte destination array.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn mask_18_write_bytes(src: *const u8, dst: *mut [u8; 18]) {
        let out: *mut u8 = dst.cast::<u8>();
        let stars: u64 = u64::from_ne_bytes([MASK_BYTE; MASK_END - MASK_START]);
        unsafe {
            write_unaligned(out.cast::<u64>(), read_unaligned(src.cast::<u64>()));
            write_unaligned(out.add(MASK_START).cast::<u64>(), stars);
            write_unaligned(
                out.add(MASK_END).cast::<u32>(),
                read_unaligned(src.add(MASK_END).cast::<u32>()),
            );
        }
    }

    /// Validates and redacts birth dates (`6..14` -> `'*'`) for a batch of candidate ID strings into reusable buffers.
    ///
    /// Fuses 8-way NEON validation with single-instruction `vbslq_u8` masking on `aarch64` (and
    /// 16-way AVX-512 / 8-way AVX2 validation on `x86_64`) with zero per-ID heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Slice of candidate Chinese ID card strings.
    /// - `&mut Vec<[u8; 18]>` - Reusable destination vector receiving masked 18-byte arrays (meaningful where `valid[i]` is `true`).
    /// - `&mut Vec<bool>` - Reusable destination vector populated with per-ID validation booleans.
    #[inline]
    pub fn mask_batch_into(ids: &[&str], masked: &mut Vec<[u8; 18]>, valid: &mut Vec<bool>) {
        masked.clear();
        valid.clear();
        let len: usize = ids.len();
        if len == 0 {
            return;
        }
        masked.reserve(len);
        valid.reserve(len);
        let m_dst: *mut [u8; 18] = masked.as_mut_ptr();
        let v_dst: *mut bool = valid.as_mut_ptr();
        let mut i: usize = 0;
        #[cfg(target_arch = "aarch64")]
        unsafe {
            let v_zero: uint8x16_t = vdupq_n_u8(ASCII_ZERO);
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            let check_tbl: uint8x16_t = vld1q_u8(CHECK_CODES_16.as_ptr());
            let mask_v: uint8x16_t = vld1q_u8(MASK_NEON_SELECT.as_ptr());
            let v_star: uint8x16_t = vdupq_n_u8(MASK_BYTE);
            let consts8: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
                (v_zero, weights, check_tbl, mask_v, v_star);
            while i + 8 <= len {
                let b0: &[u8] = ids.get_unchecked(i).as_bytes();
                let b1: &[u8] = ids.get_unchecked(i + 1).as_bytes();
                let b2: &[u8] = ids.get_unchecked(i + 2).as_bytes();
                let b3: &[u8] = ids.get_unchecked(i + 3).as_bytes();
                let b4: &[u8] = ids.get_unchecked(i + 4).as_bytes();
                let b5: &[u8] = ids.get_unchecked(i + 5).as_bytes();
                let b6: &[u8] = ids.get_unchecked(i + 6).as_bytes();
                let b7: &[u8] = ids.get_unchecked(i + 7).as_bytes();
                if (b0.len() == ID_CARD_LEN)
                    & (b1.len() == ID_CARD_LEN)
                    & (b2.len() == ID_CARD_LEN)
                    & (b3.len() == ID_CARD_LEN)
                    & (b4.len() == ID_CARD_LEN)
                    & (b5.len() == ID_CARD_LEN)
                    & (b6.len() == ID_CARD_LEN)
                    & (b7.len() == ID_CARD_LEN)
                {
                    Self::mask_8_neon_hoisted(
                        [
                            b0.as_ptr(),
                            b1.as_ptr(),
                            b2.as_ptr(),
                            b3.as_ptr(),
                            b4.as_ptr(),
                            b5.as_ptr(),
                            b6.as_ptr(),
                            b7.as_ptr(),
                        ],
                        m_dst.add(i),
                        v_dst.add(i),
                        consts8,
                    );
                } else {
                    let grp: [&[u8]; 8] = [b0, b1, b2, b3, b4, b5, b6, b7];
                    let mut k: usize = 0;
                    while k < 8 {
                        let bk: &[u8] = grp[k];
                        let ok: bool = Self::is_valid_id_bytes(bk);
                        *v_dst.add(i + k) = ok;
                        if ok {
                            Self::mask_18_write_bytes(bk.as_ptr(), m_dst.add(i + k));
                        } else {
                            m_dst.add(i + k).write([0u8; 18]);
                        }
                        k += 1;
                    }
                }
                i += 8;
            }
            while i < len {
                let b: &[u8] = ids.get_unchecked(i).as_bytes();
                let ok: bool = b.len() == ID_CARD_LEN
                    && Self::validate_18_neon_hoisted(b.as_ptr(), v_zero, weights);
                *v_dst.add(i) = ok;
                if ok {
                    Self::mask_18_write_bytes(b.as_ptr(), m_dst.add(i));
                } else {
                    m_dst.add(i).write([0u8; 18]);
                }
                i += 1;
            }
            masked.set_len(len);
            valid.set_len(len);
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            Self::validate_batch_into(ids, valid);
            unsafe {
                while i < len {
                    let b: &[u8] = ids.get_unchecked(i).as_bytes();
                    if *valid.get_unchecked(i) {
                        Self::mask_18_write_bytes(b.as_ptr(), m_dst.add(i));
                    } else {
                        m_dst.add(i).write([0u8; 18]);
                    }
                    i += 1;
                }
                masked.set_len(len);
            }
            let _: *mut bool = v_dst;
        }
    }

    /// Validates and redacts birth dates (`6..14` -> `'*'`) for a contiguous slice of fixed 18-byte IDs into reusable buffers.
    ///
    /// Eliminates per-element length checks and pointer indirection by streaming fused 8-way NEON
    /// validation + `vbslq_u8` masking directly over the contiguous `[u8; 18]` array.
    ///
    /// # Arguments
    ///
    /// - `&[[u8; 18]]` - Contiguous slice of fixed 18-byte candidate ID card numbers.
    /// - `&mut Vec<[u8; 18]>` - Reusable destination vector receiving masked 18-byte arrays.
    /// - `&mut Vec<bool>` - Reusable destination vector populated with per-ID validation booleans.
    #[inline]
    pub fn mask_fixed_batch_into(
        ids: &[[u8; 18]],
        masked: &mut Vec<[u8; 18]>,
        valid: &mut Vec<bool>,
    ) {
        masked.clear();
        valid.clear();
        let len: usize = ids.len();
        if len == 0 {
            return;
        }
        masked.reserve(len);
        valid.reserve(len);
        let m_dst: *mut [u8; 18] = masked.as_mut_ptr();
        let v_dst: *mut bool = valid.as_mut_ptr();
        let mut i: usize = 0;
        #[cfg(target_arch = "aarch64")]
        unsafe {
            let v_zero: uint8x16_t = vdupq_n_u8(ASCII_ZERO);
            let weights: uint8x16_t = vld1q_u8(WEIGHTS.as_ptr());
            let check_tbl: uint8x16_t = vld1q_u8(CHECK_CODES_16.as_ptr());
            let mask_v: uint8x16_t = vld1q_u8(MASK_NEON_SELECT.as_ptr());
            let v_star: uint8x16_t = vdupq_n_u8(MASK_BYTE);
            let consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
                (v_zero, weights, check_tbl, mask_v, v_star);
            while i + 16 <= len {
                Self::mask_16_neon_hoisted(
                    [
                        ids.get_unchecked(i).as_ptr(),
                        ids.get_unchecked(i + 1).as_ptr(),
                        ids.get_unchecked(i + 2).as_ptr(),
                        ids.get_unchecked(i + 3).as_ptr(),
                        ids.get_unchecked(i + 4).as_ptr(),
                        ids.get_unchecked(i + 5).as_ptr(),
                        ids.get_unchecked(i + 6).as_ptr(),
                        ids.get_unchecked(i + 7).as_ptr(),
                        ids.get_unchecked(i + 8).as_ptr(),
                        ids.get_unchecked(i + 9).as_ptr(),
                        ids.get_unchecked(i + 10).as_ptr(),
                        ids.get_unchecked(i + 11).as_ptr(),
                        ids.get_unchecked(i + 12).as_ptr(),
                        ids.get_unchecked(i + 13).as_ptr(),
                        ids.get_unchecked(i + 14).as_ptr(),
                        ids.get_unchecked(i + 15).as_ptr(),
                    ],
                    m_dst.add(i),
                    v_dst.add(i),
                    consts,
                );
                i += 16;
            }
            while i + 8 <= len {
                Self::mask_8_neon_hoisted(
                    [
                        ids.get_unchecked(i).as_ptr(),
                        ids.get_unchecked(i + 1).as_ptr(),
                        ids.get_unchecked(i + 2).as_ptr(),
                        ids.get_unchecked(i + 3).as_ptr(),
                        ids.get_unchecked(i + 4).as_ptr(),
                        ids.get_unchecked(i + 5).as_ptr(),
                        ids.get_unchecked(i + 6).as_ptr(),
                        ids.get_unchecked(i + 7).as_ptr(),
                    ],
                    m_dst.add(i),
                    v_dst.add(i),
                    consts,
                );
                i += 8;
            }
            while i < len {
                let p: *const u8 = ids.get_unchecked(i).as_ptr();
                let ok: bool = Self::validate_18_neon_hoisted(p, v_zero, weights);
                *v_dst.add(i) = ok;
                Self::mask_18_write_bytes(p, m_dst.add(i));
                i += 1;
            }
            masked.set_len(len);
            valid.set_len(len);
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            Self::validate_fixed_batch_into(ids, valid);
            unsafe {
                while i < len {
                    Self::mask_18_write_bytes(ids.get_unchecked(i).as_ptr(), m_dst.add(i));
                    i += 1;
                }
                masked.set_len(len);
            }
            let _: *mut bool = v_dst;
        }
    }
}
