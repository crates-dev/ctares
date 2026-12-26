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
            #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
            if len >= 8 {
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
            while i + 4 <= len {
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
            #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
            if len >= 8 {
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
            let consts4: (uint8x16_t, uint8x16_t, uint8x16_t) = (v_zero, weights, check_tbl);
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
                    Self::parse_4_neon_hoisted(
                        [b0.as_ptr(), b1.as_ptr(), b2.as_ptr(), b3.as_ptr()],
                        dst.add(i),
                        consts4,
                    );
                } else {
                    dst.add(i).write(if b0.len() == ID_CARD_LEN {
                        Self::parse_18_neon_hoisted(b0.as_ptr(), v_zero, weights)
                    } else {
                        None
                    });
                    dst.add(i + 1).write(if b1.len() == ID_CARD_LEN {
                        Self::parse_18_neon_hoisted(b1.as_ptr(), v_zero, weights)
                    } else {
                        None
                    });
                    dst.add(i + 2).write(if b2.len() == ID_CARD_LEN {
                        Self::parse_18_neon_hoisted(b2.as_ptr(), v_zero, weights)
                    } else {
                        None
                    });
                    dst.add(i + 3).write(if b3.len() == ID_CARD_LEN {
                        Self::parse_18_neon_hoisted(b3.as_ptr(), v_zero, weights)
                    } else {
                        None
                    });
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
            let consts4: (uint8x16_t, uint8x16_t, uint8x16_t) = (v_zero, weights, check_tbl);
            while i + 4 <= len {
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
            copy_nonoverlapping(src, dst, MASK_START);
            write_unaligned(dst.add(MASK_START).cast::<u64>(), stars);
            write_unaligned(
                dst.add(MASK_END).cast::<u32>(),
                read_unaligned(src.add(MASK_END).cast::<u32>()),
            );
            out.set_len(ID_CARD_LEN);
        }
        true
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
        if !Self::is_valid_id_bytes(bytes) {
            return None;
        }
        let mut out: Vec<u8> = Vec::with_capacity(ID_CARD_LEN);
        let src: *const u8 = bytes.as_ptr();
        let dst: *mut u8 = out.as_mut_ptr();
        let stars: u64 = u64::from_ne_bytes([MASK_BYTE; MASK_END - MASK_START]);
        // SAFETY: `out` has capacity `ID_CARD_LEN` (18) and `bytes` has validated ASCII length 18.
        unsafe {
            copy_nonoverlapping(src, dst, MASK_START);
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
