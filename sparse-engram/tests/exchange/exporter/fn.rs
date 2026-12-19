use super::*;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn unique_temp_dir() -> PathBuf {
    let seq: u64 = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    env::temp_dir().join(format!("engram-exchange-test-{}-{seq}", process::id()))
}

#[test]
fn export_writer_canonical_order_filters_and_hypotheses() {
    let mut brain: EngramBrain = EngramBrain::default();
    for i in 0..3_usize {
        let x: String = format!("sx_{i}");
        let y: String = format!("sy_{i}");
        let z: String = format!("sz_{i}");
        let _: ObservationReport = brain.observe_triple(&x, "rel_a", &y).unwrap();
        let _: ObservationReport = brain.observe_triple(&y, "rel_b", &z).unwrap();
        let _: ObservationReport = brain.observe_triple(&x, "rel_c", &z).unwrap();
    }
    let _: ObservationReport = brain.observe_triple("hx_0", "rel_a", "hy_0").unwrap();
    let _: ObservationReport = brain.observe_triple("hy_0", "rel_b", "hz_0").unwrap();
    let mut rng: SeededRng = SeededRng::new(99);
    let raw: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let _: ObservationReport = brain.observe_sdr(raw).unwrap();
    let _: ObservationReport = brain
        .observe_labelled_text("bright warm sunshine", "weather")
        .unwrap();
    let _: ObservationReport = brain.observe_text("first note").unwrap();
    let _: ObservationReport = brain.observe_symbol("marker_one").unwrap();
    let _: ObservationReport = brain.observe_scalar("voltage", 3_300).unwrap();
    let mut sleep_cfg: SleepConfig = SleepConfig::default();
    sleep_cfg.set_prune_consolidated_episodes(false);
    let sleep_report: SleepReport = brain.sleep(sleep_cfg).unwrap();
    assert!(sleep_report.get_hypotheses_created() >= 1);
    let hyp_exists: bool = brain
        .get_lexicon()
        .lookup_with_mode("hx_0", EncodingMode::Symbol)
        .and_then(|s: u32| {
            let r: u32 = brain
                .get_lexicon()
                .lookup_with_mode("rel_c", EncodingMode::Symbol)?;
            let o: u32 = brain
                .get_lexicon()
                .lookup_with_mode("hz_0", EncodingMode::Symbol)?;
            brain.get_neocortex().get_fact(s, r, o)
        })
        .is_some_and(|f: &SemanticFact| f.get_status() == FactStatus::Hypothesis);
    assert!(hyp_exists);
    let mut no_hyp_buf: Vec<u8> = Vec::new();
    let no_hyp_report: ExportReport =
        DataExporter::export_writer(&brain, &mut no_hyp_buf, ExportOptions::default()).unwrap();
    assert_eq!(no_hyp_report, ExportReport::new(11, 1, 1, 1, 14));
    let mut with_hyp_opts: ExportOptions = ExportOptions::default();
    with_hyp_opts.set_include_hypotheses(true);
    let mut with_hyp_buf: Vec<u8> = Vec::new();
    let with_hyp_report: ExportReport =
        DataExporter::export_writer(&brain, &mut with_hyp_buf, with_hyp_opts).unwrap();
    assert!(with_hyp_report.get_triples() >= 12);
    let (no_hyp_recs, _): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(no_hyp_buf), ImportOptions::default()).unwrap();
    let (with_hyp_recs, _): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(with_hyp_buf), ImportOptions::default()).unwrap();
    let hyp_record: ExchangeRecord = ExchangeRecord::Triple {
        subject: "hx_0".to_string(),
        relation: "rel_c".to_string(),
        object: "hz_0".to_string(),
    };
    assert!(!no_hyp_recs.contains(&hyp_record));
    assert!(with_hyp_recs.contains(&hyp_record));
    assert!(
        no_hyp_recs
            .iter()
            .all(|r: &ExchangeRecord| !matches!(r, ExchangeRecord::Labelled { .. }))
    );
    assert_eq!(
        &no_hyp_recs[11..],
        &[
            ExchangeRecord::Text {
                text: "first note".to_string(),
            },
            ExchangeRecord::Symbol {
                symbol: "marker_one".to_string(),
            },
            ExchangeRecord::Scalar {
                channel: "voltage".to_string(),
                value_milli: 3_300,
            },
        ]
    );
    let only_texts_opts: ExportOptions =
        ExportOptions::new(DataFormat::Jsonl, true, false, true, false, false);
    let mut only_texts_buf: Vec<u8> = Vec::new();
    let only_texts_report: ExportReport =
        DataExporter::export_writer(&brain, &mut only_texts_buf, only_texts_opts).unwrap();
    assert_eq!(only_texts_report, ExportReport::new(0, 1, 0, 0, 1));
    let only_symbols_opts: ExportOptions =
        ExportOptions::new(DataFormat::Tsv, false, false, false, true, false);
    let mut only_symbols_buf: Vec<u8> = Vec::new();
    let only_symbols_report: ExportReport =
        DataExporter::export_writer(&brain, &mut only_symbols_buf, only_symbols_opts).unwrap();
    assert_eq!(only_symbols_report, ExportReport::new(0, 0, 1, 0, 1));
    let only_scalars_opts: ExportOptions =
        ExportOptions::new(DataFormat::Tsv, false, false, false, false, true);
    let mut only_scalars_buf: Vec<u8> = Vec::new();
    let only_scalars_report: ExportReport =
        DataExporter::export_writer(&brain, &mut only_scalars_buf, only_scalars_opts).unwrap();
    assert_eq!(only_scalars_report, ExportReport::new(0, 0, 0, 1, 1));
}

#[test]
fn export_import_export_deterministic_parity_tsv_and_jsonl() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain.observe_triple("zeta", "links", "alpha").unwrap();
    let _: ObservationReport = brain.observe_triple("beta", "is_a", "gamma").unwrap();
    let _: ObservationReport = brain
        .observe_text("note with\ttab\nnewline\rcr \"quote\" \\slash \u{4E2D}\u{6587}")
        .unwrap();
    let _: ObservationReport = brain.observe_symbol("sym_first").unwrap();
    let _: ObservationReport = brain.observe_symbol("sym_second").unwrap();
    let _: ObservationReport = brain.observe_scalar("ch_min", i64::MIN).unwrap();
    let _: ObservationReport = brain.observe_scalar("ch_max", i64::MAX).unwrap();
    for format in [DataFormat::Tsv, DataFormat::Jsonl] {
        let mut export_opts: ExportOptions = ExportOptions::default();
        export_opts.set_format(format);
        let mut first_export: Vec<u8> = Vec::new();
        let report_one: ExportReport =
            DataExporter::export_writer(&brain, &mut first_export, export_opts).unwrap();
        let mut restored: EngramBrain = EngramBrain::default();
        let mut import_opts: ImportOptions = ImportOptions::default();
        import_opts.set_format(format);
        let imported: ImportReport = DataImporter::import_reader(
            &mut restored,
            Cursor::new(first_export.as_slice()),
            import_opts,
        )
        .unwrap();
        assert_eq!(imported.get_total_records(), report_one.get_total_records());
        let mut second_export: Vec<u8> = Vec::new();
        let report_two: ExportReport =
            DataExporter::export_writer(&restored, &mut second_export, export_opts).unwrap();
        assert_eq!(report_two, report_one);
        assert_eq!(second_export, first_export);
    }
}

#[test]
fn export_file_and_import_file_round_trip() {
    let dir: PathBuf = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    let tsv_path: PathBuf = dir.join("dump.tsv");
    let jsonl_path: PathBuf = dir.join("dump.jsonl");
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain.observe_triple("earth", "orbits", "sun").unwrap();
    let _: ObservationReport = brain.observe_text("orbital record").unwrap();
    let _: ObservationReport = brain.observe_symbol("orbit_tick").unwrap();
    let _: ObservationReport = brain.observe_scalar("au", 1_000).unwrap();
    let tsv_out: ExportReport =
        DataExporter::export_file(&brain, &tsv_path, ExportOptions::default()).unwrap();
    let mut jsonl_export_opts: ExportOptions = ExportOptions::default();
    jsonl_export_opts.set_format(DataFormat::Jsonl);
    let jsonl_out: ExportReport =
        DataExporter::export_file(&brain, &jsonl_path, jsonl_export_opts).unwrap();
    let mut from_tsv: EngramBrain = EngramBrain::default();
    let tsv_in: ImportReport =
        DataImporter::import_file(&mut from_tsv, &tsv_path, ImportOptions::default()).unwrap();
    let mut from_jsonl: EngramBrain = EngramBrain::default();
    let mut jsonl_import_opts: ImportOptions = ImportOptions::default();
    jsonl_import_opts.set_format(DataFormat::Jsonl);
    let jsonl_in: ImportReport =
        DataImporter::import_file(&mut from_jsonl, &jsonl_path, jsonl_import_opts).unwrap();
    let tsv_bytes: Vec<u8> = fs::read(&tsv_path).unwrap();
    let mut reexport_tsv: Vec<u8> = Vec::new();
    let _: ExportReport =
        DataExporter::export_writer(&from_tsv, &mut reexport_tsv, ExportOptions::default())
            .unwrap();
    let _: Result<(), io::Error> = fs::remove_dir_all(&dir);
    assert_eq!(tsv_out, ExportReport::new(1, 1, 1, 1, 4));
    assert_eq!(jsonl_out, ExportReport::new(1, 1, 1, 1, 4));
    assert_eq!(tsv_in, ImportReport::new(1, 1, 0, 1, 1, 0, 4));
    assert_eq!(jsonl_in, ImportReport::new(1, 1, 0, 1, 1, 0, 4));
    assert_eq!(reexport_tsv, tsv_bytes);
}

#[test]
fn write_records_escapes_json_control_chars_uppercase_hex() {
    let records: [ExchangeRecord; 1] = [ExchangeRecord::Text {
        text: "\u{0000}\u{0008}\u{000C}\n\r\t\u{001F}\"\\".to_string(),
    }];
    let mut out: Vec<u8> = Vec::new();
    let count: usize = DataExporter::write_records(&mut out, &records, DataFormat::Jsonl).unwrap();
    assert_eq!(count, 1);
    let line: String = String::from_utf8(out).unwrap();
    assert_eq!(
        line,
        "{\"kind\":\"text\",\"text\":\"\\u0000\\b\\f\\n\\r\\t\\u001F\\\"\\\\\"}\n"
    );
}

#[test]
fn export_triples_sorted_lexicographically_across_reimport_and_order() {
    let input: &str = "symbol\tb\ntriple\ta\tr\tc\ntriple\td\tr\tb\ntriple\td\tr\tc\n";
    let expected: Vec<ExchangeRecord> = vec![
        ExchangeRecord::Triple {
            subject: "a".to_string(),
            relation: "r".to_string(),
            object: "c".to_string(),
        },
        ExchangeRecord::Triple {
            subject: "d".to_string(),
            relation: "r".to_string(),
            object: "b".to_string(),
        },
        ExchangeRecord::Triple {
            subject: "d".to_string(),
            relation: "r".to_string(),
            object: "c".to_string(),
        },
        ExchangeRecord::Symbol {
            symbol: "b".to_string(),
        },
    ];
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ImportReport = DataImporter::import_reader(
        &mut brain,
        Cursor::new(input.as_bytes()),
        ImportOptions::default(),
    )
    .unwrap();
    let mut reordered: EngramBrain = EngramBrain::default();
    let _: ObservationReport = reordered.observe_triple("d", "r", "c").unwrap();
    let _: ObservationReport = reordered.observe_triple("d", "r", "b").unwrap();
    let _: ObservationReport = reordered.observe_triple("a", "r", "c").unwrap();
    let _: ObservationReport = reordered.observe_symbol("b").unwrap();
    for format in [DataFormat::Tsv, DataFormat::Jsonl] {
        let mut export_opts: ExportOptions = ExportOptions::default();
        export_opts.set_format(format);
        let mut import_opts: ImportOptions = ImportOptions::default();
        import_opts.set_format(format);
        let mut first_export: Vec<u8> = Vec::new();
        let report_one: ExportReport =
            DataExporter::export_writer(&brain, &mut first_export, export_opts).unwrap();
        assert_eq!(report_one, ExportReport::new(3, 0, 1, 0, 4));
        let (parsed, skipped): (Vec<ExchangeRecord>, usize) =
            DataImporter::read_records(Cursor::new(first_export.as_slice()), import_opts).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(parsed, expected);
        let mut restored: EngramBrain = EngramBrain::default();
        let _: ImportReport = DataImporter::import_reader(
            &mut restored,
            Cursor::new(first_export.as_slice()),
            import_opts,
        )
        .unwrap();
        let mut second_export: Vec<u8> = Vec::new();
        let report_two: ExportReport =
            DataExporter::export_writer(&restored, &mut second_export, export_opts).unwrap();
        assert_eq!(report_two, report_one);
        assert_eq!(second_export, first_export);
        let mut reordered_export: Vec<u8> = Vec::new();
        let _: ExportReport =
            DataExporter::export_writer(&reordered, &mut reordered_export, export_opts).unwrap();
        assert_eq!(reordered_export, first_export);
    }
    let mut tuple_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = tuple_brain.observe_triple("b", "r", "a").unwrap();
    let _: ObservationReport = tuple_brain.observe_triple("a", "s", "a").unwrap();
    let _: ObservationReport = tuple_brain.observe_triple("a", "r", "b").unwrap();
    let _: ObservationReport = tuple_brain.observe_triple("a", "r", "a").unwrap();
    let mut tuple_tsv: Vec<u8> = Vec::new();
    let _: ExportReport =
        DataExporter::export_writer(&tuple_brain, &mut tuple_tsv, ExportOptions::default())
            .unwrap();
    assert_eq!(
        String::from_utf8(tuple_tsv).unwrap(),
        "triple\ta\tr\ta\ntriple\ta\tr\tb\ntriple\ta\ts\ta\ntriple\tb\tr\ta\n"
    );
}

#[test]
fn import_str_and_export_string_round_trip_and_reject_invalid_jsonl() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain.observe_triple("mars", "orbits", "sun").unwrap();
    let _: ObservationReport = brain
        .observe_text("note with\ttab\nnewline \"quote\" \u{4E2D}\u{6587}")
        .unwrap();
    let _: ObservationReport = brain.observe_symbol("tick_0").unwrap();
    let _: ObservationReport = brain.observe_scalar("temp_c", -12_500).unwrap();
    for format in [DataFormat::Tsv, DataFormat::Jsonl] {
        let mut export_opts: ExportOptions = ExportOptions::default();
        export_opts.set_format(format);
        let mut import_opts: ImportOptions = ImportOptions::default();
        import_opts.set_format(format);
        let exported: String = DataExporter::export_string(&brain, export_opts).unwrap();
        let mut raw_buf: Vec<u8> = Vec::new();
        let writer_report: ExportReport =
            DataExporter::export_writer(&brain, &mut raw_buf, export_opts).unwrap();
        assert_eq!(exported.as_bytes(), raw_buf.as_slice());
        let mut restored: EngramBrain = EngramBrain::default();
        let import_report: ImportReport =
            DataImporter::import_str(&mut restored, &exported, import_opts).unwrap();
        assert_eq!(
            import_report.get_total_records(),
            writer_report.get_total_records()
        );
        let reexported: String = DataExporter::export_string(&restored, export_opts).unwrap();
        assert_eq!(reexported, exported);
    }
    let mut jsonl_opts: ImportOptions = ImportOptions::default();
    jsonl_opts.set_format(DataFormat::Jsonl);
    let mut target: EngramBrain = EngramBrain::default();
    let bad: Result<ImportReport, EngramError> = DataImporter::import_str(
        &mut target,
        "{\"kind\":\"text\",\"text\":123}\n",
        jsonl_opts,
    );
    assert!(matches!(bad, Err(EngramError::CorruptData(_))));
}

#[test]
fn export_writer_skips_episode_scan_when_all_episode_flags_disabled() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain.observe_triple("earth", "orbits", "sun").unwrap();
    let _: ObservationReport = brain.observe_text("ignored note").unwrap();
    let _: ObservationReport = brain.observe_symbol("ignored_sym").unwrap();
    let _: ObservationReport = brain.observe_scalar("ignored_ch", 42).unwrap();
    let mut opts: ExportOptions = ExportOptions::default();
    opts.set_include_texts(false)
        .set_include_symbols(false)
        .set_include_scalars(false);
    let mut out: Vec<u8> = Vec::new();
    let report: ExportReport = DataExporter::export_writer(&brain, &mut out, opts).unwrap();
    assert_eq!(report.get_triples(), 1);
    assert_eq!(report.get_texts(), 0);
    assert_eq!(report.get_symbols(), 0);
    assert_eq!(report.get_scalars(), 0);
    assert_eq!(report.get_total_records(), 1);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "triple\tearth\torbits\tsun\n"
    );
    let triples_only_str: String = DataExporter::export_string(&brain, opts).unwrap();
    assert_eq!(triples_only_str, "triple\tearth\torbits\tsun\n");
    let no_triples_opts: ExportOptions =
        ExportOptions::new(DataFormat::Jsonl, false, false, true, false, false);
    let no_triples_str: String = DataExporter::export_string(&brain, no_triples_opts).unwrap();
    let mut no_triples_buf: Vec<u8> = Vec::new();
    let _: ExportReport =
        DataExporter::export_writer(&brain, &mut no_triples_buf, no_triples_opts).unwrap();
    assert_eq!(no_triples_str.as_bytes(), no_triples_buf.as_slice());
}
