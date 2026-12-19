use super::*;

#[test]
fn cortex_rejects_invalid_config_and_mismatched_sdr_width() {
    let valid_sdr: SdrConfig = SdrConfig::default();
    let valid_cortex: CortexConfig = CortexConfig::default();
    let valid_neuromod: NeuromodConfig = NeuromodConfig::default();
    let mut overflow_sdr: SdrConfig = SdrConfig::new(4_096, 64, 64);
    let mut overflow_cortex: CortexConfig = CortexConfig::default();
    overflow_cortex.set_cells_per_column(16);
    let overflow_res: Result<Cortex, EngramError> =
        Cortex::with_config(overflow_sdr, overflow_cortex, valid_neuromod, DEFAULT_SEED);
    assert!(matches!(overflow_res, Err(EngramError::InvalidConfig(_))));
    overflow_sdr.set_width(2_048);
    overflow_sdr.set_target_active(32);
    let mut bad_thr: CortexConfig = CortexConfig::default();
    bad_thr.set_min_threshold(20);
    bad_thr.set_activation_threshold(10);
    let bad_thr_res: Result<Cortex, EngramError> =
        Cortex::with_config(valid_sdr, bad_thr, valid_neuromod, DEFAULT_SEED);
    assert!(matches!(bad_thr_res, Err(EngramError::InvalidConfig(_))));
    let mut bad_mod: NeuromodConfig = NeuromodConfig::default();
    bad_mod.set_trace_decay_bps(10_001);
    let bad_mod_res: Result<Cortex, EngramError> =
        Cortex::with_config(valid_sdr, valid_cortex, bad_mod, DEFAULT_SEED);
    assert!(matches!(bad_mod_res, Err(EngramError::InvalidConfig(_))));
    let mut cortex: Cortex =
        Cortex::with_config(valid_sdr, valid_cortex, valid_neuromod, DEFAULT_SEED).unwrap();
    let stats: CortexStats = cortex.stats();
    assert_eq!(stats.get_num_columns(), 2_048);
    assert_eq!(stats.get_cells_per_column(), 8);
    assert_eq!(stats.get_total_cells(), 16_384);
    assert_eq!(stats.get_distal_segments(), 0);
    assert_eq!(stats.get_apical_segments(), 0);
    assert_eq!(stats.get_active_traces(), 0);
    assert!(stats.get_estimated_ram_bytes() > 0);
    let wrong: Sdr = Sdr::empty(1_024);
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let step_err: Result<CortexStepOutput, EngramError> =
        cortex.step(&wrong, None, modulator, true);
    assert_eq!(
        step_err,
        Err(EngramError::DimensionMismatch {
            expected: 2_048,
            actual: 1_024,
        })
    );
    let empty_ok: Sdr = Sdr::empty(2_048);
    let apical_err: Result<CortexStepOutput, EngramError> =
        cortex.step(&empty_ok, Some(&wrong), modulator, true);
    assert_eq!(
        apical_err,
        Err(EngramError::DimensionMismatch {
            expected: 2_048,
            actual: 1_024,
        })
    );
}

#[test]
fn cortex_learn_false_preserves_structure_and_reset_clears_state() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let mut cortex: Cortex = Cortex::with_config(
        sdr_cfg,
        CortexConfig::default(),
        NeuromodConfig::default(),
        DEFAULT_SEED,
    )
    .unwrap();
    let mut rng: SeededRng = SeededRng::new(11);
    let a: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let b: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let out_a: CortexStepOutput = cortex.step(&a, None, modulator, false).unwrap();
    assert_eq!(out_a.get_segments_grown(), 0);
    assert_eq!(out_a.get_surprise_bps(), BPS_SCALE);
    let out_b: CortexStepOutput = cortex.step(&b, None, modulator, false).unwrap();
    assert_eq!(out_b.get_segments_grown(), 0);
    assert_eq!(cortex.stats().get_distal_segments(), 0);
    assert_eq!(cortex.stats().get_active_traces(), 0);
    assert_eq!(cortex.stats().get_step_count(), 0);
    cortex.reset_sequence();
    let _: CortexStepOutput = cortex.step(&a, None, modulator, true).unwrap();
    let grown: CortexStepOutput = cortex.step(&b, None, modulator, true).unwrap();
    assert_eq!(grown.get_segments_grown(), 32);
    assert_eq!(cortex.stats().get_active_traces(), 32);
    let before: CortexState = cortex.to_state();
    let _: CortexStepOutput = cortex.step(&a, None, modulator, false).unwrap();
    let after: CortexState = cortex.to_state();
    assert_eq!(before.get_distal_segments(), after.get_distal_segments());
    assert_eq!(before.get_step_count(), 2);
    assert_eq!(after.get_step_count(), 2);
    assert_eq!(cortex.stats().get_active_traces(), 32);
    cortex.clear_traces();
    assert_eq!(cortex.stats().get_active_traces(), 0);
    cortex.reset_sequence();
    assert!(cortex.get_last_predicted_columns().is_empty());
    assert!(cortex.get_last_predictive_sdr().is_empty());
}

#[test]
fn cortex_respects_global_max_segments_budget() {
    let sdr_cfg: SdrConfig = SdrConfig::new(1_024, 32, 32);
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_max_segments(40);
    let mut cortex: Cortex =
        Cortex::with_config(sdr_cfg, c_cfg, NeuromodConfig::default(), DEFAULT_SEED).unwrap();
    let mut rng: SeededRng = SeededRng::new(99);
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    for _ in 0..8_usize {
        let pat: Sdr = Sdr::random_block_code(1_024, 32, &mut rng).unwrap();
        let _: CortexStepOutput = cortex.step(&pat, None, modulator, true).unwrap();
        assert!(cortex.stats().get_distal_segments() <= 40);
    }
    assert_eq!(cortex.stats().get_distal_segments(), 40);
}

#[test]
fn cortex_slot_reuse_per_cell_eviction_and_segment_id_exhaustion() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(1);
    c_cfg.set_min_threshold(2);
    c_cfg.set_activation_threshold(2);
    c_cfg.set_max_synapses_per_segment(4);
    c_cfg.set_max_segments_per_cell(2);
    c_cfg.set_max_segments(16);
    c_cfg.set_predicted_decrement(0);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let mut state: CortexState = CortexState::default();
    state.set_next_segment_id(7);
    state.set_distal_segments(vec![
        DendriticSegment::new(
            1,
            0,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(10, 100), Synapse::new(11, 100)],
        ),
        DendriticSegment::new(
            2,
            0,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(12, 200), Synapse::new(13, 200)],
        ),
        DendriticSegment::new(
            3,
            1,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(10, 90), Synapse::new(11, 90)],
        ),
        DendriticSegment::new(
            5,
            2,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(10, 70), Synapse::new(11, 70)],
        ),
        DendriticSegment::new(
            6,
            3,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(10, 220), Synapse::new(11, 220)],
        ),
    ]);
    state.set_apical_segments(vec![DendriticSegment::new(
        4,
        0,
        SegmentKind::Apical,
        0,
        vec![Synapse::new(1, 80), Synapse::new(2, 80)],
    )]);
    let mut cortex: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, state).unwrap();
    let first_prune: CortexPruneReport = cortex.homeostatic_prune(255, 0, 255, 95);
    assert_eq!(first_prune.get_segments_pruned(), 3);
    assert_eq!(cortex.stats().get_apical_segments(), 0);
    let second_prune: CortexPruneReport = cortex.homeostatic_prune(100, 10, 200, 95);
    assert_eq!(second_prune.get_segments_pruned(), 1);
    assert_eq!(cortex.stats().get_distal_segments(), 2);
    let cols_20_21: Sdr = Sdr::from_bits(64, vec![20, 21]).unwrap();
    let col_0: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let ap_5_6: Sdr = Sdr::from_bits(64, vec![5, 6]).unwrap();
    let cols_30_31: Sdr = Sdr::from_bits(64, vec![30, 31]).unwrap();
    let empty: Sdr = Sdr::empty(64);
    let _: CortexStepOutput = cortex
        .step(&cols_20_21, Some(&empty), modulator, true)
        .unwrap();
    let grown: CortexStepOutput = cortex.step(&col_0, Some(&ap_5_6), modulator, true).unwrap();
    assert_eq!(grown.get_segments_grown(), 2);
    let _: CortexStepOutput = cortex.step(&cols_30_31, None, modulator, false).unwrap();
    let evicted: CortexStepOutput = cortex.step(&col_0, None, modulator, true).unwrap();
    assert_eq!(evicted.get_segments_grown(), 1);
    let stats: CortexStats = cortex.stats();
    assert_eq!(stats.get_distal_segments(), 3);
    assert_eq!(stats.get_apical_segments(), 1);
    let cell_zero_ids: Vec<u32> = cortex
        .to_state()
        .get_distal_segments()
        .iter()
        .filter(|seg: &&DendriticSegment| seg.get_cell() == 0)
        .map(|seg: &DendriticSegment| seg.get_id())
        .collect();
    assert_eq!(cell_zero_ids, vec![2, 9]);
    let mut exhausted_state: CortexState = CortexState::default();
    exhausted_state.set_next_segment_id(u32::MAX);
    let mut exhausted: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, exhausted_state).unwrap();
    let col_1: Sdr = Sdr::from_bits(64, vec![1]).unwrap();
    let _: CortexStepOutput = exhausted.step(&col_0, None, modulator, true).unwrap();
    let blocked: CortexStepOutput = exhausted
        .step(&col_1, Some(&ap_5_6), modulator, true)
        .unwrap();
    assert_eq!(blocked.get_segments_grown(), 0);
    assert_eq!(exhausted.stats().get_distal_segments(), 0);
    assert_eq!(exhausted.stats().get_apical_segments(), 0);
    let mut cap1_cfg: CortexConfig = c_cfg;
    cap1_cfg.set_max_segments(1);
    cap1_cfg.set_max_segments_per_cell(1);
    let mut full_ex_state: CortexState = CortexState::default();
    full_ex_state.set_next_segment_id(u32::MAX);
    full_ex_state.set_distal_segments(vec![DendriticSegment::new(
        u32::MAX - 1,
        1,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(10, 100)],
    )]);
    let mut full_ex: Cortex = Cortex::from_state(sdr_cfg, cap1_cfg, m_cfg, full_ex_state).unwrap();
    let _: CortexStepOutput = full_ex.step(&col_0, None, modulator, true).unwrap();
    let keep: CortexStepOutput = full_ex.step(&col_1, None, modulator, true).unwrap();
    assert_eq!(keep.get_segments_grown(), 0);
    assert_eq!(full_ex.stats().get_distal_segments(), 1);
}

#[test]
fn cortex_default_matches_explicit_default_configs() {
    let default_ctx: Cortex = Cortex::default();
    let explicit_ctx: Cortex = Cortex::with_config(
        SdrConfig::default(),
        CortexConfig::default(),
        NeuromodConfig::default(),
        DEFAULT_SEED,
    )
    .unwrap();
    assert_eq!(default_ctx, explicit_ctx);
    assert_eq!(default_ctx.stats().get_num_columns(), DEFAULT_SDR_WIDTH);
    assert_eq!(default_ctx.stats().get_total_cells(), 16_384);
}

#[test]
fn cortex_global_eviction_tie_breaks_skips_stale_and_compacts_heap() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(1);
    c_cfg.set_min_threshold(1);
    c_cfg.set_activation_threshold(1);
    c_cfg.set_max_synapses_per_segment(4);
    c_cfg.set_max_segments_per_cell(4);
    c_cfg.set_max_segments(2);
    c_cfg.set_initial_permanence(100);
    c_cfg.set_permanence_increment(40);
    c_cfg.set_permanence_decrement(0);
    c_cfg.set_predicted_decrement(0);
    c_cfg.set_connected_threshold(90);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let mut tie_state: CortexState = CortexState::default();
    tie_state.set_next_segment_id(3);
    tie_state.set_distal_segments(vec![
        DendriticSegment::new(
            1,
            0,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(10, 100), Synapse::new(11, 100)],
        ),
        DendriticSegment::new(
            2,
            1,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(12, 100), Synapse::new(13, 100)],
        ),
    ]);
    let mut tie_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, tie_state).unwrap();
    let col_20: Sdr = Sdr::from_bits(64, vec![20]).unwrap();
    let col_2: Sdr = Sdr::from_bits(64, vec![2]).unwrap();
    let _: CortexStepOutput = tie_ctx.step(&col_20, None, modulator, false).unwrap();
    let _: CortexStepOutput = tie_ctx.step(&col_2, None, modulator, true).unwrap();
    let tie_ids: Vec<u32> = tie_ctx
        .to_state()
        .get_distal_segments()
        .iter()
        .map(|seg: &DendriticSegment| seg.get_id())
        .collect();
    assert_eq!(tie_ids, vec![2, 3]);
    let mut stale_state: CortexState = CortexState::default();
    stale_state.set_next_segment_id(4);
    stale_state.set_distal_segments(vec![
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(10, 50)]),
        DendriticSegment::new(2, 1, SegmentKind::Distal, 0, vec![Synapse::new(11, 60)]),
    ]);
    let mut stale_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, stale_state).unwrap();
    let col_10: Sdr = Sdr::from_bits(64, vec![10]).unwrap();
    let col_0: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let col_3: Sdr = Sdr::from_bits(64, vec![3]).unwrap();
    let _: CortexStepOutput = stale_ctx.step(&col_10, None, modulator, false).unwrap();
    let _: CortexStepOutput = stale_ctx.step(&col_0, None, modulator, true).unwrap();
    let _: CortexStepOutput = stale_ctx.step(&col_20, None, modulator, false).unwrap();
    let _: CortexStepOutput = stale_ctx.step(&col_3, None, modulator, true).unwrap();
    let stale_ids: Vec<u32> = stale_ctx
        .to_state()
        .get_distal_segments()
        .iter()
        .map(|seg: &DendriticSegment| seg.get_id())
        .collect();
    assert_eq!(stale_ids, vec![1, 4]);
    let mut aba_state: CortexState = CortexState::default();
    aba_state.set_next_segment_id(4);
    c_cfg.set_max_segments(3);
    aba_state.set_distal_segments(vec![
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(10, 20)]),
        DendriticSegment::new(2, 1, SegmentKind::Distal, 0, vec![Synapse::new(11, 25)]),
        DendriticSegment::new(3, 2, SegmentKind::Distal, 0, vec![Synapse::new(12, 200)]),
    ]);
    let mut aba_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, aba_state).unwrap();
    let _: CortexPruneReport = aba_ctx.homeostatic_prune(255, 0, 255, 30);
    let col_4: Sdr = Sdr::from_bits(64, vec![4]).unwrap();
    let col_5: Sdr = Sdr::from_bits(64, vec![5]).unwrap();
    let _: CortexStepOutput = aba_ctx.step(&col_20, None, modulator, false).unwrap();
    let _: CortexStepOutput = aba_ctx.step(&col_4, None, modulator, true).unwrap();
    let _: CortexStepOutput = aba_ctx.step(&col_20, None, modulator, false).unwrap();
    let _: CortexStepOutput = aba_ctx.step(&col_5, None, modulator, true).unwrap();
    let _: CortexStepOutput = aba_ctx.step(&col_20, None, modulator, false).unwrap();
    let _: CortexStepOutput = aba_ctx.step(&col_3, None, modulator, true).unwrap();
    let aba_ids: Vec<u32> = aba_ctx
        .to_state()
        .get_distal_segments()
        .iter()
        .map(|seg: &DendriticSegment| seg.get_id())
        .collect();
    assert_eq!(aba_ids.len(), 3);
    assert!(aba_ids.contains(&3));
    let mut compact_cfg: CortexConfig = CortexConfig::default();
    compact_cfg.set_cells_per_column(1);
    compact_cfg.set_min_threshold(1);
    compact_cfg.set_activation_threshold(1);
    compact_cfg.set_max_synapses_per_segment(1);
    compact_cfg.set_max_segments_per_cell(4);
    compact_cfg.set_max_segments(16);
    compact_cfg.set_connected_threshold(50);
    compact_cfg.set_permanence_increment(4);
    compact_cfg.set_permanence_decrement(0);
    compact_cfg.set_predicted_decrement(2);
    let mut compact_state: CortexState = CortexState::default();
    compact_state.set_next_segment_id(4);
    compact_state.set_distal_segments(vec![
        DendriticSegment::new(1, 1, SegmentKind::Distal, 0, vec![Synapse::new(15, 20)]),
        DendriticSegment::new(2, 2, SegmentKind::Distal, 0, vec![Synapse::new(16, 20)]),
        DendriticSegment::new(3, 0, SegmentKind::Distal, 0, vec![Synapse::new(10, 100)]),
    ]);
    let mut compact_ctx: Cortex =
        Cortex::from_state(sdr_cfg, compact_cfg, m_cfg, compact_state).unwrap();
    let _: CortexPruneReport = compact_ctx.homeostatic_prune(255, 0, 255, 30);
    for _ in 0..100_usize {
        let _: CortexStepOutput = compact_ctx.step(&col_10, None, modulator, false).unwrap();
        let _: CortexStepOutput = compact_ctx.step(&col_0, None, modulator, true).unwrap();
        let _: CortexStepOutput = compact_ctx.step(&col_10, None, modulator, false).unwrap();
        let _: CortexStepOutput = compact_ctx.step(&col_3, None, modulator, true).unwrap();
        let _: CortexStepOutput = compact_ctx.step(&col_10, None, modulator, false).unwrap();
        let _: CortexStepOutput = compact_ctx.step(&col_3, None, modulator, true).unwrap();
    }
    assert!(compact_ctx.stats().get_distal_segments() <= 16);
    let mut no_trace: Cortex = compact_ctx.clone();
    no_trace.clear_traces();
    let reloaded: Cortex =
        Cortex::from_state(sdr_cfg, compact_cfg, m_cfg, no_trace.to_state()).unwrap();
    assert_eq!(no_trace, reloaded);
}

#[test]
fn cortex_eviction_clears_nonempty_prev_active_and_matching_segments() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut cfg: CortexConfig = CortexConfig::default();
    cfg.set_cells_per_column(2)
        .set_max_segments(1)
        .set_max_segments_per_cell(1)
        .set_activation_threshold(1)
        .set_min_threshold(1)
        .set_initial_permanence(140)
        .set_connected_threshold(128);
    let mut cortex: Cortex =
        Cortex::with_config(sdr_cfg, cfg, NeuromodConfig::default(), DEFAULT_SEED).unwrap();
    let nm: NeuromodulatorState = NeuromodulatorState::default();
    let a: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 32, 40, 48, 56]).unwrap();
    let b: Sdr = Sdr::from_bits(64, vec![1, 9, 17, 25, 33, 41, 49, 57]).unwrap();
    let c: Sdr = Sdr::from_bits(64, vec![2, 10, 18, 26, 34, 42, 50, 58]).unwrap();
    let _: CortexStepOutput = cortex.step(&a, None, nm, true).unwrap();
    let _: CortexStepOutput = cortex.step(&b, None, nm, true).unwrap();
    cortex.reset_sequence();
    let pred: CortexStepOutput = cortex.step(&a, None, nm, true).unwrap();
    assert!(!pred.get_predicted_columns().is_empty());
    let _: CortexStepOutput = cortex.step(&c, None, nm, true).unwrap();
    assert_eq!(cortex.stats().get_distal_segments(), 1);
}
