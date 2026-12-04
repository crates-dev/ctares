use super::*;

/// Inherent implementation of [`FormField`].
impl FormField {
    /// Build one bracketed parameter.
    ///
    /// # Arguments
    ///
    /// - `String` - the bracketed parameter name.
    /// - `String` - the field's value.
    ///
    /// # Returns
    ///
    /// - `Self` - the field.
    #[inline(always)]
    pub const fn new(key: String, value: String) -> Self {
        Self { key, value }
    }

    /// Percent-encode a form key or value for Stripe's request body.
    ///
    /// Stripe expects `application/x-www-form-urlencoded`, which
    /// encodes a space as `+` and every other reserved character as
    /// `%XX` over uppercase hex digits. Encoding the bracketed key is
    /// what turns `metadata[order_id]` into `metadata%5Border_id%5D`.
    ///
    /// # Arguments
    ///
    /// - `&str` - the raw key or value to escape.
    ///
    /// # Returns
    ///
    /// - `String` - the percent-encoded text.
    #[inline]
    pub fn percent_encode(raw: &str) -> String {
        let bytes: &[u8] = raw.as_bytes();
        let extra: usize = Self::encoded_extra_len(bytes);
        if extra == 0 && !bytes.contains(&SPACE) {
            return String::from(raw);
        }
        let mut out: Vec<u8> = Vec::with_capacity(bytes.len() + extra);
        Self::percent_encode_into(bytes, &mut out);
        unsafe { String::from_utf8_unchecked(out) }
    }

    /// Computes additional bytes beyond `bytes.len()` required by `%XX` escapes.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw input bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Extra bytes needed (`2` per percent-escaped byte).
    #[inline(always)]
    pub(crate) fn encoded_extra_len(bytes: &[u8]) -> usize {
        let mut extra: usize = 0;
        let mut idx: usize = 0;
        let len: usize = bytes.len();
        while idx < len {
            let byte: u8 = bytes[idx];
            if !UNRESERVED_LUT[byte as usize] && byte != SPACE {
                extra += 2;
            }
            idx += 1;
        }
        extra
    }

    /// Appends the percent-encoded representation of `bytes` directly into `out`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw bytes to encode.
    /// - `&mut Vec<u8>` - Destination ASCII byte buffer.
    #[inline(always)]
    pub(crate) fn percent_encode_into(bytes: &[u8], out: &mut Vec<u8>) {
        let len: usize = bytes.len();
        let mut run_start: usize = 0;
        let mut idx: usize = 0;
        while idx < len {
            let byte: u8 = bytes[idx];
            if UNRESERVED_LUT[byte as usize] {
                idx += 1;
                continue;
            }
            if run_start < idx {
                out.extend_from_slice(&bytes[run_start..idx]);
            }
            if byte == SPACE {
                out.push(PLUS_BYTE);
            } else {
                out.extend_from_slice(&[
                    PERCENT_BYTE,
                    HEX_UPPER[(byte >> 4) as usize],
                    HEX_UPPER[(byte & 0x0F) as usize],
                ]);
            }
            idx += 1;
            run_start = idx;
        }
        if run_start < len {
            out.extend_from_slice(&bytes[run_start..len]);
        }
    }

    /// Formats an `i64` in ASCII decimal into a caller-provided stack buffer.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed integer to format.
    /// - `&mut [u8; 20]` - Stack scratch buffer.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Formatted ASCII slice inside `buf`.
    #[inline(always)]
    pub(crate) fn format_i64_stack(value: i64, buf: &mut [u8; 20]) -> &[u8] {
        let negative: bool = value < 0;
        let mut abs: u64 = value.unsigned_abs();
        let mut pos: usize = 20;
        while abs >= 100 {
            let rem: usize = (abs % 100) as usize * 2;
            abs /= 100;
            pos -= 2;
            buf[pos] = DIGIT_PAIRS[rem];
            buf[pos + 1] = DIGIT_PAIRS[rem + 1];
        }
        if abs >= 10 {
            let rem: usize = (abs as usize) * 2;
            pos -= 2;
            buf[pos] = DIGIT_PAIRS[rem];
            buf[pos + 1] = DIGIT_PAIRS[rem + 1];
        } else {
            pos -= 1;
            buf[pos] = ASCII_ZERO_BYTE + abs as u8;
        }
        if negative {
            pos -= 1;
            buf[pos] = ASCII_MINUS_BYTE;
        }
        &buf[pos..]
    }

    /// Formats a `usize` in ASCII decimal into a caller-provided stack buffer.
    ///
    /// # Arguments
    ///
    /// - `usize` - Unsigned integer to format.
    /// - `&mut [u8; 20]` - Stack scratch buffer.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Formatted ASCII slice inside `buf`.
    #[inline(always)]
    pub(crate) fn format_usize_stack(mut value: usize, buf: &mut [u8; 20]) -> &[u8] {
        let mut pos: usize = 20;
        while value >= 100 {
            let rem: usize = (value % 100) * 2;
            value /= 100;
            pos -= 2;
            buf[pos] = DIGIT_PAIRS[rem];
            buf[pos + 1] = DIGIT_PAIRS[rem + 1];
        }
        if value >= 10 {
            let rem: usize = value * 2;
            pos -= 2;
            buf[pos] = DIGIT_PAIRS[rem];
            buf[pos + 1] = DIGIT_PAIRS[rem + 1];
        } else {
            pos -= 1;
            buf[pos] = ASCII_ZERO_BYTE + value as u8;
        }
        &buf[pos..]
    }

    /// Return whether a byte may appear in a form body unescaped.
    ///
    /// This is the RFC 3986 unreserved set plus the five characters
    /// `application/x-www-form-urlencoded` also passes through:
    /// alphanumerics and `-` `_` `.` `~`. Brackets deliberately fall
    /// outside the set, which is what turns `metadata[order_id]` into
    /// `metadata%5Border_id%5D`.
    ///
    /// # Arguments
    ///
    /// - `u8` - the byte to classify.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the byte needs no percent-escaping.
    #[inline(always)]
    pub fn is_unreserved(byte: u8) -> bool {
        UNRESERVED_LUT[byte as usize]
    }

    /// Build the bracketed key Stripe uses for one metadata entry.
    ///
    /// # Arguments
    ///
    /// - `&str` - the bare metadata key such as `order_id`.
    ///
    /// # Returns
    ///
    /// - `String` - the full parameter name `metadata[order_id]`.
    #[inline(always)]
    pub fn metadata_key(key: &str) -> String {
        let mut full: String = String::with_capacity(METADATA_PREFIX.len() + key.len() + 2);
        full.push_str(METADATA_PREFIX);
        full.push(FORM_OPEN_BRACKET);
        full.push_str(key);
        full.push(FORM_CLOSE_BRACKET);
        full
    }

    /// Build the bracketed key Stripe uses for one `expand[]` entry.
    ///
    /// Stripe takes repeated list parameters as `expand[0]`, `expand[1]`,
    /// so a caller expanding two fields must get two distinct keys.
    ///
    /// # Arguments
    ///
    /// - `usize` - the field's position in the expand list.
    ///
    /// # Returns
    ///
    /// - `String` - the full parameter name `expand[0]`.
    #[inline(always)]
    pub fn expand_key(index: usize) -> String {
        let mut digit_buf: [u8; 20] = [0u8; 20];
        let digits: &[u8] = Self::format_usize_stack(index, &mut digit_buf);
        let mut out: Vec<u8> = Vec::with_capacity(EXPAND_PREFIX.len() + digits.len() + 2);
        out.extend_from_slice(EXPAND_PREFIX.as_bytes());
        out.push(FORM_OPEN_BRACKET as u8);
        out.extend_from_slice(digits);
        out.push(FORM_CLOSE_BRACKET as u8);
        unsafe { String::from_utf8_unchecked(out) }
    }
}

/// Inherent implementation of [`FormParams`].
impl FormParams {
    /// Build an empty parameter set.
    ///
    /// # Returns
    ///
    /// - `Self` - a builder with no fields.
    #[inline(always)]
    pub const fn new() -> Self {
        Self { fields: Vec::new() }
    }

    /// Return the fields in insertion order.
    ///
    /// `#[derive(Getter)]` cannot express this accessor: a `clone`
    /// getter hands back an owned `Vec` whose borrow dies at the end
    /// of the statement, and a `deref` getter breaks the matching
    /// `GetterMut` signature. A slice is the only return type that lets
    /// `encode` sort the fields in place.
    ///
    /// # Returns
    ///
    /// - `&[FormField]` - the fields, in insertion order.
    #[inline(always)]
    pub fn get_fields(&self) -> &[FormField] {
        &self.fields
    }

    /// Return a mutable view of the fields.
    ///
    /// Kept crate-private on purpose: the public `set` builder is the
    /// only path that should add a field, because it is what preserves
    /// the one-entry-per-key invariant.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<FormField>` - the fields, for in-place maintenance.
    #[inline(always)]
    fn get_mut_fields(&mut self) -> &mut Vec<FormField> {
        &mut self.fields
    }

    /// Return the number of fields in the builder.
    ///
    /// # Returns
    ///
    /// - `usize` - the field count.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.get_fields().len()
    }

    /// Return whether the builder holds no fields.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when there is nothing to encode.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.get_fields().is_empty()
    }

    /// Add a field, replacing any existing field with the same key.
    ///
    /// # Arguments
    ///
    /// - `String` - the bracketed parameter name.
    /// - `String` - the field's value.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - the builder with the field added or replaced.
    #[inline]
    pub fn set(&mut self, key: String, value: String) -> &mut Self {
        let fields: &mut Vec<FormField> = self.get_mut_fields();
        for field in fields.iter_mut() {
            if *field.get_key() == key {
                field.value = value;
                return self;
            }
        }
        fields.push(FormField::new(key, value));
        self
    }

    /// Add a field and return the builder by value.
    ///
    /// # Arguments
    ///
    /// - `String` - the bracketed parameter name.
    /// - `String` - the field's value.
    ///
    /// # Returns
    ///
    /// - `Self` - the builder with the field added or replaced.
    #[inline(always)]
    pub fn with(mut self, key: String, value: String) -> Self {
        self.set(key, value);
        self
    }

    /// Add a nested metadata entry using Stripe's bracket notation.
    ///
    /// Stripe limits metadata keys to 40 characters and values to 500;
    /// both are checked here so a bad key fails at build time rather
    /// than as an opaque 400 from the API.
    ///
    /// # Arguments
    ///
    /// - `String` - the metadata key.
    /// - `String` - the metadata value.
    ///
    /// # Returns
    ///
    /// - `Result<Self, StripeError>` - the builder, or the reason the
    ///   key or value exceeded Stripe's documented limits.
    #[inline]
    pub fn with_metadata(mut self, key: String, value: String) -> Result<Self, StripeError> {
        if key.is_empty()
            || (key.len() > METADATA_KEY_MAX_CHARS && key.chars().count() > METADATA_KEY_MAX_CHARS)
        {
            return Err(StripeError::Malformed(String::from(
                METADATA_KEY_LIMIT_MESSAGE,
            )));
        }
        if value.len() > METADATA_VALUE_MAX_CHARS
            && value.chars().count() > METADATA_VALUE_MAX_CHARS
        {
            return Err(StripeError::Malformed(String::from(
                METADATA_VALUE_LIMIT_MESSAGE,
            )));
        }
        self.set(FormField::metadata_key(&key), value);
        Ok(self)
    }

    /// Return the body as a percent-encoded `key=value` string.
    ///
    /// Keys are sorted so the same logical request always produces the
    /// same body, which makes request signing and test fixtures
    /// reproducible.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded body.
    pub fn encode(&self) -> String {
        let fields: &[FormField] = self.get_fields();
        let count: usize = fields.len();
        if count == 0 {
            return String::new();
        }
        let mut raw_len: usize = count.saturating_sub(1);
        for field in fields {
            raw_len += field.get_key().len() + 1 + field.get_value().len();
        }
        let mut out: Vec<u8> = Vec::with_capacity(raw_len + 24);
        if count == 1 {
            Self::write_encoded_field(&fields[0], &mut out);
            return unsafe { String::from_utf8_unchecked(out) };
        }
        if count <= STACK_SORT_LIMIT {
            let mut already_sorted: bool = true;
            let mut k: usize = 1;
            while k < count {
                if fields[k - 1].get_key().as_str() > fields[k].get_key().as_str() {
                    already_sorted = false;
                    break;
                }
                k += 1;
            }
            if already_sorted {
                let mut out_idx: usize = 0;
                while out_idx < count {
                    if out_idx > 0 {
                        out.push(FORM_PAIR_BYTE);
                    }
                    Self::write_encoded_field(&fields[out_idx], &mut out);
                    out_idx += 1;
                }
                return unsafe { String::from_utf8_unchecked(out) };
            }
            let mut order: [usize; STACK_SORT_LIMIT] = [0usize; STACK_SORT_LIMIT];
            let mut idx: usize = 0;
            while idx < count {
                order[idx] = idx;
                idx += 1;
            }
            let active: &mut [usize] = &mut order[..count];
            let mut i: usize = 1;
            while i < count {
                let current: usize = active[i];
                let current_key: &str = fields[current].get_key().as_str();
                let mut j: usize = i;
                while j > 0 && fields[active[j - 1]].get_key().as_str() > current_key {
                    active[j] = active[j - 1];
                    j -= 1;
                }
                active[j] = current;
                i += 1;
            }
            let mut out_idx: usize = 0;
            while out_idx < count {
                if out_idx > 0 {
                    out.push(FORM_PAIR_BYTE);
                }
                Self::write_encoded_field(&fields[active[out_idx]], &mut out);
                out_idx += 1;
            }
            return unsafe { String::from_utf8_unchecked(out) };
        }
        let mut sorted: Vec<&FormField> = fields.iter().collect();
        sorted.sort_unstable_by(|left: &&FormField, right: &&FormField| {
            left.get_key().cmp(right.get_key())
        });
        let mut first: bool = true;
        for field in sorted {
            if !first {
                out.push(FORM_PAIR_BYTE);
            }
            first = false;
            Self::write_encoded_field(field, &mut out);
        }
        unsafe { String::from_utf8_unchecked(out) }
    }

    /// Appends one percent-encoded `key=value` pair into `out`.
    ///
    /// # Arguments
    ///
    /// - `&FormField` - Field to encode.
    /// - `&mut Vec<u8>` - Destination ASCII buffer.
    #[inline(always)]
    fn write_encoded_field(field: &FormField, out: &mut Vec<u8>) {
        FormField::percent_encode_into(field.get_key().as_bytes(), out);
        out.push(FORM_KEY_VALUE_BYTE);
        FormField::percent_encode_into(field.get_value().as_bytes(), out);
    }

    /// Build the request body for creating a PaymentIntent.
    ///
    /// Stripe creates a PaymentIntent with a flat form body; the amount
    /// travels as a minor-unit integer and the currency as its ISO 4217
    /// code, exactly as `Money` stores them.
    ///
    /// # Arguments
    ///
    /// - `Money` - the amount to capture.
    /// - `Option<String>` - the customer to charge, or `None` for an
    ///   intent that is not yet attached to a customer.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded request body.
    pub fn encode_create_payment_intent(amount: Money, customer: Option<String>) -> String {
        let mut amt_buf: [u8; 20] = [0u8; 20];
        let amt_bytes: &[u8] = FormField::format_i64_stack(amount.get_amount(), &mut amt_buf);
        let cur_bytes: &[u8] = amount.currency_code().as_bytes();
        let cust_extra: usize = match customer.as_deref() {
            Some(cust) => {
                1 + FORM_CUSTOMER.len()
                    + 1
                    + cust.len()
                    + FormField::encoded_extra_len(cust.as_bytes())
            }
            None => 0,
        };
        let total_len: usize = FORM_AMOUNT.len()
            + 1
            + amt_bytes.len()
            + 1
            + FORM_CURRENCY.len()
            + 1
            + cur_bytes.len()
            + cust_extra;
        let mut out: Vec<u8> = Vec::with_capacity(total_len);
        out.extend_from_slice(FORM_AMOUNT.as_bytes());
        out.push(FORM_KEY_VALUE_BYTE);
        out.extend_from_slice(amt_bytes);
        out.push(FORM_PAIR_BYTE);
        out.extend_from_slice(FORM_CURRENCY.as_bytes());
        out.push(FORM_KEY_VALUE_BYTE);
        out.extend_from_slice(cur_bytes);
        if let Some(customer_id) = customer {
            out.push(FORM_PAIR_BYTE);
            out.extend_from_slice(FORM_CUSTOMER.as_bytes());
            out.push(FORM_KEY_VALUE_BYTE);
            FormField::percent_encode_into(customer_id.as_bytes(), &mut out);
        }
        unsafe { String::from_utf8_unchecked(out) }
    }

    /// Build the request body for refunding part or all of a charge.
    ///
    /// # Arguments
    ///
    /// - `&str` - the charge being refunded.
    /// - `Option<Money>` - the amount to return, or `None` to refund
    ///   the charge's full remaining balance.
    /// - `RefundReason` - why the money is being returned.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded request body.
    pub fn encode_create_refund(
        charge: &str,
        amount: Option<Money>,
        reason: RefundReason,
    ) -> String {
        let mut amt_buf: [u8; 20] = [0u8; 20];
        let amt_slice: Option<&[u8]> = amount.map(|refund_amount: Money| {
            FormField::format_i64_stack(refund_amount.get_amount(), &mut amt_buf)
        });
        let charge_bytes: &[u8] = charge.as_bytes();
        let reason_bytes: &[u8] = reason.as_str().as_bytes();
        let amt_len: usize = match amt_slice {
            Some(bytes) => FORM_AMOUNT.len() + 1 + bytes.len() + 1,
            None => 0,
        };
        let total_len: usize = amt_len
            + FORM_CHARGE.len()
            + 1
            + charge_bytes.len()
            + FormField::encoded_extra_len(charge_bytes)
            + 1
            + FORM_REASON.len()
            + 1
            + reason_bytes.len();
        let mut out: Vec<u8> = Vec::with_capacity(total_len);
        if let Some(bytes) = amt_slice {
            out.extend_from_slice(FORM_AMOUNT.as_bytes());
            out.push(FORM_KEY_VALUE_BYTE);
            out.extend_from_slice(bytes);
            out.push(FORM_PAIR_BYTE);
        }
        out.extend_from_slice(FORM_CHARGE.as_bytes());
        out.push(FORM_KEY_VALUE_BYTE);
        FormField::percent_encode_into(charge_bytes, &mut out);
        out.push(FORM_PAIR_BYTE);
        out.extend_from_slice(FORM_REASON.as_bytes());
        out.push(FORM_KEY_VALUE_BYTE);
        out.extend_from_slice(reason_bytes);
        unsafe { String::from_utf8_unchecked(out) }
    }

    /// Build the request body for confirming a PaymentIntent.
    ///
    /// Confirmation names the payment method and may set the return URL
    /// the browser lands on once 3-D Secure finishes.
    ///
    /// # Arguments
    ///
    /// - `&str` - the PaymentIntent to confirm.
    /// - `&str` - the payment method to charge.
    /// - `Option<&str>` - the browser return URL, or `None` when the
    ///   payment method owes no redirect.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded request body.
    pub fn encode_confirm_payment_intent(
        payment_intent: &str,
        payment_method: &str,
        return_url: Option<&str>,
    ) -> String {
        let pi_bytes: &[u8] = payment_intent.as_bytes();
        let pm_bytes: &[u8] = payment_method.as_bytes();
        let url_len: usize = match return_url {
            Some(url) => {
                1 + FORM_RETURN_URL.len()
                    + 1
                    + url.len()
                    + FormField::encoded_extra_len(url.as_bytes())
            }
            None => 0,
        };
        let total_len: usize = FORM_CONFIRM.len()
            + 1
            + TRUE_LITERAL.len()
            + 1
            + FORM_PAYMENT_INTENT.len()
            + 1
            + pi_bytes.len()
            + FormField::encoded_extra_len(pi_bytes)
            + 1
            + FORM_PAYMENT_METHOD.len()
            + 1
            + pm_bytes.len()
            + FormField::encoded_extra_len(pm_bytes)
            + url_len;
        let mut out: Vec<u8> = Vec::with_capacity(total_len);
        out.extend_from_slice(FORM_CONFIRM.as_bytes());
        out.push(FORM_KEY_VALUE_BYTE);
        out.extend_from_slice(TRUE_LITERAL.as_bytes());
        out.push(FORM_PAIR_BYTE);
        out.extend_from_slice(FORM_PAYMENT_INTENT.as_bytes());
        out.push(FORM_KEY_VALUE_BYTE);
        FormField::percent_encode_into(pi_bytes, &mut out);
        out.push(FORM_PAIR_BYTE);
        out.extend_from_slice(FORM_PAYMENT_METHOD.as_bytes());
        out.push(FORM_KEY_VALUE_BYTE);
        FormField::percent_encode_into(pm_bytes, &mut out);
        if let Some(url) = return_url {
            out.push(FORM_PAIR_BYTE);
            out.extend_from_slice(FORM_RETURN_URL.as_bytes());
            out.push(FORM_KEY_VALUE_BYTE);
            FormField::percent_encode_into(url.as_bytes(), &mut out);
        }
        unsafe { String::from_utf8_unchecked(out) }
    }

    /// Build the request body for creating a Customer.
    ///
    /// Stripe accepts a customer's email and description as flat form
    /// fields; both are optional.
    ///
    /// # Arguments
    ///
    /// - `Option<&str>` - the customer's email, or `None` to omit it.
    /// - `Option<&str>` - an internal description, or `None` to omit it.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded request body.
    pub fn encode_create_customer(email: Option<&str>, description: Option<&str>) -> String {
        if email.is_none() && description.is_none() {
            return String::new();
        }
        let desc_len: usize = match description {
            Some(text) => {
                FORM_DESCRIPTION.len()
                    + 1
                    + text.len()
                    + FormField::encoded_extra_len(text.as_bytes())
            }
            None => 0,
        };
        let email_len: usize = match email {
            Some(addr) => {
                FORM_EMAIL.len() + 1 + addr.len() + FormField::encoded_extra_len(addr.as_bytes())
            }
            None => 0,
        };
        let sep_len: usize = if email.is_some() && description.is_some() {
            1
        } else {
            0
        };
        let mut out: Vec<u8> = Vec::with_capacity(desc_len + sep_len + email_len);
        if let Some(text) = description {
            out.extend_from_slice(FORM_DESCRIPTION.as_bytes());
            out.push(FORM_KEY_VALUE_BYTE);
            FormField::percent_encode_into(text.as_bytes(), &mut out);
        }
        if let Some(address) = email {
            if !out.is_empty() {
                out.push(FORM_PAIR_BYTE);
            }
            out.extend_from_slice(FORM_EMAIL.as_bytes());
            out.push(FORM_KEY_VALUE_BYTE);
            FormField::percent_encode_into(address.as_bytes(), &mut out);
        }
        unsafe { String::from_utf8_unchecked(out) }
    }
}
