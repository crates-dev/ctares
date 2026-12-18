use super::*;

#[test]
fn facade_end_to_end_lifecycle_sleep_and_persistence() {
    let mut brain: EngramBrain = EngramBrain::compact();
    let mut rng: SeededRng = SeededRng::from_seed(2026);
    let width: u16 = brain.get_config().get_sdr().get_width();
    let block_size: u16 = brain.get_config().get_sdr().get_block_size();
    let proto_a: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
    let proto_b: Sdr = Sdr::random_block_code(width, block_size, &mut rng).unwrap();
    for _ in 0..8 {
        let noisy_a: Sdr = proto_a.corrupt_blocks(4, block_size, &mut rng);
        let noisy_b: Sdr = proto_b.corrupt_blocks(4, block_size, &mut rng);
        let _: ObservationReport = brain.observe_labelled_sdr(noisy_a, "class_a").unwrap();
        let _: ObservationReport = brain.observe_labelled_sdr(noisy_b, "class_b").unwrap();
    }
    let _: ObservationReport = brain
        .observe_labelled_text("warm golden sunshine morning", "sunny")
        .unwrap();
    let _: ObservationReport = brain
        .observe_triple("paris", "capital_of", "france")
        .unwrap();
    let _: ObservationReport = brain
        .observe_triple("tokyo", "capital_of", "japan")
        .unwrap();
    let _: ObservationReport = brain.observe_triple("dog", "is_a", "mammal").unwrap();
    let _: ObservationReport = brain.observe_triple("mammal", "has_trait", "warm").unwrap();
    for _ in 0..4 {
        brain.reset_sequence();
        let rep_a: ObservationReport = brain.observe_symbol("cue").unwrap();
        assert!(rep_a.try_get_episode_id().is_some());
        let _: ObservationReport = brain.observe_symbol("rewarded").unwrap();
        let fb: FeedbackReport = brain.feedback(8_000);
        assert_eq!(fb.get_reward_bps(), 8_000);
        brain.reset_sequence();
        let _: ObservationReport = brain.observe_symbol("cue").unwrap();
        let _: ObservationReport = brain.observe_symbol("penalized").unwrap();
        let _: FeedbackReport = brain.feedback(-8_000);
    }
    brain.reset_sequence();
    let _: ObservationReport = brain.step_symbol("cue", false).unwrap();
    let preds: Vec<Prediction> = brain.predict(2);
    assert!(!preds.is_empty());
    assert_eq!(preds[0].get_text(), "rewarded");
    let answers: Vec<QueryAnswer> = brain.ask("dog has_trait ?", 3);
    assert!(
        answers
            .iter()
            .any(|ans: &QueryAnswer| ans.get_text() == "warm"
                && ans.get_source() == AnswerSource::InferredFact)
    );
    let analogies: Vec<AnalogyResult> = brain.analogy("paris", "france", "tokyo", 3);
    assert!(!analogies.is_empty());
    assert_eq!(analogies[0].get_answer(), "japan");
    let sleep_report: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    assert!(sleep_report.get_episodes_consolidated() > 0);
    assert!(sleep_report.get_bytes_after() <= sleep_report.get_bytes_before());
    let cls_sdr: Vec<ClassificationResult> = brain.classify_sdr(&proto_a, 2);
    assert!(!cls_sdr.is_empty());
    assert_eq!(cls_sdr[0].get_label(), "class_a");
    let cls_txt: Vec<ClassificationResult> = brain.classify_text("warm golden sunshine", 2);
    assert!(!cls_txt.is_empty());
    let stats: BrainStats = brain.inspect().unwrap();
    let bytes: Vec<u8> = brain.to_bytes().unwrap();
    assert_eq!(stats.get_codec().get_total_bytes() as usize, bytes.len());
    let path: PathBuf = env::temp_dir().join(format!("engram_facade_e2e_{}.eng", process::id()));
    let written: usize = brain.save_file(&path).unwrap();
    assert_eq!(written, bytes.len());
    let reloaded: EngramBrain = EngramBrain::load_file(&path).unwrap();
    let _: Result<(), io::Error> = fs::remove_file(&path);
    assert_eq!(reloaded.to_bytes().unwrap(), bytes);
}

#[test]
fn facade_import_ground_sleep_export_round_trip() {
    let tsv: &str = concat!(
        "# facade integration dataset\n",
        "text\tThe quick brown fox visited the cedar cabin.\n",
        "text\tRenew the hardware backup key before November.\n",
        "symbol\tboot_ok\n",
        "scalar\ttemp_c\t42000\n",
        "triple\tdog\tis_a\tmammal\n",
        "triple\tmammal\thas_trait\twarm_blooded\n",
        "triple\tfrance\thas_capital\tparis\n",
        "triple\tfrance\thas_capital\tlyon\n",
        "triple\tsx_0\trel_a\tsy_0\n",
        "triple\tsy_0\trel_b\tsz_0\n",
        "triple\tsx_0\trel_c\tsz_0\n",
        "triple\tsx_1\trel_a\tsy_1\n",
        "triple\tsy_1\trel_b\tsz_1\n",
        "triple\tsx_1\trel_c\tsz_1\n",
        "triple\tsx_2\trel_a\tsy_2\n",
        "triple\tsy_2\trel_b\tsz_2\n",
        "triple\tsx_2\trel_c\tsz_2\n",
        "triple\thx_0\trel_a\thy_0\n",
        "triple\thy_0\trel_b\thz_0\n",
    );
    let mut brain: EngramBrain = EngramBrain::default();
    let imp: ImportReport = DataImporter::import_reader(
        &mut brain,
        Cursor::new(tsv.as_bytes()),
        ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(imp.get_texts(), 2);
    assert_eq!(imp.get_symbols(), 1);
    assert_eq!(imp.get_scalars(), 1);
    assert_eq!(imp.get_triples(), 15);
    assert_eq!(imp.get_skipped_lines(), 1);
    let strict: GroundedQuery = GroundedQuery::strict();
    let inferred: GroundedQuery = GroundedQuery::with_policy(GroundPolicy::with_inferred());
    assert_eq!(
        strict
            .answer(&brain, "dog is_a ?")
            .try_get_answer()
            .as_deref(),
        Some("mammal")
    );
    assert_eq!(
        strict.answer(&brain, "fox").try_get_answer().as_deref(),
        Some("The quick brown fox visited the cedar cabin.")
    );
    assert_eq!(
        strict
            .answer(&brain, "dog has_trait ?")
            .try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert_eq!(
        inferred
            .answer(&brain, "dog has_trait ?")
            .try_get_answer()
            .as_deref(),
        Some("warm_blooded")
    );
    assert!(
        inferred
            .check_claim(&brain, "dog", "has_trait", "warm_blooded")
            .is_grounded()
    );
    let conflict: GroundVerdict = strict.answer(&brain, "france has_capital ?");
    assert!(matches!(
        conflict.try_get_abstain_reason(),
        Some(AbstainReason::AmbiguousConflict { .. })
    ));
    assert_eq!(conflict.get_alternatives().len(), 2);
    assert_eq!(
        strict
            .answer(&brain, "unknown_planet_xyz")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let sleep_rep: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    assert!(sleep_rep.get_hypotheses_created() >= 1);
    assert_eq!(
        strict
            .answer(&brain, "hx_0 rel_c ?")
            .try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    let mut exp_opts: ExportOptions = ExportOptions::default();
    let _: &mut ExportOptions = exp_opts.set_format(DataFormat::Jsonl);
    let mut jsonl_first: Vec<u8> = Vec::new();
    let exp_first: ExportReport =
        DataExporter::export_writer(&brain, &mut jsonl_first, exp_opts).unwrap();
    assert_eq!(exp_first.get_triples(), 15);
    assert_eq!(exp_first.get_texts(), 2);
    assert_eq!(exp_first.get_symbols(), 0);
    assert_eq!(exp_first.get_scalars(), 0);
    assert_eq!(
        strict.answer(&brain, "fox").try_get_answer().as_deref(),
        Some("The quick brown fox visited the cedar cabin.")
    );
    let jsonl_text: String = String::from_utf8(jsonl_first.clone()).unwrap();
    assert!(
        !jsonl_text
            .lines()
            .any(|line: &str| line.contains("\"hx_0\"")
                && line.contains("\"rel_c\"")
                && line.contains("\"hz_0\""))
    );
    let mut restored: EngramBrain = EngramBrain::default();
    let mut imp_jsonl: ImportOptions = ImportOptions::default();
    let _: &mut ImportOptions = imp_jsonl.set_format(DataFormat::Jsonl);
    let _: ImportReport = DataImporter::import_reader(
        &mut restored,
        Cursor::new(jsonl_first.as_slice()),
        imp_jsonl,
    )
    .unwrap();
    let mut jsonl_second: Vec<u8> = Vec::new();
    let _: ExportReport =
        DataExporter::export_writer(&restored, &mut jsonl_second, exp_opts).unwrap();
    assert_eq!(jsonl_first, jsonl_second);
    let mut exp_with_hyp: ExportOptions = exp_opts;
    let _: &mut ExportOptions = exp_with_hyp.set_include_hypotheses(true);
    let mut jsonl_hyp: Vec<u8> = Vec::new();
    let hyp_rep: ExportReport =
        DataExporter::export_writer(&brain, &mut jsonl_hyp, exp_with_hyp).unwrap();
    assert!(hyp_rep.get_triples() > exp_first.get_triples());
}

#[test]
fn facade_forget_episode_and_fact_survive_sleep_and_round_trip() -> EngramResult<()> {
    let mut brain: EngramBrain = EngramBrain::default();
    let ephemeral: ObservationReport = brain.observe_text("ephemeral secret note")?;
    let ephemeral_id: u32 = ephemeral
        .try_get_episode_id()
        .ok_or(EngramError::UnknownEpisode(0))?;
    let _: ObservationReport = brain.observe_text("retained public note")?;
    let _: ObservationReport = brain.observe_triple("jupiter", "has_moon", "io")?;
    let _: ObservationReport = brain.observe_triple("jupiter", "has_moon", "europa")?;
    let _: SleepReport = brain.sleep(SleepConfig::default())?;
    let strict: GroundedQuery = GroundedQuery::strict();
    assert_eq!(
        strict
            .answer(&brain, "ephemeral")
            .try_get_answer()
            .as_deref(),
        Some("ephemeral secret note")
    );
    assert!(brain.forget_episode(ephemeral_id));
    assert!(!brain.forget_episode(ephemeral_id));
    assert!(brain.forget_fact("jupiter", "has_moon", "io"));
    assert!(!brain.forget_fact("jupiter", "has_moon", "io"));
    assert_eq!(
        strict.answer(&brain, "ephemeral").try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict
            .answer(&brain, "retained")
            .try_get_answer()
            .as_deref(),
        Some("retained public note")
    );
    assert_eq!(
        strict
            .answer(&brain, "jupiter has_moon ?")
            .try_get_answer()
            .as_deref(),
        Some("europa")
    );
    assert_eq!(
        strict
            .check_claim(&brain, "jupiter", "has_moon", "io")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let _: SleepReport = brain.sleep(SleepConfig::default())?;
    let encoded: Vec<u8> = brain.to_bytes()?;
    let reloaded: EngramBrain = EngramBrain::from_bytes(&encoded)?;
    assert_eq!(
        strict
            .answer(&reloaded, "ephemeral")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict
            .answer(&reloaded, "jupiter has_moon ?")
            .try_get_answer()
            .as_deref(),
        Some("europa")
    );
    let dumped: String = DataExporter::export_string(&reloaded, ExportOptions::default())?;
    assert!(!dumped.contains("ephemeral secret note"));
    assert!(!dumped.contains("jupiter\thas_moon\tio"));
    assert!(dumped.contains("retained public note"));
    assert!(dumped.contains("jupiter\thas_moon\teuropa"));
    let mut imported: EngramBrain = EngramBrain::default();
    let rep: ImportReport =
        DataImporter::import_str(&mut imported, &dumped, ImportOptions::default())?;
    assert_eq!(rep.get_texts(), 1);
    assert_eq!(rep.get_triples(), 1);
    Ok(())
}
