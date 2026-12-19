use super::*;

#[test]
fn brain_predicts_third_order_sequences_and_one_shot_chains() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain.observe_symbol("once_a").unwrap();
    let _: ObservationReport = brain.observe_symbol("once_b").unwrap();
    brain.reset_sequence();
    let _: ObservationReport = brain.step_symbol("once_a", false).unwrap();
    let one_shot: Vec<Prediction> = brain.predict(3);
    assert!(!one_shot.is_empty());
    assert_eq!(one_shot[0].get_text(), "once_b");
    for _ in 0..3_usize {
        brain.reset_sequence();
        for tok in ["a", "b", "c", "d"] {
            let _: ObservationReport = brain.observe_symbol(tok).unwrap();
        }
        brain.reset_sequence();
        for tok in ["x", "b", "c", "y"] {
            let _: ObservationReport = brain.observe_symbol(tok).unwrap();
        }
    }
    brain.reset_sequence();
    for tok in ["a", "b", "c"] {
        let _: ObservationReport = brain.step_symbol(tok, false).unwrap();
    }
    let pred_a: Vec<Prediction> = brain.predict(3);
    assert_eq!(pred_a[0].get_text(), "d");
    assert!(!brain.predict_sdr().is_empty());
    brain.reset_sequence();
    for tok in ["x", "b", "c"] {
        let _: ObservationReport = brain.step_symbol(tok, false).unwrap();
    }
    let pred_x: Vec<Prediction> = brain.predict(3);
    assert_eq!(pred_x[0].get_text(), "y");
}

#[test]
fn brain_reward_and_reversal_learning_switches_top_prediction() {
    let mut brain: EngramBrain = EngramBrain::default();
    for _ in 0..3_usize {
        brain.reset_sequence();
        let _: ObservationReport = brain.observe_symbol("cue").unwrap();
        let _: ObservationReport = brain.observe_symbol("opt_a").unwrap();
        brain.reset_sequence();
        let _: ObservationReport = brain.observe_symbol("cue").unwrap();
        let _: ObservationReport = brain.observe_symbol("opt_b").unwrap();
    }
    for _ in 0..5_usize {
        brain.reset_sequence();
        let _: ObservationReport = brain.observe_symbol("cue").unwrap();
        let _: ObservationReport = brain.observe_symbol("opt_a").unwrap();
        let fb_a: FeedbackReport = brain.feedback(8_000);
        assert!(fb_a.get_rpe_bps() > 0);
        brain.reset_sequence();
        let _: ObservationReport = brain.observe_symbol("cue").unwrap();
        let _: ObservationReport = brain.observe_symbol("opt_b").unwrap();
        let fb_b: FeedbackReport = brain.feedback(-8_000);
        assert!(fb_b.get_rpe_bps() < 0);
    }
    brain.reset_sequence();
    let _: ObservationReport = brain.step_symbol("cue", false).unwrap();
    let p1: Vec<Prediction> = brain.predict(2);
    assert_eq!(p1[0].get_text(), "opt_a");
    for _ in 0..10_usize {
        brain.reset_sequence();
        let _: ObservationReport = brain.observe_symbol("cue").unwrap();
        let _: ObservationReport = brain.observe_symbol("opt_a").unwrap();
        let _: FeedbackReport = brain.feedback(-8_000);
        brain.reset_sequence();
        let _: ObservationReport = brain.observe_symbol("cue").unwrap();
        let _: ObservationReport = brain.observe_symbol("opt_b").unwrap();
        let _: FeedbackReport = brain.feedback(8_000);
    }
    brain.reset_sequence();
    let _: ObservationReport = brain.step_symbol("cue", false).unwrap();
    let p2: Vec<Prediction> = brain.predict(2);
    assert_eq!(p2[0].get_text(), "opt_b");
}

#[test]
fn brain_supports_relational_qa_multihop_analogy_and_ask() {
    let mut brain: EngramBrain = EngramBrain::default();
    let triples: [(&str, &str, &str); 9] = [
        ("France", "has_capital", "Paris"),
        ("Japan", "has_capital", "Tokyo"),
        ("Italy", "has_capital", "Rome"),
        ("dog", "is_a", "mammal"),
        ("mammal", "is_a", "animal"),
        ("mammal", "has_trait", "warm_blooded"),
        ("whale", "is_a", "mammal"),
        ("paris", "located_in", "france"),
        ("france", "located_in", "europe"),
    ];
    for (s, r, o) in triples {
        let _: ObservationReport = brain.observe_triple(s, r, o).unwrap();
    }
    assert_eq!(brain.get_cortex().stats().get_distal_segments(), 0);
    let direct: Vec<QueryAnswer> =
        brain.query_relation(Some("france"), Some("has_capital"), None, 3);
    assert_eq!(direct[0].get_text(), "paris");
    assert_eq!(direct[0].get_source(), AnswerSource::SemanticFact);
    assert!(!direct[0].get_is_hypothesis());
    let rev: Vec<QueryAnswer> = brain.query_relation(None, Some("has_capital"), Some("tokyo"), 3);
    assert_eq!(rev[0].get_text(), "japan");
    let inherited: Vec<QueryAnswer> =
        brain.query_relation(Some("whale"), Some("has_trait"), None, 3);
    assert_eq!(inherited[0].get_text(), "warm_blooded");
    assert_eq!(inherited[0].get_source(), AnswerSource::InferredFact);
    let trans: Vec<QueryAnswer> = brain.query_relation(Some("paris"), Some("located_in"), None, 5);
    assert!(trans.iter().any(|a: &QueryAnswer| a.get_text() == "europe"));
    let analogies: Vec<AnalogyResult> = brain.analogy("France", "Paris", "Italy", 3);
    assert_eq!(analogies[0].get_answer(), "rome");
    assert_eq!(analogies[0].get_relation(), "has_capital");
    assert!(!analogies[0].get_via_vector_algebra());
    let ask_wild: Vec<QueryAnswer> = brain.ask("japan has_capital ?", 3);
    assert_eq!(ask_wild[0].get_text(), "tokyo");
    let ask_free: Vec<QueryAnswer> = brain.ask("what is france has_capital", 3);
    assert!(
        ask_free
            .iter()
            .any(|a: &QueryAnswer| a.get_text() == "paris")
    );
    let bytes: Vec<u8> = brain.to_bytes().unwrap();
    let restored: EngramBrain = EngramBrain::from_bytes(&bytes).unwrap();
    let restored_inh: Vec<QueryAnswer> =
        restored.query_relation(Some("dog"), Some("is_a"), None, 5);
    assert!(
        restored_inh
            .iter()
            .any(|a: &QueryAnswer| a.get_text() == "animal")
    );
    let restored_ana: Vec<AnalogyResult> = restored.analogy("france", "paris", "japan", 3);
    assert_eq!(restored_ana[0].get_answer(), "tokyo");
}

#[test]
fn brain_supports_apical_context_and_one_shot_classification() {
    let mut brain: EngramBrain = EngramBrain::default();
    let mut rng: SeededRng = SeededRng::new(91);
    let mut protos: Vec<Sdr> = Vec::new();
    for idx in 0..10_usize {
        let proto: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
        let label: String = format!("cls_{idx}");
        let _: ObservationReport = brain.observe_labelled_sdr(proto.clone(), &label).unwrap();
        protos.push(proto);
    }
    assert_eq!(brain.get_cortex().stats().get_distal_segments(), 0);
    for (idx, proto) in protos.iter().enumerate() {
        let noisy: Sdr = proto.corrupt_blocks(8, 64, &mut rng);
        let hits: Vec<ClassificationResult> = brain.classify_sdr(&noisy, 3);
        assert_eq!(hits[0].get_label(), &format!("cls_{idx}"));
    }
    brain.set_apical_context(Some("work mode"));
    let _: ObservationReport = brain.observe_symbol("desk").unwrap();
    brain.set_apical_context(None);
    assert!(brain.get_cortex().stats().get_apical_segments() > 0);
}

#[test]
fn brain_predict_handles_empty_scalar_partial_overlap_and_zero_score() {
    let mut brain: EngramBrain = EngramBrain::compact();
    assert!(brain.predict(0).is_empty());
    assert!(brain.predict(3).is_empty());
    let _: ObservationReport = brain.observe_symbol("solo").unwrap();
    assert!(brain.predict(3).is_empty());
    brain.reset_sequence();
    let _: ObservationReport = brain.observe_symbol("cue_sc").unwrap();
    let _: ObservationReport = brain.observe_scalar("alpha", 1_000).unwrap();
    brain.reset_sequence();
    let _: ObservationReport = brain.step_symbol("cue_sc", false).unwrap();
    assert!(brain.predict(3).is_empty());
    let _: ObservationReport = brain.observe_text("alpha zebra_extra").unwrap();
    for _ in 0..3_usize {
        brain.reset_sequence();
        let _: ObservationReport = brain.observe_symbol("branch").unwrap();
        let _: ObservationReport = brain.observe_symbol("alpha").unwrap();
        brain.reset_sequence();
        let _: ObservationReport = brain.observe_symbol("branch").unwrap();
        let _: ObservationReport = brain.observe_symbol("beta").unwrap();
    }
    brain.reset_sequence();
    let _: ObservationReport = brain.step_symbol("branch", false).unwrap();
    let preds: Vec<Prediction> = brain.predict(10);
    assert!(preds.iter().any(|p: &Prediction| p.get_text() == "alpha"));
    assert!(preds.iter().any(|p: &Prediction| p.get_text() == "beta"));
    let mut tiny_cfg: BrainConfig = BrainConfig::compact();
    tiny_cfg.set_sdr(SdrConfig::new(64, 8, 8));
    tiny_cfg
        .get_mut_cortex()
        .set_cells_per_column(1)
        .set_max_synapses_per_segment(64)
        .set_activation_threshold(2)
        .set_min_threshold(1)
        .set_connected_threshold(1)
        .set_prune_threshold(0)
        .set_initial_permanence(255)
        .set_permanence_increment(1);
    tiny_cfg.get_mut_neuromod().set_reward_ema_alpha_bps(0);
    let mut neg_brain: EngramBrain = EngramBrain::with_config(tiny_cfg).unwrap();
    let mut target_sym: String = String::new();
    let mut target_sdr: Sdr = Sdr::empty(64);
    for idx in 0..64_usize {
        let name: String = format!("p_bad_{idx}");
        let sdr: Sdr = neg_brain.get_encoder().encode_symbol(&name);
        if sdr.get_bits().last().copied().unwrap_or(63) < 60 {
            target_sym = name;
            target_sdr = sdr;
            break;
        }
    }
    let target_last: u16 = target_sdr.get_bits().last().copied().unwrap();
    let mut tail_sym: String = String::new();
    for idx in 0..512_usize {
        let name: String = format!("p_tail_{idx}");
        let sdr: Sdr = neg_brain.get_encoder().encode_symbol(&name);
        let last: u16 = sdr.get_bits().last().copied().unwrap();
        if sdr.overlap(&target_sdr) >= 3 && last > target_last {
            tail_sym = name;
            break;
        }
    }
    assert!(!tail_sym.is_empty());
    let _: ObservationReport = neg_brain.observe_symbol(&tail_sym).unwrap();
    for _ in 0..10_usize {
        neg_brain.reset_sequence();
        let _: ObservationReport = neg_brain.observe_symbol("p_cue").unwrap();
        let _: ObservationReport = neg_brain.observe_symbol(&target_sym).unwrap();
        let _: FeedbackReport = neg_brain.feedback(-10_000);
    }
    neg_brain.reset_sequence();
    let _: ObservationReport = neg_brain.step_symbol("p_cue", false).unwrap();
    assert!(!neg_brain.predict_sdr().is_empty());
    let neg_preds: Vec<Prediction> = neg_brain.predict(5);
    assert!(
        neg_preds
            .iter()
            .all(|p: &Prediction| p.get_cortex_bps() == 0)
    );
}

#[test]
fn brain_query_relation_all_masks_and_ask_edge_paths() {
    let mut brain: EngramBrain = EngramBrain::compact();
    let _: ObservationReport = brain
        .observe_triple("france", "has_capital", "paris")
        .unwrap();
    let _: ObservationReport = brain
        .observe_triple("spain", "has_capital", "paris")
        .unwrap();
    let _: ObservationReport = brain.observe_triple("whale", "is_a", "mammal").unwrap();
    let _: ObservationReport = brain.observe_triple("mammal", "has_trait", "warm").unwrap();
    assert!(brain.query_relation(None, None, None, 0).is_empty());
    assert!(
        brain
            .query_relation(Some("france"), Some("unknown_rel"), None, 3)
            .is_empty()
    );
    assert_eq!(
        brain.query_relation(Some("france"), Some("has_capital"), Some("paris"), 3)[0].get_text(),
        "france has_capital paris"
    );
    assert_eq!(
        brain.query_relation(Some("france"), None, Some("paris"), 3)[0].get_text(),
        "has_capital"
    );
    assert_eq!(
        brain.query_relation(Some("france"), None, None, 3)[0].get_text(),
        "france has_capital paris"
    );
    assert!(
        !brain
            .query_relation(None, Some("has_capital"), None, 3)
            .is_empty()
    );
    assert!(
        !brain
            .query_relation(None, None, Some("paris"), 3)
            .is_empty()
    );
    assert!(!brain.query_relation(None, None, None, 5).is_empty());
    assert!(brain.ask("france", 0).is_empty());
    assert!(brain.ask("   ", 3).is_empty());
    assert_eq!(brain.ask("france ? paris", 3)[0].get_text(), "has_capital");
    let rev_ask: Vec<QueryAnswer> = brain.ask("? has_capital paris", 5);
    assert!(
        rev_ask
            .iter()
            .any(|a: &QueryAnswer| a.get_text() == "france")
    );
    let free_rev: Vec<QueryAnswer> = brain.ask("has_capital paris", 5);
    assert!(
        free_rev
            .iter()
            .any(|a: &QueryAnswer| a.get_text() == "france")
    );
    let dup_ans: Vec<QueryAnswer> = brain.ask("france spain has_capital", 5);
    assert_eq!(
        dup_ans
            .iter()
            .filter(|a: &&QueryAnswer| {
                a.get_text() == "paris" && a.get_source() == AnswerSource::SemanticFact
            })
            .count(),
        1
    );
    let mixed: Vec<QueryAnswer> = brain.ask("whale is_a has_trait", 10);
    assert!(
        mixed
            .iter()
            .any(|a: &QueryAnswer| a.get_source() == AnswerSource::SemanticFact)
    );
    assert!(
        mixed
            .iter()
            .any(|a: &QueryAnswer| a.get_source() == AnswerSource::InferredFact)
    );
    for idx in 0..10_usize {
        let _: ObservationReport = brain.observe_symbol(&format!("k{idx}")).unwrap();
    }
    let _: Vec<QueryAnswer> = brain.ask("k0 k0 k1 k2 k3 k4 k5 k6 k7 k8 k9", 5);
}

#[test]
fn brain_analogy_covers_limits_exclusions_missing_bundle_and_vector_algebra() {
    let mut cfg: BrainConfig = BrainConfig::compact();
    cfg.set_sdr(SdrConfig::new(64, 8, 8));
    let mut brain: EngramBrain = EngramBrain::with_config(cfg).unwrap();
    let _: ObservationReport = brain.observe_triple("a", "rel", "b").unwrap();
    let _: ObservationReport = brain.observe_triple("c", "rel", "b").unwrap();
    let _: ObservationReport = brain.observe_triple("c", "rel", "d").unwrap();
    let _: ObservationReport = brain.observe_triple("c", "rel", "e").unwrap();
    assert_eq!(
        brain.observe_triple("a", "empty_rel", "").unwrap(),
        ObservationReport::default()
    );
    let _: ObservationReport = brain.observe_scalar("d", 500).unwrap();
    let _: ObservationReport = brain.observe_text("e note").unwrap();
    for idx in 0..32_usize {
        let _: ObservationReport = brain.observe_symbol(&format!("sym_{idx}")).unwrap();
    }
    assert!(brain.analogy("a", "b", "c", 0).is_empty());
    let _: Vec<AnalogyResult> = brain.analogy("missing_a", "b", "c", 3);
    let _: Vec<AnalogyResult> = brain.analogy("a", "b", "missing_c", 3);
    let one: Vec<AnalogyResult> = brain.analogy("a", "b", "c", 1);
    assert_eq!(one.len(), 1);
    let many: Vec<AnalogyResult> = brain.analogy("a", "b", "c", 10);
    assert!(many.iter().all(|r: &AnalogyResult| r.get_answer() != "b"));
    assert!(many.len() >= 2);
    let mut snap: BrainSnapshot = EngramCodec::decode(&brain.to_bytes().unwrap()).unwrap();
    let mut lex_entries: Vec<LexiconEntry> = snap.get_lexicon().get_entries().clone();
    let a_id: u32 = snap
        .get_lexicon()
        .lookup_with_mode("a", EncodingMode::Symbol)
        .unwrap();
    let hyp_rel_id: u32 = lex_entries.len() as u32;
    lex_entries.push(LexiconEntry::new(
        hyp_rel_id,
        "hyp_rel".to_string(),
        EncodingMode::Symbol,
    ));
    let hyp_obj_id: u32 = lex_entries.len() as u32;
    lex_entries.push(LexiconEntry::new(
        hyp_obj_id,
        "hyp_obj".to_string(),
        EncodingMode::Symbol,
    ));
    snap.set_lexicon(Lexicon::from_entries(lex_entries).unwrap());
    let mut facts: Vec<SemanticFact> = snap.get_neocortex().get_facts().clone();
    facts.push(SemanticFact::new(
        a_id,
        hyp_rel_id,
        hyp_obj_id,
        5_000,
        1,
        FactStatus::Hypothesis,
    ));
    snap.get_mut_neocortex().set_facts(facts);
    let mut restored: EngramBrain =
        EngramBrain::from_bytes(&EngramCodec::encode(&snap).unwrap()).unwrap();
    let _: Vec<AnalogyResult> = restored.analogy("a", "hyp_obj", "c", 3);
    let a_sdr: Sdr = restored.get_encoder().encode_symbol("sym_0");
    let b_sdr: Sdr = restored.get_encoder().encode_symbol("sym_1");
    let c_sdr: Sdr = restored.get_encoder().encode_symbol("sym_2");
    let target: Sdr = c_sdr.bind(&b_sdr.unbind(&a_sdr, 8), 8);
    let mut planted: String = String::new();
    for idx in 0..4_096_usize {
        let cand: String = format!("vec_hit_{idx}");
        if restored
            .get_encoder()
            .encode_symbol(&cand)
            .similarity_bps(&target)
            >= 5_000
        {
            planted = cand;
            break;
        }
    }
    assert!(!planted.is_empty());
    let _: ObservationReport = restored.observe_symbol(&planted).unwrap();
    let vec_hits: Vec<AnalogyResult> = restored.analogy("sym_0", "sym_1", "sym_2", 10);
    assert!(
        vec_hits
            .iter()
            .any(|r: &AnalogyResult| r.get_via_vector_algebra() && r.get_answer() == &planted)
    );
    let _: Vec<AnalogyResult> = restored.analogy("a", "b", "c", 10);
}

#[test]
fn brain_classify_and_ask_cover_guards_and_dangling_snapshot_labels() {
    let mut brain: EngramBrain = EngramBrain::compact();
    let width: u16 = brain.get_config().get_sdr().get_width();
    let cue: Sdr = brain.get_encoder().encode_text("sunny beach");
    assert!(brain.classify_sdr(&cue, 0).is_empty());
    assert!(brain.classify_sdr(&Sdr::empty(width), 3).is_empty());
    let wrong: Sdr = Sdr::from_bits(width + 1, vec![0]).unwrap();
    assert!(brain.classify_sdr(&wrong, 3).is_empty());
    let _: ObservationReport = brain
        .observe_labelled_text("sunny beach", "summer")
        .unwrap();
    let mut keep_sleep: SleepConfig = SleepConfig::default();
    keep_sleep
        .set_prune_consolidated_episodes(false)
        .set_rem_enabled(false);
    let _: SleepReport = brain.sleep(keep_sleep).unwrap();
    let both: Vec<ClassificationResult> = brain.classify_sdr(&cue, 3);
    assert_eq!(both[0].get_label(), "summer");
    assert!(both[0].get_from_neocortex());
    let mut snap_brain: EngramBrain = EngramBrain::compact();
    let _: ObservationReport = snap_brain.observe_symbol("dup").unwrap();
    let _: ObservationReport = snap_brain.observe_text("dup").unwrap();
    let dup_sym: u32 = snap_brain
        .get_lexicon()
        .lookup_with_mode("dup", EncodingMode::Symbol)
        .unwrap();
    let dup_txt: u32 = snap_brain
        .get_lexicon()
        .lookup_with_mode("dup", EncodingMode::Text)
        .unwrap();
    let query_sdr: Sdr = snap_brain.get_encoder().encode_text("dup");
    let support: Vec<BitWeight> = query_sdr
        .get_bits()
        .iter()
        .map(|&bit: &u16| BitWeight::new(bit, 10))
        .collect();
    let mut c0: ConceptAssembly = ConceptAssembly::default();
    c0.set_id(0)
        .set_label_id(Some(dup_sym))
        .set_bit_support(support.clone())
        .set_member_count(1)
        .set_strength_bps(9_000);
    let mut c1: ConceptAssembly = ConceptAssembly::default();
    c1.set_id(1)
        .set_label_id(Some(dup_txt))
        .set_bit_support(support.clone())
        .set_member_count(1)
        .set_strength_bps(9_000);
    let mut c2: ConceptAssembly = ConceptAssembly::default();
    c2.set_id(2)
        .set_label_id(None)
        .set_bit_support(support)
        .set_member_count(1)
        .set_strength_bps(9_000);
    let raw: Vec<u8> = snap_brain.to_bytes().unwrap();
    let mut snap: BrainSnapshot = EngramCodec::decode(&raw).unwrap();
    snap.get_mut_neocortex()
        .set_next_concept_id(3)
        .set_concepts(vec![c0, c1, c2]);
    let mut eps: Vec<Episode> = snap.get_hippocampus().get_episodes().clone();
    let next_ep_id: u32 = snap.get_hippocampus().get_next_id();
    let mut bad_ep: Episode = Episode::default();
    bad_ep
        .set_id(next_ep_id)
        .set_pattern(query_sdr.clone())
        .set_payload(EpisodePayload::Labelled {
            label: None,
            class_id: 999,
        });
    eps.push(bad_ep);
    snap.get_mut_hippocampus()
        .set_next_id(next_ep_id + 1)
        .set_episodes(eps);
    let restored: EngramBrain =
        EngramBrain::from_bytes(&EngramCodec::encode(&snap).unwrap()).unwrap();
    let cls: Vec<ClassificationResult> = restored.classify_sdr(&query_sdr, 5);
    assert_eq!(cls.len(), 1);
    assert_eq!(cls[0].get_label(), "dup");
    let asked: Vec<QueryAnswer> = restored.ask("dup", 5);
    assert!(asked.iter().any(|a: &QueryAnswer| a.get_text() == "dup"));
}

#[test]
fn brain_ask_guards_negation_order_unknowns_and_fuses_text_recall() {
    let mut brain: EngramBrain = EngramBrain::default();
    assert!(brain.recall_text("anything", 0).is_empty());
    assert!(brain.recall_text("anything", 3).is_empty());
    let _: ObservationReport = brain.observe_triple("alice", "manages", "bob").unwrap();
    let _: ObservationReport = brain
        .observe_triple("france", "has_capital", "paris")
        .unwrap();
    let _: ObservationReport = brain
        .observe_triple("germany", "has_capital", "berlin")
        .unwrap();
    assert!(brain.ask_grounded("alice manages ?").is_grounded());
    assert!(brain.check_claim("alice", "manages", "bob").is_grounded());
    assert!(!brain.check_claim("bob", "manages", "alice").is_grounded());
    let neg_ans: Vec<QueryAnswer> = brain.ask("alice not manages bob", 5);
    assert!(
        neg_ans
            .iter()
            .all(|a: &QueryAnswer| a.get_source() != AnswerSource::SemanticFact)
    );
    let unk_ans: Vec<QueryAnswer> = brain.ask("zorglon manages bob", 5);
    assert!(
        unk_ans
            .iter()
            .all(|a: &QueryAnswer| a.get_source() != AnswerSource::SemanticFact)
    );
    let false_claim: Vec<QueryAnswer> = brain.ask("france has_capital berlin", 5);
    assert!(
        false_claim
            .iter()
            .all(|a: &QueryAnswer| a.get_text() != "paris")
    );
    let rev_claim: Vec<QueryAnswer> = brain.ask("bob manages alice", 5);
    assert!(
        rev_claim
            .iter()
            .all(|a: &QueryAnswer| a.get_source() != AnswerSource::SemanticFact)
    );
    let rev_partial: Vec<QueryAnswer> = brain.ask("bob manages", 5);
    assert!(
        rev_partial
            .iter()
            .all(|a: &QueryAnswer| a.get_text() != "alice")
    );
    let true_claim: Vec<QueryAnswer> = brain.ask("alice manages bob", 5);
    assert!(true_claim.iter().any(|a: &QueryAnswer| {
        a.get_text() == "alice manages bob" && a.get_source() == AnswerSource::SemanticFact
    }));
    let rel_between: Vec<QueryAnswer> = brain.ask("what is the relation between alice and bob", 5);
    assert!(
        rel_between
            .iter()
            .any(|a: &QueryAnswer| a.get_text() == "manages")
    );
    let rev_between: Vec<QueryAnswer> = brain.ask("bob alice", 5);
    assert!(
        rev_between
            .iter()
            .all(|a: &QueryAnswer| a.get_text() != "manages")
    );
    let mut filler: String = String::new();
    for idx in 0..80_usize {
        filler.push_str(&format!(" fillerword{idx}"));
    }
    let long_doc: String = format!("prefix{filler} err-9941 suffix");
    let _: ObservationReport = brain.observe_text(&long_doc).unwrap();
    for idx in 0..20_usize {
        let _: ObservationReport = brain
            .observe_text(&format!("cluster node_{idx} status ok"))
            .unwrap();
    }
    assert!(brain.recall_text("the and of", 5).is_empty());
    assert!(brain.recall_text("totally_absent_xyz", 5).is_empty());
    let buried: Vec<QueryAnswer> = brain.recall_text("err-9941", 3);
    assert!(!buried.is_empty());
    assert!(buried[0].get_text().contains("err-9941"));
    let capped: Vec<QueryAnswer> = brain.recall_text("cluster absent_hint", 2);
    assert_eq!(capped.len(), 2);
    let exact: Vec<QueryAnswer> = brain.recall_text("cluster node_0 status ok", 2);
    assert_eq!(exact[0].get_confidence_bps(), BPS_SCALE);
    let partial_boost: Vec<QueryAnswer> = brain.recall_text("cluster node_0", 2);
    assert_eq!(partial_boost[0].get_confidence_bps(), BPS_SCALE);
    let mut ctx_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = ctx_brain.observe_symbol("p_a").unwrap();
    let _: ObservationReport = ctx_brain.observe_symbol("p_b").unwrap();
    let _: ObservationReport = ctx_brain.observe_symbol("p_c").unwrap();
    ctx_brain.reset_sequence();
    let _: ObservationReport = ctx_brain.observe_symbol("p_x").unwrap();
    let _: ObservationReport = ctx_brain.observe_symbol("p_b").unwrap();
    let _: ObservationReport = ctx_brain.observe_symbol("p_y").unwrap();
    ctx_brain.reset_sequence();
    let _: ObservationReport = ctx_brain.step_symbol("p_a", false).unwrap();
    let _: ObservationReport = ctx_brain.step_symbol("p_b", false).unwrap();
    let ctx_preds: Vec<Prediction> = ctx_brain.predict(3);
    assert_eq!(ctx_preds[0].get_text(), "p_c");
    assert!(
        ctx_preds[0].get_confidence_bps()
            >= ctx_preds[0]
                .get_cortex_bps()
                .max(ctx_preds[0].get_episodic_bps())
    );
    let mut cls_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = cls_brain
        .observe_labelled_text("alpha beta gamma delta", "cls_a")
        .unwrap();
    let _: ObservationReport = cls_brain
        .observe_labelled_text("alpha beta epsilon zeta", "cls_a")
        .unwrap();
    let _: ObservationReport = cls_brain
        .observe_labelled_text("omega sigma theta kappa", "cls_b")
        .unwrap();
    let cls_hit: Vec<ClassificationResult> = cls_brain.classify_text("alpha beta gamma delta", 1);
    assert_eq!(cls_hit[0].get_label(), "cls_a");
    assert!(cls_hit[0].get_confidence_bps() >= 7_000);
    assert!(cls_brain.classify_text("zzzz_unseen_qv", 3).is_empty());
    let mut b5_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = b5_brain.observe_triple("alice", "role", "admin").unwrap();
    let _: ObservationReport = b5_brain
        .observe_triple("france", "capital", "paris")
        .unwrap();
    let _: ObservationReport = b5_brain.observe_triple("alice", "角色", "管理员").unwrap();
    let _: ObservationReport = b5_brain.observe_triple("张三", "角色", "工程师").unwrap();
    let poss: Vec<QueryAnswer> = b5_brain.ask("What is Alice's role?", 3);
    assert!(poss.iter().any(|a: &QueryAnswer| a.get_text() == "admin"));
    let cap_of: Vec<QueryAnswer> = b5_brain.ask("What is the capital of France?", 3);
    assert!(cap_of.iter().any(|a: &QueryAnswer| a.get_text() == "paris"));
    let zh_mix: Vec<QueryAnswer> = b5_brain.ask("Alice 的角色是什么", 3);
    assert!(
        zh_mix
            .iter()
            .any(|a: &QueryAnswer| a.get_text() == "管理员")
    );
    let zh_full: Vec<QueryAnswer> = b5_brain.ask("张三的角色是什么", 3);
    assert!(
        zh_full
            .iter()
            .any(|a: &QueryAnswer| a.get_text() == "工程师")
    );
    assert!(
        b5_brain
            .ask("王五的角色是什么", 3)
            .iter()
            .all(|a: &QueryAnswer| a.get_source() != AnswerSource::SemanticFact)
    );
    assert!(
        b5_brain
            .ask("王 的角色是什么", 3)
            .iter()
            .all(|a: &QueryAnswer| a.get_source() != AnswerSource::SemanticFact)
    );
    assert!(b5_brain.ask("It's ---", 3).is_empty());
    let mut idf_brain: EngramBrain = EngramBrain::default();
    for idx in 0..60_usize {
        let _: ObservationReport = idf_brain
            .observe_text(&format!("report server item_{idx}"))
            .unwrap();
    }
    let _: ObservationReport = idf_brain
        .observe_text("incident zephyr_01 foo--bar a-team no-op Café's Alice中文")
        .unwrap();
    let _: ObservationReport = idf_brain.observe_text("the and of").unwrap();
    let idf_hits: Vec<QueryAnswer> = idf_brain.recall_text("report server zephyr_01", 3);
    assert!(idf_hits[0].get_text().contains("zephyr_01"));
    assert!(!idf_brain.recall_text("café", 2).is_empty());
    assert!(!idf_brain.recall_text("foo", 2).is_empty());
    assert!(!idf_brain.recall_text("alice", 2).is_empty());
    assert!(!idf_brain.recall_text("中文", 2).is_empty());
    let idf_reloaded: EngramBrain =
        EngramBrain::from_bytes(&idf_brain.to_bytes().unwrap()).unwrap();
    assert!(
        idf_reloaded.recall_text("report server zephyr_01", 1)[0]
            .get_text()
            .contains("zephyr_01")
    );
    for (hi_id, tag) in [(5_000_u32, "mid_span"), (20_000_u32, "wide_span")] {
        let base: EngramBrain = EngramBrain::compact();
        let mut snap: BrainSnapshot = EngramCodec::decode(&base.to_bytes().unwrap()).unwrap();
        let lex: Lexicon = Lexicon::from_entries(vec![
            LexiconEntry::new(0, format!("{tag} shared_tok"), EncodingMode::Text),
            LexiconEntry::new(1, format!("{tag} shared_tok rare_tok"), EncodingMode::Text),
        ])
        .unwrap();
        let mut ep0: Episode = Episode::default();
        ep0.set_id(0)
            .set_pattern(base.get_encoder().encode_text(&format!("{tag} shared_tok")))
            .set_payload(EpisodePayload::Text(0));
        let mut ep1: Episode = Episode::default();
        ep1.set_id(hi_id)
            .set_pattern(
                base.get_encoder()
                    .encode_text(&format!("{tag} shared_tok rare_tok")),
            )
            .set_payload(EpisodePayload::Text(1));
        snap.set_lexicon(lex);
        snap.get_mut_hippocampus()
            .set_next_id(hi_id + 1)
            .set_episodes(vec![ep0, ep1]);
        let span_brain: EngramBrain =
            EngramBrain::from_bytes(&EngramCodec::encode(&snap).unwrap()).unwrap();
        let hits: Vec<QueryAnswer> = span_brain.recall_text("shared_tok rare_tok", 2);
        assert_eq!(hits.len(), 2);
        assert!(hits[0].get_text().contains("rare_tok"));
    }
}

#[test]
fn brain_coverage_edges_classify_query_relation_and_intersection() {
    let mut cfg: BrainConfig = BrainConfig::default();
    cfg.set_sdr(SdrConfig::new(64, 8, 8));
    let mut brain: EngramBrain = EngramBrain::with_config(cfg).unwrap();
    let _: ObservationReport = brain.observe_triple("猫", "likes", "fish").unwrap();
    assert!(
        brain
            .query_relation(Some("no_such_subj"), None, None, 1)
            .is_empty()
    );
    assert!(
        brain
            .query_relation(None, None, Some("no_such_obj"), 1)
            .is_empty()
    );
    assert!(!brain.ask("猫 likes", 4).is_empty());
    let _: ObservationReport = brain.observe_text("red apple").unwrap();
    let _: ObservationReport = brain.observe_text("blue banana").unwrap();
    assert!(brain.ask_grounded("red banana").is_abstained());
    assert!(brain.ask_grounded("如何多少").is_abstained());
    assert!(brain.ask_grounded("' hello").is_abstained());
    assert!(
        brain
            .ask_grounded("srv-1 srv-1 v1.2.3 _-_ _._")
            .is_abstained()
    );
    let p_a: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 32, 40, 48, 56]).unwrap();
    let p_b: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 33, 41, 49, 57]).unwrap();
    let q_tiny: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let _: ObservationReport = brain.observe_labelled_sdr(p_a.clone(), "cls_a").unwrap();
    let _: ObservationReport = brain.observe_labelled_sdr(p_b, "cls_b").unwrap();
    let _: ObservationReport = brain.observe_sdr(p_a.clone()).unwrap();
    let ranked: Vec<ClassificationResult> = brain.classify_sdr(&p_a, 2);
    assert_eq!(ranked.len(), 2);
    assert!(brain.classify_sdr(&q_tiny, 2).is_empty());
    let cpu_policy: DispatchPolicy = DispatchPolicy::cpu_only();
    let batch_1t: Vec<Vec<EpisodeMatch>> =
        brain.recall_sdr_batch(&[&p_a, &q_tiny], None, 2, 0, &cpu_policy, None);
    let mut mt_policy: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = mt_policy
        .set_batch_cpu_mt_work(1)
        .set_batch_cpu_mt_min_queries(2);
    let batch_mt: Vec<Vec<EpisodeMatch>> =
        brain.recall_sdr_batch(&[&p_a, &q_tiny], None, 2, 0, &mt_policy, None);
    assert_eq!(batch_1t, batch_mt);
    assert_eq!(
        batch_1t[0],
        brain.get_hippocampus().recall(&p_a, None, 2, 0)
    );
    assert_eq!(
        batch_1t[1],
        brain.get_hippocampus().recall(&q_tiny, None, 2, 0)
    );
}

#[test]
fn brain_batch_text_recall_classify_ask_and_galloping_intersection() {
    let mut brain: EngramBrain = EngramBrain::new();
    for idx in 0..45_u32 {
        let note: String = if idx == 2 || idx == 38 {
            format!("common_token alpha_rare note_{idx}")
        } else if idx < 6 {
            format!("common_token early_only note_{idx}")
        } else if idx >= 42 {
            format!("common_token late_only note_{idx}")
        } else {
            format!("common_token filler_term note_{idx}")
        };
        let _: ObservationReport = brain.observe_text(&note).unwrap();
    }
    let _: ObservationReport = brain
        .observe_labelled_text("rust sparse memory engine", "systems")
        .unwrap();
    let _: ObservationReport = brain
        .observe_labelled_text("chocolate cake bakery recipe", "cooking")
        .unwrap();
    assert!(brain.recall_text_batch(&[], 3).is_empty());
    assert_eq!(
        brain.recall_text_batch(&["alpha_rare"], 0),
        vec![Vec::new()]
    );
    let q_list: [&str; 2] = ["alpha_rare note_38", "early_only note_2"];
    let batch_recall: Vec<Vec<QueryAnswer>> = brain.recall_text_batch(&q_list, 3);
    assert_eq!(batch_recall.len(), 2);
    assert_eq!(batch_recall[0], brain.recall_text(q_list[0], 3));
    assert_eq!(batch_recall[1], brain.recall_text(q_list[1], 3));
    assert!(brain.classify_text_batch(&[], 2).is_empty());
    assert_eq!(
        brain.classify_text_batch(&["rust sparse"], 0),
        vec![Vec::new()]
    );
    let cls_inputs: [&str; 2] = ["rust sparse memory", "chocolate cake recipe"];
    let cls_batch: Vec<Vec<ClassificationResult>> = brain.classify_text_batch(&cls_inputs, 2);
    assert_eq!(cls_batch[0], brain.classify_text(cls_inputs[0], 2));
    assert_eq!(cls_batch[1], brain.classify_text(cls_inputs[1], 2));
    let ask_res: Vec<Vec<QueryAnswer>> = brain.ask_batch(&q_list, 2);
    assert_eq!(ask_res[0], brain.ask(q_list[0], 2));
    assert_eq!(ask_res[1], brain.ask(q_list[1], 2));
    let verdict_hit: GroundVerdict = brain.ask_grounded("common_token alpha_rare note_38");
    assert!(verdict_hit.is_grounded());
    let verdict_ambig: GroundVerdict = brain.ask_grounded("common_token alpha_rare");
    assert!(verdict_ambig.is_abstained());
    let verdict_miss: GroundVerdict = brain.ask_grounded("early_only filler_term");
    assert!(verdict_miss.is_abstained());
    let verdict_exhaust: GroundVerdict = brain.ask_grounded("early_only late_only");
    assert!(verdict_exhaust.is_abstained());
}
