use super::*;

#[test]
fn options_and_reports_defaults_and_accessors() {
    let mut import_opts: ImportOptions = ImportOptions::default();
    assert_eq!(import_opts.get_format(), DataFormat::Tsv);
    assert_eq!(import_opts.get_max_records(), 100_000);
    assert_eq!(import_opts.get_max_line_bytes(), 65_536);
    assert!(!import_opts.get_skip_invalid());
    import_opts
        .set_format(DataFormat::Jsonl)
        .set_max_records(42)
        .set_max_line_bytes(512)
        .set_skip_invalid(true);
    let import_built: ImportOptions = ImportOptions::new(DataFormat::Jsonl, 42, 512, true);
    assert_eq!(import_opts, import_built);
    let mut export_opts: ExportOptions = ExportOptions::default();
    assert_eq!(export_opts.get_format(), DataFormat::Tsv);
    assert!(!export_opts.get_include_hypotheses());
    assert!(export_opts.get_include_triples());
    assert!(export_opts.get_include_texts());
    assert!(export_opts.get_include_symbols());
    assert!(export_opts.get_include_scalars());
    export_opts
        .set_format(DataFormat::Jsonl)
        .set_include_hypotheses(true)
        .set_include_triples(false)
        .set_include_texts(false)
        .set_include_symbols(false)
        .set_include_scalars(false);
    let export_built: ExportOptions =
        ExportOptions::new(DataFormat::Jsonl, true, false, false, false, false);
    assert_eq!(export_opts, export_built);
    let empty_import: ImportReport = ImportReport::default();
    assert_eq!(empty_import.get_triples(), 0);
    assert_eq!(empty_import.get_texts(), 0);
    assert_eq!(empty_import.get_labelled(), 0);
    assert_eq!(empty_import.get_symbols(), 0);
    assert_eq!(empty_import.get_scalars(), 0);
    assert_eq!(empty_import.get_skipped_lines(), 0);
    assert_eq!(empty_import.get_total_records(), 0);
    let full_import: ImportReport = ImportReport::new(1, 2, 3, 4, 5, 6, 15);
    assert_eq!(full_import.get_total_records(), 15);
    assert_eq!(full_import.get_skipped_lines(), 6);
    let empty_export: ExportReport = ExportReport::default();
    assert_eq!(empty_export.get_total_records(), 0);
    let full_export: ExportReport = ExportReport::new(1, 2, 3, 4, 10);
    assert_eq!(full_export.get_triples(), 1);
    assert_eq!(full_export.get_texts(), 2);
    assert_eq!(full_export.get_symbols(), 3);
    assert_eq!(full_export.get_scalars(), 4);
    assert_eq!(full_export.get_total_records(), 10);
    let import_set: BTreeSet<ImportOptions> =
        BTreeSet::from([ImportOptions::default(), import_opts]);
    assert_eq!(import_set.len(), 2);
    let export_set: BTreeSet<ExportOptions> =
        BTreeSet::from([ExportOptions::default(), export_opts]);
    assert_eq!(export_set.len(), 2);
    let rec_a: ExchangeRecord = ExchangeRecord::Text {
        text: "alpha".to_string(),
    };
    let rec_b: ExchangeRecord = ExchangeRecord::Symbol {
        symbol: "beta".to_string(),
    };
    let rec_set: BTreeSet<ExchangeRecord> = BTreeSet::from([rec_b, rec_a]);
    assert_eq!(rec_set.len(), 2);
}
