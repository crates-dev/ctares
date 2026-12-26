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

    /// Computes the GB 11643-1999 check byte for a 17-byte ID body using NEON SIMD and magic mod-11.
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
            let lo: uint16x8_t = vmull_u8(vget_low_u8(digits), vget_low_u8(weights));
            let acc: uint16x8_t = vmlal_high_u8(lo, digits, weights);
            (max_d, vaddlvq_u16(acc))
        };
        if max_digit.max(d16) > 9 {
            return None;
        }
        let sum: u32 = sum16 + (u32::from(d16) << 1);
        let q: u32 = (sum * 2979) >> 15;
        let rem: usize = (sum - q * 11) as usize;
        Some(unsafe { *CHECK_CODES.get_unchecked(rem) })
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
