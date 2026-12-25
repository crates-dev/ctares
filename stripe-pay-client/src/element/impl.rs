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
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 bytes to scan.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if escaping is needed.
    #[inline(always)]
    fn needs_json_escape(bytes: &[u8]) -> bool {
        bytes
            .iter()
            .any(|&b: &u8| b < ASCII_PRINTABLE_MIN || b == b'"' || b == b'\\')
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
        let secret_str: &str = self.get_client_secret();
        let secret: &[u8] = secret_str.as_bytes();
        if secret.is_empty()
            || (secret[0].wrapping_sub(ASCII_PRINTABLE_MIN + 1)
                >= (ASCII_MAX_BYTE - ASCII_PRINTABLE_MIN - 1)
                && !Self::has_non_whitespace(secret_str))
        {
            return Err(ElementError::MissingClientSecret);
        }
        let locale: &[u8] = self.effective_locale().as_bytes();
        if Self::needs_json_escape(secret) || Self::needs_json_escape(locale) {
            let mut out: Vec<u8> =
                Vec::with_capacity(OPTIONS_FIXED_LEN + secret.len() + locale.len() + 16);
            out.extend_from_slice(OPTIONS_PREFIX);
            Self::push_json_escaped(&mut out, secret);
            out.extend_from_slice(OPTIONS_MID);
            Self::push_json_escaped(&mut out, locale);
            out.extend_from_slice(OPTIONS_SUFFIX);
            return Ok(unsafe { String::from_utf8_unchecked(out) });
        }
        let total: usize = OPTIONS_FIXED_LEN + secret.len() + locale.len();
        let mut out: Vec<u8> = Vec::with_capacity(total);
        let dst: *mut u8 = out.as_mut_ptr();
        let mut offset: usize = 0;
        // SAFETY: `out` has capacity `total` and all slices are valid UTF-8.
        unsafe {
            copy_nonoverlapping(OPTIONS_PREFIX.as_ptr(), dst, OPTIONS_PREFIX.len());
            offset += OPTIONS_PREFIX.len();
            copy_nonoverlapping(secret.as_ptr(), dst.add(offset), secret.len());
            offset += secret.len();
            copy_nonoverlapping(OPTIONS_MID.as_ptr(), dst.add(offset), OPTIONS_MID.len());
            offset += OPTIONS_MID.len();
            copy_nonoverlapping(locale.as_ptr(), dst.add(offset), locale.len());
            offset += locale.len();
            copy_nonoverlapping(
                OPTIONS_SUFFIX.as_ptr(),
                dst.add(offset),
                OPTIONS_SUFFIX.len(),
            );
            out.set_len(total);
            Ok(String::from_utf8_unchecked(out))
        }
    }

    /// Render a strict RFC 8259 JSON options object (`{"clientSecret":"...","locale":"..."}`) with full string escaping.
    ///
    /// # Returns
    ///
    /// - `Result<String, ElementError>` - Strict JSON payload, or `MissingClientSecret` when unusable.
    pub fn build_options_json(&self) -> Result<String, ElementError> {
        if !self.is_mountable() {
            return Err(ElementError::MissingClientSecret);
        }
        let secret: &[u8] = self.get_client_secret().as_bytes();
        let locale: &[u8] = self.effective_locale().as_bytes();
        let mut out: Vec<u8> = Vec::with_capacity(
            JSON_OPTIONS_PREFIX.len()
                + JSON_OPTIONS_MID.len()
                + JSON_OPTIONS_SUFFIX.len()
                + secret.len()
                + locale.len()
                + 16,
        );
        out.extend_from_slice(JSON_OPTIONS_PREFIX);
        Self::push_json_escaped(&mut out, secret);
        out.extend_from_slice(JSON_OPTIONS_MID);
        Self::push_json_escaped(&mut out, locale);
        out.extend_from_slice(JSON_OPTIONS_SUFFIX);
        Ok(unsafe { String::from_utf8_unchecked(out) })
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
