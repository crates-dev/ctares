use super::*;

/// Serialization and brain export methods on [`DataExporter`].
impl DataExporter {
    /// Serializes a slice of records into `writer` using `format`, ending each line with `\n`.
    ///
    /// # Arguments
    ///
    /// - `W` - Destination byte writer.
    /// - `&[ExchangeRecord]` - Ordered slice of records to serialize.
    /// - `DataFormat` - Target line-oriented format.
    ///
    /// # Returns
    ///
    /// - `Result<usize, EngramError>` - Number of records written before flushing.
    pub fn write_records<W>(
        mut writer: W,
        records: &[ExchangeRecord],
        format: DataFormat,
    ) -> Result<usize, EngramError>
    where
        W: Write,
    {
        for record in records {
            Self::write_record(&mut writer, record, format)?;
        }
        writer.flush()?;
        Ok(records.len())
    }

    /// Exports a brain's exportable knowledge to `writer` in canonical deterministic order.
    ///
    /// Semantic triples are sorted lexicographically by resolved `(subject, relation, object)`.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Source brain to export.
    /// - `W` - Destination byte writer.
    /// - `ExportOptions` - Format and payload-filtering configuration.
    ///
    /// # Returns
    ///
    /// - `Result<ExportReport, EngramError>` - Per-kind record counts emitted before flushing.
    pub fn export_writer<W>(
        brain: &EngramBrain,
        mut writer: W,
        options: ExportOptions,
    ) -> Result<ExportReport, EngramError>
    where
        W: Write,
    {
        let format: DataFormat = options.get_format();
        let lexicon: &Lexicon = brain.get_lexicon();
        let mut triples: usize = 0;
        let mut texts: usize = 0;
        let mut symbols: usize = 0;
        let mut scalars: usize = 0;
        if options.get_include_triples() {
            let facts: &BTreeMap<(u32, u32, u32), SemanticFact> = brain.get_neocortex().get_facts();
            let include_hypotheses: bool = options.get_include_hypotheses();
            let mut resolved_triples: Vec<(&str, &str, &str)> = Vec::with_capacity(facts.len());
            for fact in facts.values() {
                if fact.get_status() == FactStatus::Hypothesis && !include_hypotheses {
                    continue;
                }
                let subject: &str = Self::resolve_symbol(lexicon, fact.get_subject())?;
                let relation: &str = Self::resolve_symbol(lexicon, fact.get_relation())?;
                let object: &str = Self::resolve_symbol(lexicon, fact.get_object())?;
                resolved_triples.push((subject, relation, object));
            }
            resolved_triples.sort_unstable();
            for (subject, relation, object) in resolved_triples {
                Self::write_triple(&mut writer, format, subject, relation, object)?;
                triples += 1;
            }
        }
        if Self::needs_episodes(options) {
            let hippocampus: &Hippocampus = brain.get_hippocampus();
            for episode in hippocampus.get_episodes().values() {
                match episode.get_payload() {
                    EpisodePayload::Text(id) if options.get_include_texts() => {
                        let text: &str = Self::resolve_symbol(lexicon, id)?;
                        Self::write_text(&mut writer, format, text)?;
                        texts += 1;
                    }
                    EpisodePayload::Symbol(id) if options.get_include_symbols() => {
                        let symbol: &str = Self::resolve_symbol(lexicon, id)?;
                        Self::write_symbol(&mut writer, format, symbol)?;
                        symbols += 1;
                    }
                    EpisodePayload::Scalar {
                        channel,
                        value_milli,
                    } if options.get_include_scalars() => {
                        let name: &str = Self::resolve_symbol(lexicon, channel)?;
                        Self::write_scalar(&mut writer, format, name, value_milli)?;
                        scalars += 1;
                    }
                    _ => {}
                }
            }
        }
        writer.flush()?;
        let total_records: usize = triples + texts + symbols + scalars;
        Ok(ExportReport::new(
            triples,
            texts,
            symbols,
            scalars,
            total_records,
        ))
    }

    /// Exports a brain to `path` using a buffered file writer.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Source brain to export.
    /// - `P` - Destination filesystem path.
    /// - `ExportOptions` - Format and payload-filtering configuration.
    ///
    /// # Returns
    ///
    /// - `Result<ExportReport, EngramError>` - Per-kind record counts written to disk.
    pub fn export_file<P>(
        brain: &EngramBrain,
        path: P,
        options: ExportOptions,
    ) -> Result<ExportReport, EngramError>
    where
        P: AsRef<Path>,
    {
        let file: File = File::create(path)?;
        let writer: BufWriter<File> = BufWriter::new(file);
        Self::export_writer(brain, writer, options)
    }

    /// Exports a brain's exportable knowledge into a canonical UTF-8 [`String`].
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Source brain to export.
    /// - `ExportOptions` - Format and payload-filtering configuration.
    ///
    /// # Returns
    ///
    /// - `Result<String, EngramError>` - Serialized TSV or JSONL payload.
    pub fn export_string(
        brain: &EngramBrain,
        options: ExportOptions,
    ) -> Result<String, EngramError> {
        let triple_hint: usize = if options.get_include_triples() {
            brain.get_neocortex().get_facts().len()
        } else {
            0
        };
        let episode_hint: usize = if Self::needs_episodes(options) {
            brain.get_hippocampus().get_episodes().len()
        } else {
            0
        };
        let bytes_per_record: usize = match options.get_format() {
            DataFormat::Tsv => EST_TSV_RECORD_BYTES,
            DataFormat::Jsonl => EST_JSONL_RECORD_BYTES,
        };
        let capacity: usize = triple_hint
            .saturating_add(episode_hint)
            .saturating_mul(bytes_per_record);
        let mut buf: Vec<u8> = Vec::with_capacity(capacity);
        let _: ExportReport = Self::export_writer(brain, &mut buf, options)?;
        String::from_utf8(buf).ok().ok_or(EngramError::InvalidUtf8)
    }

    /// Returns whether any hippocampal episode payload kind is enabled in `options`.
    ///
    /// # Arguments
    ///
    /// - `ExportOptions` - Payload-filtering configuration.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when texts, symbols, or scalars are enabled.
    fn needs_episodes(options: ExportOptions) -> bool {
        options.get_include_texts()
            || options.get_include_symbols()
            || options.get_include_scalars()
    }

    /// Resolves a lexicon identifier into its stored string slice.
    ///
    /// # Arguments
    ///
    /// - `&Lexicon` - Lexicon storing canonical strings.
    /// - `u32` - Identifier to look up.
    ///
    /// # Returns
    ///
    /// - `Result<&str, EngramError>` - Resolved string slice or [`EngramError::UnknownSymbol`].
    fn resolve_symbol(lexicon: &Lexicon, id: u32) -> Result<&str, EngramError> {
        lexicon.resolve(id).ok_or(EngramError::UnknownSymbol(id))
    }

    /// Writes a single [`ExchangeRecord`] line in the selected format.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Destination byte writer.
    /// - `&ExchangeRecord` - Record to serialize.
    /// - `DataFormat` - Target line-oriented format.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or write error.
    fn write_record<W>(
        writer: &mut W,
        record: &ExchangeRecord,
        format: DataFormat,
    ) -> Result<(), EngramError>
    where
        W: Write,
    {
        match record {
            ExchangeRecord::Triple {
                subject,
                relation,
                object,
            } => Self::write_triple(writer, format, subject, relation, object),
            ExchangeRecord::Text { text } => Self::write_text(writer, format, text),
            ExchangeRecord::Labelled { label, text } => {
                Self::write_labelled(writer, format, label, text)
            }
            ExchangeRecord::Symbol { symbol } => Self::write_symbol(writer, format, symbol),
            ExchangeRecord::Scalar {
                channel,
                value_milli,
            } => Self::write_scalar(writer, format, channel, *value_milli),
        }
    }

    /// Writes a single relational triple line.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Destination byte writer.
    /// - `DataFormat` - Target line-oriented format.
    /// - `&str` - Subject symbol text.
    /// - `&str` - Relation symbol text.
    /// - `&str` - Object symbol text.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or write error.
    fn write_triple<W>(
        writer: &mut W,
        format: DataFormat,
        subject: &str,
        relation: &str,
        object: &str,
    ) -> Result<(), EngramError>
    where
        W: Write,
    {
        match format {
            DataFormat::Tsv => {
                writer.write_all(TSV_PREFIX_TRIPLE)?;
                Self::write_tsv_field(writer, subject)?;
                writer.write_all(TAB_SLICE)?;
                Self::write_tsv_field(writer, relation)?;
                writer.write_all(TAB_SLICE)?;
                Self::write_tsv_field(writer, object)?;
                writer.write_all(BYTE_NL)?;
            }
            DataFormat::Jsonl => {
                writer.write_all(JSON_PREFIX_TRIPLE)?;
                Self::write_json_string(writer, subject)?;
                writer.write_all(JSON_FIELD_RELATION)?;
                Self::write_json_string(writer, relation)?;
                writer.write_all(JSON_FIELD_OBJECT)?;
                Self::write_json_string(writer, object)?;
                writer.write_all(JSON_END)?;
            }
        }
        Ok(())
    }

    /// Writes a single text utterance line.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Destination byte writer.
    /// - `DataFormat` - Target line-oriented format.
    /// - `&str` - Utterance text.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or write error.
    fn write_text<W>(writer: &mut W, format: DataFormat, text: &str) -> Result<(), EngramError>
    where
        W: Write,
    {
        match format {
            DataFormat::Tsv => {
                writer.write_all(TSV_PREFIX_TEXT)?;
                Self::write_tsv_field(writer, text)?;
                writer.write_all(BYTE_NL)?;
            }
            DataFormat::Jsonl => {
                writer.write_all(JSON_PREFIX_TEXT)?;
                Self::write_json_string(writer, text)?;
                writer.write_all(JSON_END)?;
            }
        }
        Ok(())
    }

    /// Writes a single labelled text example line.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Destination byte writer.
    /// - `DataFormat` - Target line-oriented format.
    /// - `&str` - Class label text.
    /// - `&str` - Utterance text.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or write error.
    fn write_labelled<W>(
        writer: &mut W,
        format: DataFormat,
        label: &str,
        text: &str,
    ) -> Result<(), EngramError>
    where
        W: Write,
    {
        match format {
            DataFormat::Tsv => {
                writer.write_all(TSV_PREFIX_LABELLED)?;
                Self::write_tsv_field(writer, label)?;
                writer.write_all(TAB_SLICE)?;
                Self::write_tsv_field(writer, text)?;
                writer.write_all(BYTE_NL)?;
            }
            DataFormat::Jsonl => {
                writer.write_all(JSON_PREFIX_LABELLED)?;
                Self::write_json_string(writer, label)?;
                writer.write_all(JSON_FIELD_TEXT)?;
                Self::write_json_string(writer, text)?;
                writer.write_all(JSON_END)?;
            }
        }
        Ok(())
    }

    /// Writes a single symbol record line.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Destination byte writer.
    /// - `DataFormat` - Target line-oriented format.
    /// - `&str` - Symbol text.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or write error.
    fn write_symbol<W>(writer: &mut W, format: DataFormat, symbol: &str) -> Result<(), EngramError>
    where
        W: Write,
    {
        match format {
            DataFormat::Tsv => {
                writer.write_all(TSV_PREFIX_SYMBOL)?;
                Self::write_tsv_field(writer, symbol)?;
                writer.write_all(BYTE_NL)?;
            }
            DataFormat::Jsonl => {
                writer.write_all(JSON_PREFIX_SYMBOL)?;
                Self::write_json_string(writer, symbol)?;
                writer.write_all(JSON_END)?;
            }
        }
        Ok(())
    }

    /// Writes a single scalar reading line.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Destination byte writer.
    /// - `DataFormat` - Target line-oriented format.
    /// - `&str` - Scalar channel name.
    /// - `i64` - Signed value scaled by `1_000`.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or write error.
    fn write_scalar<W>(
        writer: &mut W,
        format: DataFormat,
        channel: &str,
        value_milli: i64,
    ) -> Result<(), EngramError>
    where
        W: Write,
    {
        match format {
            DataFormat::Tsv => {
                writer.write_all(TSV_PREFIX_SCALAR)?;
                Self::write_tsv_field(writer, channel)?;
                writeln!(writer, "\t{value_milli}")?;
            }
            DataFormat::Jsonl => {
                writer.write_all(JSON_PREFIX_SCALAR)?;
                Self::write_json_string(writer, channel)?;
                writer.write_all(JSON_FIELD_VALUE)?;
                write!(writer, "{value_milli}")?;
                writer.write_all(JSON_END)?;
            }
        }
        Ok(())
    }

    /// Writes a TSV field escaping `\`, `\t`, `\n`, and `\r`.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Destination byte writer.
    /// - `&str` - Unescaped field text.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or write error.
    fn write_tsv_field<W>(writer: &mut W, value: &str) -> Result<(), EngramError>
    where
        W: Write,
    {
        let bytes: &[u8] = value.as_bytes();
        let mut start: usize = 0;
        for (idx, byte) in bytes.iter().copied().enumerate() {
            let escaped: &[u8] = match byte {
                BYTE_BACKSLASH => ESC_BACKSLASH,
                BYTE_TAB => ESC_TAB,
                BYTE_LF => ESC_LF,
                BYTE_CR => ESC_CR,
                _ => continue,
            };
            writer.write_all(&bytes[start..idx])?;
            writer.write_all(escaped)?;
            start = idx + 1;
        }
        writer.write_all(&bytes[start..])?;
        Ok(())
    }

    /// Writes a double-quoted RFC-8259 JSON string escaping quotes, backslashes, and controls.
    ///
    /// # Arguments
    ///
    /// - `&mut W` - Destination byte writer.
    /// - `&str` - Unescaped string value.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - Unit result or write error.
    fn write_json_string<W>(writer: &mut W, value: &str) -> Result<(), EngramError>
    where
        W: Write,
    {
        writer.write_all(QUOTE_SLICE)?;
        let bytes: &[u8] = value.as_bytes();
        let mut start: usize = 0;
        for (idx, byte) in bytes.iter().copied().enumerate() {
            let escaped: Option<&[u8]> = match byte {
                BYTE_QUOTE => Some(ESC_QUOTE),
                BYTE_BACKSLASH => Some(ESC_BACKSLASH),
                BYTE_BS => Some(ESC_BS),
                BYTE_FF => Some(ESC_FF),
                BYTE_LF => Some(ESC_LF),
                BYTE_CR => Some(ESC_CR),
                BYTE_TAB => Some(ESC_TAB),
                _ => None,
            };
            if let Some(seq) = escaped {
                writer.write_all(&bytes[start..idx])?;
                writer.write_all(seq)?;
                start = idx + 1;
            } else if byte <= CTRL_MAX {
                writer.write_all(&bytes[start..idx])?;
                let hi: u8 = HEX_UPPER[(byte >> NIBBLE_SHIFT) as usize];
                let lo: u8 = HEX_UPPER[(byte & NIBBLE_MASK) as usize];
                let seq: [u8; 6] = [BYTE_BACKSLASH, BYTE_U_LOWER, BYTE_ZERO, BYTE_ZERO, hi, lo];
                writer.write_all(&seq)?;
                start = idx + 1;
            }
        }
        writer.write_all(&bytes[start..])?;
        writer.write_all(QUOTE_SLICE)?;
        Ok(())
    }
}
