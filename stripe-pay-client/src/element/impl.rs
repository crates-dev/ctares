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

    /// Reports whether `bytes` contains characters requiring JSON string escaping (`"`, `\`, or `< 0x20`).
    ///
    /// Uses 16-byte NEON/SSE2 SIMD scanning with overlapping tail loads for strings `>= 16` bytes
    /// and SWAR 8-byte/4-byte checks for shorter strings.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 bytes to scan.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if escaping is needed.
    #[inline(always)]
    fn needs_json_escape(bytes: &[u8]) -> bool {
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let mut i: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len >= 16 {
            unsafe {
                let v_space: uint8x16_t = vdupq_n_u8(ASCII_PRINTABLE_MIN);
                let v_quote: uint8x16_t = vdupq_n_u8(b'"');
                let v_bslash: uint8x16_t = vdupq_n_u8(b'\\');
                while i + 16 <= len {
                    let v: uint8x16_t = vld1q_u8(ptr.add(i));
                    let hit: uint8x16_t = vorrq_u8(
                        vcltq_u8(v, v_space),
                        vorrq_u8(vceqq_u8(v, v_quote), vceqq_u8(v, v_bslash)),
                    );
                    if vmaxvq_u8(hit) != 0 {
                        return true;
                    }
                    i += 16;
                }
                if i < len {
                    let v: uint8x16_t = vld1q_u8(ptr.add(len - 16));
                    let hit: uint8x16_t = vorrq_u8(
                        vcltq_u8(v, v_space),
                        vorrq_u8(vceqq_u8(v, v_quote), vceqq_u8(v, v_bslash)),
                    );
                    return vmaxvq_u8(hit) != 0;
                }
                return false;
            }
        }
        #[cfg(target_arch = "x86_64")]
        if len >= 16 {
            unsafe {
                let v_ctrl_max: __m128i = _mm_set1_epi8((ASCII_PRINTABLE_MIN - 1) as i8);
                let v_quote: __m128i = _mm_set1_epi8(b'"' as i8);
                let v_bslash: __m128i = _mm_set1_epi8(b'\\' as i8);
                while i + 16 <= len {
                    let v: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
                    let is_ctrl: __m128i = _mm_cmpeq_epi8(_mm_max_epu8(v, v_ctrl_max), v_ctrl_max);
                    let hit: __m128i = _mm_or_si128(
                        is_ctrl,
                        _mm_or_si128(_mm_cmpeq_epi8(v, v_quote), _mm_cmpeq_epi8(v, v_bslash)),
                    );
                    if _mm_movemask_epi8(hit) != 0 {
                        return true;
                    }
                    i += 16;
                }
                if i < len {
                    let v: __m128i = _mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>());
                    let is_ctrl: __m128i = _mm_cmpeq_epi8(_mm_max_epu8(v, v_ctrl_max), v_ctrl_max);
                    let hit: __m128i = _mm_or_si128(
                        is_ctrl,
                        _mm_or_si128(_mm_cmpeq_epi8(v, v_quote), _mm_cmpeq_epi8(v, v_bslash)),
                    );
                    return _mm_movemask_epi8(hit) != 0;
                }
                return false;
            }
        }
        #[cfg(target_endian = "little")]
        {
            if len >= 8 {
                let w0: u64 = unsafe { read_unaligned(ptr.cast::<u64>()) };
                let w1: u64 = unsafe { read_unaligned(ptr.add(len - 8).cast::<u64>()) };
                return Self::swar_needs_json_escape_u64(w0)
                    || Self::swar_needs_json_escape_u64(w1);
            }
            if len >= 4 {
                let w0: u32 = unsafe { read_unaligned(ptr.cast::<u32>()) };
                let w1: u32 = unsafe { read_unaligned(ptr.add(len - 4).cast::<u32>()) };
                return Self::swar_needs_json_escape_u32(w0)
                    || Self::swar_needs_json_escape_u32(w1);
            }
        }
        while i < len {
            let b: u8 = unsafe { *ptr.add(i) };
            if b < ASCII_PRINTABLE_MIN || b == b'"' || b == b'\\' {
                return true;
            }
            i += 1;
        }
        false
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

    /// Appends `bytes` into `out` applying RFC 8259 JSON string escaping via SIMD scan-and-copy.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination UTF-8 byte buffer.
    /// - `&[u8]` - Source UTF-8 bytes to escape.
    #[cold]
    #[inline(never)]
    fn push_json_escaped(out: &mut Vec<u8>, bytes: &[u8]) {
        let len: usize = bytes.len();
        let src: *const u8 = bytes.as_ptr();
        let mut i: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len >= 16 {
            out.reserve(len + 96);
            let mut written: usize = out.len();
            unsafe {
                let v_space: uint8x16_t = vdupq_n_u8(ASCII_PRINTABLE_MIN);
                let v_quote: uint8x16_t = vdupq_n_u8(b'"');
                let v_bslash: uint8x16_t = vdupq_n_u8(b'\\');
                while i + 16 <= len {
                    if out.capacity() - written < 96 {
                        out.set_len(written);
                        out.reserve((len - i) + 96);
                    }
                    let dst: *mut u8 = out.as_mut_ptr();
                    let v: uint8x16_t = vld1q_u8(src.add(i));
                    let hit: uint8x16_t = vorrq_u8(
                        vcltq_u8(v, v_space),
                        vorrq_u8(vceqq_u8(v, v_quote), vceqq_u8(v, v_bslash)),
                    );
                    let mut mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                        vreinterpretq_u16_u8(hit),
                    )));
                    if mask == 0 {
                        vst1q_u8(dst.add(written), v);
                        written += 16;
                        i += 16;
                        continue;
                    }
                    let mut cur: usize = 0;
                    while mask != 0 {
                        let lane: usize = (mask.trailing_zeros() as usize) >> 2;
                        mask &= !(0xFu64 << (lane * 4));
                        let clean: usize = lane - cur;
                        if clean > 0 {
                            copy_nonoverlapping(src.add(i + cur), dst.add(written), clean);
                            written += clean;
                        }
                        written +=
                            Self::write_json_escape_byte(dst.add(written), *src.add(i + lane));
                        cur = lane + 1;
                    }
                    if cur < 16 {
                        let rem: usize = 16 - cur;
                        copy_nonoverlapping(src.add(i + cur), dst.add(written), rem);
                        written += rem;
                    }
                    i += 16;
                }
                out.set_len(written);
            }
        }
        #[cfg(target_arch = "x86_64")]
        if len >= 16 {
            out.reserve(len + 96);
            let mut written: usize = out.len();
            unsafe {
                let v_ctrl_max: __m128i = _mm_set1_epi8((ASCII_PRINTABLE_MIN - 1) as i8);
                let v_quote: __m128i = _mm_set1_epi8(b'"' as i8);
                let v_bslash: __m128i = _mm_set1_epi8(b'\\' as i8);
                while i + 16 <= len {
                    if out.capacity() - written < 96 {
                        out.set_len(written);
                        out.reserve((len - i) + 96);
                    }
                    let dst: *mut u8 = out.as_mut_ptr();
                    let v: __m128i = _mm_loadu_si128(src.add(i).cast::<__m128i>());
                    let is_ctrl: __m128i = _mm_cmpeq_epi8(_mm_max_epu8(v, v_ctrl_max), v_ctrl_max);
                    let hit: __m128i = _mm_or_si128(
                        is_ctrl,
                        _mm_or_si128(_mm_cmpeq_epi8(v, v_quote), _mm_cmpeq_epi8(v, v_bslash)),
                    );
                    let mut mask: u32 = _mm_movemask_epi8(hit) as u32;
                    if mask == 0 {
                        _mm_storeu_si128(dst.add(written).cast::<__m128i>(), v);
                        written += 16;
                        i += 16;
                        continue;
                    }
                    let mut cur: usize = 0;
                    while mask != 0 {
                        let lane: usize = mask.trailing_zeros() as usize;
                        mask &= mask - 1;
                        let clean: usize = lane - cur;
                        if clean > 0 {
                            copy_nonoverlapping(src.add(i + cur), dst.add(written), clean);
                            written += clean;
                        }
                        written +=
                            Self::write_json_escape_byte(dst.add(written), *src.add(i + lane));
                        cur = lane + 1;
                    }
                    if cur < 16 {
                        let rem: usize = 16 - cur;
                        copy_nonoverlapping(src.add(i + cur), dst.add(written), rem);
                        written += rem;
                    }
                    i += 16;
                }
                out.set_len(written);
            }
        }
        let tail_len: usize = len - i;
        if tail_len > 0 {
            out.reserve(tail_len * 6);
            let mut written: usize = out.len();
            let dst: *mut u8 = out.as_mut_ptr();
            unsafe {
                while i < len {
                    let b: u8 = *src.add(i);
                    if b < ASCII_PRINTABLE_MIN || b == b'"' || b == b'\\' {
                        written += Self::write_json_escape_byte(dst.add(written), b);
                    } else {
                        *dst.add(written) = b;
                        written += 1;
                    }
                    i += 1;
                }
                out.set_len(written);
            }
        }
    }

    /// Writes `(prefix, secret, mid, locale, suffix)` into `out`, reusing its capacity with a SIMD fast path.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    /// - `(&[u8], &[u8], &[u8], usize)` - `(prefix, mid, suffix, fixed_len)`.
    ///
    /// # Returns
    ///
    /// - `Result<(), ElementError>` - `Ok(())` or `MissingClientSecret` when unusable.
    #[inline(always)]
    fn write_options_into(
        &self,
        out: &mut String,
        parts: (&[u8], &[u8], &[u8], usize),
    ) -> Result<(), ElementError> {
        out.clear();
        let secret_str: &str = self.get_client_secret();
        let secret: &[u8] = secret_str.as_bytes();
        if secret.is_empty()
            || (secret[0].wrapping_sub(ASCII_PRINTABLE_MIN + 1)
                >= (ASCII_MAX_BYTE - ASCII_PRINTABLE_MIN - 1)
                && !Self::has_non_whitespace(secret_str))
        {
            return Err(ElementError::MissingClientSecret);
        }
        let (prefix, mid, suffix, fixed_len): (&[u8], &[u8], &[u8], usize) = parts;
        let locale: &[u8] = self.effective_locale().as_bytes();
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        if Self::needs_json_escape(secret) || Self::needs_json_escape(locale) {
            buf.reserve(fixed_len + secret.len() + locale.len() + 16);
            buf.extend_from_slice(prefix);
            Self::push_json_escaped(buf, secret);
            buf.extend_from_slice(mid);
            Self::push_json_escaped(buf, locale);
            buf.extend_from_slice(suffix);
            return Ok(());
        }
        let total: usize = fixed_len + secret.len() + locale.len();
        if buf.capacity() < total {
            buf.reserve(total);
        }
        let dst: *mut u8 = buf.as_mut_ptr();
        let mut offset: usize = 0;
        // SAFETY: `buf` has capacity `>= total` and all slices are valid UTF-8.
        unsafe {
            copy_nonoverlapping(prefix.as_ptr(), dst, prefix.len());
            offset += prefix.len();
            copy_nonoverlapping(secret.as_ptr(), dst.add(offset), secret.len());
            offset += secret.len();
            copy_nonoverlapping(mid.as_ptr(), dst.add(offset), mid.len());
            offset += mid.len();
            copy_nonoverlapping(locale.as_ptr(), dst.add(offset), locale.len());
            offset += locale.len();
            copy_nonoverlapping(suffix.as_ptr(), dst.add(offset), suffix.len());
            buf.set_len(total);
        }
        Ok(())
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
        self.write_options_into(
            out,
            (
                OPTIONS_PREFIX,
                OPTIONS_MID,
                OPTIONS_SUFFIX,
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
        let secret_len: usize = self.get_client_secret().len();
        let locale_len: usize = self.effective_locale().len();
        let mut out: String = if secret_len > 0 {
            String::with_capacity(OPTIONS_FIXED_LEN + secret_len + locale_len)
        } else {
            String::new()
        };
        self.build_options_into(&mut out)?;
        Ok(out)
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
        self.write_options_into(
            out,
            (
                JSON_OPTIONS_PREFIX,
                JSON_OPTIONS_MID,
                JSON_OPTIONS_SUFFIX,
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
        let secret_len: usize = self.get_client_secret().len();
        let locale_len: usize = self.effective_locale().len();
        let mut out: String = if secret_len > 0 {
            String::with_capacity(JSON_OPTIONS_FIXED_LEN + secret_len + locale_len)
        } else {
            String::new()
        };
        self.build_options_json_into(&mut out)?;
        Ok(out)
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
