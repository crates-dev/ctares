use super::*;

#[test]
fn cortex_rejects_invalid_config_and_mismatched_sdr_width() {
    let valid_sdr: SdrConfig = SdrConfig::default();
    let valid_cortex: CortexConfig = CortexConfig::default();
    let valid_neuromod: NeuromodConfig = NeuromodConfig::default();
    let mut overflow_sdr: SdrConfig = SdrConfig::new(4_096, 64, 64);
    let mut overflow_cortex: CortexConfig = CortexConfig::default();
    overflow_cortex.set_cells_per_column(16);
    let overflow_res: EngramResult<Cortex> =
        Cortex::with_config(overflow_sdr, overflow_cortex, valid_neuromod, DEFAULT_SEED);
    assert!(matches!(overflow_res, Err(EngramError::InvalidConfig(_))));
    overflow_sdr.set_width(2_048);
    overflow_sdr.set_target_active(32);
    let mut bad_thr: CortexConfig = CortexConfig::default();
    bad_thr.set_min_threshold(20);
    bad_thr.set_activation_threshold(10);
    let bad_thr_res: EngramResult<Cortex> =
        Cortex::with_config(valid_sdr, bad_thr, valid_neuromod, DEFAULT_SEED);
    assert!(matches!(bad_thr_res, Err(EngramError::InvalidConfig(_))));
    let mut bad_mod: NeuromodConfig = NeuromodConfig::default();
    bad_mod.set_trace_decay_bps(10_001);
    let bad_mod_res: EngramResult<Cortex> =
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
    let step_err: EngramResult<CortexStepOutput> = cortex.step(&wrong, None, modulator, true);
    assert_eq!(
        step_err,
        Err(EngramError::DimensionMismatch {
            expected: 2_048,
            actual: 1_024,
        })
    );
    let empty_ok: Sdr = Sdr::empty(2_048);
    let apical_err: EngramResult<CortexStepOutput> =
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
fn segment_kind_tags_round_trip_and_reject_unknown() {
    assert_eq!(SegmentKind::Distal.to_tag(), 0);
    assert_eq!(SegmentKind::Apical.to_tag(), 1);
    assert_eq!(SegmentKind::from_tag(0), Ok(SegmentKind::Distal));
    assert_eq!(SegmentKind::from_tag(1), Ok(SegmentKind::Apical));
    assert!(matches!(
        SegmentKind::from_tag(2),
        Err(EngramError::CorruptData(_))
    ));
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
    let mut rng: SeededRng = SeededRng::from_seed(11);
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
    let mut rng: SeededRng = SeededRng::from_seed(99);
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
}
