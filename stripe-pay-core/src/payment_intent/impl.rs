use super::*;

/// Inherent implementation of [`PaymentIntentStatus`].
impl PaymentIntentStatus {
    /// Return the wire string Stripe uses for this state.
    ///
    /// # Returns
    ///
    /// - `&'static str` - the `status` value in a Stripe response.
    pub const fn as_str(&self) -> &'static str {
        match self {
            PaymentIntentStatus::RequiresPaymentMethod => STATUS_REQUIRES_PAYMENT_METHOD,
            PaymentIntentStatus::RequiresAction => STATUS_REQUIRES_ACTION,
            PaymentIntentStatus::RequiresConfirmation => STATUS_REQUIRES_CONFIRMATION,
            PaymentIntentStatus::Processing => STATUS_PROCESSING,
            PaymentIntentStatus::RequiresCapture => STATUS_REQUIRES_CAPTURE,
            PaymentIntentStatus::Succeeded => STATUS_SUCCEEDED,
            PaymentIntentStatus::Canceled => STATUS_CANCELED,
        }
    }

    /// Return whether no further state change is possible.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for `Succeeded` and `Canceled`, the two states
    ///   Stripe never moves out of.
    pub const fn is_terminal(&self) -> bool {
        matches!(
            self,
            PaymentIntentStatus::Succeeded | PaymentIntentStatus::Canceled
        )
    }

    /// Return whether Stripe can move this state to `next`.
    ///
    /// The table mirrors the PaymentIntent lifecycle Stripe documents:
    /// a failed confirmation returns the intent to
    /// `RequiresPaymentMethod` so the customer can retry, a manual
    /// capture flow parks on `RequiresCapture`, and neither
    /// `Succeeded` nor `Canceled` ever moves again.
    ///
    /// # Arguments
    ///
    /// - `&PaymentIntentStatus` - the state Stripe would move into.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the transition is reachable.
    #[inline]
    pub const fn can_transition_to(&self, next: &PaymentIntentStatus) -> bool {
        (PAYMENT_INTENT_TRANSITION_MASKS[*self as usize] & (1u8 << (*next as u8))) != 0
    }
}

/// Formatting / debug-printing for [`PaymentIntentStatus`].
impl Display for PaymentIntentStatus {
    /// Render the wire string.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - the formatter to write the value into.
    ///
    /// # Returns
    ///
    /// A `Formatter` writing the status as Stripe spells it.
    #[inline]
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Inherent implementation of [`PaymentIntentNextAction`].
impl PaymentIntentNextAction {
    /// Return whether the browser must handle a challenge.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the client owes the user a 3-D Secure or
    ///   bank-redirect flow before the payment can proceed.
    pub const fn requires_client_action(&self) -> bool {
        matches!(self, PaymentIntentNextAction::RequireAction)
    }
}

/// Inherent implementation of [`PaymentIntent`].
impl PaymentIntent {
    /// Build a PaymentIntent from its wire fields.
    ///
    /// # Arguments
    ///
    /// - `String` - Stripe's identifier for the intent.
    /// - `Money` - the amount to capture.
    /// - `PaymentIntentStatus` - the intent's lifecycle state.
    /// - `PaymentIntentNextAction` - what the customer must still do.
    ///
    /// # Returns
    ///
    /// - `Self` - the assembled intent.
    pub fn new(
        id: String,
        amount: Money,
        status: PaymentIntentStatus,
        next_action: PaymentIntentNextAction,
    ) -> Self {
        Self {
            id,
            amount: amount.get_amount(),
            currency: String::from(amount.currency_code()),
            status,
            next_action,
            latest_charge: None,
            customer: None,
        }
    }

    /// Return the amount this intent will capture.
    ///
    /// The minor-unit count is paired with the currency recorded in
    /// the response, so the two never drift apart. The `amount` and
    /// `currency` fields are not exposed separately for this reason.
    ///
    /// # Returns
    ///
    /// - `Result<Money, StripeParseError>` - the amount, or an error
    ///   when the response carried a currency this crate does not model.
    pub fn get_amount(&self) -> Result<Money, StripeParseError> {
        let currency: Currency = self.currency.parse()?;
        Ok(Money::from_minor(self.amount, currency))
    }

    /// Return whether the payment has been captured.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` once the intent reaches a terminal state that
    ///   means money moved.
    pub fn is_succeeded(&self) -> bool {
        matches!(self.get_status(), PaymentIntentStatus::Succeeded)
    }

    /// Return whether the browser must handle a bank challenge.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the client still owes the user a 3-D
    ///   Secure or redirect step.
    pub fn requires_action(&self) -> bool {
        self.get_next_action().requires_client_action()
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

    /// Scans past a JSON string starting at `start` (`pos + 1`) using 32-byte x86_64 AVX2 vectors.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - JSON input byte pointer.
    /// - `usize` - Total JSON input byte length.
    /// - `usize` - Starting byte offset right after the opening `"` byte.
    ///
    /// # Returns
    ///
    /// - `Option<(usize, bool)>` - `(index_after_closing_quote, had_escape)` or `None` if unterminated.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn scan_json_string_avx2(
        ptr: *const u8,
        len: usize,
        mut i: usize,
    ) -> Option<(usize, bool)> {
        let mut escaped: bool = false;
        unsafe {
            let v_quote: __m256i = _mm256_set1_epi8(b'"' as i8);
            let v_bslash: __m256i = _mm256_set1_epi8(b'\\' as i8);
            while i + 32 <= len {
                let v: __m256i = _mm256_loadu_si256(ptr.add(i).cast::<__m256i>());
                let eq: __m256i = _mm256_or_si256(
                    _mm256_cmpeq_epi8(v, v_quote),
                    _mm256_cmpeq_epi8(v, v_bslash),
                );
                let mask: u32 = _mm256_movemask_epi8(eq) as u32;
                if mask != 0 {
                    let hit: usize = i + (mask.trailing_zeros() as usize);
                    if *ptr.add(hit) == b'"' {
                        return Some((hit + 1, escaped));
                    }
                    escaped = true;
                    i = hit + 2;
                    continue;
                }
                i += 32;
            }
            let v_quote16: __m128i = _mm_set1_epi8(b'"' as i8);
            let v_bslash16: __m128i = _mm_set1_epi8(b'\\' as i8);
            while i + 16 <= len {
                let v: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
                let eq: __m128i =
                    _mm_or_si128(_mm_cmpeq_epi8(v, v_quote16), _mm_cmpeq_epi8(v, v_bslash16));
                let mask: i32 = _mm_movemask_epi8(eq);
                if mask != 0 {
                    let hit: usize = i + (mask.trailing_zeros() as usize);
                    if *ptr.add(hit) == b'"' {
                        return Some((hit + 1, escaped));
                    }
                    escaped = true;
                    i = hit + 2;
                    continue;
                }
                i += 16;
            }
            while i < len {
                let b: u8 = *ptr.add(i);
                if b == b'"' {
                    return Some((i + 1, escaped));
                }
                if b == b'\\' {
                    escaped = true;
                    i += 2;
                    continue;
                }
                i += 1;
            }
        }
        None
    }

    /// Skips ASCII JSON whitespace bytes (`' '`, `'\t'`, `'\n'`, `'\r'`) starting at `pos`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - JSON input byte slice.
    /// - `usize` - Starting byte offset.
    ///
    /// # Returns
    ///
    /// - `usize` - First non-whitespace byte offset or `bytes.len()`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn skip_json_ws(bytes: &[u8], mut pos: usize) -> usize {
        let len: usize = bytes.len();
        if pos < len && unsafe { *bytes.get_unchecked(pos) } > b' ' {
            return pos;
        }
        while pos < len {
            match unsafe { *bytes.get_unchecked(pos) } {
                b' ' | b'\t' | b'\n' | b'\r' => pos += 1,
                _ => break,
            }
        }
        pos
    }

    /// Scans past a JSON string starting at the opening `"` byte at `pos` using SIMD.
    ///
    /// Uses 32-byte AVX2 on release `x86_64`, 16-byte SSE2 on `x86_64`, and 16-byte NEON on `aarch64`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - JSON input byte slice.
    /// - `usize` - Index of the opening `"` byte.
    ///
    /// # Returns
    ///
    /// - `Option<(usize, bool)>` - `(index_after_closing_quote, had_escape)` or `None` if unterminated.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn scan_json_string(bytes: &[u8], pos: usize) -> Option<(usize, bool)> {
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let mut i: usize = pos + 1;
        let mut escaped: bool = false;
        #[cfg(target_arch = "x86_64")]
        #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
        if i + 32 <= len {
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
                return unsafe { Self::scan_json_string_avx2(ptr, len, i) };
            }
        }
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if i + 16 <= len {
            unsafe {
                let v_quote: uint8x16_t = vdupq_n_u8(b'"');
                let v_bslash: uint8x16_t = vdupq_n_u8(b'\\');
                while i + 16 <= len {
                    let v: uint8x16_t = vld1q_u8(ptr.add(i));
                    let eq: uint8x16_t = vorrq_u8(vceqq_u8(v, v_quote), vceqq_u8(v, v_bslash));
                    let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                        vreinterpretq_u16_u8(eq),
                    )));
                    if mask != 0 {
                        let hit: usize = i + ((mask.trailing_zeros() as usize) >> 2);
                        if *ptr.add(hit) == b'"' {
                            return Some((hit + 1, escaped));
                        }
                        escaped = true;
                        i = hit + 2;
                        continue;
                    }
                    i += 16;
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        if i + 16 <= len {
            unsafe {
                let v_quote: __m128i = _mm_set1_epi8(b'"' as i8);
                let v_bslash: __m128i = _mm_set1_epi8(b'\\' as i8);
                while i + 16 <= len {
                    let v: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
                    let eq: __m128i =
                        _mm_or_si128(_mm_cmpeq_epi8(v, v_quote), _mm_cmpeq_epi8(v, v_bslash));
                    let mask: i32 = _mm_movemask_epi8(eq);
                    if mask != 0 {
                        let hit: usize = i + (mask.trailing_zeros() as usize);
                        if *ptr.add(hit) == b'"' {
                            return Some((hit + 1, escaped));
                        }
                        escaped = true;
                        i = hit + 2;
                        continue;
                    }
                    i += 16;
                }
            }
        }
        while i < len {
            let b: u8 = unsafe { *ptr.add(i) };
            if b == b'"' {
                return Some((i + 1, escaped));
            }
            if b == b'\\' {
                escaped = true;
                i += 2;
                continue;
            }
            i += 1;
        }
        None
    }

    /// Computes 64-byte `(quote_mask, bslash_mask, brace_mask)` structural bitmasks in one SIMD pass.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 64 readable bytes.
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u64)` - `(quote_mask, bslash_mask, brace_mask)` where `brace_mask` marks `{`, `[`, `}`, `]`.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn json_compound_masks_64(ptr: *const u8) -> (u64, u64, u64) {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let v0: uint8x16_t = vld1q_u8(ptr);
            let v1: uint8x16_t = vld1q_u8(ptr.add(16));
            let v2: uint8x16_t = vld1q_u8(ptr.add(32));
            let v3: uint8x16_t = vld1q_u8(ptr.add(48));
            let vq: uint8x16_t = vdupq_n_u8(b'"');
            let vb: uint8x16_t = vdupq_n_u8(b'\\');
            let v20: uint8x16_t = vdupq_n_u8(0x20);
            let v_open: uint8x16_t = vdupq_n_u8(b'{');
            let v_close: uint8x16_t = vdupq_n_u8(b'}');
            let bm: uint8x16_t = vld1q_u8(JSON_NEON_BIT_MASK.as_ptr());
            let q0: uint8x16_t = vceqq_u8(v0, vq);
            let q1: uint8x16_t = vceqq_u8(v1, vq);
            let q2: uint8x16_t = vceqq_u8(v2, vq);
            let q3: uint8x16_t = vceqq_u8(v3, vq);
            let b0: uint8x16_t = vceqq_u8(v0, vb);
            let b1: uint8x16_t = vceqq_u8(v1, vb);
            let b2: uint8x16_t = vceqq_u8(v2, vb);
            let b3: uint8x16_t = vceqq_u8(v3, vb);
            let o0: uint8x16_t = vorrq_u8(v0, v20);
            let o1: uint8x16_t = vorrq_u8(v1, v20);
            let o2: uint8x16_t = vorrq_u8(v2, v20);
            let o3: uint8x16_t = vorrq_u8(v3, v20);
            let br0: uint8x16_t = vorrq_u8(vceqq_u8(o0, v_open), vceqq_u8(o0, v_close));
            let br1: uint8x16_t = vorrq_u8(vceqq_u8(o1, v_open), vceqq_u8(o1, v_close));
            let br2: uint8x16_t = vorrq_u8(vceqq_u8(o2, v_open), vceqq_u8(o2, v_close));
            let br3: uint8x16_t = vorrq_u8(vceqq_u8(o3, v_open), vceqq_u8(o3, v_close));
            let any_q: u8 = vmaxvq_u8(vorrq_u8(vorrq_u8(q0, q1), vorrq_u8(q2, q3)));
            let q_mask: u64 = if any_q == 0 {
                0
            } else {
                Self::json_neon_movemask_64(q0, q1, q2, q3, bm)
            };
            let any_bslash: u8 = vmaxvq_u8(vorrq_u8(vorrq_u8(b0, b1), vorrq_u8(b2, b3)));
            let bs_mask: u64 = if any_bslash == 0 {
                0
            } else {
                Self::json_neon_movemask_64(b0, b1, b2, b3, bm)
            };
            let any_br: u8 = vmaxvq_u8(vorrq_u8(vorrq_u8(br0, br1), vorrq_u8(br2, br3)));
            let br_mask: u64 = if any_br == 0 {
                0
            } else {
                Self::json_neon_movemask_64(br0, br1, br2, br3, bm)
            };
            (q_mask, bs_mask, br_mask)
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let v0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
            let v1: __m128i = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
            let v2: __m128i = _mm_loadu_si128(ptr.add(32).cast::<__m128i>());
            let v3: __m128i = _mm_loadu_si128(ptr.add(48).cast::<__m128i>());
            let vq: __m128i = _mm_set1_epi8(b'"' as i8);
            let vb: __m128i = _mm_set1_epi8(b'\\' as i8);
            let v20: __m128i = _mm_set1_epi8(0x20);
            let v_open: __m128i = _mm_set1_epi8(b'{' as i8);
            let v_close: __m128i = _mm_set1_epi8(b'}' as i8);
            let q0: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v0, vq)) as u32 as u64;
            let q1: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v1, vq)) as u32 as u64;
            let q2: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v2, vq)) as u32 as u64;
            let q3: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v3, vq)) as u32 as u64;
            let b0: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v0, vb)) as u32 as u64;
            let b1: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v1, vb)) as u32 as u64;
            let b2: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v2, vb)) as u32 as u64;
            let b3: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v3, vb)) as u32 as u64;
            let o0: __m128i = _mm_or_si128(v0, v20);
            let o1: __m128i = _mm_or_si128(v1, v20);
            let o2: __m128i = _mm_or_si128(v2, v20);
            let o3: __m128i = _mm_or_si128(v3, v20);
            let br0: u64 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o0, v_open),
                _mm_cmpeq_epi8(o0, v_close),
            )) as u32 as u64;
            let br1: u64 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o1, v_open),
                _mm_cmpeq_epi8(o1, v_close),
            )) as u32 as u64;
            let br2: u64 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o2, v_open),
                _mm_cmpeq_epi8(o2, v_close),
            )) as u32 as u64;
            let br3: u64 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o3, v_open),
                _mm_cmpeq_epi8(o3, v_close),
            )) as u32 as u64;
            (
                (q0 | (q1 << 16)) | ((q2 << 32) | (q3 << 48)),
                (b0 | (b1 << 16)) | ((b2 << 32) | (b3 << 48)),
                (br0 | (br1 << 16)) | ((br2 << 32) | (br3 << 48)),
            )
        }
    }

    /// Computes the 64-bit cumulative prefix XOR of `q_mask` directly in integer registers.
    ///
    /// # Arguments
    ///
    /// - `u64` - Bitmask of unescaped quote positions within a 64-byte block.
    ///
    /// # Returns
    ///
    /// - `u64` - Prefix-XOR string-interior mask prior to combining with `prev_in_str`.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn json_prefix_xor(q_mask: u64) -> u64 {
        let mut p: u64 = q_mask;
        p ^= p << 1;
        p ^= p << 2;
        p ^= p << 4;
        p ^= p << 8;
        p ^= p << 16;
        p ^= p << 32;
        p
    }

    /// Computes the bitmask of non-backslash bytes escaped by odd-length backslash runs across a 64-byte block.
    ///
    /// Handles arbitrary consecutive `\\` runs and carries trailing odd backslashes across 64-byte
    /// boundaries via `prev_escaped` in branchless O(1) bit-parallel arithmetic.
    ///
    /// # Arguments
    ///
    /// - `u64` - Bitmask of `\` positions within the current 64-byte block.
    /// - `&mut u64` - Carry-in escape flag (`0` or `1`) updated in place for the next block.
    ///
    /// # Returns
    ///
    /// - `u64` - Bitmask with bit `k` set for every non-backslash position escaped by a preceding `\`.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cold]
    #[inline(never)]
    fn json_escaped_mask_64(bs_mask: u64, prev_escaped: &mut u64) -> u64 {
        let follows_escape: u64 = *prev_escaped;
        if bs_mask == 0 {
            *prev_escaped = 0;
            return follows_escape;
        }
        const EVEN_BITS: u64 = 0x5555_5555_5555_5555;
        const ODD_BITS: u64 = 0xAAAA_AAAA_AAAA_AAAA;
        let bs: u64 = bs_mask & !follows_escape;
        let starts: u64 = bs & !(bs << 1);
        let even_starts: u64 = starts & EVEN_BITS;
        let odd_starts: u64 = starts & ODD_BITS;
        let even_ends: u64 = bs.wrapping_add(even_starts) & !bs;
        let (odd_sum, carry_out): (u64, bool) = bs.overflowing_add(odd_starts);
        let odd_ends: u64 = odd_sum & !bs;
        *prev_escaped = u64::from(carry_out);
        ((even_ends & ODD_BITS) | (odd_ends & EVEN_BITS)) | follows_escape
    }

    /// Scans from `pos` inside an already-open JSON string to the byte immediately past its closing quote.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Full raw UTF-8 JSON object bytes.
    /// - `usize` - Current offset inside the open string.
    /// - `bool` - Whether the byte at `pos` is already escaped by a trailing `\` in the prior block.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Byte offset immediately past the closing `"`, or `None` if unterminated.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn finish_open_json_string(bytes: &[u8], pos: usize, start_escaped: bool) -> Option<usize> {
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let mut i: usize = pos + usize::from(start_escaped);
        while i < len {
            let b: u8 = unsafe { *ptr.add(i) };
            if b == b'"' {
                return Some(i + 1);
            }
            if b == b'\\' {
                i += 2;
                continue;
            }
            i += 1;
        }
        None
    }

    /// Skips a nested JSON object or array starting at `pos` via 64-byte SIMD prefix-XOR string masking.
    ///
    /// Computes string interiors across all 64 bytes simultaneously via prefix-XOR and branchless
    /// escape masking, bypassing every embedded string literal (escaped or unescaped) in O(1).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - JSON input byte slice.
    /// - `usize` - Index of the opening `{` or `[` byte.
    /// - `&mut (usize, usize, u64)` - Shared 64-byte SIMD quote/backslash mask cache.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Byte offset immediately past the matching closing brace/bracket, or `None`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn skip_json_compound_cached(
        bytes: &[u8],
        pos: usize,
        win: &mut (usize, usize, u64),
    ) -> Option<usize> {
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let mut depth: usize = 1;
        let mut i: usize = pos + 1;
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        #[cfg(target_endian = "little")]
        {
            let mut prev_in_str: u64 = 0;
            let mut prev_escaped: u64 = 0;
            while i + 64 <= len {
                let (q_mask, bs_mask, br_mask): (u64, u64, u64) =
                    unsafe { Self::json_compound_masks_64(ptr.add(i)) };
                let unesc_q: u64 = if (bs_mask | prev_escaped) == 0 {
                    q_mask
                } else {
                    q_mask & !Self::json_escaped_mask_64(bs_mask, &mut prev_escaped)
                };
                let in_str: u64 = if unesc_q == 0 {
                    prev_in_str
                } else {
                    Self::json_prefix_xor(unesc_q) ^ prev_in_str
                };
                prev_in_str = ((in_str as i64) >> 63) as u64;
                let mut active: u64 = br_mask & !in_str;
                while active != 0 {
                    let rel: usize = active.trailing_zeros() as usize;
                    active &= active - 1;
                    let hit: usize = i + rel;
                    if (unsafe { *ptr.add(hit) } & 0x04) == 0 {
                        depth += 1;
                    } else {
                        depth -= 1;
                        if depth == 0 {
                            *win = (i, i + 64, q_mask | bs_mask);
                            return Some(hit + 1);
                        }
                    }
                }
                i += 64;
            }
            if prev_in_str != 0 {
                i = Self::finish_open_json_string(bytes, i, prev_escaped != 0)?;
            }
        }
        while i < len && depth > 0 {
            match unsafe { *ptr.add(i) } {
                b'"' => {
                    let (next, _): (usize, bool) = Self::scan_json_string_cached(bytes, i, win)?;
                    i = next;
                }
                b'{' | b'[' => {
                    depth += 1;
                    i += 1;
                }
                b'}' | b']' => {
                    depth -= 1;
                    i += 1;
                }
                _ => i += 1,
            }
        }
        if depth == 0 { Some(i) } else { None }
    }

    /// Advances past one arbitrary top-level JSON value starting at `pos`, reusing the 64-byte mask cache.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - JSON input byte slice.
    /// - `usize` - Starting offset of the JSON value.
    /// - `&mut (usize, usize, u64)` - Shared 64-byte SIMD quote/backslash mask cache.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Byte offset immediately following the value, or `None` if malformed.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn skip_json_value_cached(
        bytes: &[u8],
        pos: usize,
        win: &mut (usize, usize, u64),
    ) -> Option<usize> {
        let len: usize = bytes.len();
        if pos >= len {
            return None;
        }
        match unsafe { *bytes.get_unchecked(pos) } {
            b'"' => {
                Self::scan_json_string_cached(bytes, pos, win).map(|(next, _): (usize, bool)| next)
            }
            b'{' | b'[' => Self::skip_json_compound_cached(bytes, pos, win),
            _ => {
                let mut i: usize = pos;
                while i < len {
                    match unsafe { *bytes.get_unchecked(i) } {
                        b',' | b'}' | b' ' | b'\t' | b'\n' | b'\r' => break,
                        _ => i += 1,
                    }
                }
                Some(i)
            }
        }
    }

    /// Computes 64-byte `(quote_mask, bslash_mask, brace_mask, key0_mask)` masks in one SIMD pass.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 64 readable bytes.
    /// - `u8` - First byte of the target top-level JSON key.
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u64, u64)` - `(quote_mask, bslash_mask, brace_mask, key0_mask)`.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn json_key_search_masks_64(ptr: *const u8, key0: u8) -> (u64, u64, u64, u64) {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let v0: uint8x16_t = vld1q_u8(ptr);
            let v1: uint8x16_t = vld1q_u8(ptr.add(16));
            let v2: uint8x16_t = vld1q_u8(ptr.add(32));
            let v3: uint8x16_t = vld1q_u8(ptr.add(48));
            let vq: uint8x16_t = vdupq_n_u8(b'"');
            let vb: uint8x16_t = vdupq_n_u8(b'\\');
            let vk: uint8x16_t = vdupq_n_u8(key0);
            let v20: uint8x16_t = vdupq_n_u8(0x20);
            let v_open: uint8x16_t = vdupq_n_u8(b'{');
            let v_close: uint8x16_t = vdupq_n_u8(b'}');
            let bm: uint8x16_t = vld1q_u8(JSON_NEON_BIT_MASK.as_ptr());
            let q0: uint8x16_t = vceqq_u8(v0, vq);
            let q1: uint8x16_t = vceqq_u8(v1, vq);
            let q2: uint8x16_t = vceqq_u8(v2, vq);
            let q3: uint8x16_t = vceqq_u8(v3, vq);
            let any_q: u8 = vmaxvq_u8(vorrq_u8(vorrq_u8(q0, q1), vorrq_u8(q2, q3)));
            let q_mask: u64 = if any_q == 0 {
                0
            } else {
                Self::json_neon_movemask_64(q0, q1, q2, q3, bm)
            };
            let b0: uint8x16_t = vceqq_u8(v0, vb);
            let b1: uint8x16_t = vceqq_u8(v1, vb);
            let b2: uint8x16_t = vceqq_u8(v2, vb);
            let b3: uint8x16_t = vceqq_u8(v3, vb);
            let any_bs: u8 = vmaxvq_u8(vorrq_u8(vorrq_u8(b0, b1), vorrq_u8(b2, b3)));
            let bs_mask: u64 = if any_bs == 0 {
                0
            } else {
                Self::json_neon_movemask_64(b0, b1, b2, b3, bm)
            };
            let o0: uint8x16_t = vorrq_u8(v0, v20);
            let o1: uint8x16_t = vorrq_u8(v1, v20);
            let o2: uint8x16_t = vorrq_u8(v2, v20);
            let o3: uint8x16_t = vorrq_u8(v3, v20);
            let br0: uint8x16_t = vorrq_u8(vceqq_u8(o0, v_open), vceqq_u8(o0, v_close));
            let br1: uint8x16_t = vorrq_u8(vceqq_u8(o1, v_open), vceqq_u8(o1, v_close));
            let br2: uint8x16_t = vorrq_u8(vceqq_u8(o2, v_open), vceqq_u8(o2, v_close));
            let br3: uint8x16_t = vorrq_u8(vceqq_u8(o3, v_open), vceqq_u8(o3, v_close));
            let any_br: u8 = vmaxvq_u8(vorrq_u8(vorrq_u8(br0, br1), vorrq_u8(br2, br3)));
            let br_mask: u64 = if any_br == 0 {
                0
            } else {
                Self::json_neon_movemask_64(br0, br1, br2, br3, bm)
            };
            let k0_mask: u64 = if q_mask == 0 {
                0
            } else {
                let km0: uint8x16_t = vceqq_u8(v0, vk);
                let km1: uint8x16_t = vceqq_u8(v1, vk);
                let km2: uint8x16_t = vceqq_u8(v2, vk);
                let km3: uint8x16_t = vceqq_u8(v3, vk);
                if vmaxvq_u8(vorrq_u8(vorrq_u8(km0, km1), vorrq_u8(km2, km3))) == 0 {
                    0
                } else {
                    Self::json_neon_movemask_64(km0, km1, km2, km3, bm)
                }
            };
            (q_mask, bs_mask, br_mask, k0_mask)
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let v0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
            let v1: __m128i = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
            let v2: __m128i = _mm_loadu_si128(ptr.add(32).cast::<__m128i>());
            let v3: __m128i = _mm_loadu_si128(ptr.add(48).cast::<__m128i>());
            let vq: __m128i = _mm_set1_epi8(b'"' as i8);
            let vb: __m128i = _mm_set1_epi8(b'\\' as i8);
            let vk: __m128i = _mm_set1_epi8(key0 as i8);
            let v20: __m128i = _mm_set1_epi8(0x20);
            let v_open: __m128i = _mm_set1_epi8(b'{' as i8);
            let v_close: __m128i = _mm_set1_epi8(b'}' as i8);
            let mut q_mask: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v0, vq)) as u32 as u64;
            q_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v1, vq)) as u32 as u64) << 16;
            q_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v2, vq)) as u32 as u64) << 32;
            q_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v3, vq)) as u32 as u64) << 48;
            let mut bs_mask: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v0, vb)) as u32 as u64;
            bs_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v1, vb)) as u32 as u64) << 16;
            bs_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v2, vb)) as u32 as u64) << 32;
            bs_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v3, vb)) as u32 as u64) << 48;
            let o0: __m128i = _mm_or_si128(v0, v20);
            let o1: __m128i = _mm_or_si128(v1, v20);
            let o2: __m128i = _mm_or_si128(v2, v20);
            let o3: __m128i = _mm_or_si128(v3, v20);
            let mut br_mask: u64 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o0, v_open),
                _mm_cmpeq_epi8(o0, v_close),
            )) as u32 as u64;
            br_mask |= (_mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o1, v_open),
                _mm_cmpeq_epi8(o1, v_close),
            )) as u32 as u64)
                << 16;
            br_mask |= (_mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o2, v_open),
                _mm_cmpeq_epi8(o2, v_close),
            )) as u32 as u64)
                << 32;
            br_mask |= (_mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o3, v_open),
                _mm_cmpeq_epi8(o3, v_close),
            )) as u32 as u64)
                << 48;
            let mut k0_mask: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v0, vk)) as u32 as u64;
            k0_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v1, vk)) as u32 as u64) << 16;
            k0_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v2, vk)) as u32 as u64) << 32;
            k0_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v3, vk)) as u32 as u64) << 48;
            (q_mask, bs_mask, br_mask, k0_mask)
        }
    }

    /// Scans `bytes[start..end]` with depth tracking to locate a top-level `target_key` field value.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Full raw UTF-8 JSON object bytes.
    /// - `&[u8]` - Target top-level field key bytes.
    /// - `(usize, usize)` - `(start, end)` byte range to scan.
    /// - `&mut usize` - Running brace/bracket nesting depth (`1` at top-level object).
    ///
    /// # Returns
    ///
    /// - `(Option<usize>, usize)` - `(Some(val_offset), next_pos)` on match, or `(None, next_pos)` when continuing/exiting.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn scan_json_field_range(
        bytes: &[u8],
        target_key: &[u8],
        range: (usize, usize),
        depth: &mut usize,
    ) -> (Option<usize>, usize) {
        let len: usize = bytes.len();
        let klen: usize = target_key.len();
        let (mut i, end): (usize, usize) = range;
        while i < end {
            match unsafe { *bytes.get_unchecked(i) } {
                b'"' => {
                    let Some((next, escaped)) = Self::scan_json_string(bytes, i) else {
                        *depth = 0;
                        return (None, len);
                    };
                    if *depth == 1
                        && !escaped
                        && (next - 2 - i) == klen
                        && Self::key_bytes_eq(
                            unsafe { bytes.get_unchecked(i + 1..next - 1) },
                            target_key,
                        )
                    {
                        let after: usize = Self::skip_json_ws(bytes, next);
                        if after < len && unsafe { *bytes.get_unchecked(after) } == b':' {
                            return (Some(Self::skip_json_ws(bytes, after + 1)), next);
                        }
                    }
                    i = next;
                }
                b'{' | b'[' => {
                    *depth += 1;
                    i += 1;
                }
                b'}' | b']' => {
                    *depth -= 1;
                    i += 1;
                    if *depth == 0 {
                        return (None, i);
                    }
                }
                _ => i += 1,
            }
        }
        (None, i)
    }

    /// Advances a 64-byte SIMD JSON scan while nested (`depth > 1`), skipping key matching until returning to top-level depth 1.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer of the JSON input buffer.
    /// - `usize` - Current 64-byte block offset (`i + 64 <= len`).
    /// - `&mut usize` - Mutable nesting depth (`> 1` on entry).
    /// - `&mut u64` - Carry-over in-string bitmask (`0` or `!0`).
    /// - `&mut u64` - Carry-over escape state (`0` or `1`).
    ///
    /// # Returns
    ///
    /// - `usize` - Next byte offset (`hit + 1` on returning to depth 1, or `i + 64`).
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn skip_nested_json_block_64(
        ptr: *const u8,
        i: usize,
        depth: &mut usize,
        prev_in_str: &mut u64,
        prev_escaped: &mut u64,
    ) -> usize {
        let (q_mask, bs_mask, br_mask): (u64, u64, u64) =
            unsafe { Self::json_compound_masks_64(ptr.add(i)) };
        let unesc_q: u64 = if (bs_mask | *prev_escaped) == 0 {
            q_mask
        } else {
            q_mask & !Self::json_escaped_mask_64(bs_mask, prev_escaped)
        };
        let in_str: u64 = if unesc_q == 0 {
            *prev_in_str
        } else {
            Self::json_prefix_xor(unesc_q) ^ *prev_in_str
        };
        *prev_in_str = ((in_str as i64) >> 63) as u64;
        let mut active: u64 = br_mask & !in_str;
        while active != 0 {
            let rel: usize = active.trailing_zeros() as usize;
            active &= active - 1;
            let hit: usize = i + rel;
            if (unsafe { *ptr.add(hit) } & 0x04) == 0 {
                *depth += 1;
            } else {
                *depth -= 1;
                if *depth == 1 {
                    *prev_in_str = 0;
                    *prev_escaped = 0;
                    return hit + 1;
                }
            }
        }
        i + 64
    }

    /// Locates the raw byte offset of a top-level field value in a JSON object without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 JSON object bytes.
    /// - `&[u8]` - Target top-level field key bytes.
    /// - `&mut (usize, usize, u64)` - Shared 64-byte SIMD quote/backslash mask cache.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Byte offset of the matching field value, or `None` if not found.
    #[inline]
    fn find_json_field_value_offset_cached(
        bytes: &[u8],
        target_key: &[u8],
        win: &mut (usize, usize, u64),
    ) -> Option<usize> {
        let len: usize = bytes.len();
        let mut pos: usize = Self::skip_json_ws(bytes, 0);
        if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b'{' {
            return None;
        }
        pos += 1;
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        #[cfg(target_endian = "little")]
        if len.saturating_sub(pos) >= 64 && !target_key.is_empty() {
            let ptr: *const u8 = bytes.as_ptr();
            let klen: usize = target_key.len();
            let key0: u8 = unsafe { *target_key.get_unchecked(0) };
            let mut depth: usize = 1;
            let mut prev_in_str: u64 = 0;
            let mut prev_escaped: u64 = 0;
            let mut i: usize = pos;
            while i + 64 <= len {
                if depth > 1 {
                    i = unsafe {
                        Self::skip_nested_json_block_64(
                            ptr,
                            i,
                            &mut depth,
                            &mut prev_in_str,
                            &mut prev_escaped,
                        )
                    };
                    continue;
                }
                let (q_mask, bs_mask, br_mask, k0_mask): (u64, u64, u64, u64) =
                    unsafe { Self::json_key_search_masks_64(ptr.add(i), key0) };
                let unesc_q: u64 = if (bs_mask | prev_escaped) == 0 {
                    q_mask
                } else {
                    q_mask & !Self::json_escaped_mask_64(bs_mask, &mut prev_escaped)
                };
                let in_str: u64 = if unesc_q == 0 {
                    prev_in_str
                } else {
                    Self::json_prefix_xor(unesc_q) ^ prev_in_str
                };
                prev_in_str = ((in_str as i64) >> 63) as u64;
                let open_q: u64 = unesc_q & in_str;
                let cand_mask: u64 = (open_q & (k0_mask >> 1)) | (open_q & (1u64 << 63));
                let mut events: u64 = (br_mask & !in_str) | cand_mask;
                while events != 0 {
                    let rel: usize = events.trailing_zeros() as usize;
                    events &= events - 1;
                    let hit: usize = i + rel;
                    if (cand_mask & (1u64 << rel)) != 0 {
                        if depth == 1 {
                            let key_start: usize = hit + 1;
                            let key_end: usize = key_start + klen;
                            if key_end < len
                                && unsafe { *ptr.add(key_end) } == b'"'
                                && Self::key_bytes_eq(
                                    unsafe { bytes.get_unchecked(key_start..key_end) },
                                    target_key,
                                )
                            {
                                let after: usize = Self::skip_json_ws(bytes, key_end + 1);
                                if after < len && unsafe { *ptr.add(after) } == b':' {
                                    *win = (i, i + 64, q_mask | bs_mask);
                                    return Some(Self::skip_json_ws(bytes, after + 1));
                                }
                            }
                        }
                    } else if (unsafe { *ptr.add(hit) } & 0x04) == 0 {
                        depth += 1;
                    } else {
                        depth -= 1;
                        if depth == 0 {
                            return None;
                        }
                    }
                }
                i += 64;
            }
            if prev_in_str != 0 {
                i = Self::finish_open_json_string(bytes, i, prev_escaped != 0)?;
            }
            let (found, _): (Option<usize>, usize) =
                Self::scan_json_field_range(bytes, target_key, (i, len), &mut depth);
            return found;
        }
        loop {
            pos = Self::skip_json_ws(bytes, pos);
            if pos >= len || unsafe { *bytes.get_unchecked(pos) } == b'}' {
                return None;
            }
            if unsafe { *bytes.get_unchecked(pos) } == b',' {
                pos = Self::skip_json_ws(bytes, pos + 1);
            }
            if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b'"' {
                return None;
            }
            let key_start: usize = pos + 1;
            let (after_key, key_escaped): (usize, bool) =
                Self::scan_json_string_cached(bytes, pos, win)?;
            let key_slice: &[u8] = unsafe { bytes.get_unchecked(key_start..after_key - 1) };
            pos = Self::skip_json_ws(bytes, after_key);
            if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b':' {
                return None;
            }
            let val_start: usize = Self::skip_json_ws(bytes, pos + 1);
            if !key_escaped && Self::key_bytes_eq(key_slice, target_key) {
                return Some(val_start);
            }
            pos = Self::skip_json_value_cached(bytes, val_start, win)?;
        }
    }

    /// Extracts an unescaped top-level JSON string field directly as a zero-copy `&str` slice.
    ///
    /// Skips nested objects and arrays without allocating or parsing unused fields, making common
    /// Stripe response and webhook lookups (`"id"`, `"status"`, `"currency"`, `"type"`) O(n) zero-alloc.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw JSON object text.
    /// - `&str` - Top-level field name to extract.
    ///
    /// # Returns
    ///
    /// - `Option<&'a str>` - Borrowed string slice if present and unescaped, otherwise `None`.
    #[inline]
    pub fn extract_json_str_field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
        let bytes: &[u8] = json.as_bytes();
        let mut win: (usize, usize, u64) = (0, 0, 0);
        let val_start: usize =
            Self::find_json_field_value_offset_cached(bytes, key.as_bytes(), &mut win)?;
        if val_start >= bytes.len() || unsafe { *bytes.get_unchecked(val_start) } != b'"' {
            return None;
        }
        let (after_val, escaped): (usize, bool) =
            Self::scan_json_string_cached(bytes, val_start, &mut win)?;
        if escaped {
            return None;
        }
        Some(unsafe { json.get_unchecked(val_start + 1..after_val - 1) })
    }

    /// Extracts a top-level signed 64-bit integer field from a JSON object with zero heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw JSON object text.
    /// - `&str` - Top-level field name to extract (e.g. `"amount"`, `"created"`).
    ///
    /// # Returns
    ///
    /// - `Option<i64>` - Parsed signed integer if present and valid, otherwise `None`.
    #[inline]
    pub fn extract_json_i64_field(json: &str, key: &str) -> Option<i64> {
        let bytes: &[u8] = json.as_bytes();
        let mut win: (usize, usize, u64) = (0, 0, 0);
        let mut i: usize =
            Self::find_json_field_value_offset_cached(bytes, key.as_bytes(), &mut win)?;
        let len: usize = bytes.len();
        if i >= len {
            return None;
        }
        let negative: bool = unsafe { *bytes.get_unchecked(i) } == ASCII_MINUS_BYTE;
        if negative {
            i += 1;
        }
        let start: usize = i;
        let fast_limit: usize = len.min(start + 18);
        let mut acc: i64 = 0;
        while i < fast_limit {
            let d: u8 = unsafe { *bytes.get_unchecked(i) }.wrapping_sub(ASCII_ZERO_BYTE);
            if d > 9 {
                break;
            }
            acc = acc * 10 + i64::from(d);
            i += 1;
        }
        if i == start {
            return None;
        }
        if i < len && unsafe { *bytes.get_unchecked(i) }.wrapping_sub(ASCII_ZERO_BYTE) <= 9 {
            let mut signed_acc: i64 = if negative { -acc } else { acc };
            while i < len {
                let d: u8 = unsafe { *bytes.get_unchecked(i) }.wrapping_sub(ASCII_ZERO_BYTE);
                if d > 9 {
                    break;
                }
                let digit: i64 = i64::from(d);
                signed_acc = if negative {
                    signed_acc.checked_mul(10)?.checked_sub(digit)?
                } else {
                    signed_acc.checked_mul(10)?.checked_add(digit)?
                };
                i += 1;
            }
            return Some(signed_acc);
        }
        Some(if negative { -acc } else { acc })
    }

    /// Packs four 16-byte NEON comparison masks into a 64-bit bitmask.
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - Comparison mask for bytes `0..16`.
    /// - `uint8x16_t` - Comparison mask for bytes `16..32`.
    /// - `uint8x16_t` - Comparison mask for bytes `32..48`.
    /// - `uint8x16_t` - Comparison mask for bytes `48..64`.
    /// - `uint8x16_t` - Preloaded `JSON_NEON_BIT_MASK` lane vector.
    ///
    /// # Returns
    ///
    /// - `u64` - Bitmask with bit `k` set iff byte `k` matched.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn json_neon_movemask_64(
        e0: uint8x16_t,
        e1: uint8x16_t,
        e2: uint8x16_t,
        e3: uint8x16_t,
        bit_mask: uint8x16_t,
    ) -> u64 {
        unsafe {
            let p0: uint8x16_t = vpaddq_u8(vandq_u8(e0, bit_mask), vandq_u8(e1, bit_mask));
            let p1: uint8x16_t = vpaddq_u8(vandq_u8(e2, bit_mask), vandq_u8(e3, bit_mask));
            let q0: uint8x16_t = vpaddq_u8(p0, p1);
            let q1: uint8x16_t = vpaddq_u8(q0, q0);
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(q1))
        }
    }

    /// Computes a 64-bit mask marking `b'"'` or `b'\\'` bytes in the 64 bytes starting at `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 64 readable bytes.
    ///
    /// # Returns
    ///
    /// - `u64` - Bitmask where bit `k` is set iff `ptr[k]` is `b'"'` or `b'\\'`.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn json_special_mask_64(ptr: *const u8) -> u64 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let v0: uint8x16_t = vld1q_u8(ptr);
            let v1: uint8x16_t = vld1q_u8(ptr.add(16));
            let v2: uint8x16_t = vld1q_u8(ptr.add(32));
            let v3: uint8x16_t = vld1q_u8(ptr.add(48));
            let vq: uint8x16_t = vdupq_n_u8(b'"');
            let vb: uint8x16_t = vdupq_n_u8(b'\\');
            let bm: uint8x16_t = vld1q_u8(JSON_NEON_BIT_MASK.as_ptr());
            Self::json_neon_movemask_64(
                vorrq_u8(vceqq_u8(v0, vq), vceqq_u8(v0, vb)),
                vorrq_u8(vceqq_u8(v1, vq), vceqq_u8(v1, vb)),
                vorrq_u8(vceqq_u8(v2, vq), vceqq_u8(v2, vb)),
                vorrq_u8(vceqq_u8(v3, vq), vceqq_u8(v3, vb)),
                bm,
            )
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let v0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
            let v1: __m128i = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
            let v2: __m128i = _mm_loadu_si128(ptr.add(32).cast::<__m128i>());
            let v3: __m128i = _mm_loadu_si128(ptr.add(48).cast::<__m128i>());
            let vq: __m128i = _mm_set1_epi8(b'"' as i8);
            let vb: __m128i = _mm_set1_epi8(b'\\' as i8);
            let m0: u64 =
                _mm_movemask_epi8(_mm_or_si128(_mm_cmpeq_epi8(v0, vq), _mm_cmpeq_epi8(v0, vb)))
                    as u32 as u64;
            let m1: u64 =
                _mm_movemask_epi8(_mm_or_si128(_mm_cmpeq_epi8(v1, vq), _mm_cmpeq_epi8(v1, vb)))
                    as u32 as u64;
            let m2: u64 =
                _mm_movemask_epi8(_mm_or_si128(_mm_cmpeq_epi8(v2, vq), _mm_cmpeq_epi8(v2, vb)))
                    as u32 as u64;
            let m3: u64 =
                _mm_movemask_epi8(_mm_or_si128(_mm_cmpeq_epi8(v3, vq), _mm_cmpeq_epi8(v3, vb)))
                    as u32 as u64;
            m0 | (m1 << 16) | (m2 << 32) | (m3 << 48)
        }
    }

    /// Scans past a JSON string at `pos` reusing a 64-byte SIMD special-character mask window.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - JSON input byte slice.
    /// - `usize` - Index of the opening `"` byte.
    /// - `&mut (usize, usize, u64)` - Cached `(chunk_start, chunk_end, special_mask)`.
    ///
    /// # Returns
    ///
    /// - `Option<(usize, bool)>` - `(index_after_closing_quote, had_escape)` or `None` if unterminated.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn scan_json_string_cached(
        bytes: &[u8],
        pos: usize,
        win: &mut (usize, usize, u64),
    ) -> Option<(usize, bool)> {
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        #[cfg(target_endian = "little")]
        {
            let len: usize = bytes.len();
            if len >= 64 {
                let mut i: usize = pos + 1;
                while i < len {
                    if i >= win.1 {
                        let base: usize = if i + 64 <= len { i } else { len - 64 };
                        let sm: u64 =
                            unsafe { Self::json_special_mask_64(bytes.as_ptr().add(base)) };
                        *win = (base, base + 64, sm);
                    }
                    let m: u64 = win.2 >> (i - win.0);
                    if m != 0 {
                        let hit: usize = i + (m.trailing_zeros() as usize);
                        if unsafe { *bytes.get_unchecked(hit) } == b'"' {
                            return Some((hit + 1, false));
                        }
                        return Self::scan_json_string(bytes, pos);
                    }
                    i = win.1;
                }
                return None;
            }
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        let _: &mut (usize, usize, u64) = win;
        Self::scan_json_string(bytes, pos)
    }

    /// Extracts one scalar JSON value starting at `val_start` using the 64-byte mask cache.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw JSON object text.
    /// - `&[u8]` - Raw byte view of `json`.
    /// - `usize` - Starting byte offset of the JSON value.
    /// - `&mut (usize, usize, u64)` - Cached 64-byte SIMD special-character mask window.
    ///
    /// # Returns
    ///
    /// - `Option<(Option<&'a str>, usize)>` - `(optional_value_slice, next_offset)` or `None` if malformed.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn parse_json_scalar_cached<'a>(
        json: &'a str,
        bytes: &[u8],
        val_start: usize,
        win: &mut (usize, usize, u64),
    ) -> Option<(Option<&'a str>, usize)> {
        let len: usize = bytes.len();
        if val_start >= len {
            return None;
        }
        match unsafe { *bytes.get_unchecked(val_start) } {
            b'"' => {
                let (after, escaped): (usize, bool) =
                    Self::scan_json_string_cached(bytes, val_start, win)?;
                let val: Option<&'a str> = if escaped {
                    None
                } else {
                    Some(unsafe { json.get_unchecked(val_start + 1..after - 1) })
                };
                Some((val, after))
            }
            b'{' | b'[' => {
                let after: usize = Self::skip_json_compound_cached(bytes, val_start, win)?;
                Some((None, after))
            }
            _ => {
                let mut i: usize = val_start;
                while i < len {
                    match unsafe { *bytes.get_unchecked(i) } {
                        b',' | b'}' | b' ' | b'\t' | b'\n' | b'\r' => break,
                        _ => i += 1,
                    }
                }
                Some((Some(unsafe { json.get_unchecked(val_start..i) }), i))
            }
        }
    }

    /// Compares two byte slices inline without PLT `bcmp` calls, fast-pathing short JSON keys.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate JSON key slice.
    /// - `&[u8]` - Target key slice.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff both slices have identical length and bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn key_bytes_eq(a: &[u8], b: &[u8]) -> bool {
        let n: usize = a.len();
        if n != b.len() {
            return false;
        }
        let ap: *const u8 = a.as_ptr();
        let bp: *const u8 = b.as_ptr();
        unsafe {
            if n >= 8 {
                if read_unaligned(ap.cast::<u64>()) != read_unaligned(bp.cast::<u64>()) {
                    return false;
                }
                if read_unaligned(ap.add(n - 8).cast::<u64>())
                    != read_unaligned(bp.add(n - 8).cast::<u64>())
                {
                    return false;
                }
                if n <= 16 {
                    return true;
                }
                let mut off: usize = 8;
                while off + 8 < n {
                    if read_unaligned(ap.add(off).cast::<u64>())
                        != read_unaligned(bp.add(off).cast::<u64>())
                    {
                        return false;
                    }
                    off += 8;
                }
                true
            } else if n >= 4 {
                read_unaligned(ap.cast::<u32>()) == read_unaligned(bp.cast::<u32>())
                    && read_unaligned(ap.add(n - 4).cast::<u32>())
                        == read_unaligned(bp.add(n - 4).cast::<u32>())
            } else if n >= 2 {
                read_unaligned(ap.cast::<u16>()) == read_unaligned(bp.cast::<u16>())
                    && *ap.add(n - 1) == *bp.add(n - 1)
            } else {
                n == 0 || *ap == *bp
            }
        }
    }

    /// Computes 64-byte `(quote_mask, has_bslash, brace_mask, keys_mask)` for 2 or 3 target first-key bytes.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 64 readable bytes.
    /// - `(u8, u8, u8)` - First bytes `(k0, k1, k2)` of the target top-level JSON keys.
    ///
    /// # Returns
    ///
    /// - `(u64, u64, u64, u64)` - `(quote_mask, bslash_mask, brace_mask, keys_mask)`.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn json_multi_key_masks_64(
        ptr: *const u8,
        k_bytes: (u8, u8, u8),
    ) -> (u64, u64, u64, u64) {
        let (kb0, kb1, kb2): (u8, u8, u8) = k_bytes;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let v0: uint8x16_t = vld1q_u8(ptr);
            let v1: uint8x16_t = vld1q_u8(ptr.add(16));
            let v2: uint8x16_t = vld1q_u8(ptr.add(32));
            let v3: uint8x16_t = vld1q_u8(ptr.add(48));
            let vq: uint8x16_t = vdupq_n_u8(b'"');
            let vb: uint8x16_t = vdupq_n_u8(b'\\');
            let vk0: uint8x16_t = vdupq_n_u8(kb0);
            let vk1: uint8x16_t = vdupq_n_u8(kb1);
            let vk2: uint8x16_t = vdupq_n_u8(kb2);
            let v20: uint8x16_t = vdupq_n_u8(0x20);
            let v_open: uint8x16_t = vdupq_n_u8(b'{');
            let v_close: uint8x16_t = vdupq_n_u8(b'}');
            let bm: uint8x16_t = vld1q_u8(JSON_NEON_BIT_MASK.as_ptr());
            let q0: uint8x16_t = vceqq_u8(v0, vq);
            let q1: uint8x16_t = vceqq_u8(v1, vq);
            let q2: uint8x16_t = vceqq_u8(v2, vq);
            let q3: uint8x16_t = vceqq_u8(v3, vq);
            let any_q: u8 = vmaxvq_u8(vorrq_u8(vorrq_u8(q0, q1), vorrq_u8(q2, q3)));
            let q_mask: u64 = if any_q == 0 {
                0
            } else {
                Self::json_neon_movemask_64(q0, q1, q2, q3, bm)
            };
            let b0: uint8x16_t = vceqq_u8(v0, vb);
            let b1: uint8x16_t = vceqq_u8(v1, vb);
            let b2: uint8x16_t = vceqq_u8(v2, vb);
            let b3: uint8x16_t = vceqq_u8(v3, vb);
            let any_bs: u8 = vmaxvq_u8(vorrq_u8(vorrq_u8(b0, b1), vorrq_u8(b2, b3)));
            let bs_mask: u64 = if any_bs == 0 {
                0
            } else {
                Self::json_neon_movemask_64(b0, b1, b2, b3, bm)
            };
            let o0: uint8x16_t = vorrq_u8(v0, v20);
            let o1: uint8x16_t = vorrq_u8(v1, v20);
            let o2: uint8x16_t = vorrq_u8(v2, v20);
            let o3: uint8x16_t = vorrq_u8(v3, v20);
            let br0: uint8x16_t = vorrq_u8(vceqq_u8(o0, v_open), vceqq_u8(o0, v_close));
            let br1: uint8x16_t = vorrq_u8(vceqq_u8(o1, v_open), vceqq_u8(o1, v_close));
            let br2: uint8x16_t = vorrq_u8(vceqq_u8(o2, v_open), vceqq_u8(o2, v_close));
            let br3: uint8x16_t = vorrq_u8(vceqq_u8(o3, v_open), vceqq_u8(o3, v_close));
            let any_br: u8 = vmaxvq_u8(vorrq_u8(vorrq_u8(br0, br1), vorrq_u8(br2, br3)));
            let br_mask: u64 = if any_br == 0 {
                0
            } else {
                Self::json_neon_movemask_64(br0, br1, br2, br3, bm)
            };
            let k_mask: u64 = if q_mask == 0 {
                0
            } else {
                let km0: uint8x16_t = vorrq_u8(
                    vorrq_u8(vceqq_u8(v0, vk0), vceqq_u8(v0, vk1)),
                    vceqq_u8(v0, vk2),
                );
                let km1: uint8x16_t = vorrq_u8(
                    vorrq_u8(vceqq_u8(v1, vk0), vceqq_u8(v1, vk1)),
                    vceqq_u8(v1, vk2),
                );
                let km2: uint8x16_t = vorrq_u8(
                    vorrq_u8(vceqq_u8(v2, vk0), vceqq_u8(v2, vk1)),
                    vceqq_u8(v2, vk2),
                );
                let km3: uint8x16_t = vorrq_u8(
                    vorrq_u8(vceqq_u8(v3, vk0), vceqq_u8(v3, vk1)),
                    vceqq_u8(v3, vk2),
                );
                if vmaxvq_u8(vorrq_u8(vorrq_u8(km0, km1), vorrq_u8(km2, km3))) == 0 {
                    0
                } else {
                    Self::json_neon_movemask_64(km0, km1, km2, km3, bm)
                }
            };
            (q_mask, bs_mask, br_mask, k_mask)
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let v0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
            let v1: __m128i = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
            let v2: __m128i = _mm_loadu_si128(ptr.add(32).cast::<__m128i>());
            let v3: __m128i = _mm_loadu_si128(ptr.add(48).cast::<__m128i>());
            let vq: __m128i = _mm_set1_epi8(b'"' as i8);
            let vb: __m128i = _mm_set1_epi8(b'\\' as i8);
            let vk0: __m128i = _mm_set1_epi8(kb0 as i8);
            let vk1: __m128i = _mm_set1_epi8(kb1 as i8);
            let vk2: __m128i = _mm_set1_epi8(kb2 as i8);
            let v20: __m128i = _mm_set1_epi8(0x20);
            let v_open: __m128i = _mm_set1_epi8(b'{' as i8);
            let v_close: __m128i = _mm_set1_epi8(b'}' as i8);
            let mut q_mask: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v0, vq)) as u32 as u64;
            q_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v1, vq)) as u32 as u64) << 16;
            q_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v2, vq)) as u32 as u64) << 32;
            q_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v3, vq)) as u32 as u64) << 48;
            let mut bs_mask: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v0, vb)) as u32 as u64;
            bs_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v1, vb)) as u32 as u64) << 16;
            bs_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v2, vb)) as u32 as u64) << 32;
            bs_mask |= (_mm_movemask_epi8(_mm_cmpeq_epi8(v3, vb)) as u32 as u64) << 48;
            let o0: __m128i = _mm_or_si128(v0, v20);
            let o1: __m128i = _mm_or_si128(v1, v20);
            let o2: __m128i = _mm_or_si128(v2, v20);
            let o3: __m128i = _mm_or_si128(v3, v20);
            let mut br_mask: u64 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o0, v_open),
                _mm_cmpeq_epi8(o0, v_close),
            )) as u32 as u64;
            br_mask |= (_mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o1, v_open),
                _mm_cmpeq_epi8(o1, v_close),
            )) as u32 as u64)
                << 16;
            br_mask |= (_mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o2, v_open),
                _mm_cmpeq_epi8(o2, v_close),
            )) as u32 as u64)
                << 32;
            br_mask |= (_mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(o3, v_open),
                _mm_cmpeq_epi8(o3, v_close),
            )) as u32 as u64)
                << 48;
            let mut k_mask: u64 = _mm_movemask_epi8(_mm_or_si128(
                _mm_or_si128(_mm_cmpeq_epi8(v0, vk0), _mm_cmpeq_epi8(v0, vk1)),
                _mm_cmpeq_epi8(v0, vk2),
            )) as u32 as u64;
            k_mask |= (_mm_movemask_epi8(_mm_or_si128(
                _mm_or_si128(_mm_cmpeq_epi8(v1, vk0), _mm_cmpeq_epi8(v1, vk1)),
                _mm_cmpeq_epi8(v1, vk2),
            )) as u32 as u64)
                << 16;
            k_mask |= (_mm_movemask_epi8(_mm_or_si128(
                _mm_or_si128(_mm_cmpeq_epi8(v2, vk0), _mm_cmpeq_epi8(v2, vk1)),
                _mm_cmpeq_epi8(v2, vk2),
            )) as u32 as u64)
                << 32;
            k_mask |= (_mm_movemask_epi8(_mm_or_si128(
                _mm_or_si128(_mm_cmpeq_epi8(v3, vk0), _mm_cmpeq_epi8(v3, vk1)),
                _mm_cmpeq_epi8(v3, vk2),
            )) as u32 as u64)
                << 48;
            (q_mask, bs_mask, br_mask, k_mask)
        }
    }

    /// Reads one scalar top-level JSON value starting at `val_start` without modifying depth tracking.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw JSON object text.
    /// - `&[u8]` - Raw byte view of `json`.
    /// - `usize` - Starting byte offset of the JSON value.
    /// - `&mut (usize, usize, u64)` - Shared 64-byte SIMD special-character mask cache.
    ///
    /// # Returns
    ///
    /// - `Option<Option<&'a str>>` - `Some(val)` on well-formed value, `None` if malformed/unterminated.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn read_json_scalar_at<'a>(
        json: &'a str,
        bytes: &[u8],
        val_start: usize,
        win: &mut (usize, usize, u64),
    ) -> Option<Option<&'a str>> {
        let len: usize = bytes.len();
        if val_start >= len {
            return None;
        }
        match unsafe { *bytes.get_unchecked(val_start) } {
            b'"' => {
                let (after, escaped): (usize, bool) =
                    Self::scan_json_string_cached(bytes, val_start, win)?;
                let val: Option<&'a str> = if escaped {
                    None
                } else {
                    Some(unsafe { json.get_unchecked(val_start + 1..after - 1) })
                };
                Some(val)
            }
            b'{' | b'[' => {
                let _: usize = Self::skip_json_compound_cached(bytes, val_start, win)?;
                Some(None)
            }
            _ => {
                let mut i: usize = val_start;
                while i < len {
                    match unsafe { *bytes.get_unchecked(i) } {
                        b',' | b'}' | b' ' | b'\t' | b'\n' | b'\r' => break,
                        _ => i += 1,
                    }
                }
                Some(Some(unsafe { json.get_unchecked(val_start..i) }))
            }
        }
    }

    /// Scans `bytes[start..end]` with depth tracking to extract up to 3 top-level scalar JSON fields.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw JSON object text.
    /// - `&[u8]` - Raw byte view of `json`.
    /// - `[&[u8]; 3]` - Target field key byte slices (slot 2 unused when `rem` starts at 2 and `seen[2] == true`).
    /// - `(usize, usize)` - `(start, end)` byte range to scan.
    /// - `JsonMultiExtractState<'a, 'b>` - Mutable `(depth, vals, seen, rem)` state.
    /// - `&mut (usize, usize, u64)` - Shared 64-byte SIMD special-character mask cache.
    ///
    /// # Returns
    ///
    /// - `usize` - Next byte offset after scanning `range` (or `bytes.len()` on early exit).
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn scan_json_multi_range<'a, 'b>(
        json: &'a str,
        bytes: &[u8],
        keys: [&[u8]; 3],
        range: (usize, usize),
        state: JsonMultiExtractState<'a, 'b>,
        win: &mut (usize, usize, u64),
    ) -> usize {
        let (depth, vals, seen, rem): (
            &mut usize,
            &mut [Option<&'a str>; 3],
            &mut [bool; 3],
            &mut usize,
        ) = state;
        let len: usize = bytes.len();
        let (mut i, end): (usize, usize) = range;
        while i < end {
            match unsafe { *bytes.get_unchecked(i) } {
                b'"' => {
                    let Some((next, escaped)) = Self::scan_json_string(bytes, i) else {
                        *depth = 0;
                        return len;
                    };
                    if *depth == 1 && !escaped {
                        let key_slice: &[u8] = unsafe { bytes.get_unchecked(i + 1..next - 1) };
                        let mut slot: usize = 3;
                        if !seen[0] && Self::key_bytes_eq(key_slice, keys[0]) {
                            slot = 0;
                        } else if !seen[1] && Self::key_bytes_eq(key_slice, keys[1]) {
                            slot = 1;
                        } else if !seen[2] && Self::key_bytes_eq(key_slice, keys[2]) {
                            slot = 2;
                        }
                        if slot < 3 {
                            let after: usize = Self::skip_json_ws(bytes, next);
                            if after < len && unsafe { *bytes.get_unchecked(after) } == b':' {
                                let val_start: usize = Self::skip_json_ws(bytes, after + 1);
                                let Some(val) =
                                    Self::read_json_scalar_at(json, bytes, val_start, win)
                                else {
                                    *depth = 0;
                                    return len;
                                };
                                vals[slot] = val;
                                seen[slot] = true;
                                *rem -= 1;
                                if *rem == 0 {
                                    *depth = 0;
                                    return len;
                                }
                            }
                        }
                    }
                    i = next;
                }
                b'{' | b'[' => {
                    *depth += 1;
                    i += 1;
                }
                b'}' | b']' => {
                    *depth -= 1;
                    i += 1;
                    if *depth == 0 {
                        return i;
                    }
                }
                _ => i += 1,
            }
        }
        i
    }

    /// Extracts 2 or 3 non-empty top-level scalar JSON fields in one 64-byte SIMD prefix-XOR pass.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw JSON object text (`>= 64` bytes past opening `{`).
    /// - `[&[u8]; 3]` - Target non-empty key byte slices.
    /// - `usize` - Number of active target keys (`2` or `3`).
    ///
    /// # Returns
    ///
    /// - `[Option<&'a str>; 3]` - Extracted borrowed slices in argument order.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[cfg(target_endian = "little")]
    #[inline]
    fn extract_json_fields_simd_64<'a>(
        json: &'a str,
        keys: [&[u8]; 3],
        active_count: usize,
    ) -> [Option<&'a str>; 3] {
        let mut vals: [Option<&'a str>; 3] = [None; 3];
        let mut seen: [bool; 3] = [false, false, active_count < 3];
        let mut rem: usize = active_count;
        let bytes: &[u8] = json.as_bytes();
        let len: usize = bytes.len();
        let mut pos: usize = Self::skip_json_ws(bytes, 0);
        if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b'{' {
            return vals;
        }
        pos += 1;
        let ptr: *const u8 = bytes.as_ptr();
        let k_bytes: (u8, u8, u8) = (
            unsafe { *keys[0].get_unchecked(0) },
            unsafe { *keys[1].get_unchecked(0) },
            unsafe { *keys[2].get_unchecked(0) },
        );
        let mut depth: usize = 1;
        let mut prev_in_str: u64 = 0;
        let mut prev_escaped: u64 = 0;
        let mut i: usize = pos;
        let mut win: (usize, usize, u64) = (0, 0, 0);
        while i + 64 <= len {
            if depth > 1 {
                i = unsafe {
                    Self::skip_nested_json_block_64(
                        ptr,
                        i,
                        &mut depth,
                        &mut prev_in_str,
                        &mut prev_escaped,
                    )
                };
                continue;
            }
            let (q_mask, bs_mask, br_mask, k_mask): (u64, u64, u64, u64) =
                unsafe { Self::json_multi_key_masks_64(ptr.add(i), k_bytes) };
            let unesc_q: u64 = if (bs_mask | prev_escaped) == 0 {
                q_mask
            } else {
                q_mask & !Self::json_escaped_mask_64(bs_mask, &mut prev_escaped)
            };
            let in_str: u64 = if unesc_q == 0 {
                prev_in_str
            } else {
                Self::json_prefix_xor(unesc_q) ^ prev_in_str
            };
            prev_in_str = ((in_str as i64) >> 63) as u64;
            let open_q: u64 = unesc_q & in_str;
            let cand_mask: u64 = (open_q & (k_mask >> 1)) | (open_q & (1u64 << 63));
            let mut events: u64 = (br_mask & !in_str) | cand_mask;
            while events != 0 {
                let rel: usize = events.trailing_zeros() as usize;
                events &= events - 1;
                let hit: usize = i + rel;
                if (cand_mask & (1u64 << rel)) != 0 {
                    if depth == 1 {
                        let key_start: usize = hit + 1;
                        let mut slot: usize = 3;
                        let mut key_end: usize = 0;
                        if !seen[0] {
                            let ke: usize = key_start + keys[0].len();
                            if ke < len
                                && unsafe { *ptr.add(ke) } == b'"'
                                && Self::key_bytes_eq(
                                    unsafe { bytes.get_unchecked(key_start..ke) },
                                    keys[0],
                                )
                            {
                                slot = 0;
                                key_end = ke;
                            }
                        }
                        if slot == 3 && !seen[1] {
                            let ke: usize = key_start + keys[1].len();
                            if ke < len
                                && unsafe { *ptr.add(ke) } == b'"'
                                && Self::key_bytes_eq(
                                    unsafe { bytes.get_unchecked(key_start..ke) },
                                    keys[1],
                                )
                            {
                                slot = 1;
                                key_end = ke;
                            }
                        }
                        if slot == 3 && !seen[2] {
                            let ke: usize = key_start + keys[2].len();
                            if ke < len
                                && unsafe { *ptr.add(ke) } == b'"'
                                && Self::key_bytes_eq(
                                    unsafe { bytes.get_unchecked(key_start..ke) },
                                    keys[2],
                                )
                            {
                                slot = 2;
                                key_end = ke;
                            }
                        }
                        if slot < 3 {
                            let after: usize = Self::skip_json_ws(bytes, key_end + 1);
                            if after < len && unsafe { *ptr.add(after) } == b':' {
                                win = (i, i + 64, q_mask | bs_mask);
                                let val_start: usize = Self::skip_json_ws(bytes, after + 1);
                                let Some(val) =
                                    Self::read_json_scalar_at(json, bytes, val_start, &mut win)
                                else {
                                    return vals;
                                };
                                vals[slot] = val;
                                seen[slot] = true;
                                rem -= 1;
                                if rem == 0 {
                                    return vals;
                                }
                            }
                        }
                    }
                } else if (unsafe { *ptr.add(hit) } & 0x04) == 0 {
                    depth += 1;
                } else {
                    depth -= 1;
                    if depth == 0 {
                        return vals;
                    }
                }
            }
            i += 64;
        }
        if prev_in_str != 0 {
            let Some(next) = Self::finish_open_json_string(bytes, i, prev_escaped != 0) else {
                return vals;
            };
            i = next;
        }
        let _: usize = Self::scan_json_multi_range(
            json,
            bytes,
            keys,
            (i, len),
            (&mut depth, &mut vals, &mut seen, &mut rem),
            &mut win,
        );
        vals
    }

    /// Extracts two top-level scalar JSON fields in a single zero-allocation SIMD pass.
    ///
    /// Unescaped string fields return their inner borrowed `&str`; primitive fields (numbers,
    /// booleans, `null`) return their raw trimmed token slice; escaped strings, compound
    /// values (`{...}`, `[...]`), and absent keys return `None`. Stops scanning immediately
    /// once both keys are observed.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw JSON object text.
    /// - `&str` - First top-level field name.
    /// - `&str` - Second top-level field name.
    ///
    /// # Returns
    ///
    /// - `(Option<&'a str>, Option<&'a str>)` - Extracted borrowed slices in argument order.
    #[inline]
    pub fn extract_json_fields_2<'a>(
        json: &'a str,
        key0: &str,
        key1: &str,
    ) -> (Option<&'a str>, Option<&'a str>) {
        let k0: &[u8] = key0.as_bytes();
        let k1: &[u8] = key1.as_bytes();
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        #[cfg(target_endian = "little")]
        if json.len() >= 65 && !k0.is_empty() && !k1.is_empty() {
            let [v0, v1, _]: [Option<&'a str>; 3] =
                Self::extract_json_fields_simd_64(json, [k0, k1, k0], 2);
            return (v0, v1);
        }
        let mut v0: Option<&'a str> = None;
        let mut v1: Option<&'a str> = None;
        let mut s0: bool = false;
        let mut s1: bool = false;
        let mut rem: usize = 2;
        let wanted_lens: u64 = (1u64 << k0.len().min(63)) | (1u64 << k1.len().min(63));
        let bytes: &[u8] = json.as_bytes();
        let len: usize = bytes.len();
        let mut pos: usize = Self::skip_json_ws(bytes, 0);
        if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b'{' {
            return (None, None);
        }
        pos += 1;
        let mut win: (usize, usize, u64) = (0, 0, 0);
        loop {
            pos = Self::skip_json_ws(bytes, pos);
            if pos >= len || unsafe { *bytes.get_unchecked(pos) } == b'}' {
                break;
            }
            if unsafe { *bytes.get_unchecked(pos) } == b',' {
                pos = Self::skip_json_ws(bytes, pos + 1);
            }
            if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b'"' {
                break;
            }
            let key_start: usize = pos + 1;
            let Some((after_key, key_escaped)) =
                Self::scan_json_string_cached(bytes, pos, &mut win)
            else {
                break;
            };
            let key_slice: &[u8] = unsafe { bytes.get_unchecked(key_start..after_key - 1) };
            pos = Self::skip_json_ws(bytes, after_key);
            if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b':' {
                break;
            }
            let val_start: usize = Self::skip_json_ws(bytes, pos + 1);
            let len_hit: bool = !key_escaped && ((wanted_lens >> key_slice.len().min(63)) & 1) != 0;
            if len_hit && !s0 && Self::key_bytes_eq(key_slice, k0) {
                let Some((val, next_pos)) =
                    Self::parse_json_scalar_cached(json, bytes, val_start, &mut win)
                else {
                    break;
                };
                v0 = val;
                s0 = true;
                rem -= 1;
                if rem == 0 {
                    break;
                }
                pos = next_pos;
            } else if len_hit && !s1 && Self::key_bytes_eq(key_slice, k1) {
                let Some((val, next_pos)) =
                    Self::parse_json_scalar_cached(json, bytes, val_start, &mut win)
                else {
                    break;
                };
                v1 = val;
                s1 = true;
                rem -= 1;
                if rem == 0 {
                    break;
                }
                pos = next_pos;
            } else if val_start < len && unsafe { *bytes.get_unchecked(val_start) } == b'"' {
                let Some((next_pos, _)) = Self::scan_json_string_cached(bytes, val_start, &mut win)
                else {
                    break;
                };
                pos = next_pos;
            } else {
                let Some(next_pos) = Self::skip_json_value_cached(bytes, val_start, &mut win)
                else {
                    break;
                };
                pos = next_pos;
            }
        }
        (v0, v1)
    }

    /// Extracts three top-level scalar JSON fields in a single zero-allocation SIMD pass.
    ///
    /// Unescaped string fields return their inner borrowed `&str`; primitive fields (numbers,
    /// booleans, `null`) return their raw trimmed token slice; escaped strings, compound
    /// values (`{...}`, `[...]`), and absent keys return `None`. Stops scanning immediately
    /// once all three keys are observed.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw JSON object text.
    /// - `&str` - First top-level field name.
    /// - `&str` - Second top-level field name.
    /// - `&str` - Third top-level field name.
    ///
    /// # Returns
    ///
    /// - `(Option<&'a str>, Option<&'a str>, Option<&'a str>)` - Extracted borrowed slices in argument order.
    #[inline]
    pub fn extract_json_fields_3<'a>(
        json: &'a str,
        key0: &str,
        key1: &str,
        key2: &str,
    ) -> (Option<&'a str>, Option<&'a str>, Option<&'a str>) {
        let k0: &[u8] = key0.as_bytes();
        let k1: &[u8] = key1.as_bytes();
        let k2: &[u8] = key2.as_bytes();
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        #[cfg(target_endian = "little")]
        if json.len() >= 65 && !k0.is_empty() && !k1.is_empty() && !k2.is_empty() {
            let [v0, v1, v2]: [Option<&'a str>; 3] =
                Self::extract_json_fields_simd_64(json, [k0, k1, k2], 3);
            return (v0, v1, v2);
        }
        let mut v0: Option<&'a str> = None;
        let mut v1: Option<&'a str> = None;
        let mut v2: Option<&'a str> = None;
        let mut s0: bool = false;
        let mut s1: bool = false;
        let mut s2: bool = false;
        let mut rem: usize = 3;
        let mut wanted_lens: u64 = 1u64 << k0.len().min(63);
        wanted_lens |= 1u64 << k1.len().min(63);
        wanted_lens |= 1u64 << k2.len().min(63);
        let bytes: &[u8] = json.as_bytes();
        let len: usize = bytes.len();
        let mut pos: usize = Self::skip_json_ws(bytes, 0);
        if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b'{' {
            return (None, None, None);
        }
        pos += 1;
        let mut win: (usize, usize, u64) = (0, 0, 0);
        loop {
            pos = Self::skip_json_ws(bytes, pos);
            if pos >= len || unsafe { *bytes.get_unchecked(pos) } == b'}' {
                break;
            }
            if unsafe { *bytes.get_unchecked(pos) } == b',' {
                pos = Self::skip_json_ws(bytes, pos + 1);
            }
            if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b'"' {
                break;
            }
            let key_start: usize = pos + 1;
            let Some((after_key, key_escaped)) =
                Self::scan_json_string_cached(bytes, pos, &mut win)
            else {
                break;
            };
            let key_slice: &[u8] = unsafe { bytes.get_unchecked(key_start..after_key - 1) };
            pos = Self::skip_json_ws(bytes, after_key);
            if pos >= len || unsafe { *bytes.get_unchecked(pos) } != b':' {
                break;
            }
            let val_start: usize = Self::skip_json_ws(bytes, pos + 1);
            let len_hit: bool = !key_escaped && ((wanted_lens >> key_slice.len().min(63)) & 1) != 0;
            if len_hit && !s0 && Self::key_bytes_eq(key_slice, k0) {
                let Some((val, next_pos)) =
                    Self::parse_json_scalar_cached(json, bytes, val_start, &mut win)
                else {
                    break;
                };
                v0 = val;
                s0 = true;
                rem -= 1;
                if rem == 0 {
                    break;
                }
                pos = next_pos;
            } else if len_hit && !s1 && Self::key_bytes_eq(key_slice, k1) {
                let Some((val, next_pos)) =
                    Self::parse_json_scalar_cached(json, bytes, val_start, &mut win)
                else {
                    break;
                };
                v1 = val;
                s1 = true;
                rem -= 1;
                if rem == 0 {
                    break;
                }
                pos = next_pos;
            } else if len_hit && !s2 && Self::key_bytes_eq(key_slice, k2) {
                let Some((val, next_pos)) =
                    Self::parse_json_scalar_cached(json, bytes, val_start, &mut win)
                else {
                    break;
                };
                v2 = val;
                s2 = true;
                rem -= 1;
                if rem == 0 {
                    break;
                }
                pos = next_pos;
            } else if val_start < len && unsafe { *bytes.get_unchecked(val_start) } == b'"' {
                let Some((next_pos, _)) = Self::scan_json_string_cached(bytes, val_start, &mut win)
                else {
                    break;
                };
                pos = next_pos;
            } else {
                let Some(next_pos) = Self::skip_json_value_cached(bytes, val_start, &mut win)
                else {
                    break;
                };
                pos = next_pos;
            }
        }
        (v0, v1, v2)
    }
}
