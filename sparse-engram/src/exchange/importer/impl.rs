use super::*;

/// Owned conversion helper for [`BorrowedRecord`].
impl BorrowedRecord<'_> {
    /// Converts this borrowed record into an owned [`ExchangeRecord`], reusing owned buffers.
    ///
    /// # Returns
    ///
    /// - `ExchangeRecord` - Owned record carrying identical field values.
    fn into_owned(self) -> ExchangeRecord {
        match self {
            Self::Triple {
                subject,
                relation,
                object,
            } => ExchangeRecord::Triple {
                subject: subject.into_owned(),
                relation: relation.into_owned(),
                object: object.into_owned(),
            },
            Self::Text { text } => ExchangeRecord::Text {
                text: text.into_owned(),
            },
            Self::Labelled { label, text } => ExchangeRecord::Labelled {
                label: label.into_owned(),
                text: text.into_owned(),
            },
            Self::Symbol { symbol } => ExchangeRecord::Symbol {
                symbol: symbol.into_owned(),
            },
            Self::Scalar {
                channel,
                value_milli,
            } => ExchangeRecord::Scalar {
                channel: channel.into_owned(),
                value_milli,
            },
        }
    }
}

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
    /// - `Result<(Vec<ExchangeRecord>, usize), EngramError>` - Parsed records and skipped-line count.
    pub fn read_records<R>(
        reader: R,
        options: ImportOptions,
    ) -> Result<(Vec<ExchangeRecord>, usize), EngramError>
    where
        R: BufRead,
    {
        let mut records: Vec<ExchangeRecord> = Vec::new();
        let skipped: usize =
            Self::for_each_record_reader(reader, options, |record: BorrowedRecord<'_>| {
                records.push(record.into_owned());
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
    /// - `Result<ImportReport, EngramError>` - Per-kind ingestion counts and skipped-line count.
    pub fn import_reader<R>(
        brain: &mut EngramBrain,
        reader: R,
        options: ImportOptions,
    ) -> Result<ImportReport, EngramError>
    where
        R: BufRead,
    {
        let mut report: ImportReport = ImportReport::default();
        let skipped_lines: usize =
            Self::for_each_record_reader(reader, options, |record: BorrowedRecord<'_>| {
                Self::ingest_record(brain, &mut report, record)
            })?;
        Ok(Self::finalize_report(report, skipped_lines))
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
    /// - `Result<ImportReport, EngramError>` - Per-kind ingestion counts and skipped-line count.
    pub fn import_file<P>(
        brain: &mut EngramBrain,
        path: P,
        options: ImportOptions,
    ) -> Result<ImportReport, EngramError>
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
    /// - `Result<ImportReport, EngramError>` - Per-kind ingestion counts and skipped-line count.
    pub fn import_str(
        brain: &mut EngramBrain,
        input: &str,
        options: ImportOptions,
    ) -> Result<ImportReport, EngramError> {
        let max_line_bytes: usize = Self::validate_max_line_bytes(options)?;
        let mut report: ImportReport = ImportReport::default();
        let mut skipped_lines: usize = 0;
        let mut accepted_records: usize = 0;
        for raw in input.split_inclusive(CHAR_LF) {
            if raw.len() > max_line_bytes {
                return Err(EngramError::PayloadTooLarge(
                    max_line_bytes.saturating_add(1),
                ));
            }
            let without_lf: &str = raw.strip_suffix(CHAR_LF).unwrap_or(raw);
            let line: &str = without_lf.strip_suffix(CHAR_CR).unwrap_or(without_lf);
            Self::process_line(
                line,
                options,
                &mut skipped_lines,
                &mut accepted_records,
                &mut |record: BorrowedRecord<'_>| Self::ingest_record(brain, &mut report, record),
            )?;
        }
        Ok(Self::finalize_report(report, skipped_lines))
    }

    /// Validates that `options.max_line_bytes` is at least one byte.
    ///
    /// # Arguments
    ///
    /// - `ImportOptions` - Import configuration to validate.
    ///
    /// # Returns
    ///
    /// - `Result<usize, EngramError>` - Validated maximum line byte length or [`EngramError::InvalidConfig`].
    fn validate_max_line_bytes(options: ImportOptions) -> Result<usize, EngramError> {
        let max_line_bytes: usize = options.get_max_line_bytes();
        if max_line_bytes == 0 {
            return Err(EngramError::InvalidConfig(ERR_ZERO_LINE_BYTES.to_string()));
        }
        Ok(max_line_bytes)
    }

    /// Applies skipped and total record counts to a populated [`ImportReport`].
    ///
    /// # Arguments
    ///
    /// - `ImportReport` - Report containing per-kind ingested counts.
    /// - `usize` - Number of skipped blank, comment, or invalid lines.
    ///
    /// # Returns
    ///
    /// - `ImportReport` - Completed report with `skipped_lines` and `total_records` populated.
    fn finalize_report(mut report: ImportReport, skipped_lines: usize) -> ImportReport {
        let total: usize = report.get_triples()
            + report.get_texts()
            + report.get_labelled()
            + report.get_symbols()
            + report.get_scalars();
        report.set_skipped_lines(skipped_lines);
        report.set_total_records(total);
        report
    }

    /// Ingests a single borrowed record directly into `brain` and increments its counter in `report`.
    ///
    /// # Arguments
    ///
    /// - `&mut EngramBrain` - Target brain updated in place.
    /// - `&mut ImportReport` - Running per-kind ingestion counts.
    /// - `BorrowedRecord<'_>` - Borrowed record to observe.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or brain observation error.
    fn ingest_record(
        brain: &mut EngramBrain,
        report: &mut ImportReport,
        record: BorrowedRecord<'_>,
    ) -> Result<(), EngramError> {
        match record {
            BorrowedRecord::Triple {
                subject,
                relation,
                object,
            } => {
                let _: ObservationReport = brain.observe_triple(&subject, &relation, &object)?;
                *report.get_mut_triples() += 1;
            }
            BorrowedRecord::Text { text } => {
                let _: ObservationReport = brain.observe_text(&text)?;
                *report.get_mut_texts() += 1;
            }
            BorrowedRecord::Labelled { label, text } => {
                let _: ObservationReport = brain.observe_labelled_text(&text, &label)?;
                *report.get_mut_labelled() += 1;
            }
            BorrowedRecord::Symbol { symbol } => {
                let _: ObservationReport = brain.observe_symbol(&symbol)?;
                *report.get_mut_symbols() += 1;
            }
            BorrowedRecord::Scalar {
                channel,
                value_milli,
            } => {
                let _: ObservationReport = brain.observe_scalar(&channel, value_milli)?;
                *report.get_mut_scalars() += 1;
            }
        }
        Ok(())
    }

    /// Reads bounded lines from `reader`, parses each data line, and invokes `on_record`.
    ///
    /// # Arguments
    ///
    /// - `R` - Buffered input stream.
    /// - `ImportOptions` - Format, line/record bounds, and error-handling settings.
    /// - `F` - Fallible callback receiving each accepted borrowed record.
    ///
    /// # Returns
    ///
    /// - `Result<usize, EngramError>` - Total number of skipped lines.
    fn for_each_record_reader<R, F>(
        mut reader: R,
        options: ImportOptions,
        mut on_record: F,
    ) -> Result<usize, EngramError>
    where
        R: BufRead,
        F: for<'a> FnMut(BorrowedRecord<'a>) -> Result<(), EngramError>,
    {
        let max_line_bytes: usize = Self::validate_max_line_bytes(options)?;
        let read_limit: u64 = (max_line_bytes as u64).saturating_add(1);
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
            Self::process_line(
                line,
                options,
                &mut skipped_lines,
                &mut accepted_records,
                &mut on_record,
            )?;
        }
        Ok(skipped_lines)
    }

    /// Parses one line stripped of `\r\n`, updates skip/accept counters, and invokes `on_record`.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Single UTF-8 line stripped of trailing `\r\n`.
    /// - `ImportOptions` - Format, record bound, and error-handling settings.
    /// - `&mut usize` - Running skipped-line counter.
    /// - `&mut usize` - Running accepted-record counter.
    /// - `&mut F` - Fallible callback receiving the accepted borrowed record.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or parse/limit/callback error.
    fn process_line<'a, F>(
        line: &'a str,
        options: ImportOptions,
        skipped_lines: &mut usize,
        accepted_records: &mut usize,
        on_record: &mut F,
    ) -> Result<(), EngramError>
    where
        F: FnMut(BorrowedRecord<'a>) -> Result<(), EngramError>,
    {
        let format: DataFormat = options.get_format();
        let is_ignorable: bool = match format {
            DataFormat::Tsv => line.trim().is_empty() || line.trim_start().starts_with(CHAR_HASH),
            DataFormat::Jsonl => line.bytes().all(Self::is_json_ws),
        };
        if is_ignorable {
            *skipped_lines += 1;
            return Ok(());
        }
        let parsed: Result<BorrowedRecord<'a>, EngramError> = match format {
            DataFormat::Tsv => Self::parse_tsv_line(line),
            DataFormat::Jsonl => Self::parse_jsonl_line(line),
        };
        let record: BorrowedRecord<'a> = match parsed {
            Ok(item) => item,
            Err(_) if options.get_skip_invalid() => {
                *skipped_lines += 1;
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        if *accepted_records >= options.get_max_records() {
            return Err(EngramError::CorruptData(ERR_MAX_RECORDS.to_string()));
        }
        on_record(record)?;
        *accepted_records += 1;
        Ok(())
    }

    /// Parses a single non-empty, non-comment TSV line into a [`BorrowedRecord`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Single UTF-8 line stripped of trailing `\r\n`.
    ///
    /// # Returns
    ///
    /// - `Result<BorrowedRecord<'_>, EngramError>` - Parsed record or [`EngramError::CorruptData`].
    fn parse_tsv_line(line: &str) -> Result<BorrowedRecord<'_>, EngramError> {
        let (kind, rest): (&str, &str) = Self::split_tsv_col(line)?;
        match kind {
            KIND_TRIPLE => {
                let (raw_subject, tail): (&str, &str) = Self::split_tsv_col(rest)?;
                let (raw_relation, tail_object): (&str, &str) = Self::split_tsv_col(tail)?;
                let raw_object: &str = Self::last_tsv_col(tail_object)?;
                Ok(BorrowedRecord::Triple {
                    subject: Self::parse_tsv_field(raw_subject)?,
                    relation: Self::parse_tsv_field(raw_relation)?,
                    object: Self::parse_tsv_field(raw_object)?,
                })
            }
            KIND_TEXT => Ok(BorrowedRecord::Text {
                text: Self::parse_tsv_field(Self::last_tsv_col(rest)?)?,
            }),
            KIND_LABELLED => {
                let (raw_label, tail_text): (&str, &str) = Self::split_tsv_col(rest)?;
                let raw_text: &str = Self::last_tsv_col(tail_text)?;
                Ok(BorrowedRecord::Labelled {
                    label: Self::parse_tsv_field(raw_label)?,
                    text: Self::parse_tsv_field(raw_text)?,
                })
            }
            KIND_SYMBOL => Ok(BorrowedRecord::Symbol {
                symbol: Self::parse_tsv_field(Self::last_tsv_col(rest)?)?,
            }),
            KIND_SCALAR => {
                let (raw_channel, tail_value): (&str, &str) = Self::split_tsv_col(rest)?;
                let raw_value: &str = Self::last_tsv_col(tail_value)?;
                let channel: Cow<'_, str> = Self::parse_tsv_field(raw_channel)?;
                let value_milli: i64 = raw_value.parse::<i64>().map_err(|_: ParseIntError| {
                    EngramError::CorruptData(ERR_TSV_SCALAR.to_string())
                })?;
                Ok(BorrowedRecord::Scalar {
                    channel,
                    value_milli,
                })
            }
            _ => Err(EngramError::CorruptData(ERR_UNKNOWN_KIND.to_string())),
        }
    }

    /// Splits a TSV remainder at its next tab separator, failing on missing columns.
    ///
    /// # Arguments
    ///
    /// - `&str` - Remaining unparsed TSV slice.
    ///
    /// # Returns
    ///
    /// - `Result<(&str, &str), EngramError>` - Leading column and trailing remainder.
    fn split_tsv_col(rest: &str) -> Result<(&str, &str), EngramError> {
        rest.split_once(CHAR_TAB)
            .ok_or_else(|| EngramError::CorruptData(ERR_TSV_COLUMNS.to_string()))
    }

    /// Verifies that the final TSV column contains no extra tab separator.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate final TSV column slice.
    ///
    /// # Returns
    ///
    /// - `Result<&str, EngramError>` - Original column slice or [`EngramError::CorruptData`].
    fn last_tsv_col(col: &str) -> Result<&str, EngramError> {
        if col.as_bytes().contains(&BYTE_TAB) {
            return Err(EngramError::CorruptData(ERR_TSV_COLUMNS.to_string()));
        }
        Ok(col)
    }

    /// Unescapes a raw TSV field and ensures it is not empty or whitespace-only.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw tab-delimited TSV field slice.
    ///
    /// # Returns
    ///
    /// - `Result<Cow<'_, str>, EngramError>` - Validated field or [`EngramError::CorruptData`].
    fn parse_tsv_field(raw: &str) -> Result<Cow<'_, str>, EngramError> {
        Self::validate_non_empty(Self::unescape_tsv(raw)?)
    }

    /// Unescapes a single raw TSV field supporting only `\\`, `\t`, `\n`, and `\r`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw tab-delimited TSV field slice.
    ///
    /// # Returns
    ///
    /// - `Result<Cow<'_, str>, EngramError>` - Borrowed slice when unescaped, or owned decoded string.
    fn unescape_tsv(raw: &str) -> Result<Cow<'_, str>, EngramError> {
        let bytes: &[u8] = raw.as_bytes();
        let Some(first) = bytes.iter().position(|byte: &u8| *byte == BYTE_BACKSLASH) else {
            return Ok(Cow::Borrowed(raw));
        };
        let mut out: String = String::with_capacity(raw.len());
        out.push_str(&raw[..first]);
        let mut idx: usize = first;
        loop {
            idx += 1;
            let escaped: char = match bytes.get(idx).copied() {
                Some(BYTE_BACKSLASH) => CHAR_BACKSLASH,
                Some(BYTE_LOWER_T) => CHAR_TAB,
                Some(BYTE_LOWER_N) => CHAR_LF,
                Some(BYTE_LOWER_R) => CHAR_CR,
                _ => return Err(EngramError::CorruptData(ERR_TSV_ESCAPE.to_string())),
            };
            idx += 1;
            out.push(escaped);
            let chunk_start: usize = idx;
            if let Some(rel) = bytes[chunk_start..]
                .iter()
                .position(|byte: &u8| *byte == BYTE_BACKSLASH)
            {
                idx = chunk_start + rel;
                out.push_str(&raw[chunk_start..idx]);
            } else {
                out.push_str(&raw[chunk_start..]);
                return Ok(Cow::Owned(out));
            }
        }
    }

    /// Parses a single non-empty JSONL line as a flat RFC-8259 object into a [`BorrowedRecord`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Single UTF-8 line stripped of trailing `\r\n`.
    ///
    /// # Returns
    ///
    /// - `Result<BorrowedRecord<'_>, EngramError>` - Parsed record or [`EngramError::CorruptData`].
    fn parse_jsonl_line(line: &str) -> Result<BorrowedRecord<'_>, EngramError> {
        let bytes: &[u8] = line.as_bytes();
        let mut pos: usize = 0;
        Self::skip_json_ws(bytes, &mut pos);
        Self::expect_byte(bytes, &mut pos, BYTE_LBRACE, ERR_JSON_OBJECT)?;
        Self::skip_json_ws(bytes, &mut pos);
        let mut fields: JsonFields<'_> = JsonFields::default();
        if bytes.get(pos).copied() == Some(BYTE_RBRACE) {
            pos += 1;
        } else {
            loop {
                Self::expect_byte(bytes, &mut pos, BYTE_QUOTE, ERR_JSON_SYNTAX)?;
                let key: Cow<'_, str> = Self::parse_json_string(line, &mut pos)?;
                Self::skip_json_ws(bytes, &mut pos);
                Self::expect_byte(bytes, &mut pos, BYTE_COLON, ERR_JSON_SYNTAX)?;
                Self::skip_json_ws(bytes, &mut pos);
                Self::parse_json_field(&mut fields, key.as_ref(), line, &mut pos)?;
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
        Self::extract_json_record(fields)
    }

    /// Parses the value for a single JSON object key into the matching slot of `fields`.
    ///
    /// # Arguments
    ///
    /// - `&mut JsonFields<'a>` - Destination stack struct of known record fields.
    /// - `&str` - Decoded JSON object key name.
    /// - `&'a str` - Full UTF-8 source line.
    /// - `&mut usize` - Cursor positioned at the start of the JSON value; updated past it.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or [`EngramError::CorruptData`].
    fn parse_json_field<'a>(
        fields: &mut JsonFields<'a>,
        key: &str,
        line: &'a str,
        pos: &mut usize,
    ) -> Result<(), EngramError> {
        if key == KEY_VALUE_MILLI {
            if fields.value_milli.is_some() {
                return Err(EngramError::CorruptData(ERR_JSON_DUPLICATE_KEY.to_string()));
            }
            fields.value_milli = Some(Self::parse_json_int(line, pos)?);
            fields.count += 1;
            return Ok(());
        }
        let slot: &mut Option<Cow<'a, str>> = match key {
            KEY_KIND => &mut fields.kind,
            KEY_SUBJECT => &mut fields.subject,
            KEY_RELATION => &mut fields.relation,
            KEY_OBJECT => &mut fields.object,
            KEY_TEXT => &mut fields.text,
            KEY_LABEL => &mut fields.label,
            KEY_SYMBOL => &mut fields.symbol,
            KEY_CHANNEL => &mut fields.channel,
            _ => return Err(EngramError::CorruptData(ERR_JSON_EXTRA_KEY.to_string())),
        };
        if slot.is_some() {
            return Err(EngramError::CorruptData(ERR_JSON_DUPLICATE_KEY.to_string()));
        }
        Self::expect_byte(line.as_bytes(), pos, BYTE_QUOTE, ERR_JSON_FIELD)?;
        *slot = Some(Self::parse_json_string(line, pos)?);
        fields.count += 1;
        Ok(())
    }

    /// Converts parsed [`JsonFields`] into a strictly validated [`BorrowedRecord`].
    ///
    /// # Arguments
    ///
    /// - `JsonFields<'a>` - Parsed flat JSON object fields.
    ///
    /// # Returns
    ///
    /// - `Result<BorrowedRecord<'a>, EngramError>` - Validated record or [`EngramError::CorruptData`].
    fn extract_json_record<'a>(fields: JsonFields<'a>) -> Result<BorrowedRecord<'a>, EngramError> {
        let kind: Cow<'a, str> = Self::require_json_field(fields.kind)?;
        let (record, expected): (BorrowedRecord<'a>, usize) = match kind.as_ref() {
            KIND_TRIPLE => (
                BorrowedRecord::Triple {
                    subject: Self::require_json_text(fields.subject)?,
                    relation: Self::require_json_text(fields.relation)?,
                    object: Self::require_json_text(fields.object)?,
                },
                COLS_TRIPLE,
            ),
            KIND_TEXT => (
                BorrowedRecord::Text {
                    text: Self::require_json_text(fields.text)?,
                },
                COLS_TEXT,
            ),
            KIND_LABELLED => (
                BorrowedRecord::Labelled {
                    label: Self::require_json_text(fields.label)?,
                    text: Self::require_json_text(fields.text)?,
                },
                COLS_LABELLED,
            ),
            KIND_SYMBOL => (
                BorrowedRecord::Symbol {
                    symbol: Self::require_json_text(fields.symbol)?,
                },
                COLS_SYMBOL,
            ),
            KIND_SCALAR => (
                BorrowedRecord::Scalar {
                    channel: Self::require_json_text(fields.channel)?,
                    value_milli: Self::require_json_field(fields.value_milli)?,
                },
                COLS_SCALAR,
            ),
            _ => return Err(EngramError::CorruptData(ERR_UNKNOWN_KIND.to_string())),
        };
        if fields.count != expected {
            return Err(EngramError::CorruptData(ERR_JSON_EXTRA_KEY.to_string()));
        }
        Ok(record)
    }

    /// Unwraps a required JSON field slot or returns [`ERR_JSON_FIELD`].
    ///
    /// # Arguments
    ///
    /// - `Option<T>` - Candidate parsed field slot.
    ///
    /// # Returns
    ///
    /// - `Result<T, EngramError>` - Present field value or [`EngramError::CorruptData`].
    fn require_json_field<T>(value: Option<T>) -> Result<T, EngramError> {
        value.ok_or_else(|| EngramError::CorruptData(ERR_JSON_FIELD.to_string()))
    }

    /// Unwraps a required JSON string slot and ensures it is not empty or whitespace-only.
    ///
    /// # Arguments
    ///
    /// - `Option<Cow<'_, str>>` - Candidate parsed string slot.
    ///
    /// # Returns
    ///
    /// - `Result<Cow<'_, str>, EngramError>` - Validated field value or [`EngramError::CorruptData`].
    fn require_json_text(value: Option<Cow<'_, str>>) -> Result<Cow<'_, str>, EngramError> {
        Self::validate_non_empty(Self::require_json_field(value)?)
    }

    /// Parses the body of an RFC-8259 JSON string including UTF-16 surrogate pairs.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Full UTF-8 source line.
    /// - `&mut usize` - Cursor immediately after the opening quote; updated past the closing quote.
    ///
    /// # Returns
    ///
    /// - `Result<Cow<'a, str>, EngramError>` - Borrowed slice when unescaped, or owned decoded string.
    fn parse_json_string<'a>(line: &'a str, pos: &mut usize) -> Result<Cow<'a, str>, EngramError> {
        let bytes: &[u8] = line.as_bytes();
        let start: usize = *pos;
        let mut out: Option<String> = None;
        let mut chunk_start: usize = start;
        while let Some(&byte) = bytes.get(*pos) {
            if byte == BYTE_QUOTE {
                let end: usize = *pos;
                *pos += 1;
                return match out {
                    Some(mut owned) => {
                        owned.push_str(&line[chunk_start..end]);
                        Ok(Cow::Owned(owned))
                    }
                    None => Ok(Cow::Borrowed(&line[start..end])),
                };
            }
            if byte == BYTE_BACKSLASH {
                let owned: &mut String = out.get_or_insert_with(String::new);
                owned.push_str(&line[chunk_start..*pos]);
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
                owned.push(decoded);
                chunk_start = *pos;
                continue;
            }
            if byte <= CTRL_MAX {
                return Err(EngramError::CorruptData(ERR_JSON_CONTROL.to_string()));
            }
            *pos += 1;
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
    /// - `Result<char, EngramError>` - Decoded Unicode scalar value or [`EngramError::CorruptData`].
    fn parse_json_unicode(bytes: &[u8], pos: &mut usize) -> Result<char, EngramError> {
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
    /// - `Result<u16, EngramError>` - Parsed 16-bit code unit or [`EngramError::CorruptData`].
    fn parse_hex_u16(bytes: &[u8], pos: &mut usize) -> Result<u16, EngramError> {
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
    /// - `Result<i64, EngramError>` - Parsed signed 64-bit integer or [`EngramError::CorruptData`].
    fn parse_json_int(line: &str, pos: &mut usize) -> Result<i64, EngramError> {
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
    /// - `Result<(), EngramError>` - Unit result or [`EngramError::CorruptData`].
    fn expect_byte(
        bytes: &[u8],
        pos: &mut usize,
        expected: u8,
        message: &str,
    ) -> Result<(), EngramError> {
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
    /// - `Result<u8, EngramError>` - Consumed byte or [`EngramError::CorruptData`].
    fn next_byte(bytes: &[u8], pos: &mut usize, message: &str) -> Result<u8, EngramError> {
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
    /// - `Cow<'_, str>` - Candidate field value.
    ///
    /// # Returns
    ///
    /// - `Result<Cow<'_, str>, EngramError>` - Original unmodified value or [`EngramError::CorruptData`].
    fn validate_non_empty(value: Cow<'_, str>) -> Result<Cow<'_, str>, EngramError> {
        if value.trim().is_empty() {
            return Err(EngramError::CorruptData(ERR_EMPTY_FIELD.to_string()));
        }
        Ok(value)
    }
}
