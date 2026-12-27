use super::*;

/// Fast non-cryptographic `Hasher` implementation for [`SpanHasher`].
impl Hasher for SpanHasher {
    /// Returns the accumulated 64-bit hash value.
    ///
    /// # Returns
    ///
    /// - `u64` - Finalized hash value.
    #[inline(always)]
    fn finish(&self) -> u64 {
        let Self { state } = self;
        *state
    }

    /// Mixes input byte chunks into the rolling hash state.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input key bytes.
    #[inline(always)]
    fn write(&mut self, bytes: &[u8]) {
        let Self { state } = self;
        let mut h: u64 = *state;
        for chunk in bytes.as_chunks::<8>().0 {
            let word: u64 = u64::from_ne_bytes([
                chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
            ]);
            h = (h.rotate_left(5) ^ word).wrapping_mul(SPAN_HASH_K);
        }
        *state = h;
    }
}

/// Zero-DOM streaming JSON byte cursor for `cargo llvm-cov --json` payloads.
impl<'a> JsonCursor<'a> {
    /// Creates a new JSON cursor positioned at the beginning of `bytes`.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - Raw JSON byte slice.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized cursor.
    #[inline(always)]
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    /// Constructs a canonical JSON syntax error.
    ///
    /// # Returns
    ///
    /// - `CoverageError` - Wrapped parse error.
    #[cold]
    #[inline(never)]
    pub(crate) fn syntax_err() -> CoverageError {
        CoverageError::ReportParseFailed(COV_JSON_ERR_SYNTAX.to_owned())
    }

    /// Returns whether `byte` is a JSON ASCII whitespace character.
    ///
    /// # Arguments
    ///
    /// - `u8` - Candidate byte.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for space, tab, CR, or LF.
    #[inline(always)]
    pub(crate) fn is_ws(byte: u8) -> bool {
        byte == JSON_WS_SPACE || byte == JSON_WS_TAB || byte == JSON_WS_CR || byte == JSON_WS_LF
    }

    /// Returns whether `byte` can appear inside a JSON number token.
    ///
    /// # Arguments
    ///
    /// - `u8` - Candidate byte.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for ASCII digits, signs, decimal point, or exponent markers.
    #[inline(always)]
    fn is_num_byte(byte: u8) -> bool {
        byte.wrapping_sub(JSON_DIGIT_ZERO) < 10
            || byte == JSON_CHAR_MINUS
            || byte == JSON_CHAR_PLUS
            || byte == JSON_CHAR_DOT
            || byte == JSON_CHAR_E_LOWER
            || byte == JSON_CHAR_E_UPPER
    }

    /// Advances past JSON ASCII whitespace characters.
    #[inline(always)]
    pub(crate) fn skip_ws(&mut self) {
        let Self { bytes, pos } = self;
        let len: usize = bytes.len();
        while *pos < len && Self::is_ws(bytes[*pos]) {
            *pos += 1;
        }
    }

    /// Consumes `expected` if it is the current byte, returning `true` when matched.
    ///
    /// # Arguments
    ///
    /// - `u8` - Byte to match at the current cursor offset.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when matched and consumed.
    #[inline(always)]
    pub(crate) fn consume_if(&mut self, expected: u8) -> bool {
        let Self { bytes, pos } = self;
        if *pos < bytes.len() && bytes[*pos] == expected {
            *pos += 1;
            true
        } else {
            false
        }
    }

    /// Skips whitespace and requires the next byte to equal `expected`.
    ///
    /// # Arguments
    ///
    /// - `u8` - Required delimiter byte.
    ///
    /// # Returns
    ///
    /// - `Result<(), CoverageError>` - `Ok(())` when matched, or `ReportParseFailed`.
    #[inline(always)]
    pub(crate) fn expect_byte(&mut self, expected: u8) -> Result<(), CoverageError> {
        self.skip_ws();
        if self.consume_if(expected) {
            Ok(())
        } else {
            Err(Self::syntax_err())
        }
    }

    /// Advances past a quoted JSON string literal, returning `(start_quote, end_quote, has_escape)`.
    ///
    /// # Returns
    ///
    /// - `Result<(usize, usize, bool), CoverageError>` - Quote byte bounds and escape flag.
    #[inline(always)]
    fn scan_string_bounds(&mut self) -> Result<(usize, usize, bool), CoverageError> {
        self.expect_byte(JSON_QUOTE)?;
        let Self { bytes, pos } = self;
        let start_quote: usize = *pos - 1;
        let len: usize = bytes.len();
        let mut escaped: bool = false;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let (v_quote, v_bs): (uint8x16_t, uint8x16_t) =
            unsafe { (vdupq_n_u8(JSON_QUOTE), vdupq_n_u8(JSON_BACKSLASH)) };
        #[cfg(target_arch = "x86_64")]
        let (v_quote, v_bs): (__m128i, __m128i) = unsafe {
            (
                _mm_set1_epi8(JSON_QUOTE as i8),
                _mm_set1_epi8(JSON_BACKSLASH as i8),
            )
        };
        while *pos < len {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            while *pos + 16 <= len {
                let chunk: uint8x16_t = unsafe { vld1q_u8(bytes.as_ptr().add(*pos)) };
                let hit: uint8x16_t =
                    unsafe { vorrq_u8(vceqq_u8(chunk, v_quote), vceqq_u8(chunk, v_bs)) };
                let mask: u64 = unsafe {
                    vget_lane_u64(
                        vreinterpret_u64_u8(vshrn_n_u16(vreinterpretq_u16_u8(hit), 4)),
                        0,
                    )
                };
                if mask == 0 {
                    *pos += 16;
                } else {
                    *pos += (mask.trailing_zeros() >> 2) as usize;
                    break;
                }
            }
            #[cfg(target_arch = "x86_64")]
            while *pos + 16 <= len {
                let chunk: __m128i =
                    unsafe { _mm_loadu_si128(bytes.as_ptr().add(*pos).cast::<__m128i>()) };
                let hit: __m128i = unsafe {
                    _mm_or_si128(_mm_cmpeq_epi8(chunk, v_quote), _mm_cmpeq_epi8(chunk, v_bs))
                };
                let mask: i32 = unsafe { _mm_movemask_epi8(hit) };
                if mask == 0 {
                    *pos += 16;
                } else {
                    *pos += mask.trailing_zeros() as usize;
                    break;
                }
            }
            let b: u8 = bytes[*pos];
            if b == JSON_QUOTE {
                let end_quote: usize = *pos;
                *pos += 1;
                return Ok((start_quote, end_quote, escaped));
            }
            if b == JSON_BACKSLASH {
                escaped = true;
                *pos += 2;
            } else {
                *pos += 1;
            }
        }
        Err(Self::syntax_err())
    }

    /// Parses a JSON string, borrowing directly when unescaped and unescaping via `serde_json` otherwise.
    ///
    /// # Returns
    ///
    /// - `Result<Cow<'a, str>, CoverageError>` - Decoded string slice or owned unescaped string.
    #[inline(always)]
    pub(crate) fn parse_string(&mut self) -> Result<Cow<'a, str>, CoverageError> {
        let (start_quote, end_quote, escaped): (usize, usize, bool) = self.scan_string_bounds()?;
        let Self { bytes, .. } = self;
        if !escaped {
            let s: &'a str =
                from_utf8(&bytes[start_quote + 1..end_quote]).map_err(|_| Self::syntax_err())?;
            return Ok(Cow::Borrowed(s));
        }
        let owned: String =
            serde_json::from_slice(&bytes[start_quote..=end_quote]).map_err(map_serde_err)?;
        Ok(Cow::Owned(owned))
    }

    /// Returns the byte at the current cursor offset without advancing, or `None` at EOF.
    ///
    /// # Returns
    ///
    /// - `Option<u8>` - Current byte if within bounds.
    #[inline(always)]
    fn peek(&self) -> Option<u8> {
        let Self { bytes, pos } = self;
        bytes.get(*pos).copied()
    }

    /// Parses an unsigned base-10 integer directly from ASCII bytes.
    ///
    /// # Returns
    ///
    /// - `Result<u64, CoverageError>` - Parsed integer or `ReportParseFailed`.
    #[inline(always)]
    pub(crate) fn parse_u64(&mut self) -> Result<u64, CoverageError> {
        self.skip_ws();
        let first_digit: u8 = self
            .peek()
            .ok_or_else(Self::syntax_err)?
            .wrapping_sub(JSON_DIGIT_ZERO);
        if first_digit >= 10 {
            return Err(Self::syntax_err());
        }
        let Self { bytes, pos } = self;
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let mut val: u64 = u64::from(first_digit);
        let mut i: usize = *pos + 1;
        let fast_end: usize = len.min(*pos + 18);
        while i < fast_end {
            let d: u8 = unsafe { *ptr.add(i) }.wrapping_sub(JSON_DIGIT_ZERO);
            if d >= 10 {
                *pos = i;
                return Ok(val);
            }
            val = val * 10 + u64::from(d);
            i += 1;
        }
        loop {
            let d: u8 = bytes[i].wrapping_sub(JSON_DIGIT_ZERO);
            if d >= 10 {
                break;
            }
            val = val
                .checked_mul(10)
                .and_then(|v: u64| v.checked_add(u64::from(d)))
                .ok_or_else(Self::syntax_err)?;
            i += 1;
        }
        *pos = i;
        Ok(val)
    }

    /// Consumes `expected` at `*pos` without skipping whitespace.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw JSON byte slice.
    /// - `&mut usize` - Cursor offset advanced on match.
    /// - `u8` - Required byte.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when matched and consumed.
    #[inline(always)]
    fn consume_compact_byte(bytes: &[u8], pos: &mut usize, expected: u8) -> bool {
        if bytes.get(*pos) == Some(&expected) {
            *pos += 1;
            true
        } else {
            false
        }
    }

    /// Parses an unsigned integer (`<= 18` digits) directly at `*pos` without skipping whitespace.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw JSON byte slice.
    /// - `&mut usize` - Cursor offset advanced past the parsed digits.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Parsed integer when `1..=18` ASCII digits are present, else `None`.
    #[inline(always)]
    fn parse_u64_compact(bytes: &[u8], pos: &mut usize) -> Option<u64> {
        let len: usize = bytes.len();
        let start: usize = *pos;
        let d0: u8 = bytes.get(start)?.wrapping_sub(JSON_DIGIT_ZERO);
        if d0 >= 10 {
            return None;
        }
        let ptr: *const u8 = bytes.as_ptr();
        let mut val: u64 = u64::from(d0);
        let mut i: usize = start + 1;
        let fast_end: usize = len.min(start + 18);
        while i < fast_end {
            let d: u8 = unsafe { *ptr.add(i) }.wrapping_sub(JSON_DIGIT_ZERO);
            if d >= 10 {
                *pos = i;
                return Some(val);
            }
            val = val * 10 + u64::from(d);
            i += 1;
        }
        if bytes
            .get(i)
            .is_some_and(|b: &u8| b.wrapping_sub(JSON_DIGIT_ZERO) < 10)
        {
            return None;
        }
        *pos = i;
        Some(val)
    }

    /// Parses a compact JSON boolean or `0`/`1` flag directly at `*pos` without skipping whitespace.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw JSON byte slice.
    /// - `&mut usize` - Cursor offset advanced past the flag token.
    ///
    /// # Returns
    ///
    /// - `Option<bool>` - Decoded flag value on compact hit, else `None`.
    #[inline(always)]
    fn parse_flag_compact(bytes: &[u8], pos: &mut usize) -> Option<bool> {
        let i: usize = *pos;
        match *bytes.get(i)? {
            JSON_CHAR_T => {
                if bytes[i..].starts_with(JSON_LIT_TRUE) {
                    *pos = i + JSON_LIT_TRUE.len();
                    Some(true)
                } else {
                    None
                }
            }
            JSON_CHAR_F => {
                if bytes[i..].starts_with(JSON_LIT_FALSE) {
                    *pos = i + JSON_LIT_FALSE.len();
                    Some(false)
                } else {
                    None
                }
            }
            _ => Self::parse_u64_compact(bytes, pos).map(|v: u64| v != 0),
        }
    }

    /// Consumes trailing comma-separated unsigned integers until `]` on the compact fast path.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw JSON byte slice.
    /// - `&mut usize` - Cursor offset positioned at `,` or `]`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when closing `]` was consumed cleanly without whitespace or non-integers.
    #[inline(always)]
    fn finish_compact_u64_tail(bytes: &[u8], pos: &mut usize) -> bool {
        loop {
            match bytes.get(*pos).copied() {
                Some(JSON_RBRACKET) => {
                    *pos += 1;
                    return true;
                }
                Some(JSON_COMMA) => {
                    *pos += 1;
                    if Self::parse_u64_compact(bytes, pos).is_none() {
                        return false;
                    }
                }
                _ => return false,
            }
        }
    }

    /// Parses a boolean or unsigned-integer LLVM segment flag.
    ///
    /// # Returns
    ///
    /// - `Result<bool, CoverageError>` - Decoded flag value or `ReportParseFailed`.
    #[inline(always)]
    pub(crate) fn parse_flag(&mut self) -> Result<bool, CoverageError> {
        self.skip_ws();
        let b: u8 = self.peek().ok_or_else(Self::syntax_err)?;
        let Self { bytes, pos } = self;
        match b {
            JSON_CHAR_T => {
                if bytes[*pos..].starts_with(JSON_LIT_TRUE) {
                    *pos += JSON_LIT_TRUE.len();
                    Ok(true)
                } else {
                    Err(Self::syntax_err())
                }
            }
            JSON_CHAR_F => {
                if bytes[*pos..].starts_with(JSON_LIT_FALSE) {
                    *pos += JSON_LIT_FALSE.len();
                    Ok(false)
                } else {
                    Err(Self::syntax_err())
                }
            }
            JSON_DIGIT_ZERO..=JSON_DIGIT_NINE => Ok(self.parse_u64()? != 0),
            _ => Err(Self::syntax_err()),
        }
    }

    /// Captures a balanced `{...}` or `[...]` byte span in one linear scan, respecting strings and escapes.
    ///
    /// # Arguments
    ///
    /// - `u8` - Opening delimiter (`b'{'` or `b'['`).
    /// - `u8` - Matching closing delimiter (`b'}'` or `b']'`).
    ///
    /// # Returns
    ///
    /// - `Result<&'a [u8], CoverageError>` - Raw balanced JSON slice including outer delimiters.
    #[inline]
    pub(crate) fn capture_bracket_span(
        &mut self,
        open: u8,
        close: u8,
    ) -> Result<&'a [u8], CoverageError> {
        self.expect_byte(open)?;
        let Self { bytes, pos } = self;
        let start: usize = *pos - 1;
        let len: usize = bytes.len();
        let mut depth: usize = 1;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let (v_open, v_close, v_quote, v_bs): (
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
        ) = unsafe {
            (
                vdupq_n_u8(open),
                vdupq_n_u8(close),
                vdupq_n_u8(JSON_QUOTE),
                vdupq_n_u8(JSON_BACKSLASH),
            )
        };
        #[cfg(target_arch = "x86_64")]
        let (v_open, v_close, v_quote, v_bs): (__m128i, __m128i, __m128i, __m128i) = unsafe {
            (
                _mm_set1_epi8(open as i8),
                _mm_set1_epi8(close as i8),
                _mm_set1_epi8(JSON_QUOTE as i8),
                _mm_set1_epi8(JSON_BACKSLASH as i8),
            )
        };
        while *pos < len {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            while *pos + 16 <= len {
                let chunk: uint8x16_t = unsafe { vld1q_u8(bytes.as_ptr().add(*pos)) };
                let hit: uint8x16_t = unsafe {
                    vorrq_u8(
                        vorrq_u8(vceqq_u8(chunk, v_open), vceqq_u8(chunk, v_close)),
                        vceqq_u8(chunk, v_quote),
                    )
                };
                let mask: u64 = unsafe {
                    vget_lane_u64(
                        vreinterpret_u64_u8(vshrn_n_u16(vreinterpretq_u16_u8(hit), 4)),
                        0,
                    )
                };
                if mask == 0 {
                    *pos += 16;
                } else {
                    *pos += (mask.trailing_zeros() >> 2) as usize;
                    break;
                }
            }
            #[cfg(target_arch = "x86_64")]
            while *pos + 16 <= len {
                let chunk: __m128i =
                    unsafe { _mm_loadu_si128(bytes.as_ptr().add(*pos).cast::<__m128i>()) };
                let hit: __m128i = unsafe {
                    _mm_or_si128(
                        _mm_or_si128(
                            _mm_cmpeq_epi8(chunk, v_open),
                            _mm_cmpeq_epi8(chunk, v_close),
                        ),
                        _mm_cmpeq_epi8(chunk, v_quote),
                    )
                };
                let mask: i32 = unsafe { _mm_movemask_epi8(hit) };
                if mask == 0 {
                    *pos += 16;
                } else {
                    *pos += mask.trailing_zeros() as usize;
                    break;
                }
            }
            let b: u8 = bytes[*pos];
            if b == JSON_QUOTE {
                *pos += 1;
                while *pos < len {
                    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                    while *pos + 16 <= len {
                        let chunk: uint8x16_t = unsafe { vld1q_u8(bytes.as_ptr().add(*pos)) };
                        let hit: uint8x16_t =
                            unsafe { vorrq_u8(vceqq_u8(chunk, v_quote), vceqq_u8(chunk, v_bs)) };
                        let mask: u64 = unsafe {
                            vget_lane_u64(
                                vreinterpret_u64_u8(vshrn_n_u16(vreinterpretq_u16_u8(hit), 4)),
                                0,
                            )
                        };
                        if mask == 0 {
                            *pos += 16;
                        } else {
                            *pos += (mask.trailing_zeros() >> 2) as usize;
                            break;
                        }
                    }
                    #[cfg(target_arch = "x86_64")]
                    while *pos + 16 <= len {
                        let chunk: __m128i =
                            unsafe { _mm_loadu_si128(bytes.as_ptr().add(*pos).cast::<__m128i>()) };
                        let hit: __m128i = unsafe {
                            _mm_or_si128(
                                _mm_cmpeq_epi8(chunk, v_quote),
                                _mm_cmpeq_epi8(chunk, v_bs),
                            )
                        };
                        let mask: i32 = unsafe { _mm_movemask_epi8(hit) };
                        if mask == 0 {
                            *pos += 16;
                        } else {
                            *pos += mask.trailing_zeros() as usize;
                            break;
                        }
                    }
                    let sb: u8 = bytes[*pos];
                    if sb == JSON_QUOTE {
                        *pos += 1;
                        break;
                    }
                    if sb == JSON_BACKSLASH {
                        *pos += 2;
                    } else {
                        *pos += 1;
                    }
                }
                continue;
            }
            *pos += 1;
            if b == open {
                depth += 1;
            } else if b == close {
                depth -= 1;
                if depth == 0 {
                    return Ok(&bytes[start..*pos]);
                }
            }
        }
        Err(Self::syntax_err())
    }

    /// Collects every `{...}` object byte slice from a JSON array into `out`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<&'a [u8]>` - Destination list of raw JSON object slices.
    ///
    /// # Returns
    ///
    /// - `Result<(), CoverageError>` - `Ok(())` on valid object array, or `ReportParseFailed`.
    pub(crate) fn collect_object_array(
        &mut self,
        out: &mut Vec<&'a [u8]>,
    ) -> Result<(), CoverageError> {
        self.expect_byte(JSON_LBRACKET)?;
        let mut first: bool = true;
        loop {
            self.skip_ws();
            if self.consume_if(JSON_RBRACKET) {
                return Ok(());
            }
            if !first {
                self.expect_byte(JSON_COMMA)?;
            }
            first = false;
            out.push(self.capture_bracket_span(JSON_LBRACE, JSON_RBRACE)?);
        }
    }

    /// Skips any single JSON value without heap allocation.
    ///
    /// # Returns
    ///
    /// - `Result<(), CoverageError>` - `Ok(())` on valid JSON value, or `ReportParseFailed`.
    pub(crate) fn skip_value(&mut self) -> Result<(), CoverageError> {
        self.skip_ws();
        let Self { bytes, pos } = self;
        if *pos >= bytes.len() {
            return Err(Self::syntax_err());
        }
        match bytes[*pos] {
            JSON_LBRACE => {
                let _: &[u8] = self.capture_bracket_span(JSON_LBRACE, JSON_RBRACE)?;
                Ok(())
            }
            JSON_LBRACKET => {
                let _: &[u8] = self.capture_bracket_span(JSON_LBRACKET, JSON_RBRACKET)?;
                Ok(())
            }
            JSON_QUOTE => {
                let _: (usize, usize, bool) = self.scan_string_bounds()?;
                Ok(())
            }
            JSON_CHAR_T if bytes[*pos..].starts_with(JSON_LIT_TRUE) => {
                *pos += JSON_LIT_TRUE.len();
                Ok(())
            }
            JSON_CHAR_F if bytes[*pos..].starts_with(JSON_LIT_FALSE) => {
                *pos += JSON_LIT_FALSE.len();
                Ok(())
            }
            JSON_CHAR_N if bytes[*pos..].starts_with(JSON_LIT_NULL) => {
                *pos += JSON_LIT_NULL.len();
                Ok(())
            }
            JSON_CHAR_MINUS | JSON_DIGIT_ZERO..=JSON_DIGIT_NINE => {
                while *pos < bytes.len() && Self::is_num_byte(bytes[*pos]) {
                    *pos += 1;
                }
                Ok(())
            }
            _ => Err(Self::syntax_err()),
        }
    }

    /// Skips remaining trailing elements in a JSON array until the closing `]`.
    ///
    /// # Returns
    ///
    /// - `Result<(), CoverageError>` - `Ok(())` once `]` is consumed, or `ReportParseFailed`.
    #[inline]
    fn finish_array_tail(&mut self) -> Result<(), CoverageError> {
        loop {
            self.skip_ws();
            if self.consume_if(JSON_RBRACKET) {
                return Ok(());
            }
            self.expect_byte(JSON_COMMA)?;
            self.skip_value()?;
        }
    }

    /// Decodes one `files[].segments` element (string placeholder or 6-element tuple).
    ///
    /// # Returns
    ///
    /// - `Result<LlvmSegmentRow, CoverageError>` - Decoded compact segment row.
    #[inline]
    pub(crate) fn parse_segment_row(&mut self) -> Result<LlvmSegmentRow, CoverageError> {
        {
            let Self { bytes, pos } = self;
            let mut cur: usize = *pos;
            if Self::consume_compact_byte(bytes, &mut cur, JSON_LBRACKET)
                && let Some(line) = Self::parse_u64_compact(bytes, &mut cur)
                && Self::consume_compact_byte(bytes, &mut cur, JSON_COMMA)
                && let Some(col) = Self::parse_u64_compact(bytes, &mut cur)
                && Self::consume_compact_byte(bytes, &mut cur, JSON_COMMA)
                && let Some(count) = Self::parse_u64_compact(bytes, &mut cur)
                && Self::consume_compact_byte(bytes, &mut cur, JSON_COMMA)
                && let Some(has_count) = Self::parse_flag_compact(bytes, &mut cur)
                && Self::consume_compact_byte(bytes, &mut cur, JSON_COMMA)
                && let Some(is_entry) = Self::parse_flag_compact(bytes, &mut cur)
                && Self::consume_compact_byte(bytes, &mut cur, JSON_COMMA)
                && let Some(is_gap) = Self::parse_flag_compact(bytes, &mut cur)
                && Self::consume_compact_byte(bytes, &mut cur, JSON_RBRACKET)
            {
                *pos = cur;
                return Ok(LlvmSegmentRow {
                    line: line as usize,
                    col: col as usize,
                    count: count as usize,
                    has_count,
                    is_entry,
                    is_gap,
                    tuple_len: 6,
                });
            }
        }
        self.skip_ws();
        if self.peek() == Some(JSON_QUOTE) {
            let _: (usize, usize, bool) = self.scan_string_bounds()?;
            return Ok(LlvmSegmentRow::default());
        }
        self.expect_byte(JSON_LBRACKET)?;
        let mut row: LlvmSegmentRow = LlvmSegmentRow::default();
        self.skip_ws();
        if self.consume_if(JSON_RBRACKET) {
            return Ok(row);
        }
        row.line = self.parse_u64()? as usize;
        row.tuple_len = 1;
        self.skip_ws();
        if self.consume_if(JSON_RBRACKET) {
            return Ok(row);
        }
        self.expect_byte(JSON_COMMA)?;
        row.col = self.parse_u64()? as usize;
        row.tuple_len = 2;
        self.skip_ws();
        if self.consume_if(JSON_RBRACKET) {
            return Ok(row);
        }
        self.expect_byte(JSON_COMMA)?;
        row.count = self.parse_u64()? as usize;
        row.tuple_len = 3;
        self.skip_ws();
        if self.consume_if(JSON_RBRACKET) {
            return Ok(row);
        }
        self.expect_byte(JSON_COMMA)?;
        row.has_count = self.parse_flag()?;
        row.tuple_len = 4;
        self.skip_ws();
        if self.consume_if(JSON_RBRACKET) {
            return Ok(row);
        }
        self.expect_byte(JSON_COMMA)?;
        row.is_entry = self.parse_flag()?;
        row.tuple_len = 5;
        self.skip_ws();
        if self.consume_if(JSON_RBRACKET) {
            return Ok(row);
        }
        self.expect_byte(JSON_COMMA)?;
        row.is_gap = self.parse_flag()?;
        row.tuple_len = 6;
        self.finish_array_tail()?;
        Ok(row)
    }

    /// Decodes one `files[].branches` element (string placeholder or `>= 6`-element tuple).
    ///
    /// # Returns
    ///
    /// - `Result<Option<(CoverageSpanKey, usize, usize)>, CoverageError>` - Parsed branch span and `(true, false)` counts.
    #[inline]
    pub(crate) fn parse_branch_row(
        &mut self,
    ) -> Result<Option<(CoverageSpanKey, usize, usize)>, CoverageError> {
        {
            let Self { bytes, pos } = self;
            let mut cur: usize = *pos;
            if Self::consume_compact_byte(bytes, &mut cur, JSON_LBRACKET) {
                let mut vals: [usize; 6] = [0usize; 6];
                let mut idx: usize = 0;
                let mut ok: bool = true;
                while idx < 6 {
                    if idx > 0 && !Self::consume_compact_byte(bytes, &mut cur, JSON_COMMA) {
                        ok = false;
                        break;
                    }
                    let Some(v) = Self::parse_u64_compact(bytes, &mut cur) else {
                        ok = false;
                        break;
                    };
                    vals[idx] = v as usize;
                    idx += 1;
                }
                if ok && Self::finish_compact_u64_tail(bytes, &mut cur) {
                    *pos = cur;
                    return Ok(Some((
                        (vals[0], vals[1], vals[2], vals[3]),
                        vals[4],
                        vals[5],
                    )));
                }
            }
        }
        self.skip_ws();
        if self.peek() == Some(JSON_QUOTE) {
            let _: (usize, usize, bool) = self.scan_string_bounds()?;
            return Ok(None);
        }
        self.expect_byte(JSON_LBRACKET)?;
        let mut vals: [usize; 6] = [0usize; 6];
        let mut idx: usize = 0;
        while idx < 6 {
            self.skip_ws();
            if self.consume_if(JSON_RBRACKET) {
                return Ok(None);
            }
            if idx > 0 {
                self.expect_byte(JSON_COMMA)?;
            }
            vals[idx] = self.parse_u64()? as usize;
            idx += 1;
        }
        self.finish_array_tail()?;
        Ok(Some((
            (vals[0], vals[1], vals[2], vals[3]),
            vals[4],
            vals[5],
        )))
    }

    /// Decodes one `functions[].regions` element (string placeholder or `>= 8`-element tuple).
    ///
    /// # Returns
    ///
    /// - `Result<Option<(CoverageSpanKey, usize, usize, u64)>, CoverageError>` - Parsed `(coords, count, file_id, kind)`.
    #[inline]
    pub(crate) fn parse_region_row(
        &mut self,
    ) -> Result<Option<(CoverageSpanKey, usize, usize, u64)>, CoverageError> {
        {
            let Self { bytes, pos } = self;
            let mut cur: usize = *pos;
            if Self::consume_compact_byte(bytes, &mut cur, JSON_LBRACKET) {
                let mut vals: [u64; 8] = [0u64; 8];
                let mut idx: usize = 0;
                let mut ok: bool = true;
                while idx < 8 {
                    if idx > 0 && !Self::consume_compact_byte(bytes, &mut cur, JSON_COMMA) {
                        ok = false;
                        break;
                    }
                    let Some(v) = Self::parse_u64_compact(bytes, &mut cur) else {
                        ok = false;
                        break;
                    };
                    vals[idx] = v;
                    idx += 1;
                }
                if ok && Self::finish_compact_u64_tail(bytes, &mut cur) {
                    *pos = cur;
                    return Ok(Some((
                        (
                            vals[0] as usize,
                            vals[1] as usize,
                            vals[2] as usize,
                            vals[3] as usize,
                        ),
                        vals[4] as usize,
                        vals[5] as usize,
                        vals[7],
                    )));
                }
            }
        }
        self.skip_ws();
        if self.peek() == Some(JSON_QUOTE) {
            let _: (usize, usize, bool) = self.scan_string_bounds()?;
            return Ok(None);
        }
        self.expect_byte(JSON_LBRACKET)?;
        let mut vals: [u64; 8] = [0u64; 8];
        let mut idx: usize = 0;
        while idx < 8 {
            self.skip_ws();
            if self.consume_if(JSON_RBRACKET) {
                return Ok(None);
            }
            if idx > 0 {
                self.expect_byte(JSON_COMMA)?;
            }
            vals[idx] = self.parse_u64()?;
            idx += 1;
        }
        self.finish_array_tail()?;
        Ok(Some((
            (
                vals[0] as usize,
                vals[1] as usize,
                vals[2] as usize,
                vals[3] as usize,
            ),
            vals[4] as usize,
            vals[5] as usize,
            vals[7],
        )))
    }
}

/// Default ungated coverage options leaving every threshold unset until explicitly configured.
impl Default for CoverageOptions {
    /// Constructs default coverage options with every threshold set to `None` (no gating).
    ///
    /// # Returns
    ///
    /// - `Self` - Default ungated coverage configuration.
    fn default() -> Self {
        Self {
            manifest_path: CARGO_TOML.to_owned(),
            line_threshold: None,
            branch_threshold: None,
            region_threshold: None,
            function_threshold: None,
            instantiation_threshold: None,
            inc_line_threshold: None,
            inc_branch_threshold: None,
            inc_region_threshold: None,
            inc_function_threshold: None,
            base_ref: DEFAULT_COVERAGE_BASE_REF.to_owned(),
            toolchain: None,
            target_dir: None,
            packages: Vec::new(),
            excludes: Vec::new(),
            all_features: true,
            keep_profraw: false,
            branch: false,
            show_missed: None,
            json_out: None,
            raw_json_out: None,
            input_json: None,
            cargo_args: Vec::new(),
            test_args: Vec::new(),
            cargo_bin: CARGO.to_owned(),
            git_bin: COV_GIT_BIN.to_owned(),
        }
    }
}

/// Human-readable formatting for [`CoverageError`].
impl Display for CoverageError {
    /// Formats the coverage error message.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `Result<(), Error>` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), Error> {
        match self {
            Self::Io(err) => write!(f, "coverage I/O error: {err}"),
            Self::MissingCoverageTool(msg) => {
                write!(
                    f,
                    "missing cargo-llvm-cov (install with `cargo install cargo-llvm-cov`): {msg}"
                )
            }
            Self::CargoCoverageFailed(msg) => {
                write!(f, "cargo llvm-cov failed during coverage: {msg}")
            }
            Self::GitDiffFailed(msg) => {
                write!(
                    f,
                    "git diff failed while computing incremental coverage: {msg}"
                )
            }
            Self::ReportParseFailed(msg) => write!(f, "failed to parse coverage report: {msg}"),
            Self::ThresholdNotMet(rep) => write!(
                f,
                "coverage gate failed: {}",
                rep.get_failed_gates().join("; "),
            ),
        }
    }
}

/// Standard [`error::Error`] implementation for [`CoverageError`].
impl error::Error for CoverageError {}

/// Converts `io::Error` into [`CoverageError`].
impl From<io::Error> for CoverageError {
    /// Wraps an `io::Error` into `CoverageError::Io`.
    ///
    /// # Arguments
    ///
    /// - `io::Error` - Source I/O error.
    ///
    /// # Returns
    ///
    /// - `Self` - Wrapped coverage error.
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// Chunked `BufReader`-backed streaming JSON reader methods for [`ChunkedJsonReader`].
impl<R> ChunkedJsonReader<R>
where
    R: Read,
{
    /// Wraps `reader` in a `64 KiB` buffered streaming JSON reader.
    ///
    /// # Arguments
    ///
    /// - `R` - Underlying byte stream.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized chunked JSON reader.
    #[inline]
    pub(crate) fn new(reader: R) -> Self {
        Self {
            reader: BufReader::with_capacity(COV_STREAM_BUF_BYTES, reader),
        }
    }

    /// Peeks the next unread byte from the underlying chunk buffer without consuming it.
    ///
    /// # Returns
    ///
    /// - `Result<Option<u8>, CoverageError>` - Next byte or `None` at EOF.
    #[inline(always)]
    pub(crate) fn peek_byte(&mut self) -> Result<Option<u8>, CoverageError> {
        let Self { reader } = self;
        let buf: &[u8] = reader.fill_buf()?;
        Ok(buf.first().copied())
    }

    /// Skips JSON ASCII whitespace across chunk boundaries.
    ///
    /// # Returns
    ///
    /// - `Result<(), CoverageError>` - `Ok(())` on success or I/O error.
    #[inline]
    pub(crate) fn skip_ws(&mut self) -> Result<(), CoverageError> {
        let Self { reader } = self;
        loop {
            let buf: &[u8] = reader.fill_buf()?;
            if buf.is_empty() {
                return Ok(());
            }
            let mut n: usize = 0;
            while n < buf.len() && JsonCursor::is_ws(buf[n]) {
                n += 1;
            }
            let done: bool = n < buf.len();
            reader.consume(n);
            if done {
                return Ok(());
            }
        }
    }

    /// Consumes `expected` if it is the next unread byte.
    ///
    /// # Arguments
    ///
    /// - `u8` - Byte to match.
    ///
    /// # Returns
    ///
    /// - `Result<bool, CoverageError>` - `true` when matched and consumed.
    #[inline(always)]
    pub(crate) fn consume_if(&mut self, expected: u8) -> Result<bool, CoverageError> {
        if self.peek_byte()? == Some(expected) {
            let Self { reader } = self;
            reader.consume(1);
            return Ok(true);
        }
        Ok(false)
    }

    /// Skips whitespace and requires the next byte to equal `expected`.
    ///
    /// # Arguments
    ///
    /// - `u8` - Required delimiter byte.
    ///
    /// # Returns
    ///
    /// - `Result<(), CoverageError>` - `Ok(())` when matched, or `ReportParseFailed`.
    #[inline(always)]
    pub(crate) fn expect_byte(&mut self, expected: u8) -> Result<(), CoverageError> {
        self.skip_ws()?;
        if self.consume_if(expected)? {
            Ok(())
        } else {
            Err(JsonCursor::syntax_err())
        }
    }

    /// Streams one quoted JSON string literal (including quotes) into `out` across chunk boundaries.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Reusable destination buffer overwritten with the raw JSON string bytes.
    ///
    /// # Returns
    ///
    /// - `Result<(), CoverageError>` - `Ok(())` on balanced string literal, or `ReportParseFailed`.
    pub(crate) fn read_string_into(&mut self, out: &mut Vec<u8>) -> Result<(), CoverageError> {
        self.expect_byte(JSON_QUOTE)?;
        out.clear();
        out.push(JSON_QUOTE);
        let Self { reader } = self;
        let mut escaped: bool = false;
        loop {
            let buf: &[u8] = reader.fill_buf()?;
            if buf.is_empty() {
                return Err(JsonCursor::syntax_err());
            }
            let mut i: usize = 0;
            let mut finished: bool = false;
            while i < buf.len() {
                let b: u8 = buf[i];
                i += 1;
                if escaped {
                    escaped = false;
                } else if b == JSON_BACKSLASH {
                    escaped = true;
                } else if b == JSON_QUOTE {
                    finished = true;
                    break;
                }
            }
            out.extend_from_slice(&buf[..i]);
            reader.consume(i);
            if finished {
                return Ok(());
            }
        }
    }

    /// Streams and decodes one JSON string literal into an owned `String` reusing `buf`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Reusable raw string scratch buffer.
    ///
    /// # Returns
    ///
    /// - `Result<String, CoverageError>` - Decoded UTF-8 string or syntax error.
    pub(crate) fn parse_string(&mut self, buf: &mut Vec<u8>) -> Result<String, CoverageError> {
        self.read_string_into(buf)?;
        let mut cur: JsonCursor<'_> = JsonCursor::new(buf);
        let decoded: Cow<'_, str> = cur.parse_string()?;
        Ok(decoded.into_owned())
    }

    /// Streams one balanced `{...}` or `[...]` JSON payload into `out` across chunk boundaries.
    ///
    /// # Arguments
    ///
    /// - `u8` - Opening delimiter (`b'{'` or `b'['`).
    /// - `u8` - Matching closing delimiter (`b'}'` or `b']'`).
    /// - `&mut Vec<u8>` - Reusable destination buffer overwritten with the raw JSON object/array bytes.
    ///
    /// # Returns
    ///
    /// - `Result<(), CoverageError>` - `Ok(())` once balanced delimiters close, or `ReportParseFailed`.
    pub(crate) fn read_balanced_into(
        &mut self,
        open: u8,
        close: u8,
        out: &mut Vec<u8>,
    ) -> Result<(), CoverageError> {
        self.expect_byte(open)?;
        out.clear();
        out.push(open);
        let Self { reader } = self;
        let mut depth: usize = 1;
        let mut in_string: bool = false;
        let mut escaped: bool = false;
        loop {
            let buf: &[u8] = reader.fill_buf()?;
            if buf.is_empty() {
                return Err(JsonCursor::syntax_err());
            }
            let mut i: usize = 0;
            while i < buf.len() {
                let b: u8 = buf[i];
                i += 1;
                if in_string {
                    if escaped {
                        escaped = false;
                    } else if b == JSON_BACKSLASH {
                        escaped = true;
                    } else if b == JSON_QUOTE {
                        in_string = false;
                    }
                } else if b == JSON_QUOTE {
                    in_string = true;
                } else if b == open {
                    depth += 1;
                } else if b == close {
                    depth -= 1;
                    if depth == 0 {
                        out.extend_from_slice(&buf[..i]);
                        reader.consume(i);
                        return Ok(());
                    }
                }
            }
            out.extend_from_slice(&buf[..i]);
            reader.consume(i);
        }
    }

    /// Skips one arbitrary JSON value across chunk boundaries while validating syntax.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Reusable scratch buffer.
    ///
    /// # Returns
    ///
    /// - `Result<(), CoverageError>` - `Ok(())` on valid JSON value, or `ReportParseFailed`.
    pub(crate) fn skip_value(&mut self, scratch: &mut Vec<u8>) -> Result<(), CoverageError> {
        self.skip_ws()?;
        match self.peek_byte()? {
            Some(JSON_LBRACE) => self.read_balanced_into(JSON_LBRACE, JSON_RBRACE, scratch),
            Some(JSON_LBRACKET) => self.read_balanced_into(JSON_LBRACKET, JSON_RBRACKET, scratch),
            Some(JSON_QUOTE) => self.read_string_into(scratch),
            Some(_) => {
                scratch.clear();
                let Self { reader } = self;
                loop {
                    let buf: &[u8] = reader.fill_buf()?;
                    if buf.is_empty() {
                        break;
                    }
                    let mut n: usize = 0;
                    while n < buf.len() {
                        let b: u8 = buf[n];
                        if JsonCursor::is_ws(b) || b == JSON_COMMA || b == JSON_RBRACE {
                            break;
                        }
                        n += 1;
                    }
                    scratch.extend_from_slice(&buf[..n]);
                    let done: bool = n < buf.len();
                    reader.consume(n);
                    if done {
                        break;
                    }
                }
                let mut cur: JsonCursor<'_> = JsonCursor::new(scratch);
                cur.skip_value()?;
                if cur.pos != scratch.len() {
                    return Err(JsonCursor::syntax_err());
                }
                Ok(())
            }
            None => Err(JsonCursor::syntax_err()),
        }
    }
}

/// Static methods for [`CoverageRunner`].
impl CoverageRunner {
    /// Evaluates whether a measured `(covered, total)` metric satisfies `threshold_pct`.
    ///
    /// When `threshold_pct >= 100.0`, exact equality `covered == total` is required so
    /// fractional misses such as `9999/10000` never pass via floating-point rounding.
    ///
    /// # Arguments
    ///
    /// - `usize` - Covered item count.
    /// - `usize` - Total item count.
    /// - `f64` - Minimum required percentage (`0.0..=100.0`).
    ///
    /// # Returns
    ///
    /// - `(f64, bool)` - Tuple of `(computed_percent, threshold_satisfied)`.
    pub fn check_metric_threshold(covered: usize, total: usize, threshold_pct: f64) -> (f64, bool) {
        let pct: f64 = if total == 0 {
            100.0
        } else {
            (covered as f64) * 100.0 / (total as f64)
        };
        let ok: bool = if threshold_pct >= 100.0 {
            covered == total
        } else {
            pct + 1e-9 >= threshold_pct
        };
        (pct, ok)
    }

    /// Evaluates an optional coverage threshold, always passing when `threshold_pct` is `None`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Covered item count.
    /// - `usize` - Total item count.
    /// - `Option<f64>` - Optional minimum required percentage; `None` disables gating.
    ///
    /// # Returns
    ///
    /// - `(f64, bool)` - Tuple of `(computed_percent, gate_passed)`.
    pub fn check_optional_threshold(
        covered: usize,
        total: usize,
        threshold_pct: Option<f64>,
    ) -> (f64, bool) {
        match threshold_pct {
            Some(threshold) => CoverageRunner::check_metric_threshold(covered, total, threshold),
            None => {
                let pct: f64 = if total == 0 {
                    100.0
                } else {
                    (covered as f64) * 100.0 / (total as f64)
                };
                (pct, true)
            }
        }
    }

    /// Parses `git diff --unified=0` output into a map of canonical file paths to modified 1-based line numbers.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Canonical repository root directory.
    /// - `&str` - Raw unified-zero diff text.
    ///
    /// # Returns
    ///
    /// - `HashMap<PathBuf, HashSet<usize>>` - Changed 1-based line sets keyed by canonical file path.
    pub fn parse_unified_diff_lines(
        repo_root: &Path,
        diff_text: &str,
    ) -> HashMap<PathBuf, HashSet<usize>> {
        let mut changed: HashMap<PathBuf, HashSet<usize>> = HashMap::new();
        let mut current_file: Option<PathBuf> = None;
        for line in diff_text.lines() {
            if let Some(rel) = line.strip_prefix(DIFF_PLUS_HEADER) {
                let candidate: PathBuf = repo_root.join(rel.trim());
                let resolved: PathBuf = fs::canonicalize(&candidate).unwrap_or(candidate);
                current_file = Some(resolved);
            } else if let Some(after_at) = line.strip_prefix(DIFF_HUNK_PREFIX)
                && let Some(ref file_path) = current_file
                && let Some((_, plus_part)) = after_at.split_once('+')
            {
                let range_token: &str = plus_part.split_whitespace().next().unwrap_or_default();
                let (start_str, count_opt): (&str, Option<&str>) = match range_token.split_once(',')
                {
                    Some((s, c)) => (s, Some(c)),
                    None => (range_token, None),
                };
                if let Ok(start_line) = start_str.parse::<usize>() {
                    let count: usize = match count_opt {
                        Some(c_str) => c_str.parse::<usize>().unwrap_or(0),
                        None => 1,
                    };
                    if count > 0 {
                        let set: &mut HashSet<usize> =
                            changed.entry(file_path.clone()).or_default();
                        for ln in start_line..start_line + count {
                            set.insert(ln);
                        }
                    }
                }
            }
        }
        changed
    }

    /// Returns whether dev/test profile environment overrides should be applied for instrumentation.
    ///
    /// Returns `false` when the caller explicitly requested `--release` or `--profile`.
    ///
    /// # Arguments
    ///
    /// - `&CoverageOptions` - Coverage options including passthrough `cargo_args`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when unoptimized debuginfo overrides should be applied.
    pub fn should_apply_dev_profile_overrides(options: &CoverageOptions) -> bool {
        !options.get_cargo_args().iter().any(|arg: &String| {
            arg == CARGO_FLAG_RELEASE
                || arg == CARGO_FLAG_PROFILE
                || arg.starts_with(&format!("{CARGO_FLAG_PROFILE}="))
        })
    }

    /// Evaluates a `cargo llvm-cov --json` payload from any byte reader using bounded-memory `64 KiB` chunked streaming.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Canonical workspace root directory.
    /// - `R` - Byte reader producing `cargo llvm-cov --json` output.
    /// - `&HashMap<PathBuf, HashSet<usize>>` - Changed 1-based lines per canonical file path.
    /// - `&CoverageOptions` - Thresholds and exclusion filters.
    ///
    /// # Returns
    ///
    /// - `Result<CoverageReport, CoverageError>` - Passing report or `ThresholdNotMet` / parse / I/O error.
    pub fn evaluate_llvm_cov_reader<R>(
        repo_root: &Path,
        reader: R,
        changed_lines: &HashMap<PathBuf, HashSet<usize>>,
        options: &CoverageOptions,
    ) -> Result<CoverageReport, CoverageError>
    where
        R: Read,
    {
        let accum: WorkerAccumResult =
            stream_llvm_export_reader(reader, repo_root, options.get_excludes())?;
        Self::finalize_coverage_report(
            accum.merged_files,
            accum.inst_covered,
            accum.inst_total,
            changed_lines,
            options,
        )
    }

    /// Evaluates a `cargo llvm-cov --json` payload from a `&str` slice against all optionally configured metric thresholds.
    ///
    /// Generic monomorphizations and repeated file entries are folded by exact source coordinates before
    /// computing file and workspace totals so covered generic code is never penalized by empty test targets.
    /// Any metric whose threshold is `None` is measured and reported without gating.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Canonical workspace root directory.
    /// - `&str` - Raw JSON produced by `cargo llvm-cov --json`.
    /// - `&HashMap<PathBuf, HashSet<usize>>` - Changed 1-based lines per canonical file path.
    /// - `&CoverageOptions` - Thresholds and exclusion filters.
    ///
    /// # Returns
    ///
    /// - `Result<CoverageReport, CoverageError>` - Passing report or `ThresholdNotMet` / parse error.
    pub fn evaluate_llvm_cov_export(
        repo_root: &Path,
        raw_json: &str,
        changed_lines: &HashMap<PathBuf, HashSet<usize>>,
        options: &CoverageOptions,
    ) -> Result<CoverageReport, CoverageError> {
        Self::evaluate_llvm_cov_bytes(repo_root, raw_json.as_bytes(), changed_lines, options)
    }

    /// Evaluates raw `cargo llvm-cov --json` bytes using zero-DOM streaming and parallel file + function region merging.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Canonical workspace root directory.
    /// - `&[u8]` - Raw UTF-8 JSON bytes produced by `cargo llvm-cov --json`.
    /// - `&HashMap<PathBuf, HashSet<usize>>` - Changed 1-based lines per canonical file path.
    /// - `&CoverageOptions` - Thresholds and exclusion filters.
    ///
    /// # Returns
    ///
    /// - `Result<CoverageReport, CoverageError>` - Passing report or `ThresholdNotMet` / parse error.
    pub fn evaluate_llvm_cov_bytes(
        repo_root: &Path,
        raw_bytes: &[u8],
        changed_lines: &HashMap<PathBuf, HashSet<usize>>,
        options: &CoverageOptions,
    ) -> Result<CoverageReport, CoverageError> {
        let (file_spans, func_spans): (Vec<&[u8]>, Vec<&[u8]>) =
            collect_llvm_export_spans(raw_bytes)?;
        let excludes: &[String] = options.get_excludes();
        let total_spans: usize = file_spans.len() + func_spans.len();
        let parse_workers: usize = coverage_worker_count(total_spans);
        let (merged_files, inst_covered, inst_total): (Vec<MergedFileAccum>, usize, usize) =
            if parse_workers <= 1 {
                let single: WorkerAccumResult =
                    process_spans_chunk(&file_spans, &func_spans, repo_root, excludes)?;
                (single.merged_files, single.inst_covered, single.inst_total)
            } else {
                let file_chunk: usize = file_spans.len().div_ceil(parse_workers).max(1);
                let func_chunk: usize = func_spans.len().div_ceil(parse_workers).max(1);
                let worker_results: Vec<Result<WorkerAccumResult, CoverageError>> =
                    scope(|s: &Scope<'_, '_>| {
                        let mut handles: Vec<
                            ScopedJoinHandle<'_, Result<WorkerAccumResult, CoverageError>>,
                        > = Vec::with_capacity(parse_workers);
                        let mut w: usize = 0;
                        while w < parse_workers {
                            let f_start: usize = (w * file_chunk).min(file_spans.len());
                            let f_end: usize = ((w + 1) * file_chunk).min(file_spans.len());
                            let fn_start: usize = (w * func_chunk).min(func_spans.len());
                            let fn_end: usize = ((w + 1) * func_chunk).min(func_spans.len());
                            let f_slice: &[&[u8]] = &file_spans[f_start..f_end];
                            let fn_slice: &[&[u8]] = &func_spans[fn_start..fn_end];
                            handles.push(s.spawn(move || {
                                process_spans_chunk(f_slice, fn_slice, repo_root, excludes)
                            }));
                            w += 1;
                        }
                        let mut out: Vec<Result<WorkerAccumResult, CoverageError>> =
                            Vec::with_capacity(handles.len());
                        for handle in handles {
                            out.push(handle.join().unwrap_or(Ok(WorkerAccumResult::default())));
                        }
                        out
                    });
                let mut ok_batches: Vec<WorkerAccumResult> =
                    Vec::with_capacity(worker_results.len());
                for res in worker_results {
                    ok_batches.push(res?);
                }
                merge_worker_accum_results(ok_batches)
            };
        Self::finalize_coverage_report(
            merged_files,
            inst_covered,
            inst_total,
            changed_lines,
            options,
        )
    }

    /// Summarizes merged per-file coverage accumulators, writes optional JSON output, logs diagnostics, and enforces gates.
    ///
    /// # Arguments
    ///
    /// - `Vec<MergedFileAccum>` - Deduplicated per-file coverage accumulators.
    /// - `usize` - Covered instantiation count.
    /// - `usize` - Total instantiation count.
    /// - `&HashMap<PathBuf, HashSet<usize>>` - Changed 1-based lines per canonical file path.
    /// - `&CoverageOptions` - Thresholds and reporting options.
    ///
    /// # Returns
    ///
    /// - `Result<CoverageReport, CoverageError>` - Passing report or `ThresholdNotMet` / I/O error.
    fn finalize_coverage_report(
        merged_files: Vec<MergedFileAccum>,
        inst_covered: usize,
        inst_total: usize,
        changed_lines: &HashMap<PathBuf, HashSet<usize>>,
        options: &CoverageOptions,
    ) -> Result<CoverageReport, CoverageError> {
        let total_merged: usize = merged_files.len();
        let worker_count: usize = coverage_worker_count(total_merged);
        let summary: FileSummaryBatch = if worker_count <= 1 {
            summarize_merged_slice(&merged_files, changed_lines)
        } else {
            let chunk_size: usize = total_merged.div_ceil(worker_count);
            let batches: Vec<FileSummaryBatch> = scope(|s: &Scope<'_, '_>| {
                let mut handles: Vec<ScopedJoinHandle<'_, FileSummaryBatch>> =
                    Vec::with_capacity(worker_count);
                for chunk in merged_files.chunks(chunk_size) {
                    handles.push(s.spawn(move || summarize_merged_slice(chunk, changed_lines)));
                }
                let mut out: Vec<FileSummaryBatch> = Vec::with_capacity(handles.len());
                for handle in handles {
                    out.push(handle.join().unwrap_or_default());
                }
                out
            });
            merge_summary_batches(batches, total_merged)
        };
        let FileSummaryBatch {
            lines_covered,
            lines_total,
            branches_covered,
            branches_total,
            regions_covered,
            regions_total,
            functions_covered,
            functions_total,
            inc_lines_covered,
            inc_lines_total,
            inc_branches_covered,
            inc_branches_total,
            inc_regions_covered,
            inc_regions_total,
            inc_functions_covered,
            inc_functions_total,
            mut files,
        } = summary;
        files.sort_by(|a: &FileCoverageStat, b: &FileCoverageStat| a.get_path().cmp(b.get_path()));
        let mut failed_gates: Vec<String> = Vec::new();
        let full_lines: MetricCoverage = evaluate_metric(
            METRIC_FULL_LINES,
            lines_covered,
            lines_total,
            options.try_get_line_threshold(),
            &mut failed_gates,
        );
        let full_branches: MetricCoverage = evaluate_metric(
            METRIC_FULL_BRANCHES,
            branches_covered,
            branches_total,
            options.try_get_branch_threshold(),
            &mut failed_gates,
        );
        let full_regions: MetricCoverage = evaluate_metric(
            METRIC_FULL_REGIONS,
            regions_covered,
            regions_total,
            options.try_get_region_threshold(),
            &mut failed_gates,
        );
        let full_functions: MetricCoverage = evaluate_metric(
            METRIC_FULL_FUNCTIONS,
            functions_covered,
            functions_total,
            options.try_get_function_threshold(),
            &mut failed_gates,
        );
        let full_instantiations: MetricCoverage = evaluate_metric(
            METRIC_FULL_INSTANTIATIONS,
            inst_covered,
            inst_total,
            options.try_get_instantiation_threshold(),
            &mut failed_gates,
        );
        let inc_lines: MetricCoverage = evaluate_metric(
            METRIC_INC_LINES,
            inc_lines_covered,
            inc_lines_total,
            options.try_get_inc_line_threshold(),
            &mut failed_gates,
        );
        let inc_branches: MetricCoverage = evaluate_metric(
            METRIC_INC_BRANCHES,
            inc_branches_covered,
            inc_branches_total,
            options.try_get_inc_branch_threshold(),
            &mut failed_gates,
        );
        let inc_regions: MetricCoverage = evaluate_metric(
            METRIC_INC_REGIONS,
            inc_regions_covered,
            inc_regions_total,
            options.try_get_inc_region_threshold(),
            &mut failed_gates,
        );
        let inc_functions: MetricCoverage = evaluate_metric(
            METRIC_INC_FUNCTIONS,
            inc_functions_covered,
            inc_functions_total,
            options.try_get_inc_function_threshold(),
            &mut failed_gates,
        );
        let passed: bool = failed_gates.is_empty();
        let report: CoverageReport = CoverageReport {
            full_lines,
            full_branches,
            full_regions,
            full_functions,
            full_instantiations,
            inc_lines,
            inc_branches,
            inc_regions,
            inc_functions,
            failed_gates,
            passed,
            files,
        };
        if let Some(json_path) = options.try_get_json_out() {
            let parent: &Path = json_path.parent().unwrap_or(Path::new(""));
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
            let serialized: String =
                serde_json::to_string_pretty(&report).map_err(map_serde_err)?;
            fs::write(json_path, serialized)?;
        }
        log::info!(
            "Coverage Full: lines {}/{} ({:.2}%, {}), branches {}/{} ({:.2}%, {}), regions {}/{} ({:.2}%, {}), functions {}/{} ({:.2}%, {}), instantiations {}/{} ({:.2}%, {})",
            report.get_full_lines().get_covered(),
            report.get_full_lines().get_total(),
            report.get_full_lines().get_percent(),
            format_threshold_label(options.try_get_line_threshold()),
            report.get_full_branches().get_covered(),
            report.get_full_branches().get_total(),
            report.get_full_branches().get_percent(),
            format_threshold_label(options.try_get_branch_threshold()),
            report.get_full_regions().get_covered(),
            report.get_full_regions().get_total(),
            report.get_full_regions().get_percent(),
            format_threshold_label(options.try_get_region_threshold()),
            report.get_full_functions().get_covered(),
            report.get_full_functions().get_total(),
            report.get_full_functions().get_percent(),
            format_threshold_label(options.try_get_function_threshold()),
            report.get_full_instantiations().get_covered(),
            report.get_full_instantiations().get_total(),
            report.get_full_instantiations().get_percent(),
            format_threshold_label(options.try_get_instantiation_threshold()),
        );
        log::info!(
            "Coverage Incremental ({}): lines {}/{} ({:.2}%, {}), branches {}/{} ({:.2}%, {}), regions {}/{} ({:.2}%, {}), functions {}/{} ({:.2}%, {})",
            options.get_base_ref(),
            report.get_inc_lines().get_covered(),
            report.get_inc_lines().get_total(),
            report.get_inc_lines().get_percent(),
            format_threshold_label(options.try_get_inc_line_threshold()),
            report.get_inc_branches().get_covered(),
            report.get_inc_branches().get_total(),
            report.get_inc_branches().get_percent(),
            format_threshold_label(options.try_get_inc_branch_threshold()),
            report.get_inc_regions().get_covered(),
            report.get_inc_regions().get_total(),
            report.get_inc_regions().get_percent(),
            format_threshold_label(options.try_get_inc_region_threshold()),
            report.get_inc_functions().get_covered(),
            report.get_inc_functions().get_total(),
            report.get_inc_functions().get_percent(),
            format_threshold_label(options.try_get_inc_function_threshold()),
        );
        let missed_limit: usize = match options.try_get_show_missed() {
            Some(limit) => limit,
            None if !passed => DEFAULT_SHOW_MISSED_FILES,
            None => 0,
        };
        if missed_limit > 0 {
            let mut uncovered: Vec<&FileCoverageStat> = report
                .get_files()
                .iter()
                .filter(|st: &&FileCoverageStat| {
                    st.get_lines_covered() < st.get_lines_total()
                        || st.get_branches_covered() < st.get_branches_total()
                })
                .collect();
            uncovered.sort_by_key(|st: &&FileCoverageStat| {
                cmp::Reverse(
                    (st.get_lines_total() - st.get_lines_covered())
                        + (st.get_branches_total() - st.get_branches_covered()),
                )
            });
            for st in uncovered.into_iter().take(missed_limit) {
                log::info!(
                    "  {}: lines {}/{}, branches {}/{}, missed_lines={:?}, missed_branches={:?}",
                    st.get_path(),
                    st.get_lines_covered(),
                    st.get_lines_total(),
                    st.get_branches_covered(),
                    st.get_branches_total(),
                    st.get_missed_lines(),
                    st.get_missed_branches(),
                );
            }
        }
        if !passed {
            return Err(CoverageError::ThresholdNotMet(Box::new(report)));
        }
        Ok(report)
    }

    /// Builds the full argument vector passed to `cargo` to execute `cargo llvm-cov --json`.
    ///
    /// # Arguments
    ///
    /// - `&Path` - Resolved manifest path.
    /// - `&Path` - Canonical workspace root directory.
    /// - `&Path` - Output file path for raw `cargo llvm-cov --json` export.
    /// - `&CoverageOptions` - Coverage options and passthrough arguments.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - Complete `cargo` invocation arguments.
    pub fn build_cargo_llvm_cov_args(
        manifest_path: &Path,
        repo_root: &Path,
        raw_json_path: &Path,
        options: &CoverageOptions,
    ) -> Vec<String> {
        let cargo_args: &[String] = options.get_cargo_args();
        let wants_branch: bool = options.get_branch()
            || options.try_get_branch_threshold().is_some()
            || options.try_get_inc_branch_threshold().is_some()
            || has_flag(cargo_args, LLVM_COV_FLAG_BRANCH);
        let mut args: Vec<String> = Vec::new();
        match options.try_get_toolchain() {
            Some(tc) if !tc.is_empty() => {
                args.push(format!("+{tc}"));
            }
            Some(_) => {}
            None if wants_branch => {
                args.push(format!("+{DEFAULT_COVERAGE_TOOLCHAIN}"));
            }
            None => {}
        }
        args.push(CARGO_SUBCMD_LLVM_COV.to_owned());
        if !has_flag(cargo_args, LLVM_COV_FLAG_JSON) {
            args.push(LLVM_COV_FLAG_JSON.to_owned());
        }
        if !has_flag(cargo_args, LLVM_COV_FLAG_OUTPUT_PATH) {
            args.push(LLVM_COV_FLAG_OUTPUT_PATH.to_owned());
            args.push(raw_json_path.to_string_lossy().into_owned());
        }
        if wants_branch && !has_flag(cargo_args, LLVM_COV_FLAG_BRANCH) {
            args.push(LLVM_COV_FLAG_BRANCH.to_owned());
        }
        if !has_flag(cargo_args, CLI_FLAG_MANIFEST_PATH) {
            args.push(CLI_FLAG_MANIFEST_PATH.to_owned());
            args.push(manifest_path.to_string_lossy().into_owned());
        }
        if !has_explicit_target_selector(cargo_args) {
            args.push(CARGO_FLAG_TESTS.to_owned());
        }
        if options.get_all_features() && !has_flag(cargo_args, CARGO_FLAG_ALL_FEATURES) {
            args.push(CARGO_FLAG_ALL_FEATURES.to_owned());
        }
        if options.get_keep_profraw() && !has_flag(cargo_args, LLVM_COV_FLAG_NO_CLEAN) {
            args.push(LLVM_COV_FLAG_NO_CLEAN.to_owned());
        }
        if options.get_packages().is_empty() {
            let has_short_pkg: bool = cargo_args.iter().any(|a: &String| a == CLI_SHORT_PACKAGE);
            let has_pkg_scope: bool = has_flag(cargo_args, CLI_FLAG_WORKSPACE)
                || has_flag(cargo_args, CLI_FLAG_PACKAGE)
                || has_short_pkg;
            if !has_pkg_scope {
                args.push(CLI_FLAG_WORKSPACE.to_owned());
                let excluded_pkgs: Vec<String> =
                    resolve_excluded_package_names(repo_root, options.get_excludes());
                for pkg in excluded_pkgs {
                    args.push(CLI_FLAG_EXCLUDE.to_owned());
                    args.push(pkg);
                }
            }
        } else {
            for pkg in options.get_packages() {
                args.push(CLI_SHORT_PACKAGE.to_owned());
                args.push(pkg.clone());
            }
        }
        args.extend(cargo_args.iter().cloned());
        if !options.get_test_args().is_empty() {
            args.push(CLI_PASSTHROUGH_SEP.to_owned());
            args.extend(options.get_test_args().iter().cloned());
        }
        args
    }

    /// Executes `cargo llvm-cov --json` (or loads `--input-json`), parses multi-metric results, and enforces optional gates.
    ///
    /// # Arguments
    ///
    /// - `&CoverageOptions` - Coverage execution, passthrough, and optional gate configuration.
    ///
    /// # Returns
    ///
    /// - `Result<CoverageReport, CoverageError>` - Verified coverage report or execution/gate error.
    pub async fn execute_coverage(
        options: &CoverageOptions,
    ) -> Result<CoverageReport, CoverageError> {
        let raw_manifest: PathBuf = PathBuf::from(options.get_manifest_path());
        let manifest_path: PathBuf = fs::canonicalize(&raw_manifest)?;
        let repo_root: PathBuf = manifest_path
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let (json_path, remove_raw_after): (PathBuf, bool) = if let Some(input_path) =
            options.try_get_input_json()
        {
            (input_path.clone(), false)
        } else {
            let (raw_json_path, remove_after): (PathBuf, bool) =
                match options.try_get_raw_json_out() {
                    Some(custom) => (custom.clone(), false),
                    None => {
                        match extract_cargo_flag_value(
                            options.get_cargo_args(),
                            LLVM_COV_FLAG_OUTPUT_PATH,
                        ) {
                            Some(passthrough_out) => (PathBuf::from(passthrough_out), false),
                            None => {
                                let seq: usize = COVERAGE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
                                (
                                    temp_dir().join(format!(
                                        "crate-cov-{}-{seq}-{COV_RAW_JSON_FILE}",
                                        process::id()
                                    )),
                                    true,
                                )
                            }
                        }
                    }
                };
            let parent: &Path = raw_json_path.parent().unwrap_or(Path::new(""));
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
            let cov_args: Vec<String> = CoverageRunner::build_cargo_llvm_cov_args(
                &manifest_path,
                &repo_root,
                &raw_json_path,
                options,
            );
            let mut cov_cmd: Command = Command::new(options.get_cargo_bin());
            cov_cmd.args(&cov_args);
            if let Some(target_dir) = options.try_get_target_dir() {
                cov_cmd
                    .env(ENV_CARGO_TARGET_DIR, target_dir)
                    .env(ENV_CARGO_LLVM_COV_TARGET_DIR, target_dir);
            }
            if CoverageRunner::should_apply_dev_profile_overrides(options) {
                apply_profile_overrides(&mut cov_cmd);
            }
            let cov_out: Output = cov_cmd.output().await?;
            if !cov_out.status.success() {
                if remove_after {
                    let _: Result<(), io::Error> = fs::remove_file(&raw_json_path);
                }
                let stderr: String = String::from_utf8_lossy(&cov_out.stderr).into_owned();
                let stdout: String = String::from_utf8_lossy(&cov_out.stdout).into_owned();
                let combined: String = if stderr.trim().is_empty() {
                    stdout
                } else {
                    stderr
                };
                if combined.contains(CARGO_NO_SUCH_COMMAND)
                    && combined.contains(CARGO_SUBCMD_LLVM_COV)
                {
                    return Err(CoverageError::MissingCoverageTool(combined));
                }
                return Err(CoverageError::CargoCoverageFailed(combined));
            }
            (raw_json_path, remove_after)
        };
        let mut diff_cmd: Command = Command::new(options.get_git_bin());
        diff_cmd
            .arg(GIT_FLAG_DIR)
            .arg(&repo_root)
            .arg(GIT_SUBCMD_DIFF)
            .arg(GIT_FLAG_UNIFIED_ZERO)
            .arg(options.get_base_ref())
            .arg(CLI_PASSTHROUGH_SEP)
            .arg(GIT_RS_PATHSPEC);
        let changed_res: Result<HashMap<PathBuf, HashSet<usize>>, CoverageError> =
            match diff_cmd.output().await {
                Ok(diff_out) if diff_out.status.success() => {
                    let diff_text: String = String::from_utf8_lossy(&diff_out.stdout).into_owned();
                    Ok(CoverageRunner::parse_unified_diff_lines(
                        &repo_root, &diff_text,
                    ))
                }
                Ok(diff_out) => {
                    if has_incremental_gate(options) {
                        let stderr: String = String::from_utf8_lossy(&diff_out.stderr).into_owned();
                        Err(CoverageError::GitDiffFailed(stderr))
                    } else {
                        Ok(HashMap::new())
                    }
                }
                Err(err) => {
                    if has_incremental_gate(options) {
                        Err(CoverageError::Io(err))
                    } else {
                        Ok(HashMap::new())
                    }
                }
            };
        let report_res: Result<CoverageReport, CoverageError> = changed_res.and_then(
            |changed_lines: HashMap<PathBuf, HashSet<usize>>| -> Result<CoverageReport, CoverageError> {
                let file: File = File::open(&json_path)?;
                CoverageRunner::evaluate_llvm_cov_reader(&repo_root, file, &changed_lines, options)
            },
        );
        if remove_raw_after {
            let _: Result<(), io::Error> = fs::remove_file(&json_path);
        }
        report_res
    }
}
