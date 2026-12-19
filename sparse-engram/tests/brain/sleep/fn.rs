use super::*;

#[test]
fn sleep_consolidates_compresses_and_induces_synthetic_rem_rules() {
    let mut brain: EngramBrain = EngramBrain::default();
    let mut rng: SeededRng = SeededRng::new(2_026);
    let mut protos: Vec<Sdr> = Vec::new();
    for c_idx in 0..10_usize {
        let proto: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
        let label: String = format!("cat_{c_idx}");
        for _ in 0..40_usize {
            let sample: Sdr = proto.corrupt_blocks(8, 64, &mut rng);
            let _: ObservationReport = brain.observe_labelled_sdr(sample, &label).unwrap();
        }
        protos.push(proto);
    }
    for i in 0..40_usize {
        let s: String = format!("ent_{i}");
        let o: String = format!("val_{i}");
        let _: ObservationReport = brain.observe_triple(&s, "rel_k", &o).unwrap();
    }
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
    for seq_idx in 0..4_usize {
        let t0: String = format!("q{seq_idx}_0");
        let t1: String = format!("q{seq_idx}_1");
        let t2: String = format!("q{seq_idx}_2");
        for _ in 0..2_usize {
            brain.reset_sequence();
            let _: ObservationReport = brain.observe_symbol(&t0).unwrap();
            let _: ObservationReport = brain.observe_symbol(&t1).unwrap();
            let _: ObservationReport = brain.observe_symbol(&t2).unwrap();
        }
    }
    let eps_before: u32 = brain.get_hippocampus().stats().get_episode_count();
    let report: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    assert_eq!(report.get_nrem_cycles_run(), 2);
    assert!(report.get_episodes_replayed() > 0);
    assert!(report.get_episodes_consolidated() > 0);
    assert!(report.get_episodes_pruned() > 0);
    assert!(report.get_bytes_after() * 2 <= report.get_bytes_before());
    let eps_after: u32 = brain.get_hippocampus().stats().get_episode_count();
    assert!(eps_after * 10 < eps_before * 3);
    assert!(report.get_rules_induced() >= 1);
    assert!(report.get_hypotheses_created() >= 1);
    let mut correct: usize = 0;
    for (c_idx, proto) in protos.iter().enumerate() {
        for _ in 0..10_usize {
            let test_sdr: Sdr = proto.corrupt_blocks(9, 64, &mut rng);
            let hits: Vec<ClassificationResult> = brain.classify_sdr(&test_sdr, 1);
            if !hits.is_empty()
                && hits[0].get_label() == &format!("cat_{c_idx}")
                && hits[0].get_from_neocortex()
            {
                correct += 1;
            }
        }
    }
    assert!(correct >= 95);
    let hyp_fact: Option<&SemanticFact> = brain
        .get_lexicon()
        .lookup_with_mode("hx_0", EncodingMode::Symbol)
        .and_then(|sx: u32| {
            let rc: u32 = brain
                .get_lexicon()
                .lookup_with_mode("rel_c", EncodingMode::Symbol)?;
            let sz: u32 = brain
                .get_lexicon()
                .lookup_with_mode("hz_0", EncodingMode::Symbol)?;
            brain.get_neocortex().get_fact(sx, rc, sz)
        });
    assert!(hyp_fact.is_some());
    assert_eq!(hyp_fact.unwrap().get_status(), FactStatus::Hypothesis);
    let hyp_qa: Vec<QueryAnswer> = brain.query_relation(Some("hx_0"), Some("rel_c"), None, 3);
    assert_eq!(hyp_qa[0].get_text(), "hz_0");
    assert!(hyp_qa[0].get_is_hypothesis());
    for seq_idx in 0..4_usize {
        brain.reset_sequence();
        let _: ObservationReport = brain.step_symbol(&format!("q{seq_idx}_0"), false).unwrap();
        let _: ObservationReport = brain.step_symbol(&format!("q{seq_idx}_1"), false).unwrap();
        let preds: Vec<Prediction> = brain.predict(2);
        assert_eq!(preds[0].get_text(), &format!("q{seq_idx}_2"));
    }
    let bytes_after: Vec<u8> = brain.to_bytes().unwrap();
    let reloaded: EngramBrain = EngramBrain::from_bytes(&bytes_after).unwrap();
    assert_eq!(reloaded.to_bytes().unwrap(), bytes_after);
}

#[test]
fn sleep_honors_caller_supplied_prune_threshold() {
    let mut cfg: BrainConfig = BrainConfig::default();
    cfg.get_mut_cortex().set_initial_permanence(40);
    let mut brain: EngramBrain = EngramBrain::with_config(cfg).unwrap();
    let _: ObservationReport = brain.observe_symbol("alpha").unwrap();
    let _: ObservationReport = brain.observe_symbol("beta").unwrap();
    let grown: u32 = brain.get_cortex().stats().get_distal_segments();
    assert_eq!(grown, 32);
    let mut mild: SleepConfig = SleepConfig::default();
    mild.set_nrem_cycles(0)
        .set_downscale_threshold(0)
        .set_downscale_delta(0)
        .set_prune_threshold(12)
        .set_prune_consolidated_episodes(false)
        .set_rem_enabled(false);
    let mild_report: SleepReport = brain.sleep(mild).unwrap();
    assert_eq!(mild_report.get_segments_pruned(), 0);
    assert_eq!(brain.get_cortex().stats().get_distal_segments(), 32);
    let mut strict: SleepConfig = mild;
    strict.set_prune_threshold(50);
    let strict_report: SleepReport = brain.sleep(strict).unwrap();
    assert_eq!(strict_report.get_segments_pruned(), 32);
    assert_eq!(brain.get_cortex().stats().get_distal_segments(), 0);
}

#[test]
fn sleep_preserves_text_episodes_and_forget_episode_persists() {
    let mut brain: EngramBrain = EngramBrain::default();
    let n0: u32 = brain
        .observe_text("database server listens on port 5432")
        .unwrap()
        .try_get_episode_id()
        .unwrap();
    let n1: u32 = brain
        .observe_text("backup schedule runs nightly at midnight")
        .unwrap()
        .try_get_episode_id()
        .unwrap();
    let n2: u32 = brain
        .observe_text("cache cluster restarts automatically on alert")
        .unwrap()
        .try_get_episode_id()
        .unwrap();
    brain.reset_sequence();
    let s0: u32 = brain
        .observe_symbol("sig_start")
        .unwrap()
        .try_get_episode_id()
        .unwrap();
    let mixed_text: u32 = brain
        .observe_text("release checklist requires full verification")
        .unwrap()
        .try_get_episode_id()
        .unwrap();
    let s1: u32 = brain
        .observe_symbol("sig_end")
        .unwrap()
        .try_get_episode_id()
        .unwrap();
    let _: ObservationReport = brain.observe_triple("alpha", "links", "beta").unwrap();
    let _: ObservationReport = brain
        .observe_labelled_text("sunny warm clear morning sky", "weather")
        .unwrap();
    let _: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    for id in [n0, n1, n2, mixed_text] {
        let ep: &Episode = brain.get_hippocampus().get(id).unwrap();
        assert!(!ep.get_consolidated());
    }
    assert!(brain.get_hippocampus().get(s0).is_none());
    assert!(brain.get_hippocampus().get(s1).is_none());
    let survived_mixed: &Episode = brain.get_hippocampus().get(mixed_text).unwrap();
    assert_eq!(survived_mixed.try_get_prev_episode(), None);
    assert_eq!(survived_mixed.try_get_next_episode(), None);
    assert_eq!(brain.get_hippocampus().stats().get_episode_count(), 4);
    assert!(!brain.forget_episode(999));
    assert!(brain.forget_episode(n1));
    assert!(!brain.forget_episode(n1));
    let ephemeral: u32 = brain
        .observe_text("temporary scratchpad reminder")
        .unwrap()
        .try_get_episode_id()
        .unwrap();
    assert!(brain.forget_episode(ephemeral));
    let _: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    let bytes: Vec<u8> = brain.to_bytes().unwrap();
    let reloaded: EngramBrain = EngramBrain::from_bytes(&bytes).unwrap();
    assert_eq!(reloaded.to_bytes().unwrap(), bytes);
    assert!(reloaded.get_hippocampus().get(n1).is_none());
    assert!(reloaded.get_hippocampus().get(ephemeral).is_none());
    assert!(reloaded.get_hippocampus().get(n0).is_some());
    assert!(reloaded.get_hippocampus().get(n2).is_some());
    assert!(
        reloaded
            .recall_text("backup schedule nightly midnight", 5)
            .is_empty()
    );
    let kept: Vec<QueryAnswer> = reloaded.recall_text("database server port 5432", 2);
    assert!(!kept.is_empty());
    assert!(kept[0].get_text().contains("5432"));
}

#[test]
fn forget_fact_removes_from_neocortex_bundle_and_hippocampus_permanently() {
    let mut brain: EngramBrain = EngramBrain::default();
    assert!(!brain.forget_fact("unknown", "rel", "obj"));
    let _: ObservationReport = brain
        .observe_triple("France", "has_capital", "Paris")
        .unwrap();
    let _: ObservationReport = brain
        .observe_triple("Japan", "has_capital", "Tokyo")
        .unwrap();
    let rel_id: u32 = brain
        .get_lexicon()
        .lookup_with_mode("has_capital", EncodingMode::Symbol)
        .unwrap();
    let fr_id: u32 = brain
        .get_lexicon()
        .lookup_with_mode("france", EncodingMode::Symbol)
        .unwrap();
    let pa_id: u32 = brain
        .get_lexicon()
        .lookup_with_mode("paris", EncodingMode::Symbol)
        .unwrap();
    assert_eq!(
        brain
            .get_neocortex()
            .get_bundle(rel_id)
            .unwrap()
            .entry_count(),
        2
    );
    assert!(brain.forget_fact("  france ", "HAS_CAPITAL", "PARIS"));
    assert!(!brain.forget_fact("france", "has_capital", "paris"));
    assert!(
        brain
            .get_neocortex()
            .get_fact(fr_id, rel_id, pa_id)
            .is_none()
    );
    assert!(
        brain
            .query_relation(Some("france"), Some("has_capital"), None, 5)
            .is_empty()
    );
    assert_eq!(
        brain
            .get_neocortex()
            .get_bundle(rel_id)
            .unwrap()
            .entry_count(),
        1
    );
    assert_eq!(brain.get_hippocampus().stats().get_episode_count(), 1);
    let _: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    let bytes: Vec<u8> = brain.to_bytes().unwrap();
    let mut reloaded: EngramBrain = EngramBrain::from_bytes(&bytes).unwrap();
    assert!(
        reloaded
            .query_relation(Some("france"), Some("has_capital"), None, 5)
            .is_empty()
    );
    assert_eq!(
        reloaded.query_relation(Some("japan"), Some("has_capital"), None, 5)[0].get_text(),
        "tokyo"
    );
    assert!(reloaded.forget_fact("japan", "has_capital", "tokyo"));
    assert!(reloaded.get_neocortex().get_bundle(rel_id).is_none());
    let _: SleepReport = reloaded.sleep(SleepConfig::default()).unwrap();
    let final_bytes: Vec<u8> = reloaded.to_bytes().unwrap();
    let final_brain: EngramBrain = EngramBrain::from_bytes(&final_bytes).unwrap();
    assert!(
        final_brain
            .query_relation(Some("japan"), Some("has_capital"), None, 5)
            .is_empty()
    );
}

#[test]
fn brain_supports_cjk_observe_recall_classify_and_ask() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain.observe_text("服务器数据库端口配置 5432").unwrap();
    let _: ObservationReport = brain.observe_text("今天天气晴朗适合出门散步").unwrap();
    let _: ObservationReport = brain
        .observe_labelled_text("数据库连接超时错误排查", "运维")
        .unwrap();
    let _: ObservationReport = brain
        .observe_labelled_text("新鲜苹果香蕉水果沙拉", "饮食")
        .unwrap();
    let _: ObservationReport = brain.observe_triple("东京", "首都属于", "日本").unwrap();
    let recalled: Vec<QueryAnswer> = brain.recall_text("数据库端口", 2);
    assert!(!recalled.is_empty());
    assert!(recalled[0].get_text().contains("数据库"));
    let classified: Vec<ClassificationResult> = brain.classify_text("数据库超时排查", 1);
    assert_eq!(classified[0].get_label(), "运维");
    let asked_rel: Vec<QueryAnswer> = brain.ask("东京 首都属于 ?", 2);
    assert_eq!(asked_rel[0].get_text(), "日本");
    let asked_note: Vec<QueryAnswer> = brain.ask("数据库端口", 3);
    assert!(
        asked_note
            .iter()
            .any(|ans: &QueryAnswer| ans.get_text().contains("数据库"))
    );
    let _: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    let post_sleep: Vec<QueryAnswer> = brain.recall_text("数据库端口", 2);
    assert!(!post_sleep.is_empty());
    assert!(post_sleep[0].get_text().contains("5432"));
}

#[test]
fn sleep_caps_temporal_replay_chain_length_at_sixteen() {
    let mut brain: EngramBrain = EngramBrain::compact();
    for idx in 0..20_usize {
        let _: ObservationReport = brain.observe_symbol(&format!("step_{idx}")).unwrap();
    }
    let mut sleep_cfg: SleepConfig = SleepConfig::default();
    sleep_cfg.set_nrem_cycles(1).set_rem_enabled(false);
    let report: SleepReport = brain.sleep(sleep_cfg).unwrap();
    assert_eq!(report.get_episodes_replayed(), 16);
}

#[test]
fn sleep_skips_unresolvable_class_id_and_prefers_valid_label_id() {
    let base: EngramBrain = EngramBrain::compact();
    let pat: Sdr = base.get_encoder().encode_text("hello");
    let raw: Vec<u8> = base.to_bytes().unwrap();
    let mut empty_snap: BrainSnapshot = EngramCodec::decode(&raw).unwrap();
    let mut dangling_ep: Episode = Episode::default();
    dangling_ep
        .set_id(0)
        .set_pattern(pat.clone())
        .set_payload(EpisodePayload::Labelled {
            label: None,
            class_id: 999,
        });
    empty_snap
        .get_mut_hippocampus()
        .set_next_id(1)
        .set_episodes(vec![dangling_ep]);
    let encoded_empty: Vec<u8> = EngramCodec::encode(&empty_snap).unwrap();
    let mut empty_brain: EngramBrain = EngramBrain::from_bytes(&encoded_empty).unwrap();
    let empty_report: SleepReport = empty_brain.sleep(SleepConfig::default()).unwrap();
    assert_eq!(empty_report.get_episodes_replayed(), 0);
    assert_eq!(empty_report.get_episodes_consolidated(), 0);
    assert_eq!(empty_brain.get_neocortex().stats().get_concept_count(), 0);
    assert!(empty_brain.classify_sdr(&pat, 3).is_empty());
    let empty_asked: Vec<QueryAnswer> = empty_brain.ask("hello", 3);
    assert!(empty_asked.iter().all(|ans: &QueryAnswer| {
        ans.get_source() == AnswerSource::Concept && ans.get_text() == "?"
    }));
    let empty_verdict: GroundVerdict = GroundedQuery::strict().answer(&empty_brain, "hello");
    assert!(!empty_verdict.is_grounded());
    assert!(empty_brain.to_bytes().is_ok());
    let mut labelled_snap: BrainSnapshot = EngramCodec::decode(&raw).unwrap();
    let lexicon: Lexicon = Lexicon::from_entries(vec![LexiconEntry::new(
        0,
        "greeting".to_string(),
        EncodingMode::Symbol,
    )])
    .unwrap();
    let mut valid_ep: Episode = Episode::default();
    valid_ep
        .set_id(0)
        .set_pattern(pat.clone())
        .set_payload(EpisodePayload::Labelled {
            label: Some(0),
            class_id: 999,
        });
    labelled_snap.set_lexicon(lexicon);
    labelled_snap
        .get_mut_hippocampus()
        .set_next_id(1)
        .set_episodes(vec![valid_ep]);
    let encoded_labelled: Vec<u8> = EngramCodec::encode(&labelled_snap).unwrap();
    let mut labelled_brain: EngramBrain = EngramBrain::from_bytes(&encoded_labelled).unwrap();
    let labelled_report: SleepReport = labelled_brain.sleep(SleepConfig::default()).unwrap();
    assert_eq!(labelled_report.get_episodes_consolidated(), 1);
    assert_eq!(
        labelled_brain.get_neocortex().stats().get_concept_count(),
        1
    );
    let cls: Vec<ClassificationResult> = labelled_brain.classify_sdr(&pat, 3);
    assert_eq!(cls.len(), 1);
    assert_eq!(cls[0].get_label(), "greeting");
    assert!(cls[0].get_from_neocortex());
    let asked: Vec<QueryAnswer> = labelled_brain.ask("hello", 3);
    assert!(asked.iter().any(|ans: &QueryAnswer| {
        ans.get_text() == "greeting" && ans.get_source() == AnswerSource::Concept
    }));
    let verdict: GroundVerdict = GroundedQuery::strict().answer(&labelled_brain, "hello");
    assert_eq!(
        verdict.try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert!(labelled_brain.to_bytes().is_ok());
    let mut text_snap: BrainSnapshot = EngramCodec::decode(&raw).unwrap();
    let text_lex: Lexicon = Lexicon::from_entries(vec![LexiconEntry::new(
        0,
        "stale consolidated note".to_string(),
        EncodingMode::Text,
    )])
    .unwrap();
    let mut consol_text_ep: Episode = Episode::default();
    consol_text_ep
        .set_id(0)
        .set_pattern(base.get_encoder().encode_text("stale consolidated note"))
        .set_payload(EpisodePayload::Text(0))
        .set_consolidated(true);
    text_snap.set_lexicon(text_lex);
    text_snap
        .get_mut_hippocampus()
        .set_next_id(1)
        .set_episodes(vec![consol_text_ep]);
    let mut text_brain: EngramBrain =
        EngramBrain::from_bytes(&EngramCodec::encode(&text_snap).unwrap()).unwrap();
    assert!(!text_brain.recall_text("stale consolidated", 3).is_empty());
    let prune_rep: SleepReport = text_brain.sleep(SleepConfig::default()).unwrap();
    assert_eq!(prune_rep.get_episodes_pruned(), 1);
    assert!(text_brain.recall_text("stale consolidated", 3).is_empty());
}
