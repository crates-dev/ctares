use super::*;

#[test]
fn facade_reexports_all_six_crates_without_collisions() {
    let config: BrainConfig = BrainConfig::default();
    assert!(config.validate().is_ok());
    let encoder: SdrEncoder = SdrEncoder::new(*config.get_sdr(), *config.get_encoder());
    let mut lexicon: Lexicon = Lexicon::empty();
    let sym_id: u32 = lexicon.intern("alpha", EncodingMode::Symbol);
    let entry: &LexiconEntry = lexicon.get(sym_id).unwrap();
    let sdr: Sdr = encoder.encode_entry(entry);
    assert_eq!(sdr.len(), 32);
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(config.get_sdr().get_width());
    index.insert(sym_id, &sdr);
    assert_eq!(index.query_overlaps(&sdr).len(), 1);
    let mut bundle: SparseBundle = SparseBundle::with_width(config.get_sdr().get_width());
    let other: Sdr = encoder.encode_symbol("beta");
    let block_size: u16 = config.get_sdr().get_block_size();
    let bound: Sdr = sdr.bind(&other.permute_blocks(1, block_size), block_size);
    bundle.add(&bound);
    assert_eq!(bundle.entry_count(), 1);
    assert_eq!(bundle.score_bound_bps(&bound, block_size), BPS_SCALE);
    let cortex: Cortex = Cortex::with_config(
        *config.get_sdr(),
        *config.get_cortex(),
        *config.get_neuromod(),
        DEFAULT_SEED,
    )
    .unwrap();
    assert_eq!(cortex.to_state().get_step_count(), 0);
    let hip: Hippocampus =
        Hippocampus::with_config(*config.get_sdr(), *config.get_hippocampus()).unwrap();
    assert_eq!(hip.stats().get_episode_count(), 0);
    let neo: Neocortex =
        Neocortex::with_config(*config.get_sdr(), *config.get_neocortex()).unwrap();
    assert_eq!(neo.stats().get_fact_count(), 0);
    assert_eq!(Crc32::checksum(b"123456789"), 0xCBF4_3926);
    let empty_bytes: Vec<u8> = EngramCodec::encode(&BrainSnapshot::default()).unwrap();
    let header: CodecHeader = EngramCodec::read_header(&empty_bytes).unwrap();
    assert_eq!(header.get_version(), ENGRAM_VERSION);
    assert_eq!(ENGRAM_MAGIC, *b"ENGR");
    let seg: DendriticSegment =
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(0, 140)]);
    assert_eq!(seg.get_kind(), SegmentKind::Distal);
    let _: BitWeight = BitWeight::new(0, 1);
}

#[test]
fn facade_reexports_ground_and_exchange_without_collisions() {
    let policy: GroundPolicy = GroundPolicy::strict();
    assert!(policy.validate().is_ok());
    let engine: GroundedQuery = GroundedQuery::with_policy(policy);
    let cite: Citation = Citation::new(
        "paris".to_string(),
        AnswerSource::SemanticFact,
        9_000,
        false,
        true,
        "france -[has_capital]-> paris".to_string(),
    );
    let grounded: GroundVerdict = GroundVerdict::grounded("paris".to_string(), 9_000, vec![cite]);
    assert!(grounded.is_grounded());
    let abstained: GroundVerdict =
        GroundVerdict::abstained(AbstainReason::EmptyQuery, Vec::new(), Vec::new());
    assert!(abstained.is_abstained());
    assert_eq!(AbstainReason::EmptyQuery.code(), "empty_query");
    assert_eq!(DataFormat::from_name("jsonl").unwrap(), DataFormat::Jsonl);
    assert_eq!(DataFormat::Tsv.as_str(), "tsv");
    let rec: ExchangeRecord = ExchangeRecord::Text {
        text: "sample".to_string(),
    };
    let mut out: Vec<u8> = Vec::new();
    let written: usize = DataExporter::write_records(&mut out, &[rec], DataFormat::Tsv).unwrap();
    assert_eq!(written, 1);
    let opts: ImportOptions = ImportOptions::default();
    let (parsed, skipped): (Vec<ExchangeRecord>, usize) =
        DataImporter::read_records(Cursor::new(out), opts).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(skipped, 0);
    let _: ExportOptions = ExportOptions::default();
    let _: ImportReport = ImportReport::default();
    let _: ExportReport = ExportReport::default();
    let empty_brain: EngramBrain = EngramBrain::default();
    assert_eq!(
        engine.answer(&empty_brain, "").try_get_abstain_reason(),
        Some(AbstainReason::EmptyQuery)
    );
}
