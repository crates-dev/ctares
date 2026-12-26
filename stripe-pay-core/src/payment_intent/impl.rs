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
    #[inline]
    fn skip_json_ws(bytes: &[u8], mut pos: usize) -> usize {
        let len: usize = bytes.len();
        while pos < len {
            match bytes[pos] {
                b' ' | b'\t' | b'\n' | b'\r' => pos += 1,
                _ => break,
            }
        }
        pos
    }

    /// Scans past a JSON string starting at the opening `"` byte at `pos` using 16-byte SIMD.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - JSON input byte slice.
    /// - `usize` - Index of the opening `"` byte.
    ///
    /// # Returns
    ///
    /// - `Option<(usize, bool)>` - `(index_after_closing_quote, had_escape)` or `None` if unterminated.
    #[inline]
    fn scan_json_string(bytes: &[u8], pos: usize) -> Option<(usize, bool)> {
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let mut i: usize = pos + 1;
        let mut escaped: bool = false;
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

    /// Advances past one arbitrary top-level JSON value starting at `pos`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - JSON input byte slice.
    /// - `usize` - Starting offset of the JSON value.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Byte offset immediately following the value, or `None` if malformed.
    #[inline]
    fn skip_json_value(bytes: &[u8], pos: usize) -> Option<usize> {
        let len: usize = bytes.len();
        if pos >= len {
            return None;
        }
        match bytes[pos] {
            b'"' => Self::scan_json_string(bytes, pos).map(|(next, _): (usize, bool)| next),
            b'{' | b'[' => {
                let mut depth: usize = 1;
                let mut i: usize = pos + 1;
                while i < len && depth > 0 {
                    match bytes[i] {
                        b'"' => {
                            let (next, _): (usize, bool) = Self::scan_json_string(bytes, i)?;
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
            _ => {
                let mut i: usize = pos;
                while i < len {
                    match bytes[i] {
                        b',' | b'}' | b' ' | b'\t' | b'\n' | b'\r' => break,
                        _ => i += 1,
                    }
                }
                Some(i)
            }
        }
    }

    /// Locates the raw byte offset of a top-level field value in a JSON object without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 JSON object bytes.
    /// - `&[u8]` - Target top-level field key bytes.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Byte offset of the matching field value, or `None` if not found.
    #[inline]
    fn find_json_field_value_offset(bytes: &[u8], target_key: &[u8]) -> Option<usize> {
        let len: usize = bytes.len();
        let mut pos: usize = Self::skip_json_ws(bytes, 0);
        if pos >= len || bytes[pos] != b'{' {
            return None;
        }
        pos += 1;
        loop {
            pos = Self::skip_json_ws(bytes, pos);
            if pos >= len || bytes[pos] == b'}' {
                return None;
            }
            if bytes[pos] == b',' {
                pos = Self::skip_json_ws(bytes, pos + 1);
            }
            if pos >= len || bytes[pos] != b'"' {
                return None;
            }
            let key_start: usize = pos + 1;
            let (after_key, key_escaped): (usize, bool) = Self::scan_json_string(bytes, pos)?;
            let key_slice: &[u8] = &bytes[key_start..after_key - 1];
            pos = Self::skip_json_ws(bytes, after_key);
            if pos >= len || bytes[pos] != b':' {
                return None;
            }
            let val_start: usize = Self::skip_json_ws(bytes, pos + 1);
            if !key_escaped && key_slice == target_key {
                return Some(val_start);
            }
            pos = Self::skip_json_value(bytes, val_start)?;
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
        let val_start: usize = Self::find_json_field_value_offset(bytes, key.as_bytes())?;
        if val_start >= bytes.len() || bytes[val_start] != b'"' {
            return None;
        }
        let (after_val, escaped): (usize, bool) = Self::scan_json_string(bytes, val_start)?;
        if escaped {
            return None;
        }
        Some(&json[val_start + 1..after_val - 1])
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
        let mut i: usize = Self::find_json_field_value_offset(bytes, key.as_bytes())?;
        let len: usize = bytes.len();
        if i >= len {
            return None;
        }
        let negative: bool = bytes[i] == ASCII_MINUS_BYTE;
        if negative {
            i += 1;
        }
        let start: usize = i;
        let mut acc: i64 = 0;
        while i < len {
            let d: u8 = bytes[i].wrapping_sub(ASCII_ZERO_BYTE);
            if d > 9 {
                break;
            }
            let digit: i64 = i64::from(d);
            acc = if negative {
                acc.checked_mul(10)?.checked_sub(digit)?
            } else {
                acc.checked_mul(10)?.checked_add(digit)?
            };
            i += 1;
        }
        if i == start {
            return None;
        }
        Some(acc)
    }
}
