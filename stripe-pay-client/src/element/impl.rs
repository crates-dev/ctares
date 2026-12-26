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

    /// Reports whether `bytes` contains characters requiring JSON string escaping (`"`, `\`, or `< 0x20`).
    ///
    /// Uses 16-byte NEON/SSE2 SIMD scanning for strings `>= 16` bytes before draining the scalar tail.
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

    /// Appends `bytes` into `out` applying RFC 8259 JSON string escaping.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination UTF-8 byte buffer.
    /// - `&[u8]` - Source UTF-8 bytes to escape.
    #[cold]
    #[inline(never)]
    fn push_json_escaped(out: &mut Vec<u8>, bytes: &[u8]) {
        for &b in bytes {
            match b {
                b'"' => out.extend_from_slice(b"\\\""),
                b'\\' => out.extend_from_slice(b"\\\\"),
                b'\n' => out.extend_from_slice(b"\\n"),
                b'\r' => out.extend_from_slice(b"\\r"),
                b'\t' => out.extend_from_slice(b"\\t"),
                0x00..=0x1f => {
                    out.extend_from_slice(&[
                        b'\\',
                        b'u',
                        b'0',
                        b'0',
                        HEX_DIGITS[(b >> 4) as usize],
                        HEX_DIGITS[(b & 0x0f) as usize],
                    ]);
                }
                _ => out.push(b),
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
        buf.reserve(total);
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
        let mut out: String = String::new();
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
        let mut out: String = String::new();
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
