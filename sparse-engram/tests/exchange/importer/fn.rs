use super::*;

struct CountingByteStream {
    byte: [u8; 1],
    remaining: usize,
    served: usize,
}

impl Read for CountingByteStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.remaining == 0 || buf.is_empty() {
            return Ok(0);
        }
        buf[0] = self.byte[0];
        self.remaining -= 1;
        self.served += 1;
        Ok(1)
    }
}

impl BufRead for CountingByteStream {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.remaining == 0 {
            return Ok(&[]);
        }
        Ok(&self.byte)
    }

    fn consume(&mut self, amt: usize) {
        let taken: usize = amt.min(self.remaining);
        self.remaining -= taken;
        self.served += taken;
    }
}

#[test]
fn tsv_round_trip_all_five_records_with_escapes_and_unicode() {
    let records: Vec<ExchangeRecord> = vec![
        ExchangeRecord::Triple {
            subject: "alpha\t1".to_string(),
            relation: "rel\\name".to_string(),
            object: "obj\nline\r2".to_string(),
        },
        ExchangeRecord::Text {
            text: "hello \"quoted\" \u{4E2D}\u{6587} \u{1F600}\tend".to_string(),
        },
        ExchangeRecord::Labelled {
            label: "weather\\warm".to_string(),
            text: "line1\nline2\r\nline3".to_string(),
        },
        ExchangeRecord::Symbol {
            symbol: "sym_\\t_literal".to_string(),
        },
        ExchangeRecord::Scalar {
            channel: "temp\tmin".to_string(),
            value_milli: i64::MIN,
        },
        ExchangeRecord::Scalar {
            channel: "temp_max".to_string(),
            value_milli: i64::MAX,
        },
    ];
    let mut encoded: Vec<u8> = Vec::new();
    let written: usize =
        DataExporter::write_records(&mut encoded, &records, DataFormat::Tsv).unwrap();
    assert_eq!(written, records.len());
    assert!(encoded.ends_with(b"\n"));
    let text: String = String::from_utf8(encoded).unwrap();
    let (decoded, skipped): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(text.as_bytes()), ImportOptions::default()).unwrap();
    assert_eq!(skipped, 0);
    assert_eq!(decoded, records);
    let with_noise: String = format!(
        "\r\n# leading comment\r\n   \t  \r\n  # indented comment\r\n{}# trailing comment\r\n\r\n",
        text.replace('\n', "\r\n")
    );
    let trimmed_no_final_nl: &str = with_noise.trim_end_matches("\r\n");
    let (decoded_noise, skipped_noise): (Vec<ExchangeRecord>, usize) = DataImporter::read_records(
        Cursor::new(trimmed_no_final_nl.as_bytes()),
        ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(skipped_noise, 5);
    assert_eq!(decoded_noise, records);
}

#[test]
fn jsonl_round_trip_all_five_records_with_escapes_and_surrogates() {
    let records: Vec<ExchangeRecord> = vec![
        ExchangeRecord::Triple {
            subject: "s/1\"a\\b".to_string(),
            relation: "r\tb".to_string(),
            object: "o\nc\rd".to_string(),
        },
        ExchangeRecord::Text {
            text: "\u{0000}\u{0007}\u{0008}\u{000C}\u{001F} \u{4E2D}\u{6587} \u{1F600}".to_string(),
        },
        ExchangeRecord::Labelled {
            label: "cls".to_string(),
            text: "val".to_string(),
        },
        ExchangeRecord::Symbol {
            symbol: "tok".to_string(),
        },
        ExchangeRecord::Scalar {
            channel: "lo".to_string(),
            value_milli: i64::MIN,
        },
        ExchangeRecord::Scalar {
            channel: "hi".to_string(),
            value_milli: i64::MAX,
        },
    ];
    let mut encoded: Vec<u8> = Vec::new();
    let written: usize =
        DataExporter::write_records(&mut encoded, &records, DataFormat::Jsonl).unwrap();
    assert_eq!(written, records.len());
    assert!(encoded.ends_with(b"\n"));
    let mut opts: ImportOptions = ImportOptions::default();
    opts.set_format(DataFormat::Jsonl);
    let (decoded, skipped): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(encoded), opts).unwrap();
    assert_eq!(skipped, 0);
    assert_eq!(decoded, records);
    let raw_jsonl: &str = concat!(
        "\r\n",
        "   \r\n",
        " { \"kind\" : \"text\" , \"text\" : \"\\/\\b\\f\\n\\r\\t\\\"\\\\\\u4e2d\\uD83D\\uDE00\" } \r\n",
        "{\"value_milli\":-0,\"channel\":\"zero\",\"kind\":\"scalar\"}\r\n",
        "{\"kind\":\"scalar\",\"channel\":\"min\",\"value_milli\":-9223372036854775808}"
    );
    let (parsed, parsed_skipped): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(raw_jsonl.as_bytes()), opts).unwrap();
    assert_eq!(parsed_skipped, 2);
    assert_eq!(
        parsed,
        vec![
            ExchangeRecord::Text {
                text: "/\u{0008}\u{000C}\n\r\t\"\\\u{4E2D}\u{1F600}".to_string(),
            },
            ExchangeRecord::Scalar {
                channel: "zero".to_string(),
                value_milli: 0,
            },
            ExchangeRecord::Scalar {
                channel: "min".to_string(),
                value_milli: i64::MIN,
            },
        ]
    );
}

#[test]
fn importer_rejects_malformed_tsv_and_respects_skip_invalid() {
    let bad_lines: [&str; 19] = [
        "unknown\ta",
        "triple\ta\tb",
        "triple\ta\tb\tc\td",
        "triple\t \tb\tc",
        "triple\ta\t\tc",
        "triple\ta\tb\t   ",
        "text",
        "text\ta\tb",
        "text\t   ",
        "labelled\tlbl",
        "labelled\tlbl\ttxt\textra",
        "labelled\t \ttxt",
        "symbol\t",
        "symbol\ta\tb",
        "scalar\tch",
        "scalar\tch\t1\textra",
        "scalar\tch\tnot_an_int",
        "scalar\tch\t9223372036854775808",
        "text\tbad\\xescape",
    ];
    let strict: ImportOptions = ImportOptions::default();
    for line in bad_lines {
        let res: Result<(Vec<ExchangeRecord>, usize), EngramError> =
            DataImporter::read_records(Cursor::new(line.as_bytes()), strict);
        assert!(matches!(res, Err(EngramError::CorruptData(_))), "{line}");
    }
    let trailing_bs: Result<(Vec<ExchangeRecord>, usize), EngramError> =
        DataImporter::read_records(Cursor::new("text\ttrailing\\".as_bytes()), strict);
    assert!(matches!(trailing_bs, Err(EngramError::CorruptData(_))));
    let mut combined: String = String::from("symbol\tkeep_first\n");
    for line in bad_lines {
        combined.push_str(line);
        combined.push('\n');
    }
    combined.push_str("text\ttrailing\\\n# comment\nsymbol\tkeep_last\n");
    let mut lenient: ImportOptions = ImportOptions::default();
    lenient.set_skip_invalid(true);
    let (records, skipped): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(combined.as_bytes()), lenient).unwrap();
    assert_eq!(skipped, bad_lines.len() + 2);
    assert_eq!(
        records,
        vec![
            ExchangeRecord::Symbol {
                symbol: "keep_first".to_string(),
            },
            ExchangeRecord::Symbol {
                symbol: "keep_last".to_string(),
            },
        ]
    );
}

#[test]
fn importer_rejects_malformed_jsonl_and_respects_skip_invalid() {
    let bad_lines: [&str; 31] = [
        "{}",
        "[]",
        "\"text\"",
        "# comment not allowed in jsonl",
        "{\"kind\":\"text\",\"text\":\"a\",\"text\":\"b\"}",
        "{\"kind\":\"text\",\"kind\":\"text\",\"text\":\"a\"}",
        "{\"kind\":\"text\",\"text\":\"\\uD83D\"}",
        "{\"kind\":\"text\",\"text\":\"\\uD83D\\u0041\"}",
        "{\"kind\":\"text\",\"text\":\"\\uD83Da\"}",
        "{\"kind\":\"text\",\"text\":\"\\uDC00\"}",
        "{\"kind\":\"text\",\"text\":\"\\u12\"}",
        "{\"kind\":\"text\",\"text\":\"\\uZZZZ\"}",
        "{\"kind\":\"text\",\"text\":\"\\x\"}",
        "{\"kind\":\"text\",\"text\":\"unclosed}",
        "{\"kind\":\"text\",\"text\":\"raw\u{0000}ctrl\"}",
        "{\"kind\":\"text\",\"text\":\"raw\u{001F}ctrl\"}",
        "{\"kind\":\"text\",\"text\":\"raw\tctrl\"}",
        "{\"kind\":\"text\",\"text\":\"ok\",\"extra\":\"no\"}",
        "{\"kind\":\"triple\",\"subject\":\"a\",\"relation\":\"b\"}",
        "{\"kind\":123,\"text\":\"ok\"}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":\"10\"}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":01}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":-01}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":+1}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":-}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":1.5}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":1e2}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":9223372036854775808}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":-9223372036854775809}",
        "{\"kind\":\"text\",\"text\":\"ok\",}",
        "{\"kind\":\"text\",\"text\":\"ok\"} trailing",
    ];
    let more_bad: [&str; 11] = [
        "{\"kind\":\"text\" \"text\":\"ok\"}",
        "{\"kind\" \"text\"}",
        "{\"kind\":\"text\",\"text\":{\"nested\":1}}",
        "{\"kind\":\"text\",\"text\":[1]}",
        "{\"kind\":\"text\",\"text\":true}",
        "{\"kind\":\"text\",\"text\":null}",
        "{\"kind\":\"text\",\"text\":\"   \"}",
        "{\"kind\":\"unknown\",\"text\":\"ok\"}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":1E2}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":1",
        "{\"kind\":\"text\",\"text\":\"\\u12",
    ];
    let mut strict: ImportOptions = ImportOptions::default();
    strict.set_format(DataFormat::Jsonl);
    let mut combined: String = String::from("{\"kind\":\"symbol\",\"symbol\":\"ok\"}\n");
    for line in bad_lines.into_iter().chain(more_bad) {
        let res: Result<(Vec<ExchangeRecord>, usize), EngramError> =
            DataImporter::read_records(Cursor::new(line.as_bytes()), strict);
        assert!(matches!(res, Err(EngramError::CorruptData(_))), "{line}");
        combined.push_str(line);
        combined.push('\n');
    }
    let mut lenient: ImportOptions = strict;
    lenient.set_skip_invalid(true);
    let (records, skipped): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(combined.as_bytes()), lenient).unwrap();
    assert_eq!(skipped, bad_lines.len() + more_bad.len());
    assert_eq!(
        records,
        vec![ExchangeRecord::Symbol {
            symbol: "ok".to_string(),
        }]
    );
}

#[test]
fn importer_enforces_line_length_utf8_and_record_limits() {
    let mut zero_line: ImportOptions = ImportOptions::default();
    zero_line.set_max_line_bytes(0);
    assert!(matches!(
        DataImporter::read_records(Cursor::new(b""), zero_line),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut exact_opts: ImportOptions = ImportOptions::default();
    exact_opts.set_max_line_bytes(10);
    let (exact_recs, _): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(b"symbol\tabc"), exact_opts).unwrap();
    assert_eq!(exact_recs.len(), 1);
    exact_opts.set_max_line_bytes(9);
    assert_eq!(
        DataImporter::read_records(Cursor::new(b"symbol\tabc"), exact_opts),
        Err(EngramError::PayloadTooLarge(10))
    );
    let mut stream: CountingByteStream = CountingByteStream {
        byte: *b"a",
        remaining: 1_000_000,
        served: 0,
    };
    let mut bounded_lenient: ImportOptions = ImportOptions::default();
    bounded_lenient
        .set_max_line_bytes(32)
        .set_skip_invalid(true);
    let oversized: Result<(Vec<ExchangeRecord>, usize), EngramError> =
        DataImporter::read_records(&mut stream, bounded_lenient);
    assert_eq!(oversized, Err(EngramError::PayloadTooLarge(33)));
    assert_eq!(stream.served, 33);
    let bad_utf8: [u8; 4] = [0xFF, 0xFE, b'a', b'\n'];
    assert_eq!(
        DataImporter::read_records(Cursor::new(bad_utf8), ImportOptions::default()),
        Err(EngramError::InvalidUtf8)
    );
    assert_eq!(
        DataImporter::read_records(Cursor::new(bad_utf8), bounded_lenient),
        Err(EngramError::InvalidUtf8)
    );
    let mut cap_opts: ImportOptions = ImportOptions::default();
    cap_opts.set_max_records(2);
    let two_ok: &str = "symbol\ta\nsymbol\tb\n# ignored\n\n";
    let (two_recs, two_skipped): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(two_ok.as_bytes()), cap_opts).unwrap();
    assert_eq!(two_recs.len(), 2);
    assert_eq!(two_skipped, 2);
    let mut cap_lenient: ImportOptions = cap_opts;
    cap_lenient.set_skip_invalid(true);
    let three_with_bad: &str = "symbol\ta\nbad_line\nsymbol\tb\nsymbol\tc\n";
    assert!(matches!(
        DataImporter::read_records(Cursor::new(three_with_bad.as_bytes()), cap_lenient),
        Err(EngramError::CorruptData(_))
    ));
    let mut zero_cap: ImportOptions = ImportOptions::default();
    zero_cap.set_max_records(0);
    assert_eq!(
        DataImporter::read_records(Cursor::new(b"# only comment\n"), zero_cap).unwrap(),
        (Vec::new(), 1)
    );
    assert!(matches!(
        DataImporter::read_records(Cursor::new(b"symbol\ta\n"), zero_cap),
        Err(EngramError::CorruptData(_))
    ));
}

#[test]
fn import_reader_populates_brain_and_preserves_sequence_chaining() {
    let input: &str = concat!(
        "# batch\n",
        "triple\tfrance\thas_capital\tparis\n",
        "text\tthe quick fox jumps\n",
        "labelled\tgreeting\thello friendly neighbor\n",
        "symbol\tseq_a\n",
        "symbol\tseq_b\n",
        "scalar\ttemp\t21500\n",
        "\n"
    );
    let mut brain: EngramBrain = EngramBrain::default();
    let reader: BufReader<Cursor<&[u8]>> = BufReader::new(Cursor::new(input.as_bytes()));
    let report: ImportReport =
        DataImporter::import_reader(&mut brain, reader, ImportOptions::default()).unwrap();
    assert_eq!(report, ImportReport::new(1, 1, 1, 2, 1, 2, 6));
    let answers: Vec<QueryAnswer> =
        brain.query_relation(Some("france"), Some("has_capital"), None, 2);
    assert!(!answers.is_empty());
    assert_eq!(answers[0].get_text(), "paris");
    let classes: Vec<ClassificationResult> = brain.classify_text("hello friendly neighbor", 1);
    assert!(!classes.is_empty());
    assert_eq!(classes[0].get_label(), "greeting");
    brain.reset_sequence();
    let _: ObservationReport = brain.step_symbol("seq_a", false).unwrap();
    let preds: Vec<Prediction> = brain.predict(2);
    assert!(!preds.is_empty());
    assert_eq!(preds[0].get_text(), "seq_b");
}

#[test]
fn importer_enforces_rfc8259_whitespace_for_jsonl_blank_lines() {
    let mut strict: ImportOptions = ImportOptions::default();
    strict.set_format(DataFormat::Jsonl);
    let non_rfc_ws: [&str; 4] = ["\u{000B}", "\u{000C}", "\u{00A0}", " \t\u{00A0}\t "];
    let mut combined: String = String::new();
    for line in non_rfc_ws {
        let with_nl: String = format!("{line}\n");
        let res_no_nl: Result<(Vec<ExchangeRecord>, usize), EngramError> =
            DataImporter::read_records(Cursor::new(line.as_bytes()), strict);
        assert!(
            matches!(res_no_nl, Err(EngramError::CorruptData(_))),
            "{line:?}"
        );
        let res_nl: Result<(Vec<ExchangeRecord>, usize), EngramError> =
            DataImporter::read_records(Cursor::new(with_nl.as_bytes()), strict);
        assert!(
            matches!(res_nl, Err(EngramError::CorruptData(_))),
            "{line:?}"
        );
        combined.push_str(&with_nl);
    }
    combined.push_str("{\"kind\":\"symbol\",\"symbol\":\"kept\"}\n   \t\n");
    let mut lenient: ImportOptions = strict;
    lenient.set_skip_invalid(true);
    let (lenient_recs, lenient_skipped): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(combined.as_bytes()), lenient).unwrap();
    assert_eq!(lenient_skipped, non_rfc_ws.len() + 1);
    assert_eq!(
        lenient_recs,
        vec![ExchangeRecord::Symbol {
            symbol: "kept".to_string(),
        }]
    );
    let valid_blanks: &str =
        "\n   \n\t\n \t \t \r\n\r \t\n{\"kind\":\"symbol\",\"symbol\":\"ok\"}\n\r\n   \t";
    let (valid_recs, valid_skipped): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(valid_blanks.as_bytes()), strict).unwrap();
    assert_eq!(valid_skipped, 7);
    assert_eq!(
        valid_recs,
        vec![ExchangeRecord::Symbol {
            symbol: "ok".to_string(),
        }]
    );
}

#[test]
fn import_str_and_zero_copy_parsers_cover_edge_cases() {
    let mut brain: EngramBrain = EngramBrain::default();
    let empty_report: ImportReport =
        DataImporter::import_str(&mut brain, "", ImportOptions::default()).unwrap();
    assert_eq!(empty_report, ImportReport::default());
    let mut zero_line: ImportOptions = ImportOptions::default();
    zero_line.set_max_line_bytes(0);
    assert!(matches!(
        DataImporter::import_str(&mut brain, "", zero_line),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut exact_opts: ImportOptions = ImportOptions::default();
    exact_opts.set_max_line_bytes(10);
    let ok_exact: ImportReport =
        DataImporter::import_str(&mut brain, "symbol\tabc", exact_opts).unwrap();
    assert_eq!(ok_exact.get_symbols(), 1);
    assert_eq!(
        DataImporter::import_str(&mut brain, "symbol\tabc\n", exact_opts),
        Err(EngramError::PayloadTooLarge(11))
    );
    let mut short_opts: ImportOptions = ImportOptions::default();
    short_opts.set_max_line_bytes(32);
    let long_line: String = "a".repeat(100);
    assert_eq!(
        DataImporter::import_str(&mut brain, &long_line, short_opts),
        Err(EngramError::PayloadTooLarge(33))
    );
    let tsv_mixed: &str =
        "# header\r\n\r\ntriple\ta\\t\\nb\tr\to\r\nlabelled\tcls\tplain\r\nsymbol\tend";
    let mut tsv_brain: EngramBrain = EngramBrain::default();
    let tsv_rep: ImportReport =
        DataImporter::import_str(&mut tsv_brain, tsv_mixed, ImportOptions::default()).unwrap();
    assert_eq!(tsv_rep, ImportReport::new(1, 0, 1, 1, 0, 2, 3));
    let tsv_bad: [&str; 3] = ["triple\ta", "labelled\tlbl\t ", "scalar\t \t1"];
    for line in tsv_bad {
        let res: Result<(Vec<ExchangeRecord>, usize), EngramError> =
            DataImporter::read_records(Cursor::new(line.as_bytes()), ImportOptions::default());
        assert!(matches!(res, Err(EngramError::CorruptData(_))), "{line}");
    }
    let mut json_opts: ImportOptions = ImportOptions::default();
    json_opts.set_format(DataFormat::Jsonl);
    let escaped_key_utf8: &str = concat!(
        "{\"\\u006bind\":\"symbol\",\"symbol\":\"ok\"}\n",
        "{\"kind\":\"text\",\"text\":\"\u{4E2D}\u{6587}\"}\r\n",
        "{\"kind\":\"labelled\",\"label\":\"cat\",\"text\":\"meow\"}"
    );
    let (json_recs, json_skip): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(escaped_key_utf8.as_bytes()), json_opts).unwrap();
    assert_eq!(json_skip, 0);
    assert_eq!(json_recs.len(), 3);
    let mut json_brain: EngramBrain = EngramBrain::default();
    let json_rep: ImportReport =
        DataImporter::import_str(&mut json_brain, escaped_key_utf8, json_opts).unwrap();
    assert_eq!(json_rep, ImportReport::new(0, 1, 1, 1, 0, 0, 3));
    let json_bad: [&str; 14] = [
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":1,\"value_milli\":2}",
        "{\"kind\":\"text\",\"text\":\"ok\",\"symbol\":\"extra\"}",
        "{\"kind\":\"triple\",\"relation\":\"r\",\"object\":\"o\"}",
        "{\"kind\":\"triple\",\"subject\":\"s\",\"object\":\"o\"}",
        "{\"kind\":\"text\"}",
        "{\"kind\":\"labelled\",\"text\":\"t\"}",
        "{\"kind\":\"labelled\",\"label\":\"l\"}",
        "{\"kind\":\"symbol\"}",
        "{\"kind\":\"scalar\",\"value_milli\":1}",
        "{\"kind\":\"scalar\",\"channel\":\"c\"}",
        "{\"kind\":\"text\",\"text\":\"\\t \"}",
        "{\"kind\":\"text\",\"text\":123}",
        "{\"kind\":\"scalar\",\"channel\":\"c\",\"value_milli\":null}",
        "{\"kind\":\"text\",\"text\":\"\\",
    ];
    for line in json_bad {
        let res: Result<(Vec<ExchangeRecord>, usize), EngramError> =
            DataImporter::read_records(Cursor::new(line.as_bytes()), json_opts);
        assert!(matches!(res, Err(EngramError::CorruptData(_))), "{line}");
    }
    let mut json_lenient: ImportOptions = json_opts;
    json_lenient.set_skip_invalid(true);
    let mut lenient_brain: EngramBrain = EngramBrain::default();
    let lenient_rep: ImportReport =
        DataImporter::import_str(&mut lenient_brain, "bad\n   \t\r\n", json_lenient).unwrap();
    assert_eq!(lenient_rep, ImportReport::new(0, 0, 0, 0, 0, 2, 0));
}
