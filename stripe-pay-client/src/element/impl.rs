use super::*;

/// Inherent implementation of [`ElementConfig`].
impl ElementConfig {
    /// Build a configuration for a client secret.
    ///
    /// # Arguments
    ///
    /// - `String` - the client secret Stripe issued for the intent.
    ///
    /// # Returns
    ///
    /// - `Self` - the configuration, defaulting to the payment variant.
    #[inline(always)]
    pub fn new(client_secret: String) -> Self {
        Self {
            client_secret,
            kind: ElementKind::Payment,
            locale: String::new(),
        }
    }

    /// Return a copy of this configuration rendering the given variant.
    ///
    /// # Arguments
    ///
    /// - `ElementKind` - the variant the page should mount.
    ///
    /// # Returns
    ///
    /// - `Self` - the configuration with the variant switched.
    #[inline(always)]
    pub fn with_kind(mut self, kind: ElementKind) -> Self {
        self.set_kind(kind);
        self
    }

    /// Return a copy of this configuration with an explicit locale.
    ///
    /// # Arguments
    ///
    /// - `String` - the locale tag, such as `en` or `zh-CN`.
    ///
    /// # Returns
    ///
    /// - `Self` - the configuration with the locale set.
    #[inline(always)]
    pub fn with_locale(mut self, locale: String) -> Self {
        *self.get_mut_locale() = locale;
        self
    }

    /// Return the locale actually sent to Stripe.js.
    ///
    /// An empty locale means the host page did not choose one, so the
    /// element falls back to the crate default rather than sending an
    /// empty string Stripe would reject.
    ///
    /// # Returns
    ///
    /// - `&str` - the effective locale.
    #[inline(always)]
    pub fn effective_locale(&self) -> &str {
        let requested: &str = self.get_locale();
        if requested.is_empty() {
            DEFAULT_LOCALE
        } else {
            requested
        }
    }

    /// Cold Unicode whitespace fallback when the first byte is not printable ASCII.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate client secret string.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any non-whitespace character exists.
    #[cold]
    #[inline(never)]
    fn has_non_whitespace(secret: &str) -> bool {
        !secret.trim().is_empty()
    }

    /// Return whether the configuration can mount an element.
    ///
    /// Stripe rejects an empty client secret, so a blank one has to
    /// fail before the element is ever created.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when a client secret is present.
    #[inline(always)]
    pub fn is_mountable(&self) -> bool {
        let secret: &str = self.get_client_secret();
        let bytes: &[u8] = secret.as_bytes();
        if bytes.is_empty() {
            return false;
        }
        let first: u8 = bytes[0];
        if first.wrapping_sub(ASCII_PRINTABLE_MIN + 1) < (ASCII_MAX_BYTE - ASCII_PRINTABLE_MIN - 1)
        {
            return true;
        }
        Self::has_non_whitespace(secret)
    }

    /// Checks in SWAR whether any byte in a 64-bit word requires JSON escaping (`"`, `\`, or `< 0x20`).
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed 8-byte word.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff any lane is `< 0x20`, `b'"'`, or `b'\\'`.
    #[cfg(target_endian = "little")]
    #[inline(always)]
    fn swar_needs_json_escape_u64(w: u64) -> bool {
        let hi: u64 = w & 0xE0E0_E0E0_E0E0_E0E0;
        let has_ctrl: u64 = hi.wrapping_sub(0x0101_0101_0101_0101) & !hi & 0x8080_8080_8080_8080;
        let xq: u64 = w ^ 0x2222_2222_2222_2222;
        let has_q: u64 = xq.wrapping_sub(0x0101_0101_0101_0101) & !xq & 0x8080_8080_8080_8080;
        let xb: u64 = w ^ 0x5C5C_5C5C_5C5C_5C5C;
        let has_b: u64 = xb.wrapping_sub(0x0101_0101_0101_0101) & !xb & 0x8080_8080_8080_8080;
        ((has_ctrl | has_q) | has_b) != 0
    }

    /// Checks in SWAR whether any byte in a 32-bit word requires JSON escaping (`"`, `\`, or `< 0x20`).
    ///
    /// # Arguments
    ///
    /// - `u32` - Packed 4-byte word.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff any lane is `< 0x20`, `b'"'`, or `b'\\'`.
    #[cfg(target_endian = "little")]
    #[inline(always)]
    fn swar_needs_json_escape_u32(w: u32) -> bool {
        let hi: u32 = w & 0xE0E0_E0E0;
        let has_ctrl: u32 = hi.wrapping_sub(0x0101_0101) & !hi & 0x8080_8080;
        let xq: u32 = w ^ 0x2222_2222;
        let has_q: u32 = xq.wrapping_sub(0x0101_0101) & !xq & 0x8080_8080;
        let xb: u32 = w ^ 0x5C5C_5C5C;
        let has_b: u32 = xb.wrapping_sub(0x0101_0101) & !xb & 0x8080_8080;
        ((has_ctrl | has_q) | has_b) != 0
    }

    /// Copies `bytes` directly to `dst` while simultaneously verifying no byte needs JSON escaping.
    ///
    /// Fuses NEON/SSE2 16-byte loads, stores, and escape detection into one single pass with a
    /// single horizontal reduction at the end, avoiding a redundant scan pass over clean strings.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 input slice.
    /// - `*mut u8` - Destination pointer with at least `bytes.len()` writable bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff every byte was clean and written verbatim to `dst`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn copy_if_json_clean(bytes: &[u8], dst: *mut u8) -> bool {
        let len: usize = bytes.len();
        let src: *const u8 = bytes.as_ptr();
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        if len >= 16 {
            unsafe {
                let v_space: uint8x16_t = vdupq_n_u8(ASCII_PRINTABLE_MIN);
                let v_quote: uint8x16_t = vdupq_n_u8(b'"');
                let v_bslash: uint8x16_t = vdupq_n_u8(b'\\');
                let mut acc: uint8x16_t = vdupq_n_u8(0);
                let mut i: usize = 0;
                while i + 16 <= len {
                    let v: uint8x16_t = vld1q_u8(src.add(i));
                    vst1q_u8(dst.add(i), v);
                    let hit: uint8x16_t = vorrq_u8(
                        vcltq_u8(v, v_space),
                        vorrq_u8(vceqq_u8(v, v_quote), vceqq_u8(v, v_bslash)),
                    );
                    acc = vorrq_u8(acc, hit);
                    i += 16;
                }
                if i < len {
                    let tail: usize = len - 16;
                    let v: uint8x16_t = vld1q_u8(src.add(tail));
                    vst1q_u8(dst.add(tail), v);
                    let hit: uint8x16_t = vorrq_u8(
                        vcltq_u8(v, v_space),
                        vorrq_u8(vceqq_u8(v, v_quote), vceqq_u8(v, v_bslash)),
                    );
                    acc = vorrq_u8(acc, hit);
                }
                return vmaxvq_u8(acc) == 0;
            }
        }
        #[cfg(target_arch = "x86_64")]
        if len >= 16 {
            unsafe {
                let v_ctrl_max: __m128i = _mm_set1_epi8((ASCII_PRINTABLE_MIN - 1) as i8);
                let v_quote: __m128i = _mm_set1_epi8(b'"' as i8);
                let v_bslash: __m128i = _mm_set1_epi8(b'\\' as i8);
                let mut acc: __m128i = _mm_set1_epi8(0);
                let mut i: usize = 0;
                while i + 16 <= len {
                    let v: __m128i = _mm_loadu_si128(src.add(i).cast::<__m128i>());
                    _mm_storeu_si128(dst.add(i).cast::<__m128i>(), v);
                    let is_ctrl: __m128i = _mm_cmpeq_epi8(_mm_max_epu8(v, v_ctrl_max), v_ctrl_max);
                    let hit: __m128i = _mm_or_si128(
                        is_ctrl,
                        _mm_or_si128(_mm_cmpeq_epi8(v, v_quote), _mm_cmpeq_epi8(v, v_bslash)),
                    );
                    acc = _mm_or_si128(acc, hit);
                    i += 16;
                }
                if i < len {
                    let tail: usize = len - 16;
                    let v: __m128i = _mm_loadu_si128(src.add(tail).cast::<__m128i>());
                    _mm_storeu_si128(dst.add(tail).cast::<__m128i>(), v);
                    let is_ctrl: __m128i = _mm_cmpeq_epi8(_mm_max_epu8(v, v_ctrl_max), v_ctrl_max);
                    let hit: __m128i = _mm_or_si128(
                        is_ctrl,
                        _mm_or_si128(_mm_cmpeq_epi8(v, v_quote), _mm_cmpeq_epi8(v, v_bslash)),
                    );
                    acc = _mm_or_si128(acc, hit);
                }
                return _mm_movemask_epi8(acc) == 0;
            }
        }
        #[cfg(target_endian = "little")]
        unsafe {
            if len >= 8 {
                let w0: u64 = read_unaligned(src.cast::<u64>());
                let w1: u64 = read_unaligned(src.add(len - 8).cast::<u64>());
                write_unaligned(dst.cast::<u64>(), w0);
                write_unaligned(dst.add(len - 8).cast::<u64>(), w1);
                return !Self::swar_needs_json_escape_u64(w0)
                    && !Self::swar_needs_json_escape_u64(w1);
            }
            if len >= 4 {
                let w0: u32 = read_unaligned(src.cast::<u32>());
                let w1: u32 = read_unaligned(src.add(len - 4).cast::<u32>());
                write_unaligned(dst.cast::<u32>(), w0);
                write_unaligned(dst.add(len - 4).cast::<u32>(), w1);
                return !Self::swar_needs_json_escape_u32(w0)
                    && !Self::swar_needs_json_escape_u32(w1);
            }
        }
        let mut i: usize = 0;
        let mut clean: bool = true;
        while i < len {
            let b: u8 = unsafe { *src.add(i) };
            unsafe {
                *dst.add(i) = b;
            }
            if b < ASCII_PRINTABLE_MIN || b == b'"' || b == b'\\' {
                clean = false;
            }
            i += 1;
        }
        clean
    }

    /// Writes one RFC 8259 JSON-escaped byte at `dst` and returns bytes written (`2` or `6`).
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with at least 6 writable bytes.
    /// - `u8` - Byte requiring JSON escaping (`"`, `\`, or `< 0x20`).
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII bytes written (`2` or `6`).
    #[inline(always)]
    unsafe fn write_json_escape_byte(dst: *mut u8, b: u8) -> usize {
        // SAFETY: Caller guarantees at least 6 writable bytes at `dst`.
        unsafe {
            *dst = b'\\';
            match b {
                b'"' => {
                    *dst.add(1) = b'"';
                    2
                }
                b'\\' => {
                    *dst.add(1) = b'\\';
                    2
                }
                b'\n' => {
                    *dst.add(1) = b'n';
                    2
                }
                b'\r' => {
                    *dst.add(1) = b'r';
                    2
                }
                b'\t' => {
                    *dst.add(1) = b't';
                    2
                }
                _ => {
                    *dst.add(1) = b'u';
                    *dst.add(2) = b'0';
                    *dst.add(3) = b'0';
                    *dst.add(4) = HEX_DIGITS[(b >> 4) as usize];
                    *dst.add(5) = HEX_DIGITS[(b & 0x0f) as usize];
                    6
                }
            }
        }
    }

    /// Copies `1..=15` bytes inline without invoking `memcpy` so SIMD registers stay live.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Source pointer with at least `len` readable bytes.
    /// - `*mut u8` - Destination pointer with at least `len` writable bytes.
    /// - `usize` - Byte count in `1..=15`.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(target_endian = "little")]
    #[inline(always)]
    unsafe fn copy_short_le16(src: *const u8, dst: *mut u8, len: usize) {
        // SAFETY: Caller guarantees `1 <= len <= 15`, `src` readable, and `dst` writable for `len`.
        unsafe {
            if len >= 8 {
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
            } else {
                *dst = *src;
                *dst.add(len >> 1) = *src.add(len >> 1);
                *dst.add(len - 1) = *src.add(len - 1);
            }
        }
    }

    /// Writes `bytes` into `dst` with RFC 8259 JSON string escaping using SIMD 16-byte chunk scans.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Source UTF-8 bytes to escape.
    /// - `*mut u8` - Destination pointer with at least `bytes.len() * 6` writable bytes.
    ///
    /// # Returns
    ///
    /// - `*mut u8` - Updated destination pointer immediately past the written bytes.
    #[cold]
    #[inline(never)]
    unsafe fn write_json_escaped_raw(bytes: &[u8], mut dst: *mut u8) -> *mut u8 {
        let len: usize = bytes.len();
        let src: *const u8 = bytes.as_ptr();
        let mut i: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len >= 16 {
            unsafe {
                let v_space: uint8x16_t = vdupq_n_u8(ASCII_PRINTABLE_MIN);
                let v_quote: uint8x16_t = vdupq_n_u8(b'"');
                let v_bslash: uint8x16_t = vdupq_n_u8(b'\\');
                while i + 16 <= len {
                    let v: uint8x16_t = vld1q_u8(src.add(i));
                    let hit: uint8x16_t = vorrq_u8(
                        vcltq_u8(v, v_space),
                        vorrq_u8(vceqq_u8(v, v_quote), vceqq_u8(v, v_bslash)),
                    );
                    let mut mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                        vreinterpretq_u16_u8(hit),
                    )));
                    if mask == 0 {
                        vst1q_u8(dst, v);
                        dst = dst.add(16);
                        i += 16;
                        continue;
                    }
                    let mut cur: usize = 0;
                    while mask != 0 {
                        let lane: usize = (mask.trailing_zeros() as usize) >> 2;
                        mask &= !(0xFu64 << (lane * 4));
                        let clean: usize = lane - cur;
                        if clean > 0 {
                            Self::copy_short_le16(src.add(i + cur), dst, clean);
                            dst = dst.add(clean);
                        }
                        let esc_len: usize = Self::write_json_escape_byte(dst, *src.add(i + lane));
                        dst = dst.add(esc_len);
                        cur = lane + 1;
                    }
                    if cur < 16 {
                        let rem: usize = 16 - cur;
                        Self::copy_short_le16(src.add(i + cur), dst, rem);
                        dst = dst.add(rem);
                    }
                    i += 16;
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        if len >= 16 {
            unsafe {
                let v_ctrl_max: __m128i = _mm_set1_epi8((ASCII_PRINTABLE_MIN - 1) as i8);
                let v_quote: __m128i = _mm_set1_epi8(b'"' as i8);
                let v_bslash: __m128i = _mm_set1_epi8(b'\\' as i8);
                while i + 16 <= len {
                    let v: __m128i = _mm_loadu_si128(src.add(i).cast::<__m128i>());
                    let is_ctrl: __m128i = _mm_cmpeq_epi8(_mm_max_epu8(v, v_ctrl_max), v_ctrl_max);
                    let hit: __m128i = _mm_or_si128(
                        is_ctrl,
                        _mm_or_si128(_mm_cmpeq_epi8(v, v_quote), _mm_cmpeq_epi8(v, v_bslash)),
                    );
                    let mut mask: u32 = _mm_movemask_epi8(hit) as u32;
                    if mask == 0 {
                        _mm_storeu_si128(dst.cast::<__m128i>(), v);
                        dst = dst.add(16);
                        i += 16;
                        continue;
                    }
                    let mut cur: usize = 0;
                    while mask != 0 {
                        let lane: usize = mask.trailing_zeros() as usize;
                        mask &= mask - 1;
                        let clean: usize = lane - cur;
                        if clean > 0 {
                            Self::copy_short_le16(src.add(i + cur), dst, clean);
                            dst = dst.add(clean);
                        }
                        let esc_len: usize = Self::write_json_escape_byte(dst, *src.add(i + lane));
                        dst = dst.add(esc_len);
                        cur = lane + 1;
                    }
                    if cur < 16 {
                        let rem: usize = 16 - cur;
                        Self::copy_short_le16(src.add(i + cur), dst, rem);
                        dst = dst.add(rem);
                    }
                    i += 16;
                }
            }
        }
        unsafe {
            while i < len {
                let b: u8 = *src.add(i);
                if b < ASCII_PRINTABLE_MIN || b == b'"' || b == b'\\' {
                    let esc_len: usize = Self::write_json_escape_byte(dst, b);
                    dst = dst.add(esc_len);
                } else {
                    *dst = b;
                    dst = dst.add(1);
                }
                i += 1;
            }
        }
        dst
    }

    /// Cold fallback writing escaped `(prefix, secret, mid, locale, suffix)` into cleared `buf`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination UTF-8 byte buffer.
    /// - `&[u8]` - Validated client secret bytes.
    /// - `&[u8]` - Effective locale bytes.
    /// - `(&[u8], &[u8], &[u8], usize)` - `(prefix, mid, suffix, fixed_len)`.
    #[cold]
    #[inline(never)]
    fn write_options_escaped_slow(
        buf: &mut Vec<u8>,
        secret: &[u8],
        locale: &[u8],
        parts: (&[u8], &[u8], &[u8], usize),
    ) {
        let (prefix, mid, suffix, fixed_len): (&[u8], &[u8], &[u8], usize) = parts;
        buf.clear();
        let max_len: usize = fixed_len + secret.len() * 6 + locale.len() * 6;
        if buf.capacity() < max_len {
            buf.reserve(max_len);
        }
        let base: *mut u8 = buf.as_mut_ptr();
        // SAFETY: `buf` has capacity `>= max_len`, which upper-bounds worst-case 6x JSON escaping.
        unsafe {
            copy_nonoverlapping(prefix.as_ptr(), base, prefix.len());
            let mut cur: *mut u8 = Self::write_json_escaped_raw(secret, base.add(prefix.len()));
            copy_nonoverlapping(mid.as_ptr(), cur, mid.len());
            cur = Self::write_json_escaped_raw(locale, cur.add(mid.len()));
            copy_nonoverlapping(suffix.as_ptr(), cur, suffix.len());
            buf.set_len(cur.add(suffix.len()).offset_from(base) as usize);
        }
    }

    /// Writes `(prefix, secret, mid, locale, suffix)` into `out` in a single fused SIMD copy-and-check pass.
    ///
    /// When `raw_locale` is empty, copies `default_tail` directly in one `copy_nonoverlapping` call
    /// and skips scanning the known-clean `"en"` default locale.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    /// - `&str` - Client secret string.
    /// - `&str` - Requested locale string (empty selects `default_tail`).
    /// - `(&[u8], &[u8], &[u8], &[u8], usize)` - `(prefix, mid, suffix, default_tail, fixed_len)`.
    ///
    /// # Returns
    ///
    /// - `Result<(), ElementError>` - `Ok(())` or `MissingClientSecret` when unusable.
    #[inline(always)]
    fn write_options_parts_into(
        out: &mut String,
        secret_str: &str,
        raw_locale: &str,
        parts: (&[u8], &[u8], &[u8], &[u8], usize),
    ) -> Result<(), ElementError> {
        out.clear();
        let secret: &[u8] = secret_str.as_bytes();
        if secret.is_empty()
            || (secret[0].wrapping_sub(ASCII_PRINTABLE_MIN + 1)
                >= (ASCII_MAX_BYTE - ASCII_PRINTABLE_MIN - 1)
                && !Self::has_non_whitespace(secret_str))
        {
            return Err(ElementError::MissingClientSecret);
        }
        let (prefix, mid, suffix, default_tail, fixed_len): (&[u8], &[u8], &[u8], &[u8], usize) =
            parts;
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        if raw_locale.is_empty() {
            let total: usize = prefix.len() + secret.len() + default_tail.len();
            if buf.capacity() < total {
                buf.reserve(total);
            }
            let dst: *mut u8 = buf.as_mut_ptr();
            // SAFETY: `buf` has capacity `>= total` and all slices are valid UTF-8.
            let secret_clean: bool = unsafe {
                copy_nonoverlapping(prefix.as_ptr(), dst, prefix.len());
                let clean: bool = Self::copy_if_json_clean(secret, dst.add(prefix.len()));
                copy_nonoverlapping(
                    default_tail.as_ptr(),
                    dst.add(prefix.len() + secret.len()),
                    default_tail.len(),
                );
                clean
            };
            if secret_clean {
                unsafe {
                    buf.set_len(total);
                }
                return Ok(());
            }
            Self::write_options_escaped_slow(
                buf,
                secret,
                DEFAULT_LOCALE.as_bytes(),
                (prefix, mid, suffix, fixed_len),
            );
            return Ok(());
        }
        let locale: &[u8] = raw_locale.as_bytes();
        let total: usize = fixed_len + secret.len() + locale.len();
        if buf.capacity() < total {
            buf.reserve(total);
        }
        let dst: *mut u8 = buf.as_mut_ptr();
        // SAFETY: `buf` has capacity `>= total` and all slices are valid UTF-8.
        let all_clean: bool = unsafe {
            let mut offset: usize = 0;
            copy_nonoverlapping(prefix.as_ptr(), dst, prefix.len());
            offset += prefix.len();
            let secret_clean: bool = Self::copy_if_json_clean(secret, dst.add(offset));
            offset += secret.len();
            copy_nonoverlapping(mid.as_ptr(), dst.add(offset), mid.len());
            offset += mid.len();
            let locale_clean: bool = Self::copy_if_json_clean(locale, dst.add(offset));
            offset += locale.len();
            copy_nonoverlapping(suffix.as_ptr(), dst.add(offset), suffix.len());
            secret_clean & locale_clean
        };
        if all_clean {
            unsafe {
                buf.set_len(total);
            }
            return Ok(());
        }
        Self::write_options_escaped_slow(buf, secret, locale, (prefix, mid, suffix, fixed_len));
        Ok(())
    }

    /// Allocates and populates an options `String` directly without redundant clear or capacity checks.
    ///
    /// # Arguments
    ///
    /// - `&str` - Client secret string.
    /// - `&str` - Requested locale string (empty selects `default_tail`).
    /// - `(&[u8], &[u8], &[u8], &[u8], usize)` - `(prefix, mid, suffix, default_tail, fixed_len)`.
    ///
    /// # Returns
    ///
    /// - `Result<String, ElementError>` - Rendered JSON options or `MissingClientSecret`.
    #[inline(always)]
    fn build_options_parts(
        secret_str: &str,
        raw_locale: &str,
        parts: (&[u8], &[u8], &[u8], &[u8], usize),
    ) -> Result<String, ElementError> {
        let secret: &[u8] = secret_str.as_bytes();
        if secret.is_empty()
            || (secret[0].wrapping_sub(ASCII_PRINTABLE_MIN + 1)
                >= (ASCII_MAX_BYTE - ASCII_PRINTABLE_MIN - 1)
                && !Self::has_non_whitespace(secret_str))
        {
            return Err(ElementError::MissingClientSecret);
        }
        let (prefix, mid, suffix, default_tail, fixed_len): (&[u8], &[u8], &[u8], &[u8], usize) =
            parts;
        if raw_locale.is_empty() {
            let total: usize = prefix.len() + secret.len() + default_tail.len();
            let mut buf: Vec<u8> = Vec::with_capacity(total);
            let dst: *mut u8 = buf.as_mut_ptr();
            let secret_clean: bool = unsafe {
                copy_nonoverlapping(prefix.as_ptr(), dst, prefix.len());
                let clean: bool = Self::copy_if_json_clean(secret, dst.add(prefix.len()));
                copy_nonoverlapping(
                    default_tail.as_ptr(),
                    dst.add(prefix.len() + secret.len()),
                    default_tail.len(),
                );
                clean
            };
            if secret_clean {
                unsafe {
                    buf.set_len(total);
                    return Ok(String::from_utf8_unchecked(buf));
                }
            }
            Self::write_options_escaped_slow(
                &mut buf,
                secret,
                DEFAULT_LOCALE.as_bytes(),
                (prefix, mid, suffix, fixed_len),
            );
            return Ok(unsafe { String::from_utf8_unchecked(buf) });
        }
        let locale: &[u8] = raw_locale.as_bytes();
        let total: usize = fixed_len + secret.len() + locale.len();
        let mut buf: Vec<u8> = Vec::with_capacity(total);
        let dst: *mut u8 = buf.as_mut_ptr();
        let all_clean: bool = unsafe {
            let mut offset: usize = 0;
            copy_nonoverlapping(prefix.as_ptr(), dst, prefix.len());
            offset += prefix.len();
            let secret_clean: bool = Self::copy_if_json_clean(secret, dst.add(offset));
            offset += secret.len();
            copy_nonoverlapping(mid.as_ptr(), dst.add(offset), mid.len());
            offset += mid.len();
            let locale_clean: bool = Self::copy_if_json_clean(locale, dst.add(offset));
            offset += locale.len();
            copy_nonoverlapping(suffix.as_ptr(), dst.add(offset), suffix.len());
            secret_clean & locale_clean
        };
        if all_clean {
            unsafe {
                buf.set_len(total);
                return Ok(String::from_utf8_unchecked(buf));
            }
        }
        Self::write_options_escaped_slow(
            &mut buf,
            secret,
            locale,
            (prefix, mid, suffix, fixed_len),
        );
        Ok(unsafe { String::from_utf8_unchecked(buf) })
    }

    /// Render the options object Stripe.js expects directly into a reusable `String`.
    ///
    /// Clears `out` and reuses its heap capacity for zero per-call heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    ///
    /// # Returns
    ///
    /// - `Result<(), ElementError>` - `Ok(())`, or `MissingClientSecret` when unusable.
    #[inline(always)]
    pub fn build_options_into(&self, out: &mut String) -> Result<(), ElementError> {
        Self::write_options_parts_into(
            out,
            self.get_client_secret(),
            self.get_locale(),
            (
                OPTIONS_PREFIX,
                OPTIONS_MID,
                OPTIONS_SUFFIX,
                OPTIONS_DEFAULT_TAIL,
                OPTIONS_FIXED_LEN,
            ),
        )
    }

    /// Render the options object Stripe.js expects for an element.
    ///
    /// Stripe.js is called from JavaScript, so the crate passes a JSON
    /// options object rather than typed arguments. Building it here
    /// keeps the payload identical to what a hand-written mount would
    /// send and lets the tests assert on it without a browser.
    ///
    /// # Returns
    ///
    /// - `Result<String, ElementError>` - the JSON options, or
    ///   `MissingClientSecret` when the configuration is unusable.
    #[inline(always)]
    pub fn build_options(&self) -> Result<String, ElementError> {
        Self::build_options_parts(
            self.get_client_secret(),
            self.get_locale(),
            (
                OPTIONS_PREFIX,
                OPTIONS_MID,
                OPTIONS_SUFFIX,
                OPTIONS_DEFAULT_TAIL,
                OPTIONS_FIXED_LEN,
            ),
        )
    }

    /// Render a strict RFC 8259 JSON options object directly into a reusable `String`.
    ///
    /// Clears `out` and reuses its heap capacity with SIMD escape scanning and direct pointer writes.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    ///
    /// # Returns
    ///
    /// - `Result<(), ElementError>` - `Ok(())`, or `MissingClientSecret` when unusable.
    #[inline(always)]
    pub fn build_options_json_into(&self, out: &mut String) -> Result<(), ElementError> {
        Self::write_options_parts_into(
            out,
            self.get_client_secret(),
            self.get_locale(),
            (
                JSON_OPTIONS_PREFIX,
                JSON_OPTIONS_MID,
                JSON_OPTIONS_SUFFIX,
                JSON_OPTIONS_DEFAULT_TAIL,
                JSON_OPTIONS_FIXED_LEN,
            ),
        )
    }

    /// Render a strict RFC 8259 JSON options object (`{"clientSecret":"...","locale":"..."}`) with full string escaping.
    ///
    /// # Returns
    ///
    /// - `Result<String, ElementError>` - Strict JSON payload, or `MissingClientSecret` when unusable.
    #[inline(always)]
    pub fn build_options_json(&self) -> Result<String, ElementError> {
        Self::build_options_parts(
            self.get_client_secret(),
            self.get_locale(),
            (
                JSON_OPTIONS_PREFIX,
                JSON_OPTIONS_MID,
                JSON_OPTIONS_SUFFIX,
                JSON_OPTIONS_DEFAULT_TAIL,
                JSON_OPTIONS_FIXED_LEN,
            ),
        )
    }

    /// Return whether the page has loaded the Stripe.js global.
    ///
    /// The check is a pure boolean test against the global registry,
    /// which keeps it callable from both wasm and the host target.
    ///
    /// # Arguments
    ///
    /// - `bool` - whether `window.Stripe` resolved when probed.
    ///
    /// # Returns
    ///
    /// - `Result<(), ElementError>` - `Ok(())` when Stripe.js is
    ///   present, `StripeJsUnavailable` otherwise.
    #[inline(always)]
    pub fn require_stripe_js(available: bool) -> Result<(), ElementError> {
        if available {
            return Ok(());
        }
        Err(ElementError::StripeJsUnavailable)
    }

    /// Check every precondition a mount needs, in the order a caller
    /// hits them.
    ///
    /// # Arguments
    ///
    /// - `bool` - whether the page has a mount target.
    /// - `bool` - whether Stripe.js is loaded.
    ///
    /// # Returns
    ///
    /// - `Result<(), ElementError>` - `Ok(())` when the element can
    ///   mount, or the first unmet precondition.
    #[inline(always)]
    pub fn preflight(
        &self,
        has_mount_target: bool,
        stripe_js_loaded: bool,
    ) -> Result<(), ElementError> {
        if !self.is_mountable() {
            return Err(ElementError::MissingClientSecret);
        }
        if !has_mount_target {
            return Err(ElementError::MissingMountTarget);
        }
        Self::require_stripe_js(stripe_js_loaded)
    }
}
