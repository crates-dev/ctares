use super::*;

#[test]
fn empty_brain_presets_and_bit_exact_persistence_round_trip() {
    let brain: EngramBrain = EngramBrain::default();
    let compact: EngramBrain = EngramBrain::compact();
    let rich: EngramBrain = EngramBrain::rich();
    assert_eq!(compact.get_config().get_sdr().get_width(), 1_024);
    assert_eq!(rich.get_config().get_sdr().get_width(), 4_096);
    let stats: BrainStats = brain.inspect().unwrap();
    assert_eq!(stats.get_lexicon_count(), 0);
    assert_eq!(stats.get_step_count(), 0);
    assert!(stats.get_codec().get_total_bytes() <= 256);
    assert!(stats.get_estimated_ram_bytes() > 0);
    let empty_bytes: Vec<u8> = brain.to_bytes().unwrap();
    assert!(empty_bytes.len() <= 256);
    let restored_empty: EngramBrain = EngramBrain::from_bytes(&empty_bytes).unwrap();
    assert_eq!(restored_empty.to_bytes().unwrap(), empty_bytes);
    let mut populated: EngramBrain = EngramBrain::default();
    let _: ObservationReport = populated.observe_symbol("Alpha").unwrap();
    let _: ObservationReport = populated.observe_symbol("beta").unwrap();
    let _: ObservationReport = populated.observe_text("the sky is bright blue").unwrap();
    let _: ObservationReport = populated.observe_scalar("temp", 22_500).unwrap();
    let _: ObservationReport = populated
        .observe_triple("France", "has_capital", "Paris")
        .unwrap();
    let _: ObservationReport = populated.observe_triple("dog", "is_a", "mammal").unwrap();
    let _: ObservationReport = populated
        .observe_labelled_text("sunny warm morning", "weather")
        .unwrap();
    let mut rng: SeededRng = SeededRng::new(17);
    let raw: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let _: ObservationReport = populated.observe_sdr(raw).unwrap();
    let raw_bytes: Vec<u8> = populated.to_bytes().unwrap();
    let reloaded: EngramBrain = EngramBrain::from_bytes(&raw_bytes).unwrap();
    assert_eq!(reloaded.to_bytes().unwrap(), raw_bytes);
    let file_path: PathBuf =
        env::temp_dir().join(format!("engram-brain-test-{}.eng", process::id()));
    let written: usize = populated.save_file(&file_path).unwrap();
    assert_eq!(written, raw_bytes.len());
    let from_disk: EngramBrain = EngramBrain::load_file(&file_path).unwrap();
    assert_eq!(from_disk.to_bytes().unwrap(), raw_bytes);
    let _: Result<(), io::Error> = fs::remove_file(&file_path);
}

#[test]
fn brain_rejects_invalid_config_and_mismatched_sdr_width() {
    let mut bad: BrainConfig = BrainConfig::default();
    bad.get_mut_sdr().set_width(0);
    assert!(matches!(
        EngramBrain::with_config(bad),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut brain: EngramBrain = EngramBrain::default();
    let wrong: Sdr = Sdr::empty(1_024);
    assert_eq!(
        brain.observe_sdr(wrong.clone()),
        Err(EngramError::DimensionMismatch {
            expected: 2_048,
            actual: 1_024,
        })
    );
    assert_eq!(
        brain.observe_labelled_sdr(wrong, "cls"),
        Err(EngramError::DimensionMismatch {
            expected: 2_048,
            actual: 1_024,
        })
    );
}

#[test]
fn brain_learn_false_leaves_lexicon_episodes_and_weights_unchanged() {
    let mut brain: EngramBrain = EngramBrain::default();
    let r1: ObservationReport = brain.observe_symbol("a").unwrap();
    assert!(r1.try_get_episode_id().is_some());
    assert_eq!(brain.get_lexicon().len(), 1);
    let segs_before: Vec<DendriticSegment> =
        brain.get_cortex().to_state().get_distal_segments().clone();
    let eps_before: u32 = brain.get_hippocampus().stats().get_episode_count();
    brain.reset_sequence();
    let bytes_before: Vec<u8> = brain.to_bytes().unwrap();
    let eval: ObservationReport = brain.step_symbol("unseen_token", false).unwrap();
    assert_eq!(eval.try_get_episode_id(), None);
    assert_eq!(brain.get_lexicon().len(), 1);
    assert_eq!(
        brain.get_hippocampus().stats().get_episode_count(),
        eps_before
    );
    assert_eq!(
        brain.get_cortex().to_state().get_distal_segments(),
        &segs_before
    );
    let scalar_eval: ObservationReport = brain.step_scalar("pressure", 101_325, false).unwrap();
    assert_eq!(scalar_eval.try_get_episode_id(), None);
    assert_eq!(brain.get_lexicon().len(), 1);
    let mut rng: SeededRng = SeededRng::new(3);
    let sdr: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let sdr_eval: ObservationReport = brain.step_sdr(sdr, false).unwrap();
    assert_eq!(sdr_eval.try_get_episode_id(), None);
    assert_eq!(
        brain.get_hippocampus().stats().get_episode_count(),
        eps_before
    );
    brain.reset_sequence();
    assert_eq!(brain.to_bytes().unwrap(), bytes_before);
}

#[test]
fn brain_load_file_rejects_oversized_file_without_unbounded_read() {
    let file_path: PathBuf =
        env::temp_dir().join(format!("engram-brain-oversized-{}.eng", process::id()));
    let file: File = File::create(&file_path).unwrap();
    let oversized: u64 = (ENGRAM_HEADER_LEN + MAX_PAYLOAD_LEN + 1) as u64;
    file.set_len(oversized).unwrap();
    drop(file);
    let result: Result<EngramBrain, EngramError> = EngramBrain::load_file(&file_path);
    let _: Result<(), io::Error> = fs::remove_file(&file_path);
    assert_eq!(
        result,
        Err(EngramError::PayloadTooLarge(MAX_PAYLOAD_LEN + 1))
    );
}

#[test]
fn brain_handles_eviction_and_text_recall_classification() {
    let mut cfg: BrainConfig = BrainConfig::default();
    cfg.get_mut_hippocampus().set_max_episodes(4);
    let mut brain: EngramBrain = EngramBrain::with_config(cfg).unwrap();
    let _: ObservationReport = brain.observe_symbol("t0").unwrap();
    let _: ObservationReport = brain.observe_symbol("t1").unwrap();
    for i in 0..8_usize {
        let _: ObservationReport = brain
            .observe_labelled_text(&format!("sample document {i}"), "docs")
            .unwrap();
    }
    let _: ObservationReport = brain.observe_symbol("t2").unwrap();
    let bytes: Vec<u8> = brain.to_bytes().unwrap();
    let reloaded: EngramBrain = EngramBrain::from_bytes(&bytes).unwrap();
    assert_eq!(reloaded.to_bytes().unwrap(), bytes);
    let mut text_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = text_brain
        .observe_text("rust achieves memory safety without garbage collection")
        .unwrap();
    let _: ObservationReport = text_brain
        .observe_labelled_text("warm sunny clear beach sky", "summer")
        .unwrap();
    let _: ObservationReport = text_brain
        .observe_labelled_text("cold snowy icy mountain wind", "winter")
        .unwrap();
    let hits: Vec<QueryAnswer> = text_brain.recall_text("memory safety rust", 2);
    assert!(!hits.is_empty());
    assert!(hits[0].get_text().contains("rust"));
    let cls: Vec<ClassificationResult> = text_brain.classify_text("snowy icy wind", 1);
    assert_eq!(cls[0].get_label(), "winter");
}

fn assert_send_sync<T>()
where
    T: Send + Sync,
{
}

#[test]
fn public_engine_types_are_send_and_sync() {
    assert_send_sync::<EngramBrain>();
    assert_send_sync::<Cortex>();
    assert_send_sync::<Hippocampus>();
    assert_send_sync::<Neocortex>();
    assert_send_sync::<InvertedBitIndex>();
    assert_send_sync::<SdrEncoder>();
    assert_send_sync::<Sdr>();
}

#[test]
fn brain_lifecycle_apical_symbol_eviction_recall_formats_and_edges() {
    let mut cfg: BrainConfig = BrainConfig::compact();
    cfg.get_mut_hippocampus().set_max_episodes(2);
    let mut brain: EngramBrain = EngramBrain::with_config(cfg).unwrap();
    let empty_fb: FeedbackReport = brain.feedback(500);
    assert_eq!(empty_fb.get_rpe_bps(), 500);
    brain.set_apical_context(Some("focus"));
    let _: ObservationReport = brain.observe_symbol("caf\u{00E9}").unwrap();
    brain.set_apical_context(None);
    let _: ObservationReport = brain.observe_symbol("second").unwrap();
    let _: ObservationReport = brain.observe_triple("alpha", "links", "beta").unwrap();
    assert_eq!(brain.get_hippocampus().stats().get_episode_count(), 2);
    let mut rng: SeededRng = SeededRng::new(77);
    let width: u16 = brain.get_config().get_sdr().get_width();
    let block: u16 = brain.get_config().get_sdr().get_block_size();
    let label_sdr: Sdr = Sdr::random_block_code(width, block, &mut rng).unwrap();
    let _: ObservationReport = brain.observe_labelled_sdr(label_sdr, "kind").unwrap();
    assert_eq!(brain.get_hippocampus().stats().get_episode_count(), 2);
    assert!(!brain.forget_fact("alpha", "no_such_rel", "beta"));
    assert!(!brain.forget_fact("alpha", "links", "no_such_obj"));
    let mut fmt_brain: EngramBrain = EngramBrain::compact();
    let raw_sdr: Sdr = Sdr::random_block_code(width, block, &mut rng).unwrap();
    assert!(fmt_brain.recall_sdr(&raw_sdr, 0).is_empty());
    let _: ObservationReport = fmt_brain.observe_sdr(raw_sdr.clone()).unwrap();
    let raw_hits: Vec<QueryAnswer> = fmt_brain.recall_sdr(&raw_sdr, 2);
    assert_eq!(raw_hits[0].get_text(), "raw_sdr");
    let _: ObservationReport = fmt_brain.observe_triple("alpha", "links", "beta").unwrap();
    let enc: &SdrEncoder = fmt_brain.get_encoder();
    let triple_sdr: Sdr = enc.encode_triple(
        &enc.encode_symbol("alpha"),
        &enc.encode_symbol("links"),
        &enc.encode_symbol("beta"),
    );
    let triple_hits: Vec<QueryAnswer> = fmt_brain.recall_sdr(&triple_sdr, 2);
    assert_eq!(triple_hits[0].get_text(), "alpha links beta");
    let _: ObservationReport = fmt_brain.observe_scalar("temp", 2_500).unwrap();
    let res: i64 = fmt_brain
        .get_config()
        .get_encoder()
        .get_default_scalar_resolution_milli();
    let scalar_sdr: Sdr = fmt_brain
        .get_encoder()
        .encode_channel_scalar("temp", 2_500, res);
    let scalar_hits: Vec<QueryAnswer> = fmt_brain.recall_sdr(&scalar_sdr, 2);
    assert_eq!(scalar_hits[0].get_text(), "temp=2500");
}

#[test]
fn brain_new_equality_empty_triples_and_eviction_sync() {
    assert!(EngramBrain::new() == EngramBrain::default());
    let mut seq_brain: EngramBrain = EngramBrain::compact();
    let _: ObservationReport = seq_brain.observe_triple("eq_s", "eq_r", "eq_o").unwrap();
    let restored: EngramBrain = EngramBrain::from_bytes(&seq_brain.to_bytes().unwrap()).unwrap();
    assert!(seq_brain == restored);
    let mut diff_apical: EngramBrain = restored.clone();
    diff_apical.set_apical_context(Some("ctx"));
    assert!(seq_brain != diff_apical);
    let mut diff_step: EngramBrain = EngramBrain::compact();
    let _: ObservationReport = diff_step.observe_symbol("other").unwrap();
    assert!(seq_brain != diff_step);
    let mut triple_brain: EngramBrain = EngramBrain::compact();
    assert_eq!(
        triple_brain.observe_triple("", "rel", "obj").unwrap(),
        ObservationReport::default()
    );
    assert_eq!(
        triple_brain.observe_triple("sub", "   ", "obj").unwrap(),
        ObservationReport::default()
    );
    assert_eq!(
        triple_brain.observe_triple("sub", "rel", "").unwrap(),
        ObservationReport::default()
    );
    assert_eq!(triple_brain.get_lexicon().len(), 0);
    let t_id: u32 = triple_brain
        .observe_triple("alice", "manages", "bob")
        .unwrap()
        .try_get_episode_id()
        .unwrap();
    let _: ObservationReport = triple_brain
        .observe_triple("alice", "manages", "bob")
        .unwrap();
    assert!(triple_brain.forget_episode(t_id));
    assert!(
        triple_brain
            .query_relation(Some("alice"), Some("manages"), None, 5)
            .is_empty()
    );
    let sym_id: u32 = triple_brain
        .observe_symbol("ephemeral_sym")
        .unwrap()
        .try_get_episode_id()
        .unwrap();
    assert!(triple_brain.forget_episode(sym_id));
    let mut cap_cfg: BrainConfig = BrainConfig::compact();
    cap_cfg.get_mut_hippocampus().set_max_episodes(2);
    let mut cap_brain: EngramBrain = EngramBrain::with_config(cap_cfg).unwrap();
    let _: ObservationReport = cap_brain.observe_text("shared alpha_only").unwrap();
    let _: ObservationReport = cap_brain.observe_text("shared beta_only").unwrap();
    let _: ObservationReport = cap_brain.observe_triple("k", "r", "v").unwrap();
    assert!(cap_brain.recall_text("alpha_only", 5).is_empty());
    assert!(!cap_brain.recall_text("shared", 5).is_empty());
    let mut lbl_brain: EngramBrain = EngramBrain::with_config(cap_cfg).unwrap();
    let _: ObservationReport = lbl_brain.observe_text("evict_me_text").unwrap();
    let _: ObservationReport = lbl_brain.observe_text("keep_me_text").unwrap();
    let width: u16 = lbl_brain.get_config().get_sdr().get_width();
    let block: u16 = lbl_brain.get_config().get_sdr().get_block_size();
    let mut rng: SeededRng = SeededRng::new(11);
    let pat: Sdr = Sdr::random_block_code(width, block, &mut rng).unwrap();
    let _: ObservationReport = lbl_brain.observe_labelled_sdr(pat.clone(), "tag").unwrap();
    assert!(lbl_brain.recall_text("evict_me_text", 5).is_empty());
    let labelled_hits: Vec<QueryAnswer> = lbl_brain.recall_sdr(&pat, 3);
    assert_eq!(labelled_hits[0].get_source(), AnswerSource::Concept);
    let mut txt_evict: EngramBrain = EngramBrain::with_config(cap_cfg).unwrap();
    let _: ObservationReport = txt_evict.observe_text("first_gone").unwrap();
    let _: ObservationReport = txt_evict.observe_text("second_kept").unwrap();
    let _: ObservationReport = txt_evict.observe_text("third_kept").unwrap();
    assert!(txt_evict.recall_text("first_gone", 5).is_empty());
    txt_evict.reset_sequence();
    let _: ObservationReport = txt_evict.observe_text("second_kept").unwrap();
    let mut cat_snap: BrainSnapshot =
        EngramCodec::decode(&EngramBrain::compact().to_bytes().unwrap()).unwrap();
    let cat_lex: Lexicon = Lexicon::from_entries(vec![LexiconEntry::new(
        0,
        "topic".to_string(),
        EncodingMode::Category,
    )])
    .unwrap();
    cat_snap.set_lexicon(cat_lex);
    let cat_brain: EngramBrain =
        EngramBrain::from_bytes(&EngramCodec::encode(&cat_snap).unwrap()).unwrap();
    assert_eq!(cat_brain.get_lexicon().len(), 1);
    let stats: BrainStats = txt_evict.inspect().unwrap();
    assert!(stats.get_estimated_ram_bytes() > 0);
}
