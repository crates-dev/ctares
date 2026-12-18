use super::*;

/// Bounded parsing and brain ingestion methods on [`DataImporter`].
impl DataImporter {
    /// Parses all valid records from `reader` under the bounds configured in `options`.
    ///
    /// # Arguments
    ///
    /// - `R` - Buffered input stream.
    /// - `ImportOptions` - Format, line/record bounds, and error-handling settings.
    ///
    /// # Returns
    ///
    /// - `EngramResult<(Vec<ExchangeRecord>, usize)>` - Parsed records and skipped-line count.
    pub fn read_records<R>(
        reader: R,
        options: ImportOptions,
    ) -> EngramResult<(Vec<ExchangeRecord>, usize)>
    where
        R: BufRead,
    {
        let mut records: Vec<ExchangeRecord> = Vec::new();
        let skipped: usize = Self::for_each_record(reader, options, |record: ExchangeRecord| {
            records.push(record);
            Ok(())
        })?;
        Ok((records, skipped))
    }

    /// Streams and ingests records from `reader` sequentially into `brain` in O(1) extra record RAM.
    ///
    /// # Arguments
    ///
    /// - `&mut EngramBrain` - Target brain updated sequentially without resetting sequences.
    /// - `R` - Buffered input stream.
    /// - `ImportOptions` - Format, line/record bounds, and error-handling settings.
    ///
    /// # Returns
    ///
    /// - `EngramResult<ImportReport>` - Per-kind ingestion counts and skipped-line count.
    pub fn import_reader<R>(
        brain: &mut EngramBrain,
        reader: R,
        options: ImportOptions,
    ) -> EngramResult<ImportReport>
    where
        R: BufRead,
    {
        let mut triples: usize = 0;
        let mut texts: usize = 0;
        let mut labelled: usize = 0;
        let mut symbols: usize = 0;
        let mut scalars: usize = 0;
        let skipped_lines: usize =
            Self::for_each_record(reader, options, |record: ExchangeRecord| match record {
                ExchangeRecord::Triple {
                    subject,
                    relation,
                    object,
                } => {
                    let _: ObservationReport =
                        brain.observe_triple(&subject, &relation, &object)?;
                    triples += 1;
                    Ok(())
                }
                ExchangeRecord::Text { text } => {
                    let _: ObservationReport = brain.observe_text(&text)?;
                    texts += 1;
                    Ok(())
                }
                ExchangeRecord::Labelled { label, text } => {
                    let _: ObservationReport = brain.observe_labelled_text(&text, &label)?;
                    labelled += 1;
                    Ok(())
                }
                ExchangeRecord::Symbol { symbol } => {
                    let _: ObservationReport = brain.observe_symbol(&symbol)?;
                    symbols += 1;
                    Ok(())
                }
                ExchangeRecord::Scalar {
                    channel,
                    value_milli,
                } => {
                    let _: ObservationReport = brain.observe_scalar(&channel, value_milli)?;
                    scalars += 1;
                    Ok(())
                }
            })?;
        let total_records: usize = triples + texts + labelled + symbols + scalars;
        Ok(ImportReport::new(
            triples,
            texts,
            labelled,
            symbols,
            scalars,
            skipped_lines,
            total_records,
        ))
    }

    /// Opens `path` with a buffered reader and imports its records into `brain`.
    ///
    /// # Arguments
    ///
    /// - `&mut EngramBrain` - Target brain updated sequentially.
    /// - `P` - Source filesystem path.
    /// - `ImportOptions` - Format, line/record bounds, and error-handling settings.
    ///
    /// # Returns
    ///
    /// - `EngramResult<ImportReport>` - Per-kind ingestion counts and skipped-line count.
    pub fn import_file<P>(
        brain: &mut EngramBrain,
        path: P,
        options: ImportOptions,
    ) -> EngramResult<ImportReport>
    where
        P: AsRef<Path>,
    {
        let file: File = File::open(path)?;
        let reader: BufReader<File> = BufReader::new(file);
        Self::import_reader(brain, reader, options)
    }

    /// Parses and ingests records from an in-memory UTF-8 string into `brain`.
    ///
    /// # Arguments
    ///
    /// - `&mut EngramBrain` - Target brain updated sequentially without resetting sequences.
    /// - `&str` - UTF-8 TSV or JSONL payload.
    /// - `ImportOptions` - Format, line/record bounds, and error-handling settings.
    ///
    /// # Returns
    ///
    /// - `EngramResult<ImportReport>` - Per-kind ingestion counts and skipped-line count.
    pub fn import_str(
        brain: &mut EngramBrain,
        input: &str,
        options: ImportOptions,
    ) -> EngramResult<ImportReport> {
        Self::import_reader(brain, Cursor::new(input.as_bytes()), options)
    }

    /// Reads bounded lines from `reader`, parses each data line, and invokes `on_record`.
    ///
    /// # Arguments
    ///
    /// - `R` - Buffered input stream.
    /// - `ImportOptions` - Format, line/record bounds, and error-handling settings.
    /// - `F` - Fallible callback receiving each accepted record.
    ///
    /// # Returns
    ///
    /// - `EngramResult<usize>` - Total number of skipped lines.
    fn for_each_record<R, F>(
        mut reader: R,
        options: ImportOptions,
        mut on_record: F,
    ) -> EngramResult<usize>
    where
        R: BufRead,
        F: FnMut(ExchangeRecord) -> EngramResult<()>,
    {
        let max_line_bytes: usize = options.get_max_line_bytes();
        if max_line_bytes == 0 {
            return Err(EngramError::InvalidConfig(ERR_ZERO_LINE_BYTES.to_string()));
        }
        let read_limit: u64 = (max_line_bytes as u64).saturating_add(1);
        let max_records: usize = options.get_max_records();
        let skip_invalid: bool = options.get_skip_invalid();
        let format: DataFormat = options.get_format();
        let mut buf: Vec<u8> = Vec::new();
        let mut skipped_lines: usize = 0;
        let mut accepted_records: usize = 0;
        loop {
            buf.clear();
            let read_bytes: usize = reader
                .by_ref()
                .take(read_limit)
                .read_until(BYTE_LF, &mut buf)?;
            if read_bytes == 0 {
                break;
            }
            if buf.len() > max_line_bytes {
                return Err(EngramError::PayloadTooLarge(buf.len()));
            }
            if buf.last().copied() == Some(BYTE_LF) {
                let _: Option<u8> = buf.pop();
            }
            if buf.last().copied() == Some(BYTE_CR) {
                let _: Option<u8> = buf.pop();
            }
            let line: &str = match str::from_utf8(&buf) {
                Ok(text) => text,
                Err(_) => return Err(EngramError::InvalidUtf8),
            };
            let is_ignorable: bool = match format {
                DataFormat::Tsv => {
                    line.trim().is_empty() || line.trim_start().starts_with(CHAR_HASH)
                }
                DataFormat::Jsonl => line.bytes().all(Self::is_json_ws),
            };
            if is_ignorable {
                skipped_lines += 1;
                continue;
            }
            let parsed: EngramResult<ExchangeRecord> = match format {
                DataFormat::Tsv => Self::parse_tsv_line(line),
                DataFormat::Jsonl => Self::parse_jsonl_line(line),
            };
            let record: ExchangeRecord = match parsed {
                Ok(item) => item,
                Err(_) if skip_invalid => {
                    skipped_lines += 1;
                    continue;
                }
                Err(error) => return Err(error),
            };
            if accepted_records >= max_records {
                return Err(EngramError::CorruptData(ERR_MAX_RECORDS.to_string()));
            }
            on_record(record)?;
            accepted_records += 1;
        }
        Ok(skipped_lines)
    }

    /// Parses a single non-empty, non-comment TSV line into an [`ExchangeRecord`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Single UTF-8 line stripped of trailing `\r\n`.
    ///
    /// # Returns
    ///
    /// - `EngramResult<ExchangeRecord>` - Parsed record or [`EngramError::CorruptData`].
    fn parse_tsv_line(line: &str) -> EngramResult<ExchangeRecord> {
        let cols: Vec<&str> = line.split(CHAR_TAB).collect();
        let kind: &str = cols[0];
        match kind {
            KIND_TRIPLE => {
                if cols.len() != COLS_TRIPLE {
                    return Err(EngramError::CorruptData(ERR_TSV_COLUMNS.to_string()));
                }
                let subject: String = Self::validate_non_empty(Self::unescape_tsv(cols[1])?)?;
                let relation: String = Self::validate_non_empty(Self::unescape_tsv(cols[2])?)?;
                let object: String = Self::validate_non_empty(Self::unescape_tsv(cols[3])?)?;
                Ok(ExchangeRecord::Triple {
                    subject,
                    relation,
                    object,
                })
            }
            KIND_TEXT => {
                if cols.len() != COLS_TEXT {
                    return Err(EngramError::CorruptData(ERR_TSV_COLUMNS.to_string()));
                }
                let text: String = Self::validate_non_empty(Self::unescape_tsv(cols[1])?)?;
                Ok(ExchangeRecord::Text { text })
            }
            KIND_LABELLED => {
                if cols.len() != COLS_LABELLED {
                    return Err(EngramError::CorruptData(ERR_TSV_COLUMNS.to_string()));
                }
                let label: String = Self::validate_non_empty(Self::unescape_tsv(cols[1])?)?;
                let text: String = Self::validate_non_empty(Self::unescape_tsv(cols[2])?)?;
                Ok(ExchangeRecord::Labelled { label, text })
            }
            KIND_SYMBOL => {
                if cols.len() != COLS_SYMBOL {
                    return Err(EngramError::CorruptData(ERR_TSV_COLUMNS.to_string()));
                }
                let symbol: String = Self::validate_non_empty(Self::unescape_tsv(cols[1])?)?;
                Ok(ExchangeRecord::Symbol { symbol })
            }
            KIND_SCALAR => {
                if cols.len() != COLS_SCALAR {
                    return Err(EngramError::CorruptData(ERR_TSV_COLUMNS.to_string()));
                }
                let channel: String = Self::validate_non_empty(Self::unescape_tsv(cols[1])?)?;
                let value_milli: i64 = cols[2].parse::<i64>().map_err(|_: ParseIntError| {
                    EngramError::CorruptData(ERR_TSV_SCALAR.to_string())
                })?;
                Ok(ExchangeRecord::Scalar {
                    channel,
                    value_milli,
                })
            }
            _ => Err(EngramError::CorruptData(ERR_UNKNOWN_KIND.to_string())),
        }
    }

    /// Unescapes a single raw TSV field supporting only `\\`, `\t`, `\n`, and `\r`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw tab-delimited TSV field slice.
    ///
    /// # Returns
    ///
    /// - `EngramResult<String>` - Unescaped field or [`EngramError::CorruptData`].
    fn unescape_tsv(raw: &str) -> EngramResult<String> {
        let mut out: String = String::new();
        let mut chars: Chars<'_> = raw.chars();
        while let Some(ch) = chars.next() {
            if ch != CHAR_BACKSLASH {
                out.push(ch);
                continue;
            }
            let escaped: char = match chars.next() {
                Some(CHAR_BACKSLASH) => CHAR_BACKSLASH,
                Some(CHAR_T) => CHAR_TAB,
                Some(CHAR_N) => CHAR_LF,
                Some(CHAR_R) => CHAR_CR,
                _ => return Err(EngramError::CorruptData(ERR_TSV_ESCAPE.to_string())),
            };
            out.push(escaped);
        }
        Ok(out)
    }

    /// Parses a single non-empty JSONL line as a flat RFC-8259 object into an [`ExchangeRecord`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Single UTF-8 line stripped of trailing `\r\n`.
    ///
    /// # Returns
    ///
    /// - `EngramResult<ExchangeRecord>` - Parsed record or [`EngramError::CorruptData`].
    fn parse_jsonl_line(line: &str) -> EngramResult<ExchangeRecord> {
        let bytes: &[u8] = line.as_bytes();
        let mut pos: usize = 0;
        Self::skip_json_ws(bytes, &mut pos);
        Self::expect_byte(bytes, &mut pos, BYTE_LBRACE, ERR_JSON_OBJECT)?;
        Self::skip_json_ws(bytes, &mut pos);
        let mut fields: BTreeMap<String, JsonValue> = BTreeMap::new();
        if bytes.get(pos).copied() == Some(BYTE_RBRACE) {
            pos += 1;
        } else {
            loop {
                if bytes.get(pos).copied() != Some(BYTE_QUOTE) {
                    return Err(EngramError::CorruptData(ERR_JSON_SYNTAX.to_string()));
                }
                let key: String = Self::parse_json_string(line, &mut pos)?;
                Self::skip_json_ws(bytes, &mut pos);
                Self::expect_byte(bytes, &mut pos, BYTE_COLON, ERR_JSON_SYNTAX)?;
                Self::skip_json_ws(bytes, &mut pos);
                let value: JsonValue = match bytes.get(pos).copied() {
                    Some(BYTE_QUOTE) => JsonValue::Str(Self::parse_json_string(line, &mut pos)?),
                    Some(BYTE_MINUS) => JsonValue::Int(Self::parse_json_int(line, &mut pos)?),
                    Some(byte) if byte.is_ascii_digit() => {
                        JsonValue::Int(Self::parse_json_int(line, &mut pos)?)
                    }
                    _ => return Err(EngramError::CorruptData(ERR_JSON_VALUE.to_string())),
                };
                if fields.insert(key, value).is_some() {
                    return Err(EngramError::CorruptData(ERR_JSON_DUPLICATE_KEY.to_string()));
                }
                Self::skip_json_ws(bytes, &mut pos);
                match bytes.get(pos).copied() {
                    Some(BYTE_COMMA) => {
                        pos += 1;
                        Self::skip_json_ws(bytes, &mut pos);
                    }
                    Some(BYTE_RBRACE) => {
                        pos += 1;
                        break;
                    }
                    _ => return Err(EngramError::CorruptData(ERR_JSON_SYNTAX.to_string())),
                }
            }
        }
        Self::skip_json_ws(bytes, &mut pos);
        if pos != bytes.len() {
            return Err(EngramError::CorruptData(ERR_JSON_TRAILING.to_string()));
        }
        Self::extract_json_record(&mut fields)
    }

    /// Converts a parsed flat JSON object map into a strictly validated [`ExchangeRecord`].
    ///
    /// # Arguments
    ///
    /// - `&mut BTreeMap<String, JsonValue>` - Parsed object key-value map consumed in place.
    ///
    /// # Returns
    ///
    /// - `EngramResult<ExchangeRecord>` - Validated record or [`EngramError::CorruptData`].
    fn extract_json_record(
        fields: &mut BTreeMap<String, JsonValue>,
    ) -> EngramResult<ExchangeRecord> {
        let kind: String = Self::take_json_str(fields, KEY_KIND)?;
        let record: ExchangeRecord = match kind.as_str() {
            KIND_TRIPLE => {
                let subject: String =
                    Self::validate_non_empty(Self::take_json_str(fields, KEY_SUBJECT)?)?;
                let relation: String =
                    Self::validate_non_empty(Self::take_json_str(fields, KEY_RELATION)?)?;
                let object: String =
                    Self::validate_non_empty(Self::take_json_str(fields, KEY_OBJECT)?)?;
                ExchangeRecord::Triple {
                    subject,
                    relation,
                    object,
                }
            }
            KIND_TEXT => {
                let text: String =
                    Self::validate_non_empty(Self::take_json_str(fields, KEY_TEXT)?)?;
                ExchangeRecord::Text { text }
            }
            KIND_LABELLED => {
                let label: String =
                    Self::validate_non_empty(Self::take_json_str(fields, KEY_LABEL)?)?;
                let text: String =
                    Self::validate_non_empty(Self::take_json_str(fields, KEY_TEXT)?)?;
                ExchangeRecord::Labelled { label, text }
            }
            KIND_SYMBOL => {
                let symbol: String =
                    Self::validate_non_empty(Self::take_json_str(fields, KEY_SYMBOL)?)?;
                ExchangeRecord::Symbol { symbol }
            }
            KIND_SCALAR => {
                let channel: String =
                    Self::validate_non_empty(Self::take_json_str(fields, KEY_CHANNEL)?)?;
                let value_milli: i64 = Self::take_json_int(fields, KEY_VALUE_MILLI)?;
                ExchangeRecord::Scalar {
                    channel,
                    value_milli,
                }
            }
            _ => return Err(EngramError::CorruptData(ERR_UNKNOWN_KIND.to_string())),
        };
        if !fields.is_empty() {
            return Err(EngramError::CorruptData(ERR_JSON_EXTRA_KEY.to_string()));
        }
        Ok(record)
    }

    /// Removes and returns a required string field from a parsed JSON object map.
    ///
    /// # Arguments
    ///
    /// - `&mut BTreeMap<String, JsonValue>` - Parsed object key-value map.
    /// - `&str` - Required field key.
    ///
    /// # Returns
    ///
    /// - `EngramResult<String>` - Extracted string value or [`EngramError::CorruptData`].
    fn take_json_str(fields: &mut BTreeMap<String, JsonValue>, key: &str) -> EngramResult<String> {
        match fields.remove(key) {
            Some(JsonValue::Str(value)) => Ok(value),
            _ => Err(EngramError::CorruptData(ERR_JSON_FIELD.to_string())),
        }
    }

    /// Removes and returns a required `i64` field from a parsed JSON object map.
    ///
    /// # Arguments
    ///
    /// - `&mut BTreeMap<String, JsonValue>` - Parsed object key-value map.
    /// - `&str` - Required field key.
    ///
    /// # Returns
    ///
    /// - `EngramResult<i64>` - Extracted integer value or [`EngramError::CorruptData`].
    fn take_json_int(fields: &mut BTreeMap<String, JsonValue>, key: &str) -> EngramResult<i64> {
        match fields.remove(key) {
            Some(JsonValue::Int(value)) => Ok(value),
            _ => Err(EngramError::CorruptData(ERR_JSON_FIELD.to_string())),
        }
    }

    /// Parses a double-quoted RFC-8259 JSON string including UTF-16 surrogate pairs.
    ///
    /// # Arguments
    ///
    /// - `&str` - Full UTF-8 source line.
    /// - `&mut usize` - Cursor positioned at the opening double quote; updated past closing quote.
    ///
    /// # Returns
    ///
    /// - `EngramResult<String>` - Decoded UTF-8 string or [`EngramError::CorruptData`].
    fn parse_json_string(line: &str, pos: &mut usize) -> EngramResult<String> {
        let bytes: &[u8] = line.as_bytes();
        Self::expect_byte(bytes, pos, BYTE_QUOTE, ERR_JSON_SYNTAX)?;
        let mut out: String = String::new();
        while let Some(byte) = bytes.get(*pos).copied() {
            if byte == BYTE_QUOTE {
                *pos += 1;
                return Ok(out);
            }
            if byte == BYTE_BACKSLASH {
                *pos += 1;
                let esc: u8 = Self::next_byte(bytes, pos, ERR_JSON_UNCLOSED)?;
                let decoded: char = match esc {
                    BYTE_QUOTE => CHAR_QUOTE,
                    BYTE_BACKSLASH => CHAR_BACKSLASH,
                    BYTE_SLASH => CHAR_SLASH,
                    BYTE_LOWER_B => CHAR_BS,
                    BYTE_LOWER_F => CHAR_FF,
                    BYTE_LOWER_N => CHAR_LF,
                    BYTE_LOWER_R => CHAR_CR,
                    BYTE_LOWER_T => CHAR_TAB,
                    BYTE_LOWER_U => Self::parse_json_unicode(bytes, pos)?,
                    _ => return Err(EngramError::CorruptData(ERR_JSON_ESCAPE.to_string())),
                };
                out.push(decoded);
                continue;
            }
            if byte <= CTRL_MAX {
                return Err(EngramError::CorruptData(ERR_JSON_CONTROL.to_string()));
            }
            if byte <= ASCII_MAX {
                out.push(char::from(byte));
                *pos += 1;
                continue;
            }
            let ch: char = line
                .get(*pos..)
                .and_then(|rest: &str| rest.chars().next())
                .ok_or(EngramError::InvalidUtf8)?;
            out.push(ch);
            *pos += ch.len_utf8();
        }
        Err(EngramError::CorruptData(ERR_JSON_UNCLOSED.to_string()))
    }

    /// Decodes a `\uXXXX` escape (and mandatory trailing low surrogate for high surrogates).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 line bytes.
    /// - `&mut usize` - Cursor positioned immediately after `\u`; updated past the escape.
    ///
    /// # Returns
    ///
    /// - `EngramResult<char>` - Decoded Unicode scalar value or [`EngramError::CorruptData`].
    fn parse_json_unicode(bytes: &[u8], pos: &mut usize) -> EngramResult<char> {
        let unit: u16 = Self::parse_hex_u16(bytes, pos)?;
        if (HIGH_SURROGATE_MIN..=HIGH_SURROGATE_MAX).contains(&unit) {
            Self::expect_byte(bytes, pos, BYTE_BACKSLASH, ERR_JSON_UNICODE)?;
            Self::expect_byte(bytes, pos, BYTE_LOWER_U, ERR_JSON_UNICODE)?;
            let low: u16 = Self::parse_hex_u16(bytes, pos)?;
            if !(LOW_SURROGATE_MIN..=LOW_SURROGATE_MAX).contains(&low) {
                return Err(EngramError::CorruptData(ERR_JSON_UNICODE.to_string()));
            }
            let high_part: u32 = u32::from(unit - HIGH_SURROGATE_MIN) << SURROGATE_SHIFT;
            let low_part: u32 = u32::from(low - LOW_SURROGATE_MIN);
            let scalar: u32 = SUPPLEMENTARY_BASE + high_part + low_part;
            return char::from_u32(scalar).ok_or(EngramError::CorruptData(String::new()));
        }
        if (LOW_SURROGATE_MIN..=LOW_SURROGATE_MAX).contains(&unit) {
            return Err(EngramError::CorruptData(ERR_JSON_UNICODE.to_string()));
        }
        char::from_u32(u32::from(unit)).ok_or(EngramError::CorruptData(String::new()))
    }

    /// Reads four ASCII hexadecimal digits into a UTF-16 code unit.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 line bytes.
    /// - `&mut usize` - Cursor advanced by four bytes on success.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u16>` - Parsed 16-bit code unit or [`EngramError::CorruptData`].
    fn parse_hex_u16(bytes: &[u8], pos: &mut usize) -> EngramResult<u16> {
        let mut value: u16 = 0;
        for _ in 0..HEX_ESCAPE_DIGITS {
            let byte: u8 = Self::next_byte(bytes, pos, ERR_JSON_UNICODE)?;
            let digit: u16 = if byte.is_ascii_digit() {
                u16::from(byte - BYTE_ZERO)
            } else if (BYTE_LOWER_A..=BYTE_LOWER_F).contains(&byte) {
                u16::from(byte - BYTE_LOWER_A + HEX_ALPHA_BASE)
            } else if (BYTE_UPPER_A..=BYTE_UPPER_F).contains(&byte) {
                u16::from(byte - BYTE_UPPER_A + HEX_ALPHA_BASE)
            } else {
                return Err(EngramError::CorruptData(ERR_JSON_UNICODE.to_string()));
            };
            value = (value << HEX_NIBBLE_SHIFT) | digit;
        }
        Ok(value)
    }

    /// Parses a strict RFC-8259 signed integer (`i64`) rejecting leading zeros and floats.
    ///
    /// # Arguments
    ///
    /// - `&str` - Full UTF-8 source line.
    /// - `&mut usize` - Cursor positioned at `-` or the first digit; updated past the integer.
    ///
    /// # Returns
    ///
    /// - `EngramResult<i64>` - Parsed signed 64-bit integer or [`EngramError::CorruptData`].
    fn parse_json_int(line: &str, pos: &mut usize) -> EngramResult<i64> {
        let bytes: &[u8] = line.as_bytes();
        let start: usize = *pos;
        if bytes.get(*pos).copied() == Some(BYTE_MINUS) {
            *pos += 1;
        }
        match bytes.get(*pos).copied() {
            Some(BYTE_ZERO) => {
                *pos += 1;
            }
            Some(byte) if byte.is_ascii_digit() => {
                *pos += 1;
                while bytes.get(*pos).is_some_and(|b: &u8| b.is_ascii_digit()) {
                    *pos += 1;
                }
            }
            _ => return Err(EngramError::CorruptData(ERR_JSON_INT.to_string())),
        }
        if let Some(next) = bytes.get(*pos).copied()
            && (next.is_ascii_digit()
                || next == BYTE_DOT
                || next == BYTE_LOWER_E
                || next == BYTE_UPPER_E)
        {
            return Err(EngramError::CorruptData(ERR_JSON_INT.to_string()));
        }
        let token: &str = &line[start..*pos];
        token
            .parse::<i64>()
            .map_err(|_: ParseIntError| EngramError::CorruptData(ERR_JSON_INT.to_string()))
    }

    /// Checks whether `byte` is RFC-8259 ASCII whitespace (`0x20`, `0x09`, `0x0A`, `0x0D`).
    ///
    /// # Arguments
    ///
    /// - `u8` - Byte value to inspect.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `byte` is space, tab, line feed, or carriage return.
    fn is_json_ws(byte: u8) -> bool {
        [BYTE_SPACE, BYTE_TAB, BYTE_LF, BYTE_CR].contains(&byte)
    }

    /// Advances `pos` past RFC-8259 ASCII whitespace (`0x20`, `0x09`, `0x0A`, `0x0D`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 line bytes.
    /// - `&mut usize` - Cursor updated to the first non-whitespace byte.
    fn skip_json_ws(bytes: &[u8], pos: &mut usize) {
        while let Some(byte) = bytes.get(*pos).copied() {
            if Self::is_json_ws(byte) {
                *pos += 1;
            } else {
                break;
            }
        }
    }

    /// Consumes a single byte if it equals `expected`, otherwise returns `CorruptData`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 line bytes.
    /// - `&mut usize` - Cursor advanced by one byte on match.
    /// - `u8` - Required byte value.
    /// - `&str` - Error description used on mismatch or EOF.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - Unit result or [`EngramError::CorruptData`].
    fn expect_byte(bytes: &[u8], pos: &mut usize, expected: u8, message: &str) -> EngramResult<()> {
        if bytes.get(*pos).copied() == Some(expected) {
            *pos += 1;
            Ok(())
        } else {
            Err(EngramError::CorruptData(message.to_string()))
        }
    }

    /// Reads and advances past the next byte, returning `CorruptData` on EOF.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 line bytes.
    /// - `&mut usize` - Cursor advanced by one byte on success.
    /// - `&str` - Error description used on EOF.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u8>` - Consumed byte or [`EngramError::CorruptData`].
    fn next_byte(bytes: &[u8], pos: &mut usize, message: &str) -> EngramResult<u8> {
        let byte: u8 = bytes
            .get(*pos)
            .copied()
            .ok_or_else(|| EngramError::CorruptData(message.to_string()))?;
        *pos += 1;
        Ok(byte)
    }

    /// Ensures a parsed record text field is not empty after trimming whitespace.
    ///
    /// # Arguments
    ///
    /// - `String` - Candidate field value.
    ///
    /// # Returns
    ///
    /// - `EngramResult<String>` - Original unmodified string or [`EngramError::CorruptData`].
    fn validate_non_empty(value: String) -> EngramResult<String> {
        if value.trim().is_empty() {
            return Err(EngramError::CorruptData(ERR_EMPTY_FIELD.to_string()));
        }
        Ok(value)
    }
}
