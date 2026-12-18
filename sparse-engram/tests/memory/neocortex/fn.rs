use super::*;

fn evaluate_classes(
    neocortex: &Neocortex,
    test_sets: &BTreeMap<u32, Vec<Sdr>>,
    classes: &[u32],
) -> (u32, u32) {
    let mut correct: u32 = 0;
    let mut total: u32 = 0;
    for &class_id in classes {
        if let Some(samples) = test_sets.get(&class_id) {
            for sample in samples {
                let preds: Vec<ConceptMatch> = neocortex.classify(sample, 1);
                let top_label: Option<u32> = preds
                    .first()
                    .and_then(|m: &ConceptMatch| m.try_get_label_id());
                if top_label == Some(class_id) {
                    correct += 1;
                }
                total += 1;
            }
        }
    }
    (correct, total)
}

#[test]
fn neocortex_rejects_invalid_configs() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let cfg: NeocortexConfig = NeocortexConfig::default();
    assert!(Neocortex::with_config(sdr_cfg, cfg).is_ok());
    assert!(matches!(
        Neocortex::with_config(SdrConfig::new(0, 8, 8), cfg),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_halve: NeocortexConfig = cfg;
    bad_halve.set_weight_halve_threshold(1);
    assert!(matches!(
        Neocortex::with_config(sdr_cfg, bad_halve),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_hops: NeocortexConfig = cfg;
    bad_hops.set_max_query_hops(0);
    assert!(matches!(
        Neocortex::with_config(sdr_cfg, bad_hops),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_concepts: NeocortexConfig = cfg;
    bad_concepts.set_max_concepts(0);
    assert!(matches!(
        Neocortex::with_config(sdr_cfg, bad_concepts),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_support: NeocortexConfig = cfg;
    bad_support.set_max_support_bits(0);
    assert!(matches!(
        Neocortex::with_config(sdr_cfg, bad_support),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_vig: NeocortexConfig = cfg;
    bad_vig.set_supervised_vigilance_bps(10_001);
    assert!(matches!(
        Neocortex::with_config(sdr_cfg, bad_vig),
        Err(EngramError::InvalidConfig(_))
    ));
}

#[test]
fn neocortex_five_task_sequential_continual_learning_and_multimodal() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let cfg: NeocortexConfig = NeocortexConfig::default();
    let mut neocortex: Neocortex = Neocortex::with_config(sdr_cfg, cfg).unwrap();
    let mut rng: SeededRng = SeededRng::from_seed(1337);
    let mut prototypes: BTreeMap<u32, Vec<Sdr>> = BTreeMap::new();
    let mut test_sets: BTreeMap<u32, Vec<Sdr>> = BTreeMap::new();
    for class_id in 0..20_u32 {
        let mut modes: Vec<Sdr> = Vec::new();
        let mode_count: usize = if class_id >= 16 { 2 } else { 1 };
        for _ in 0..mode_count {
            let proto: Sdr =
                Sdr::random_block_code(sdr_cfg.get_width(), sdr_cfg.get_block_size(), &mut rng)
                    .unwrap();
            modes.push(proto);
        }
        let mut tests: Vec<Sdr> = Vec::new();
        for idx in 0..10_usize {
            let base: &Sdr = &modes[idx % modes.len()];
            tests.push(base.corrupt_blocks(10, sdr_cfg.get_block_size(), &mut rng));
        }
        prototypes.insert(class_id, modes);
        test_sets.insert(class_id, tests);
    }
    let mut initial_acc_bps: Vec<u32> = Vec::new();
    for task in 0..5_u32 {
        let classes: Vec<u32> = (task * 4..task * 4 + 4).collect();
        for &class_id in &classes {
            let modes: &Vec<Sdr> = &prototypes[&class_id];
            for idx in 0..15_usize {
                let base: &Sdr = &modes[idx % modes.len()];
                let noisy: Sdr = base.corrupt_blocks(8, sdr_cfg.get_block_size(), &mut rng);
                let _: (u32, bool) = neocortex.absorb_labelled(&noisy, class_id);
            }
        }
        let (ok, total): (u32, u32) = evaluate_classes(&neocortex, &test_sets, &classes);
        initial_acc_bps.push(ok * 10_000 / total);
    }
    let all_classes: Vec<u32> = (0..20_u32).collect();
    let (final_ok, final_total): (u32, u32) =
        evaluate_classes(&neocortex, &test_sets, &all_classes);
    let final_acc_bps: u32 = final_ok * 10_000 / final_total;
    assert!(final_acc_bps >= 9_200);
    let mut forgetting_sum: u32 = 0;
    for task in 0..4_u32 {
        let classes: Vec<u32> = (task * 4..task * 4 + 4).collect();
        let (ok, total): (u32, u32) = evaluate_classes(&neocortex, &test_sets, &classes);
        let acc_bps: u32 = ok * 10_000 / total;
        let init_bps: u32 = initial_acc_bps[task as usize];
        assert!(acc_bps * 10_000 >= init_bps * 9_500);
        forgetting_sum += init_bps.saturating_sub(acc_bps);
    }
    assert!(forgetting_sum / 4 <= 300);
    let multimodal_count: usize = neocortex
        .to_state()
        .get_concepts()
        .iter()
        .filter(|c: &&ConceptAssembly| c.get_level() == 0 && c.try_get_label_id() == Some(16))
        .count();
    assert_eq!(multimodal_count, 2);
    let multi_preds: Vec<ConceptMatch> = neocortex.classify(&prototypes[&16][0], 5);
    let unique_labels: BTreeSet<u32> = multi_preds
        .iter()
        .filter_map(|m: &ConceptMatch| m.try_get_label_id())
        .collect();
    assert_eq!(unique_labels.len(), multi_preds.len());
    let sleep: SleepConfig = SleepConfig::default();
    let _: HierarchyReport = neocortex.merge_and_abstract(&sleep);
    let (post_ok, post_total): (u32, u32) = evaluate_classes(&neocortex, &test_sets, &all_classes);
    assert!(post_ok * 10_000 / post_total >= 9_200);
}

#[test]
fn neocortex_support_halving_trimming_unsupervised_and_cap() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut cfg: NeocortexConfig = NeocortexConfig::default();
    cfg.set_weight_halve_threshold(4);
    cfg.set_max_support_bits(4);
    cfg.set_max_concepts(2);
    let mut neocortex: Neocortex = Neocortex::with_config(sdr_cfg, cfg).unwrap();
    let core: Sdr = Sdr::from_bits(64, vec![1, 9, 17]).unwrap();
    let with_noise: Sdr = Sdr::from_bits(64, vec![1, 9, 17, 25, 33]).unwrap();
    let (cid, created): (u32, bool) = neocortex.absorb_labelled(&core, 1);
    assert!(created);
    let _: (u32, bool) = neocortex.absorb_labelled(&core, 1);
    let _: (u32, bool) = neocortex.absorb_labelled(&core, 1);
    let _: (u32, bool) = neocortex.absorb_labelled(&with_noise, 1);
    let concept: &ConceptAssembly = neocortex.get_concept(cid).unwrap();
    assert_eq!(
        concept.get_bit_support(),
        &vec![
            BitWeight::new(1, 2),
            BitWeight::new(9, 2),
            BitWeight::new(17, 2)
        ]
    );
    let other_a: Sdr = Sdr::from_bits(64, vec![40, 48, 56]).unwrap();
    let other_b: Sdr = Sdr::from_bits(64, vec![2, 10, 18]).unwrap();
    let (uid, u_created): (u32, bool) = neocortex.absorb_unsupervised(&other_a, Some(2));
    assert!(u_created);
    let (uid2, u_created2): (u32, bool) = neocortex.absorb_unsupervised(&other_a, None);
    assert_eq!(uid, uid2);
    assert!(!u_created2);
    let _: (u32, bool) = neocortex.absorb_labelled(&other_b, 3);
    assert!(neocortex.stats().get_concept_count() <= 2);
}

#[test]
fn neocortex_merge_and_abstract_hierarchy() {
    let sdr_cfg: SdrConfig = SdrConfig::new(128, 8, 16);
    let mut cfg: NeocortexConfig = NeocortexConfig::default();
    cfg.set_supervised_vigilance_bps(9_000);
    let mut neocortex: Neocortex = Neocortex::with_config(sdr_cfg, cfg).unwrap();
    let a1: Sdr = Sdr::from_bits(128, vec![0, 16, 32, 48, 64, 80, 96, 112]).unwrap();
    let a2: Sdr = Sdr::from_bits(128, vec![0, 16, 32, 48, 64, 80, 96, 113]).unwrap();
    let b1: Sdr = Sdr::from_bits(128, vec![0, 16, 32, 48, 65, 81, 97, 114]).unwrap();
    let c1: Sdr = Sdr::from_bits(128, vec![0, 16, 33, 49, 66, 82, 98, 115]).unwrap();
    let d1: Sdr = Sdr::from_bits(128, vec![0, 16, 33, 49, 67, 83, 99, 116]).unwrap();
    let _: (u32, bool) = neocortex.absorb_labelled(&a1, 1);
    let _: (u32, bool) = neocortex.absorb_labelled(&a2, 1);
    let _: (u32, bool) = neocortex.absorb_labelled(&b1, 2);
    let _: (u32, bool) = neocortex.absorb_labelled(&c1, 3);
    let _: (u32, bool) = neocortex.absorb_labelled(&d1, 4);
    assert_eq!(neocortex.stats().get_l0_count(), 5);
    let mut sleep: SleepConfig = SleepConfig::default();
    sleep.set_merge_similarity_bps(8_000);
    sleep.set_l1_vigilance_bps(5_000);
    sleep.set_l2_vigilance_bps(2_000);
    let report: HierarchyReport = neocortex.merge_and_abstract(&sleep);
    assert_eq!(report.get_assemblies_merged(), 1);
    assert!(report.get_abstractions_created() >= 2);
    let stats: NeocortexStats = neocortex.stats();
    assert_eq!(stats.get_l0_count(), 4);
    assert!(stats.get_l1_count() >= 1);
    let matched: Vec<ConceptMatch> = neocortex.match_concepts(&a1, 10, 1_000);
    assert!(!matched.is_empty());
    let top: Vec<&ConceptAssembly> = neocortex.top_concepts(2);
    assert_eq!(top.len(), 2);
}

#[test]
fn neocortex_relations_multihop_cycles_analogy_and_rem_induction() {
    let sdr_cfg: SdrConfig = SdrConfig::new(512, 16, 32);
    let mut neocortex: Neocortex =
        Neocortex::with_config(sdr_cfg, NeocortexConfig::default()).unwrap();
    let mut rng: SeededRng = SeededRng::from_seed(55);
    let mut sdrs: BTreeMap<u32, Sdr> = BTreeMap::new();
    for id in 1..=30_u32 {
        sdrs.insert(id, Sdr::random_block_code(512, 32, &mut rng).unwrap());
    }
    let is_a: u32 = 100;
    let has_trait: u32 = 101;
    let located_in: u32 = 102;
    let capital_of: u32 = 103;
    let rel_a: u32 = 201;
    let rel_b: u32 = 202;
    let rel_c: u32 = 203;
    neocortex.set_relation_roles(vec![is_a], vec![is_a, located_in]);
    assert!(neocortex.record_fact(FactInput::new(
        1,
        is_a,
        2,
        None,
        None,
        6_000,
        FactStatus::Hypothesis
    )));
    assert!(!neocortex.record_fact(FactInput::new(
        1,
        is_a,
        2,
        Some(sdrs[&1].clone()),
        Some(sdrs[&2].clone()),
        9_500,
        FactStatus::Consolidated
    )));
    assert!(!neocortex.record_fact(FactInput::new(
        1,
        is_a,
        2,
        Some(sdrs[&1].clone()),
        Some(sdrs[&2].clone()),
        8_000,
        FactStatus::Observed
    )));
    let upgraded: &SemanticFact = neocortex.get_fact(1, is_a, 2).unwrap();
    assert_eq!(upgraded.get_status(), &FactStatus::Consolidated);
    assert_eq!(upgraded.get_support(), 3);
    assert_eq!(upgraded.get_confidence_bps(), 9_500);
    assert_eq!(neocortex.get_bundle(is_a).unwrap().entry_count(), 1);
    assert!(neocortex.record_fact(FactInput::new(
        2,
        has_trait,
        3,
        None,
        None,
        9_000,
        FactStatus::Observed
    )));
    assert!(neocortex.record_fact(FactInput::new(
        4,
        located_in,
        5,
        None,
        None,
        9_500,
        FactStatus::Observed
    )));
    assert!(neocortex.record_fact(FactInput::new(
        5,
        located_in,
        6,
        None,
        None,
        9_500,
        FactStatus::Observed
    )));
    assert!(neocortex.record_fact(FactInput::new(
        7,
        is_a,
        8,
        None,
        None,
        9_000,
        FactStatus::Observed
    )));
    assert!(neocortex.record_fact(FactInput::new(
        8,
        is_a,
        7,
        None,
        None,
        9_000,
        FactStatus::Observed
    )));
    assert!(neocortex.record_fact(FactInput::new(
        8,
        has_trait,
        9,
        None,
        None,
        9_000,
        FactStatus::Observed
    )));
    assert!(neocortex.record_fact(FactInput::new(
        10,
        capital_of,
        5,
        None,
        None,
        9_500,
        FactStatus::Observed
    )));
    assert!(neocortex.record_fact(FactInput::new(
        11,
        capital_of,
        12,
        None,
        None,
        9_500,
        FactStatus::Observed
    )));
    assert!(
        neocortex
            .query_facts(Some(1), Some(has_trait), None, 0)
            .is_empty()
    );
    assert!(
        neocortex
            .query_facts(Some(1), Some(has_trait), None, 1)
            .is_empty()
    );
    let inh: Vec<RelationMatch> = neocortex.query_facts(Some(1), Some(has_trait), None, 4);
    assert_eq!(inh.len(), 1);
    assert_eq!(inh[0].get_object(), 3);
    assert_eq!(inh[0].get_hops(), 2);
    let rev_inh: Vec<RelationMatch> = neocortex.query_facts(None, Some(has_trait), Some(3), 4);
    let rev_subjs: BTreeSet<u32> = rev_inh
        .iter()
        .map(|m: &RelationMatch| m.get_subject())
        .collect();
    assert!(rev_subjs.contains(&1));
    assert!(rev_subjs.contains(&2));
    let trans: Vec<RelationMatch> = neocortex.query_facts(Some(4), Some(located_in), None, 4);
    let trans_objs: BTreeSet<u32> = trans
        .iter()
        .map(|m: &RelationMatch| m.get_object())
        .collect();
    assert!(trans_objs.contains(&5));
    assert!(trans_objs.contains(&6));
    let rev_trans: Vec<RelationMatch> = neocortex.query_facts(None, Some(located_in), Some(6), 4);
    let rev_t_subjs: BTreeSet<u32> = rev_trans
        .iter()
        .map(|m: &RelationMatch| m.get_subject())
        .collect();
    assert!(rev_t_subjs.contains(&4));
    assert!(rev_t_subjs.contains(&5));
    let cyc: Vec<RelationMatch> = neocortex.query_facts(Some(7), Some(has_trait), None, 4);
    assert_eq!(cyc.len(), 1);
    assert_eq!(cyc[0].get_object(), 9);
    let fwd_ana: Vec<RelationMatch> = neocortex.analogy_relations(10, 5, 11, 3);
    assert_eq!(fwd_ana[0].get_object(), 12);
    let rev_ana: Vec<RelationMatch> = neocortex.analogy_relations(5, 10, 12, 3);
    assert_eq!(rev_ana[0].get_object(), 11);
    for base in [13_u32, 16, 19] {
        assert!(neocortex.record_fact(FactInput::new(
            base,
            rel_a,
            base + 1,
            None,
            None,
            10_000,
            FactStatus::Observed
        )));
        assert!(neocortex.record_fact(FactInput::new(
            base + 1,
            rel_b,
            base + 2,
            None,
            None,
            10_000,
            FactStatus::Observed
        )));
        assert!(neocortex.record_fact(FactInput::new(
            base,
            rel_c,
            base + 2,
            None,
            None,
            10_000,
            FactStatus::Consolidated
        )));
    }
    for base in [22_u32, 25] {
        assert!(neocortex.record_fact(FactInput::new(
            base,
            rel_a,
            base + 1,
            None,
            None,
            10_000,
            FactStatus::Observed
        )));
        assert!(neocortex.record_fact(FactInput::new(
            base + 1,
            rel_b,
            base + 2,
            None,
            None,
            10_000,
            FactStatus::Observed
        )));
    }
    assert!(neocortex.record_fact(FactInput::new(
        28,
        rel_c,
        29,
        Some(sdrs[&28].clone()),
        Some(sdrs[&29].clone()),
        1_000,
        FactStatus::Hypothesis
    )));
    let params: RuleInductionParams = RuleInductionParams::new(3, 6_000, 10, 2_500);
    let report: InferenceReport =
        neocortex.induce_rules_and_hypotheses(params, |id: u32| sdrs.get(&id).cloned());
    assert_eq!(report.get_rules_induced(), 1);
    assert_eq!(report.get_hypotheses_created(), 2);
    assert_eq!(report.get_hypotheses_pruned(), 1);
    let hyp: &SemanticFact = neocortex.get_fact(22, rel_c, 24).unwrap();
    assert_eq!(hyp.get_status(), &FactStatus::Hypothesis);
    assert_eq!(hyp.get_confidence_bps(), 6_000);
    assert!(neocortex.get_fact(28, rel_c, 29).is_none());
    assert_eq!(neocortex.get_bundle(rel_c).unwrap().entry_count(), 2);
    let repeat: InferenceReport =
        neocortex.induce_rules_and_hypotheses(params, |id: u32| sdrs.get(&id).cloned());
    assert_eq!(repeat.get_rules_induced(), 0);
    assert_eq!(repeat.get_hypotheses_created(), 0);
    assert_eq!(repeat.get_hypotheses_pruned(), 0);
}

#[test]
fn neocortex_state_roundtrip_rebuild_and_validation() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 4, 16);
    let cfg: NeocortexConfig = NeocortexConfig::default();
    let mut parent: ConceptAssembly = ConceptAssembly::default();
    parent.set_id(2);
    parent.set_level(1);
    parent.set_bit_support(vec![
        BitWeight::new(0, 5),
        BitWeight::new(16, 3),
        BitWeight::new(32, 3),
        BitWeight::new(48, 3),
        BitWeight::new(60, 3),
    ]);
    parent.set_strength_bps(8_000);
    let mut child: ConceptAssembly = ConceptAssembly::default();
    child.set_id(0);
    child.set_level(0);
    child.set_label_id(Some(9));
    child.set_parent_id(Some(2));
    child.set_bit_support(vec![BitWeight::new(0, 4), BitWeight::new(16, 4)]);
    child.set_strength_bps(6_000);
    let f1: SemanticFact = SemanticFact::new(5, 1, 2, 9_000, 1, FactStatus::Observed);
    let f0: SemanticFact = SemanticFact::new(1, 1, 2, 9_000, 1, FactStatus::Observed);
    let r1: LearnedRule = LearnedRule::new(2, 3, 4, 2, 7_000);
    let r0: LearnedRule = LearnedRule::new(1, 2, 3, 2, 7_000);
    let state: NeocortexState = NeocortexState::new(
        3,
        vec![parent.clone(), child.clone()],
        vec![f1, f0],
        vec![r1, r0],
    );
    let mut neocortex: Neocortex = Neocortex::from_state(sdr_cfg, cfg, state).unwrap();
    let rebuilt_parent: &ConceptAssembly = neocortex.get_concept(2).unwrap();
    assert_eq!(
        rebuilt_parent.get_prototype().get_bits(),
        &vec![0, 16, 32, 48]
    );
    assert_eq!(rebuilt_parent.get_child_ids(), &vec![0]);
    let canonical: NeocortexState = neocortex.to_state();
    assert_eq!(canonical.get_concepts()[0].get_id(), 0);
    assert_eq!(canonical.get_concepts()[1].get_id(), 2);
    assert_eq!(canonical.get_facts()[0].get_subject(), 1);
    assert_eq!(canonical.get_rules()[0].get_first_rel(), 1);
    assert_eq!(neocortex.stats().get_bundle_count(), 0);
    let s1: Sdr = Sdr::from_bits(64, vec![1, 17, 33, 49]).unwrap();
    let s2: Sdr = Sdr::from_bits(64, vec![2, 18, 34, 50]).unwrap();
    neocortex.rebuild_bundles(|id: u32| match id {
        1 => Some(s1.clone()),
        2 => Some(s2.clone()),
        _ => None,
    });
    assert_eq!(neocortex.stats().get_bundle_count(), 1);
    assert_eq!(neocortex.score_bundle_object(1, &s1, &s2), BPS_SCALE);
    assert_eq!(neocortex.bundle_relations(), vec![1]);
    let mut bad_level: ConceptAssembly = ConceptAssembly::default();
    bad_level.set_id(0);
    bad_level.set_level(3);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(1, vec![bad_level], Vec::new(), Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    let mut bad_bit: ConceptAssembly = ConceptAssembly::default();
    bad_bit.set_id(0);
    bad_bit.set_bit_support(vec![BitWeight::new(64, 1)]);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(1, vec![bad_bit], Vec::new(), Vec::new())
        ),
        Err(EngramError::BitOutOfRange { bit: 64, width: 64 })
    ));
    let mut unsorted: ConceptAssembly = ConceptAssembly::default();
    unsorted.set_id(0);
    unsorted.set_bit_support(vec![BitWeight::new(5, 1), BitWeight::new(5, 2)]);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(1, vec![unsorted], Vec::new(), Vec::new())
        ),
        Err(EngramError::UnsortedOrDuplicateBits)
    ));
    let mut bad_parent: ConceptAssembly = ConceptAssembly::default();
    bad_parent.set_id(0);
    bad_parent.set_parent_id(Some(9));
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(10, vec![bad_parent], Vec::new(), Vec::new())
        ),
        Err(EngramError::UnknownConcept(9))
    ));
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(2, vec![parent, child], Vec::new(), Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(0, Vec::new(), vec![f0, f0], Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(0, Vec::new(), Vec::new(), vec![r0, r0])
        ),
        Err(EngramError::CorruptData(_))
    ));
    let mut zero_w: ConceptAssembly = ConceptAssembly::default();
    zero_w.set_id(0);
    zero_w.set_bit_support(vec![BitWeight::new(0, 0)]);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(1, vec![zero_w], Vec::new(), Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    let mut self_p: ConceptAssembly = ConceptAssembly::default();
    self_p.set_id(0);
    self_p.set_parent_id(Some(0));
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(1, vec![self_p], Vec::new(), Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    let mut same_lvl_a: ConceptAssembly = ConceptAssembly::default();
    same_lvl_a.set_id(0);
    same_lvl_a.set_level(1);
    same_lvl_a.set_parent_id(Some(1));
    let mut same_lvl_b: ConceptAssembly = ConceptAssembly::default();
    same_lvl_b.set_id(1);
    same_lvl_b.set_level(1);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(2, vec![same_lvl_a, same_lvl_b], Vec::new(), Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    let mut cap_concepts: NeocortexConfig = cfg;
    cap_concepts.set_max_concepts(1);
    let mut c0: ConceptAssembly = ConceptAssembly::default();
    c0.set_id(0);
    let mut c1: ConceptAssembly = ConceptAssembly::default();
    c1.set_id(1);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cap_concepts,
            NeocortexState::new(2, vec![c0, c1], Vec::new(), Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    let mut cap_support: NeocortexConfig = cfg;
    cap_support.set_max_support_bits(1);
    let mut wide_sup: ConceptAssembly = ConceptAssembly::default();
    wide_sup.set_id(0);
    wide_sup.set_bit_support(vec![BitWeight::new(0, 1), BitWeight::new(1, 1)]);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cap_support,
            NeocortexState::new(1, vec![wide_sup], Vec::new(), Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
}

#[test]
fn neocortex_wildcards_rule_query_max_new_and_shared_analogy() {
    let sdr_cfg: SdrConfig = SdrConfig::new(128, 8, 16);
    let cfg: NeocortexConfig = NeocortexConfig::default();
    let rule: LearnedRule = LearnedRule::new(10, 20, 30, 3, 8_000);
    let f1: SemanticFact = SemanticFact::new(1, 10, 2, 10_000, 1, FactStatus::Observed);
    let f2: SemanticFact = SemanticFact::new(2, 20, 3, 10_000, 1, FactStatus::Observed);
    let f3: SemanticFact = SemanticFact::new(4, 10, 5, 8_000, 1, FactStatus::Observed);
    let f4: SemanticFact = SemanticFact::new(5, 20, 6, 8_000, 1, FactStatus::Observed);
    let f5: SemanticFact = SemanticFact::new(7, 40, 9, 9_500, 1, FactStatus::Observed);
    let f6: SemanticFact = SemanticFact::new(8, 40, 9, 9_500, 1, FactStatus::Observed);
    let state: NeocortexState =
        NeocortexState::new(0, Vec::new(), vec![f1, f2, f3, f4, f5, f6], vec![rule]);
    let mut neocortex: Neocortex = Neocortex::from_state(sdr_cfg, cfg, state).unwrap();
    let all_matches: Vec<RelationMatch> = neocortex.query_facts(None, None, None, 2);
    assert_eq!(all_matches.len(), 8);
    let rule_hit: Vec<RelationMatch> = neocortex.query_facts(Some(1), Some(30), Some(3), 2);
    assert_eq!(rule_hit.len(), 1);
    assert_eq!(rule_hit[0].get_status(), &FactStatus::Hypothesis);
    assert_eq!(rule_hit[0].get_confidence_bps(), 8_000);
    assert_eq!(rule_hit[0].get_hops(), 2);
    let by_rel: Vec<RelationMatch> = neocortex.query_facts(None, Some(30), None, 2);
    assert_eq!(by_rel.len(), 2);
    assert_eq!(by_rel[0].get_subject(), 1);
    assert_eq!(by_rel[1].get_subject(), 4);
    let by_sub: Vec<RelationMatch> = neocortex.query_facts(Some(1), None, None, 2);
    assert_eq!(by_sub.len(), 2);
    let by_obj: Vec<RelationMatch> = neocortex.query_facts(None, None, Some(3), 2);
    assert_eq!(by_obj.len(), 2);
    let shared: Vec<RelationMatch> = neocortex.analogy_relations(7, 9, 8, 2);
    assert_eq!(shared[0].get_object(), 9);
    let capped: InferenceReport = neocortex
        .induce_rules_and_hypotheses(RuleInductionParams::new(5, 9_000, 1, 2_500), |_| None);
    assert_eq!(capped.get_rules_induced(), 0);
    assert_eq!(capped.get_hypotheses_created(), 1);
    assert!(neocortex.get_fact(1, 30, 3).is_some());
    assert!(neocortex.get_fact(4, 30, 6).is_none());
}

#[test]
fn neocortex_remove_fact_updates_facts_and_bundles_preserving_rules() {
    let sdr_cfg: SdrConfig = SdrConfig::new(256, 16, 16);
    let cfg: NeocortexConfig = NeocortexConfig::default();
    let rule: LearnedRule = LearnedRule::new(10, 20, 30, 3, 8_000);
    let initial: NeocortexState = NeocortexState::new(0, Vec::new(), Vec::new(), vec![rule]);
    let mut neocortex: Neocortex = Neocortex::from_state(sdr_cfg, cfg, initial).unwrap();
    let mut rng: SeededRng = SeededRng::from_seed(808);
    let s1: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let s2: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let s3: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let s4: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let rel: u32 = 10;
    assert!(!neocortex.remove_fact(1, rel, 2, Some(&s1), Some(&s2)));
    assert!(neocortex.record_fact(FactInput::new(
        1,
        rel,
        2,
        Some(s1.clone()),
        Some(s2.clone()),
        9_000,
        FactStatus::Observed
    )));
    assert!(neocortex.record_fact(FactInput::new(
        3,
        rel,
        4,
        Some(s3.clone()),
        Some(s4.clone()),
        9_000,
        FactStatus::Consolidated
    )));
    assert!(neocortex.record_fact(FactInput::new(
        5,
        20,
        6,
        None,
        None,
        8_000,
        FactStatus::Hypothesis
    )));
    assert_eq!(neocortex.get_bundle(rel).unwrap().entry_count(), 2);
    assert!(neocortex.remove_fact(1, rel, 2, Some(&s1), Some(&s2)));
    assert!(!neocortex.remove_fact(1, rel, 2, Some(&s1), Some(&s2)));
    assert!(neocortex.get_fact(1, rel, 2).is_none());
    assert!(
        neocortex
            .query_facts(Some(1), Some(rel), None, 2)
            .is_empty()
    );
    assert_eq!(neocortex.get_bundle(rel).unwrap().entry_count(), 1);
    assert_eq!(neocortex.score_bundle_object(rel, &s3, &s4), BPS_SCALE);
    assert_eq!(neocortex.stats().get_rule_count(), 1);
    assert!(neocortex.remove_fact(3, rel, 4, Some(&s3), Some(&s4)));
    assert!(neocortex.get_bundle(rel).is_none());
    assert!(neocortex.bundle_relations().is_empty());
    assert_eq!(neocortex.stats().get_bundle_count(), 0);
    assert_eq!(neocortex.stats().get_rule_count(), 1);
    assert!(neocortex.remove_fact(5, 20, 6, None, None));
    assert_eq!(neocortex.stats().get_fact_count(), 0);
    assert!(neocortex.record_fact(FactInput::new(
        1,
        rel,
        2,
        Some(s1.clone()),
        Some(s2.clone()),
        9_000,
        FactStatus::Observed
    )));
    assert_eq!(neocortex.get_bundle(rel).unwrap().entry_count(), 1);
    let restored: Neocortex = Neocortex::from_state(sdr_cfg, cfg, neocortex.to_state()).unwrap();
    assert_eq!(restored.stats().get_fact_count(), 1);
    assert_eq!(restored.stats().get_rule_count(), 1);
}

#[test]
fn neocortex_config_and_state_validation_edges() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let cfg: NeocortexConfig = NeocortexConfig::default();
    for bad_sdr in [
        SdrConfig::new(u16::MAX, 8, 8),
        SdrConfig::new(64, 8, 0),
        SdrConfig::new(64, 0, 8),
        SdrConfig::new(64, 10, 6),
        SdrConfig::new(64, 7, 8),
    ] {
        assert!(matches!(
            Neocortex::with_config(bad_sdr, cfg),
            Err(EngramError::InvalidConfig(_))
        ));
    }
    let mut bad_unsup: NeocortexConfig = cfg;
    bad_unsup.set_unsupervised_vigilance_bps(BPS_SCALE + 1);
    assert!(matches!(
        Neocortex::with_config(sdr_cfg, bad_unsup),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_strength: ConceptAssembly = ConceptAssembly::default();
    bad_strength.set_id(0).set_strength_bps(BPS_SCALE + 1);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(1, vec![bad_strength], Vec::new(), Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    let mut dup_a: ConceptAssembly = ConceptAssembly::default();
    dup_a.set_id(0);
    let mut dup_b: ConceptAssembly = ConceptAssembly::default();
    dup_b.set_id(0);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(1, vec![dup_a, dup_b], Vec::new(), Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    let bad_fact: SemanticFact = SemanticFact::new(1, 2, 3, BPS_SCALE + 1, 1, FactStatus::Observed);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(0, Vec::new(), vec![bad_fact], Vec::new())
        ),
        Err(EngramError::CorruptData(_))
    ));
    let bad_rule: LearnedRule = LearnedRule::new(1, 2, 3, 1, BPS_SCALE + 1);
    assert!(matches!(
        Neocortex::from_state(
            sdr_cfg,
            cfg,
            NeocortexState::new(0, Vec::new(), Vec::new(), vec![bad_rule])
        ),
        Err(EngramError::CorruptData(_))
    ));
}

#[test]
fn neocortex_bundle_rebuild_add_remove_and_score_edges() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut neo: Neocortex = Neocortex::with_config(sdr_cfg, NeocortexConfig::default()).unwrap();
    let s_ok: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let o_ok: Sdr = Sdr::from_bits(64, vec![56]).unwrap();
    let o_disjoint: Sdr = Sdr::from_bits(64, vec![8]).unwrap();
    let wrong: Sdr = Sdr::from_bits(16, vec![0]).unwrap();
    let empty: Sdr = Sdr::empty(64);
    assert!(neo.record_fact(FactInput::new(
        1,
        10,
        2,
        Some(wrong.clone()),
        Some(o_ok.clone()),
        8_000,
        FactStatus::Observed
    )));
    assert!(neo.record_fact(FactInput::new(
        3,
        10,
        4,
        Some(s_ok.clone()),
        Some(wrong.clone()),
        8_000,
        FactStatus::Observed
    )));
    assert!(neo.record_fact(FactInput::new(
        5,
        10,
        6,
        Some(empty.clone()),
        Some(o_ok.clone()),
        8_000,
        FactStatus::Observed
    )));
    assert!(neo.record_fact(FactInput::new(
        7,
        10,
        8,
        Some(s_ok.clone()),
        Some(empty.clone()),
        8_000,
        FactStatus::Observed
    )));
    assert!(neo.record_fact(FactInput::new(
        9,
        10,
        10,
        Some(s_ok.clone()),
        Some(o_disjoint.clone()),
        8_000,
        FactStatus::Observed
    )));
    assert!(neo.get_bundle(10).is_none());
    assert!(neo.record_fact(FactInput::new(
        11,
        10,
        12,
        Some(s_ok.clone()),
        Some(o_ok.clone()),
        8_000,
        FactStatus::Observed
    )));
    assert_eq!(neo.get_bundle(10).unwrap().entry_count(), 1);
    neo.rebuild_bundles(|sym: u32| match sym {
        1 => Some(wrong.clone()),
        2 | 6 | 12 => Some(o_ok.clone()),
        3 | 7 | 9 | 11 => Some(s_ok.clone()),
        4 => Some(wrong.clone()),
        5 | 8 => Some(empty.clone()),
        10 => Some(o_disjoint.clone()),
        _ => None,
    });
    assert_eq!(neo.get_bundle(10).unwrap().entry_count(), 1);
    assert_eq!(neo.score_bundle_object(10, &wrong, &o_ok), 0);
    assert_eq!(neo.score_bundle_object(10, &s_ok, &wrong), 0);
    assert_eq!(neo.score_bundle_object(99, &s_ok, &o_ok), 0);
    for idx in 0..4_u32 {
        assert!(neo.record_fact(FactInput::new(
            20 + idx,
            10,
            30 + idx,
            Some(s_ok.clone()),
            Some(o_ok.clone()),
            8_000,
            FactStatus::Observed
        )));
    }
    assert!(neo.remove_fact(20, 10, 30, None, None));
    assert!(neo.remove_fact(21, 10, 31, Some(&wrong), Some(&o_ok)));
    assert!(neo.remove_fact(22, 10, 32, Some(&s_ok), Some(&wrong)));
    assert!(neo.remove_fact(23, 10, 33, Some(&s_ok), Some(&o_disjoint)));
    assert!(neo.remove_fact(11, 10, 12, Some(&s_ok), Some(&o_ok)));
}

#[test]
fn neocortex_concept_learning_matching_merging_and_abstraction_edges() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut cfg: NeocortexConfig = NeocortexConfig::default();
    cfg.set_supervised_vigilance_bps(6_000);
    cfg.set_unsupervised_vigilance_bps(5_000);
    let mut neo: Neocortex = Neocortex::with_config(sdr_cfg, cfg).unwrap();
    let wrong: Sdr = Sdr::from_bits(16, vec![0]).unwrap();
    let empty: Sdr = Sdr::empty(64);
    let base: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 32, 40, 48, 56]).unwrap();
    let short_pat: Sdr = Sdr::from_bits(64, vec![0, 8]).unwrap();
    assert_eq!(neo.absorb_labelled(&wrong, 1), (0, false));
    assert_eq!(neo.absorb_labelled(&empty, 1), (0, false));
    assert_eq!(neo.absorb_unsupervised(&wrong, None), (0, false));
    assert_eq!(neo.absorb_unsupervised(&empty, None), (0, false));
    assert!(neo.classify(&base, 0).is_empty());
    assert!(neo.classify(&empty, 3).is_empty());
    assert!(neo.classify(&wrong, 3).is_empty());
    assert!(neo.match_concepts(&base, 0, 0).is_empty());
    assert!(neo.match_concepts(&empty, 3, 0).is_empty());
    assert!(neo.match_concepts(&wrong, 3, 0).is_empty());
    assert!(neo.top_concepts(0).is_empty());
    let (u0, created_u0): (u32, bool) = neo.absorb_unsupervised(&base, None);
    assert!(created_u0);
    assert_eq!(neo.absorb_unsupervised(&base, None), (u0, false));
    assert_eq!(neo.get_concept(u0).unwrap().try_get_label_id(), None);
    assert!(neo.classify(&base, 3).is_empty());
    assert_eq!(neo.absorb_unsupervised(&base, Some(7)), (u0, false));
    assert_eq!(neo.get_concept(u0).unwrap().try_get_label_id(), Some(7));
    let (short_id, short_created): (u32, bool) = neo.absorb_labelled(&short_pat, 7);
    assert!(short_created);
    assert_ne!(short_id, u0);
    let (other_lbl, _): (u32, bool) = neo.absorb_labelled(&base, 8);
    assert_ne!(other_lbl, u0);
    assert!(neo.match_concepts(&short_pat, 5, BPS_SCALE).len() <= 1);
    let (unlbl, _): (u32, bool) = neo.absorb_unsupervised(
        &Sdr::from_bits(64, vec![1, 9, 17, 25, 33, 41, 49, 57]).unwrap(),
        None,
    );
    assert_eq!(neo.get_concept(unlbl).unwrap().try_get_label_id(), None);
    let m1: Sdr = Sdr::from_bits(64, vec![2, 10, 18, 26, 34, 42, 50, 58]).unwrap();
    let m2: Sdr = Sdr::from_bits(64, vec![2, 10, 18, 26, 35, 43, 51, 59]).unwrap();
    let m3: Sdr = Sdr::from_bits(64, vec![2, 10, 18, 26, 36, 44, 52, 60]).unwrap();
    let _: (u32, bool) = neo.absorb_labelled(&m1, 20);
    let _: (u32, bool) = neo.absorb_labelled(&m2, 20);
    let _: (u32, bool) = neo.absorb_labelled(&m3, 20);
    let mut c_l1: ConceptAssembly = ConceptAssembly::default();
    c_l1.set_id(0).set_level(1).set_bit_support(
        [0_u16, 8, 16, 24, 32, 40, 48, 56]
            .into_iter()
            .map(|b: u16| BitWeight::new(b, 2))
            .collect(),
    );
    let mut c_close: ConceptAssembly = ConceptAssembly::default();
    c_close.set_id(1).set_level(0).set_bit_support(
        [0_u16, 8, 16, 24, 32, 40, 48, 57]
            .into_iter()
            .map(|b: u16| BitWeight::new(b, 1))
            .collect(),
    );
    let mut c_far: ConceptAssembly = ConceptAssembly::default();
    c_far.set_id(2).set_level(0).set_bit_support(
        [3_u16, 11, 19, 27, 35, 43, 51, 59]
            .into_iter()
            .map(|b: u16| BitWeight::new(b, 1))
            .collect(),
    );
    let mut c_match_a: ConceptAssembly = ConceptAssembly::default();
    c_match_a
        .set_id(3)
        .set_level(0)
        .set_label_id(Some(30))
        .set_bit_support(
            [4_u16, 12, 20, 28, 36, 44, 52, 60]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut c_mid: ConceptAssembly = ConceptAssembly::default();
    c_mid
        .set_id(4)
        .set_level(0)
        .set_label_id(Some(31))
        .set_bit_support(
            [5_u16, 13, 21, 29, 37, 45, 53, 61]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut c_match_b: ConceptAssembly = ConceptAssembly::default();
    c_match_b
        .set_id(5)
        .set_level(0)
        .set_label_id(Some(30))
        .set_bit_support(
            [4_u16, 12, 20, 28, 36, 44, 52, 61]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut c_match_c: ConceptAssembly = ConceptAssembly::default();
    c_match_c
        .set_id(6)
        .set_level(0)
        .set_label_id(Some(30))
        .set_bit_support(
            [4_u16, 12, 20, 28, 36, 44, 53, 62]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut h_cfg: NeocortexConfig = NeocortexConfig::default();
    h_cfg.set_supervised_vigilance_bps(5_000);
    let mut hier: Neocortex = Neocortex::from_state(
        sdr_cfg,
        h_cfg,
        NeocortexState::new(
            7,
            vec![c_l1, c_close, c_far, c_match_a, c_mid, c_match_b, c_match_c],
            Vec::new(),
            Vec::new(),
        ),
    )
    .unwrap();
    let _: Vec<ConceptMatch> = hier.classify(&base, 5);
    let near_30: Sdr = Sdr::from_bits(64, vec![4, 12, 20, 28, 36, 44, 52, 63]).unwrap();
    let (picked, created): (u32, bool) = hier.absorb_labelled(&near_30, 30);
    assert!(!created);
    assert_eq!(picked, 3);
    let _: (u32, bool) = hier.absorb_labelled(&base, 99);
    let mut sleep: SleepConfig = SleepConfig::default();
    sleep.set_merge_similarity_bps(4_000);
    sleep.set_l1_vigilance_bps(5_000);
    sleep.set_l2_vigilance_bps(5_000);
    let rep: HierarchyReport = hier.merge_and_abstract(&sleep);
    assert_eq!(rep.get_assemblies_merged(), 2);
    assert!(hier.get_concept(0).unwrap().get_child_ids().contains(&1));
    assert!(hier.get_concept(2).unwrap().try_get_parent_id().is_none());
    let mut c_u0: ConceptAssembly = ConceptAssembly::default();
    c_u0.set_id(0)
        .set_level(0)
        .set_label_id(Some(1))
        .set_bit_support(
            [0_u16, 8, 16, 24]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut c_u1: ConceptAssembly = ConceptAssembly::default();
    c_u1.set_id(1)
        .set_level(0)
        .set_label_id(Some(2))
        .set_bit_support(
            [1_u16, 9, 17, 25]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut c_u2: ConceptAssembly = ConceptAssembly::default();
    c_u2.set_id(2)
        .set_level(0)
        .set_label_id(Some(3))
        .set_bit_support(
            [0_u16, 8, 16, 26]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut cons: Neocortex = Neocortex::from_state(
        sdr_cfg,
        cfg,
        NeocortexState::new(3, vec![c_u0, c_u1, c_u2], Vec::new(), Vec::new()),
    )
    .unwrap();
    let cons_rep: HierarchyReport = cons.merge_and_abstract(&sleep);
    assert_eq!(cons_rep.get_abstractions_created(), 1);
    let mut cap_cfg: NeocortexConfig = NeocortexConfig::default();
    cap_cfg.set_max_concepts(2);
    cap_cfg.set_supervised_vigilance_bps(9_000);
    cap_cfg.set_unsupervised_vigilance_bps(9_000);
    let mut capped: Neocortex = Neocortex::with_config(sdr_cfg, cap_cfg).unwrap();
    let p0: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24]).unwrap();
    let p0_half: Sdr = Sdr::from_bits(64, vec![0, 8, 32, 40]).unwrap();
    let p1: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 25]).unwrap();
    let p_disj: Sdr = Sdr::from_bits(64, vec![6, 14, 22, 30]).unwrap();
    let (id0, _): (u32, bool) = capped.absorb_labelled(&p0, 1);
    let _: (u32, bool) = capped.absorb_labelled(&p1, 2);
    let cap_rep: HierarchyReport = capped.merge_and_abstract(&sleep);
    assert_eq!(cap_rep.get_abstractions_created(), 0);
    let (fb_id, fb_created): (u32, bool) = capped.absorb_labelled(&p0_half, 1);
    assert_eq!((fb_id, fb_created), (id0, false));
    let (_, ev_created): (u32, bool) = capped.absorb_unsupervised(&p_disj, None);
    assert!(ev_created);
    let mut parent: ConceptAssembly = ConceptAssembly::default();
    parent.set_id(0).set_level(1);
    let mut child: ConceptAssembly = ConceptAssembly::default();
    child.set_id(1).set_level(0).set_parent_id(Some(0));
    let mut evict_parent_cfg: NeocortexConfig = NeocortexConfig::default();
    evict_parent_cfg.set_max_concepts(2);
    let mut evict_neo: Neocortex = Neocortex::from_state(
        sdr_cfg,
        evict_parent_cfg,
        NeocortexState::new(2, vec![parent, child], Vec::new(), Vec::new()),
    )
    .unwrap();
    let _: (u32, bool) = evict_neo.absorb_unsupervised(&p_disj, None);
    assert!(evict_neo.get_concept(1).is_none());
    assert!(evict_neo.get_concept(0).unwrap().get_child_ids().is_empty());
    assert!(Neocortex::from_state(sdr_cfg, evict_parent_cfg, evict_neo.to_state()).is_ok());
}

#[test]
fn neocortex_analogy_inference_and_rule_induction_edges() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let cfg: NeocortexConfig = NeocortexConfig::default();
    let missing_rule: LearnedRule = LearnedRule::new(900, 901, 902, 2, 9_000);
    let mut neo: Neocortex = Neocortex::from_state(
        sdr_cfg,
        cfg,
        NeocortexState::new(0, Vec::new(), Vec::new(), vec![missing_rule]),
    )
    .unwrap();
    let s_ok: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let o_ok: Sdr = Sdr::from_bits(64, vec![56]).unwrap();
    let wrong: Sdr = Sdr::from_bits(16, vec![0]).unwrap();
    for (s, r, o, c) in [
        (10, 1, 10, 9_000_u16),
        (1, 1, 2, 9_000),
        (2, 2, 2, 9_000),
        (2, 2, 1, 9_000),
        (3, 1, 4, 9_000),
        (4, 2, 5, 9_000),
        (3, 3, 5, 9_000),
        (6, 1, 7, 9_000),
        (7, 2, 8, 9_000),
        (6, 3, 8, 9_000),
        (80, 1, 81, 9_000),
        (81, 2, 82, 9_000),
        (80, 3, 82, 9_000),
        (83, 1, 84, 9_000),
        (84, 2, 85, 9_000),
        (83, 3, 85, 9_000),
        (20, 1, 21, 9_000),
        (30, 1, 31, 1_000),
        (31, 2, 32, 1_000),
        (40, 11, 41, 9_000),
        (41, 12, 42, 9_000),
        (40, 13, 42, 9_000),
        (43, 11, 44, 9_000),
        (44, 12, 45, 9_000),
        (50, 21, 51, 9_000),
        (51, 22, 52, 9_000),
        (50, 23, 52, 9_000),
        (53, 21, 54, 9_000),
        (54, 22, 55, 9_000),
        (53, 23, 55, 9_000),
        (56, 21, 57, 9_000),
        (57, 22, 58, 9_000),
        (70, 50, 71, 9_000),
        (72, 50, 72, 9_000),
        (72, 50, 73, 9_000),
        (72, 50, 74, 8_000),
        (71, 51, 70, 9_000),
        (72, 51, 72, 9_000),
        (75, 51, 72, 7_000),
    ] {
        let _: bool = neo.record_fact(FactInput::new(s, r, o, None, None, c, FactStatus::Observed));
    }
    assert!(neo.analogy_relations(70, 71, 72, 0).is_empty());
    let analogies: Vec<RelationMatch> = neo.analogy_relations(70, 71, 72, 5);
    assert!(analogies.len() >= 2);
    assert!(
        analogies
            .iter()
            .all(|m: &RelationMatch| m.get_object() != 72)
    );
    assert!(neo.record_fact(FactInput::new(
        100,
        61,
        101,
        None,
        None,
        1_000,
        FactStatus::Hypothesis
    )));
    for (s, r, o) in [
        (102_u32, 62_u32, 103_u32),
        (104, 63, 105),
        (106, 64, 107),
        (108, 65, 109),
    ] {
        assert!(neo.record_fact(FactInput::new(
            s,
            r,
            o,
            Some(s_ok.clone()),
            Some(o_ok.clone()),
            1_000,
            FactStatus::Hypothesis
        )));
    }
    let inf: InferenceReport = neo.induce_rules_and_hypotheses(
        RuleInductionParams::new(2, 8_000, 10, 5_000),
        |sym: u32| match sym {
            102 | 103 => None,
            104 => Some(wrong.clone()),
            105 | 109 => Some(o_ok.clone()),
            106 | 108 => Some(s_ok.clone()),
            107 => Some(wrong.clone()),
            _ => None,
        },
    );
    assert!(inf.get_rules_induced() >= 1);
    assert_eq!(inf.get_hypotheses_pruned(), 5);
    assert!(neo.get_bundle(65).is_none());
    let _: Vec<RelationMatch> = neo.query_facts(None, None, None, 2);
    neo.set_relation_roles(vec![80, 81], vec![82, 83]);
    for (s, r, o) in [
        (200_u32, 80_u32, 201_u32),
        (201, 80, 200),
        (202, 80, 200),
        (201, 84, 210),
        (201, 84, 211),
        (300, 82, 301),
        (301, 82, 300),
        (302, 82, 303),
        (303, 82, 304),
    ] {
        let _: bool = neo.record_fact(FactInput::new(
            s,
            r,
            o,
            None,
            None,
            9_000,
            FactStatus::Observed,
        ));
    }
    assert!(!neo.query_facts(None, None, None, 3).is_empty());
    let fwd_inh: Vec<RelationMatch> = neo.query_facts(Some(200), None, Some(210), 2);
    assert_eq!(fwd_inh.len(), 1);
    let cyc_fwd: Vec<RelationMatch> = neo.query_facts(Some(200), Some(80), None, 3);
    assert!(
        cyc_fwd
            .iter()
            .all(|m: &RelationMatch| m.get_object() != 200)
    );
    let cyc_bwd_2: Vec<RelationMatch> = neo.query_facts(None, Some(80), Some(200), 2);
    assert!(
        cyc_bwd_2
            .iter()
            .all(|m: &RelationMatch| m.get_subject() != 200)
    );
    let _: Vec<RelationMatch> = neo.query_facts(None, Some(80), Some(200), 4);
    let _: Vec<RelationMatch> = neo.query_facts(Some(300), Some(82), None, 3);
    let _: Vec<RelationMatch> = neo.query_facts(None, Some(82), Some(300), 3);
    let bwd_trans: Vec<RelationMatch> = neo.query_facts(None, Some(82), Some(304), 2);
    assert!(
        bwd_trans
            .iter()
            .any(|m: &RelationMatch| m.get_subject() == 302)
    );
}

#[test]
fn neocortex_mint_l0_stops_cleanly_at_concept_id_exhaustion() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut cfg: NeocortexConfig = NeocortexConfig::default();
    cfg.set_supervised_vigilance_bps(BPS_SCALE);
    let mut c0: ConceptAssembly = ConceptAssembly::default();
    c0.set_id(0)
        .set_level(0)
        .set_label_id(Some(7))
        .set_bit_support(vec![BitWeight::new(10, 5), BitWeight::new(11, 5)]);
    let mut neo: Neocortex = Neocortex::from_state(
        sdr_cfg,
        cfg,
        NeocortexState::new(u32::MAX, vec![c0.clone()], Vec::new(), Vec::new()),
    )
    .unwrap();
    let before: NeocortexState = neo.to_state();
    let p_a: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    let p_b: Sdr = Sdr::from_bits(64, vec![10, 12]).unwrap();
    let p_c: Sdr = Sdr::from_bits(64, vec![2, 3]).unwrap();
    assert_eq!(neo.absorb_labelled(&p_a, 9), (0, false));
    assert_eq!(neo.absorb_labelled(&p_b, 7), (0, false));
    assert_eq!(neo.absorb_unsupervised(&p_a, None), (0, false));
    assert_eq!(neo.to_state(), before);
    let mut sleep: SleepConfig = SleepConfig::default();
    sleep.set_merge_similarity_bps(4_000);
    let report: HierarchyReport = neo.merge_and_abstract(&sleep);
    assert_eq!(report.get_assemblies_merged(), 0);
    assert_eq!(report.get_abstractions_created(), 0);
    assert!(neo.classify(&p_a, 3).is_empty());
    assert!(neo.match_concepts(&p_a, 3, 0).is_empty());
    assert_eq!(neo.absorb_unsupervised(&p_a, None), (0, false));
    assert_eq!(neo.to_state(), before);
    assert!(Neocortex::from_state(sdr_cfg, cfg, neo.to_state()).is_ok());
    let mut cap_cfg: NeocortexConfig = cfg;
    cap_cfg.set_max_concepts(1);
    let mut capped: Neocortex = Neocortex::from_state(
        sdr_cfg,
        cap_cfg,
        NeocortexState::new(u32::MAX, vec![c0], Vec::new(), Vec::new()),
    )
    .unwrap();
    let capped_before: NeocortexState = capped.to_state();
    assert_eq!(capped.absorb_labelled(&p_a, 9), (0, false));
    assert_eq!(capped.to_state(), capped_before);
    assert!(capped.get_concept(0).is_some());
    assert_eq!(capped.absorb_labelled(&p_b, 7), (0, false));
    assert_eq!(capped.get_concept(0).unwrap().get_member_count(), 1);
    assert_eq!(capped.to_state().get_next_concept_id(), u32::MAX);
    assert!(Neocortex::from_state(sdr_cfg, cap_cfg, capped.to_state()).is_ok());
    let mut near_max: Neocortex = Neocortex::from_state(
        sdr_cfg,
        cfg,
        NeocortexState::new(u32::MAX - 1, Vec::new(), Vec::new(), Vec::new()),
    )
    .unwrap();
    assert_eq!(near_max.absorb_labelled(&p_a, 9), (u32::MAX - 1, true));
    assert_eq!(near_max.to_state().get_next_concept_id(), u32::MAX);
    assert!(Neocortex::from_state(sdr_cfg, cfg, near_max.to_state()).is_ok());
    let near_before: NeocortexState = near_max.to_state();
    assert_eq!(near_max.absorb_labelled(&p_c, 10), (0, false));
    assert_eq!(near_max.to_state(), near_before);
}

#[test]
fn neocortex_abstract_level_stops_cleanly_at_concept_id_exhaustion() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let cfg: NeocortexConfig = NeocortexConfig::default();
    let mut c0: ConceptAssembly = ConceptAssembly::default();
    c0.set_id(0)
        .set_level(0)
        .set_label_id(Some(1))
        .set_bit_support(
            [0_u16, 8, 16, 24]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut c1: ConceptAssembly = ConceptAssembly::default();
    c1.set_id(1)
        .set_level(0)
        .set_label_id(Some(2))
        .set_bit_support(
            [0_u16, 8, 16, 25]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut neo: Neocortex = Neocortex::from_state(
        sdr_cfg,
        cfg,
        NeocortexState::new(
            u32::MAX,
            vec![c0.clone(), c1.clone()],
            Vec::new(),
            Vec::new(),
        ),
    )
    .unwrap();
    let before: NeocortexState = neo.to_state();
    let mut sleep: SleepConfig = SleepConfig::default();
    sleep.set_merge_similarity_bps(9_000);
    sleep.set_l1_vigilance_bps(5_000);
    sleep.set_l2_vigilance_bps(5_000);
    let report: HierarchyReport = neo.merge_and_abstract(&sleep);
    assert_eq!(report.get_assemblies_merged(), 0);
    assert_eq!(report.get_abstractions_created(), 0);
    assert_eq!(neo.to_state(), before);
    assert_eq!(neo.get_concept(0).unwrap().try_get_parent_id(), None);
    assert_eq!(neo.get_concept(1).unwrap().try_get_parent_id(), None);
    assert!(Neocortex::from_state(sdr_cfg, cfg, neo.to_state()).is_ok());
    let mut c2: ConceptAssembly = ConceptAssembly::default();
    c2.set_id(2)
        .set_level(0)
        .set_label_id(Some(3))
        .set_bit_support(
            [3_u16, 11, 19, 27]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut c3: ConceptAssembly = ConceptAssembly::default();
    c3.set_id(3)
        .set_level(0)
        .set_label_id(Some(4))
        .set_bit_support(
            [3_u16, 11, 19, 28]
                .into_iter()
                .map(|b: u16| BitWeight::new(b, 1))
                .collect(),
        );
    let mut near_max: Neocortex = Neocortex::from_state(
        sdr_cfg,
        cfg,
        NeocortexState::new(u32::MAX - 1, vec![c0, c1, c2, c3], Vec::new(), Vec::new()),
    )
    .unwrap();
    let near_report: HierarchyReport = near_max.merge_and_abstract(&sleep);
    assert_eq!(near_report.get_abstractions_created(), 1);
    assert_eq!(
        near_max.get_concept(0).unwrap().try_get_parent_id(),
        Some(u32::MAX - 1)
    );
    assert_eq!(
        near_max.get_concept(1).unwrap().try_get_parent_id(),
        Some(u32::MAX - 1)
    );
    assert_eq!(near_max.get_concept(2).unwrap().try_get_parent_id(), None);
    assert_eq!(near_max.get_concept(3).unwrap().try_get_parent_id(), None);
    assert_eq!(near_max.to_state().get_next_concept_id(), u32::MAX);
    assert!(Neocortex::from_state(sdr_cfg, cfg, near_max.to_state()).is_ok());
}
