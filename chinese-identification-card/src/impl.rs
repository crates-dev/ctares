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

/// Accessor methods for [`ChineseIdInfo`].
impl ChineseIdInfo {
    /// Returns the 6-digit administrative region code.
    ///
    /// # Returns
    ///
    /// - `u32` - Region code (`0..=999_999`).
    #[inline(always)]
    pub const fn region_code(&self) -> u32 {
        let Self { region_code, .. } = self;
        *region_code
    }

    /// Returns the 4-digit birth year.
    ///
    /// # Returns
    ///
    /// - `u16` - Birth year (`1900..=2100`).
    #[inline(always)]
    pub const fn birth_year(&self) -> u16 {
        let Self { birth_year, .. } = self;
        *birth_year
    }

    /// Returns the birth month (`1..=12`).
    ///
    /// # Returns
    ///
    /// - `u8` - Birth month.
    #[inline(always)]
    pub const fn birth_month(&self) -> u8 {
        let Self { birth_month, .. } = self;
        *birth_month
    }

    /// Returns the birth day (`1..=31`).
    ///
    /// # Returns
    ///
    /// - `u8` - Birth day.
    #[inline(always)]
    pub const fn birth_day(&self) -> u8 {
        let Self { birth_day, .. } = self;
        *birth_day
    }

    /// Returns whether the holder's gender digit denotes male.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for male (odd 17th digit), `false` for female.
    #[inline(always)]
    pub const fn is_male(&self) -> bool {
        let Self { is_male, .. } = self;
        *is_male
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
        Some(ChineseIdInfo {
            region_code,
            birth_year,
            birth_month,
            birth_day,
            is_male,
        })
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
