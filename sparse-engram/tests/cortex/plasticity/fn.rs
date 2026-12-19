use super::*;

fn mean_score_for_target(columns: &[PredictedColumn], target: &Sdr) -> u32 {
    let mut sum: u32 = 0;
    let mut count: u32 = 0;
    for &bit in target.get_bits() {
        if let Ok(idx) =
            columns.binary_search_by_key(&bit, |col: &PredictedColumn| col.get_column())
        {
            sum += u32::from(columns[idx].get_score_bps());
            count += 1;
        }
    }
    sum.checked_div(count).unwrap_or(0)
}

#[test]
fn cortex_reward_and_reversal_learning_flips_branch_preference() {
    let mut cortex: Cortex = Cortex::with_config(
        SdrConfig::default(),
        CortexConfig::default(),
        NeuromodConfig::default(),
        DEFAULT_SEED,
    )
    .unwrap();
    let mut rng: SeededRng = SeededRng::new(123);
    let cue: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let opt_a: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let opt_b: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    for _ in 0..3_usize {
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&cue, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&opt_a, None, modulator, true).unwrap();
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&cue, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&opt_b, None, modulator, true).unwrap();
    }
    let mut total_updated_a: u32 = 0;
    let mut total_updated_b: u32 = 0;
    for trial in 0..5_usize {
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&cue, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&opt_a, None, modulator, true).unwrap();
        let updated_a: u32 = cortex.apply_reward(8_000);
        if trial == 0 {
            assert!(updated_a > 0);
        }
        total_updated_a += updated_a;
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&cue, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&opt_b, None, modulator, true).unwrap();
        let updated_b: u32 = cortex.apply_reward(-8_000);
        assert!(updated_b > 0);
        total_updated_b += updated_b;
    }
    assert!(total_updated_a > 0 && total_updated_b > 0);
    cortex.reset_sequence();
    let phase_one: CortexStepOutput = cortex.step(&cue, None, modulator, false).unwrap();
    let score_a_1: u32 = mean_score_for_target(phase_one.get_predicted_columns(), &opt_a);
    let score_b_1: u32 = mean_score_for_target(phase_one.get_predicted_columns(), &opt_b);
    assert!(score_a_1 > score_b_1);
    for _ in 0..10_usize {
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&cue, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&opt_a, None, modulator, true).unwrap();
        let _: u32 = cortex.apply_reward(-8_000);
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&cue, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&opt_b, None, modulator, true).unwrap();
        let _: u32 = cortex.apply_reward(8_000);
    }
    cortex.reset_sequence();
    let phase_two: CortexStepOutput = cortex.step(&cue, None, modulator, false).unwrap();
    let score_a_2: u32 = mean_score_for_target(phase_two.get_predicted_columns(), &opt_a);
    let score_b_2: u32 = mean_score_for_target(phase_two.get_predicted_columns(), &opt_b);
    assert!(score_b_2 > score_a_2);
}

#[test]
fn cortex_ach_gates_learning_rate_and_homeostatic_prune_protects_strong() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let c_cfg: CortexConfig = CortexConfig::default();
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let mut low_ach: Cortex = Cortex::with_config(sdr_cfg, c_cfg, m_cfg, 5).unwrap();
    let mut high_ach: Cortex = Cortex::with_config(sdr_cfg, c_cfg, m_cfg, 5).unwrap();
    let mut rng: SeededRng = SeededRng::new(55);
    let a: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let b: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let low_mod: NeuromodulatorState = NeuromodulatorState::new(0, 0, 0);
    let high_mod: NeuromodulatorState = NeuromodulatorState::new(BPS_SCALE, 0, 0);
    for _ in 0..2_usize {
        low_ach.reset_sequence();
        let _: CortexStepOutput = low_ach.step(&a, None, low_mod, true).unwrap();
        let _: CortexStepOutput = low_ach.step(&b, None, low_mod, true).unwrap();
        high_ach.reset_sequence();
        let _: CortexStepOutput = high_ach.step(&a, None, high_mod, true).unwrap();
        let _: CortexStepOutput = high_ach.step(&b, None, high_mod, true).unwrap();
    }
    assert!(high_ach.stats().get_connected_synapses() > low_ach.stats().get_connected_synapses());
    let mut state: CortexState = CortexState::default();
    let weak_seg: DendriticSegment =
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(10, 15)]);
    let mixed_seg: DendriticSegment = DendriticSegment::new(
        2,
        1,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(11, 14), Synapse::new(12, 180)],
    );
    state.set_next_segment_id(3);
    state.set_distal_segments(vec![weak_seg, mixed_seg]);
    let mut pruned: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, state).unwrap();
    let report: CortexPruneReport = pruned.homeostatic_prune(40, 8, 160, 12);
    assert_eq!(report.get_synapses_downscaled(), 2);
    assert_eq!(report.get_synapses_pruned(), 2);
    assert_eq!(report.get_segments_pruned(), 1);
    let remaining: CortexState = pruned.to_state();
    assert_eq!(remaining.get_distal_segments().len(), 1);
    assert_eq!(remaining.get_distal_segments()[0].get_id(), 2);
    assert_eq!(
        remaining.get_distal_segments()[0].get_synapses(),
        &vec![Synapse::new(12, 180)]
    );
    let mut custom_state: CortexState = CortexState::default();
    custom_state.set_next_segment_id(3);
    custom_state.set_distal_segments(vec![
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(10, 40)]),
        DendriticSegment::new(2, 1, SegmentKind::Distal, 0, vec![Synapse::new(11, 60)]),
    ]);
    let mut custom: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, custom_state).unwrap();
    let kept_all: CortexPruneReport = custom.homeostatic_prune(0, 0, 200, 12);
    assert_eq!(kept_all.get_synapses_pruned(), 0);
    assert_eq!(custom.stats().get_distal_segments(), 2);
    let dropped_low: CortexPruneReport = custom.homeostatic_prune(0, 0, 200, 50);
    assert_eq!(dropped_low.get_synapses_pruned(), 1);
    assert_eq!(dropped_low.get_segments_pruned(), 1);
    assert_eq!(custom.to_state().get_distal_segments()[0].get_id(), 2);
}

#[test]
fn cortex_reward_zero_empty_active_and_unmatched_synapses() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(1);
    c_cfg.set_min_threshold(1);
    c_cfg.set_activation_threshold(1);
    c_cfg.set_max_synapses_per_segment(4);
    c_cfg.set_permanence_decrement(0);
    c_cfg.set_permanence_increment(20);
    c_cfg.set_connected_threshold(128);
    c_cfg.set_prune_threshold(12);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let mut state: CortexState = CortexState::default();
    state.set_next_segment_id(2);
    state.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![
            Synapse::new(1, 120),
            Synapse::new(5, 120),
            Synapse::new(10, 120),
        ],
    )]);
    let mut cortex: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, state).unwrap();
    assert_eq!(cortex.apply_reward(0), 0);
    assert_eq!(cortex.apply_reward(5_000), 0);
    let col_5: Sdr = Sdr::from_bits(64, vec![5]).unwrap();
    let col_0: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let _: CortexStepOutput = cortex.step(&col_5, None, modulator, false).unwrap();
    let _: CortexStepOutput = cortex.step(&col_0, None, modulator, true).unwrap();
    let updated: u32 = cortex.apply_reward(5_000);
    assert_eq!(updated, 1);
    let synapses: Vec<Synapse> = cortex.to_state().get_distal_segments()[0]
        .get_synapses()
        .clone();
    assert_eq!(synapses[0], Synapse::new(1, 120));
    assert!(synapses[1].get_permanence() > 120);
    assert_eq!(synapses[2], Synapse::new(10, 120));
}

#[test]
fn cortex_homeostatic_prune_disconnects_connected_synapses_and_skips_holes() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let c_cfg: CortexConfig = CortexConfig::default();
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let mut state: CortexState = CortexState::default();
    state.set_next_segment_id(3);
    state.set_distal_segments(vec![
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(1, 130)]),
        DendriticSegment::new(2, 1, SegmentKind::Distal, 0, vec![Synapse::new(2, 10)]),
    ]);
    let mut cortex: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, state).unwrap();
    let first: CortexPruneReport = cortex.homeostatic_prune(10, 0, 200, 12);
    assert_eq!(first.get_segments_pruned(), 1);
    let second: CortexPruneReport = cortex.homeostatic_prune(140, 10, 200, 12);
    assert_eq!(second.get_synapses_downscaled(), 1);
    assert_eq!(second.get_synapses_pruned(), 0);
    assert_eq!(cortex.stats().get_connected_synapses(), 0);
    assert_eq!(cortex.stats().get_total_synapses(), 1);
}

#[test]
fn cortex_adapt_empty_fired_and_grow_missing_synapses() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(2);
    c_cfg.set_min_threshold(1);
    c_cfg.set_activation_threshold(1);
    c_cfg.set_connected_threshold(20);
    c_cfg.set_prune_threshold(20);
    c_cfg.set_permanence_increment(1);
    c_cfg.set_permanence_decrement(25);
    c_cfg.set_max_synapses_per_segment(4);
    c_cfg.set_predicted_decrement(0);
    let col_4: Sdr = Sdr::from_bits(64, vec![4]).unwrap();
    let col_0: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let mut override_state: CortexState = CortexState::default();
    override_state.set_next_segment_id(5);
    override_state.set_distal_segments(vec![
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(9, 200)]),
        DendriticSegment::new(2, 1, SegmentKind::Distal, 0, vec![Synapse::new(8, 10)]),
        DendriticSegment::new(3, 8, SegmentKind::Distal, 0, vec![Synapse::new(0, 200)]),
        DendriticSegment::new(4, 9, SegmentKind::Distal, 0, vec![Synapse::new(0, 200)]),
    ]);
    let mut override_ctx: Cortex =
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, override_state).unwrap();
    let _: CortexStepOutput = override_ctx.step(&col_4, None, modulator, false).unwrap();
    let _: CortexStepOutput = override_ctx.step(&col_0, None, modulator, true).unwrap();
    assert_eq!(override_ctx.stats().get_distal_segments(), 3);
    assert_eq!(override_ctx.stats().get_active_traces(), 0);
    let mut pred_state: CortexState = CortexState::default();
    pred_state.set_next_segment_id(2);
    pred_state.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(8, 20)],
    )]);
    let mut pred_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, pred_state).unwrap();
    let _: CortexStepOutput = pred_ctx.step(&col_4, None, modulator, false).unwrap();
    let _: CortexPruneReport = pred_ctx.homeostatic_prune(25, 10, 255, 0);
    let _: CortexStepOutput = pred_ctx.step(&col_0, None, modulator, true).unwrap();
    assert_eq!(pred_ctx.stats().get_distal_segments(), 0);
    assert_eq!(pred_ctx.stats().get_active_traces(), 0);
    let mut burst_state: CortexState = CortexState::default();
    burst_state.set_next_segment_id(2);
    burst_state.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(8, 10)],
    )]);
    let mut burst_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, burst_state).unwrap();
    let _: CortexStepOutput = burst_ctx.step(&col_4, None, modulator, false).unwrap();
    let _: CortexStepOutput = burst_ctx.step(&col_0, None, modulator, true).unwrap();
    assert_eq!(burst_ctx.stats().get_distal_segments(), 0);
    c_cfg.set_cells_per_column(1);
    c_cfg.set_connected_threshold(100);
    let mut grow_state: CortexState = CortexState::default();
    grow_state.set_next_segment_id(2);
    grow_state.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![
            Synapse::new(1, 150),
            Synapse::new(2, 10),
            Synapse::new(4, 150),
            Synapse::new(9, 10),
        ],
    )]);
    let mut grow_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, grow_state).unwrap();
    let cols_1_4: Sdr = Sdr::from_bits(64, vec![1, 4]).unwrap();
    let _: CortexStepOutput = grow_ctx.step(&cols_1_4, None, modulator, false).unwrap();
    let _: CortexStepOutput = grow_ctx.step(&col_0, None, modulator, true).unwrap();
    assert_eq!(
        grow_ctx.to_state().get_distal_segments()[0]
            .get_synapses()
            .len(),
        2
    );
    let cols_1_3_4_6_8: Sdr = Sdr::from_bits(64, vec![1, 3, 4, 6, 8]).unwrap();
    let _: CortexStepOutput = grow_ctx
        .step(&cols_1_3_4_6_8, None, modulator, false)
        .unwrap();
    let _: CortexStepOutput = grow_ctx.step(&col_0, None, modulator, true).unwrap();
    assert_eq!(
        grow_ctx.to_state().get_distal_segments()[0]
            .get_synapses()
            .len(),
        4
    );
    c_cfg.set_connected_threshold(20);
    let mut ap_state: CortexState = CortexState::default();
    ap_state.set_next_segment_id(2);
    ap_state.set_apical_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Apical,
        0,
        vec![Synapse::new(5, 10)],
    )]);
    let mut ap_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, ap_state).unwrap();
    let ap_5: Sdr = Sdr::from_bits(64, vec![5]).unwrap();
    let _: CortexStepOutput = ap_ctx.step(&col_0, Some(&ap_5), modulator, true).unwrap();
    assert_eq!(ap_ctx.stats().get_apical_segments(), 0);
}

#[test]
fn cortex_punish_inactive_matching_and_trace_eviction_edges() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(1);
    c_cfg.set_min_threshold(1);
    c_cfg.set_activation_threshold(1);
    c_cfg.set_connected_threshold(128);
    c_cfg.set_prune_threshold(20);
    c_cfg.set_predicted_decrement(10);
    c_cfg.set_max_synapses_per_segment(4);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let mut state: CortexState = CortexState::default();
    state.set_next_segment_id(3);
    state.set_distal_segments(vec![
        DendriticSegment::new(
            1,
            1,
            SegmentKind::Distal,
            0,
            vec![
                Synapse::new(1, 200),
                Synapse::new(5, 130),
                Synapse::new(6, 25),
                Synapse::new(10, 200),
            ],
        ),
        DendriticSegment::new(2, 2, SegmentKind::Distal, 0, vec![Synapse::new(5, 25)]),
    ]);
    let mut cortex: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, state).unwrap();
    let cols_5_6: Sdr = Sdr::from_bits(64, vec![5, 6]).unwrap();
    let col_3: Sdr = Sdr::from_bits(64, vec![3]).unwrap();
    let _: CortexStepOutput = cortex.step(&cols_5_6, None, modulator, false).unwrap();
    let _: CortexStepOutput = cortex.step(&col_3, None, modulator, true).unwrap();
    let saved: CortexState = cortex.to_state();
    let seg_1: &DendriticSegment = saved
        .get_distal_segments()
        .iter()
        .find(|seg: &&DendriticSegment| seg.get_id() == 1)
        .unwrap();
    assert_eq!(
        seg_1.get_synapses(),
        &vec![
            Synapse::new(1, 200),
            Synapse::new(5, 120),
            Synapse::new(10, 200),
        ]
    );
    assert!(
        saved
            .get_distal_segments()
            .iter()
            .all(|seg: &DendriticSegment| seg.get_id() != 2)
    );
    c_cfg.set_permanence_increment(1);
    let mut empty_slot_state: CortexState = CortexState::default();
    empty_slot_state.set_next_segment_id(2);
    empty_slot_state.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(5, 10)],
    )]);
    let col_5: Sdr = Sdr::from_bits(64, vec![5]).unwrap();
    let col_0: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let mut empty_slot_ctx: Cortex =
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, empty_slot_state).unwrap();
    let _: CortexStepOutput = empty_slot_ctx.step(&col_5, None, modulator, false).unwrap();
    let _: CortexStepOutput = empty_slot_ctx.step(&col_0, None, modulator, true).unwrap();
    assert_eq!(empty_slot_ctx.stats().get_distal_segments(), 0);
    c_cfg.set_max_segments(1);
    let mut aba_state: CortexState = CortexState::default();
    aba_state.set_next_segment_id(2);
    aba_state.set_distal_segments(vec![DendriticSegment::new(
        1,
        2,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(5, 50)],
    )]);
    let mut aba_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, aba_state).unwrap();
    let _: CortexStepOutput = aba_ctx.step(&col_5, None, modulator, false).unwrap();
    let _: CortexStepOutput = aba_ctx.step(&col_0, None, modulator, true).unwrap();
    let aba_saved: CortexState = aba_ctx.to_state();
    assert_eq!(aba_saved.get_distal_segments().len(), 1);
    assert_eq!(aba_saved.get_distal_segments()[0].get_id(), 2);
    assert_eq!(
        aba_saved.get_distal_segments()[0].get_synapses()[0].get_permanence(),
        c_cfg.get_initial_permanence()
    );
    let mut zero_trace_cfg: NeuromodConfig = m_cfg;
    zero_trace_cfg.set_max_traces(0);
    let mut zero_trace_ctx: Cortex =
        Cortex::with_config(sdr_cfg, c_cfg, zero_trace_cfg, 1).unwrap();
    let _: CortexStepOutput = zero_trace_ctx.step(&col_0, None, modulator, true).unwrap();
    let _: CortexStepOutput = zero_trace_ctx.step(&col_5, None, modulator, true).unwrap();
    assert_eq!(zero_trace_ctx.stats().get_active_traces(), 0);
    let mut decay_cfg: NeuromodConfig = m_cfg;
    decay_cfg.set_trace_decay_bps(5_000);
    decay_cfg.set_min_trace_strength_bps(6_000);
    c_cfg.set_max_segments(8);
    let mut decay_ctx: Cortex = Cortex::with_config(sdr_cfg, c_cfg, decay_cfg, 1).unwrap();
    let _: CortexStepOutput = decay_ctx.step(&col_0, None, modulator, true).unwrap();
    let _: CortexStepOutput = decay_ctx.step(&col_5, None, modulator, true).unwrap();
    let _: CortexStepOutput = decay_ctx.step(&col_3, None, modulator, true).unwrap();
    assert_eq!(decay_ctx.stats().get_active_traces(), 1);
    c_cfg.set_max_segments(1);
    let cols_0_1: Sdr = Sdr::from_bits(64, vec![0, 1]).unwrap();
    let mut evict_trace_ctx: Cortex = Cortex::with_config(sdr_cfg, c_cfg, m_cfg, 1).unwrap();
    let _: CortexStepOutput = evict_trace_ctx.step(&col_5, None, modulator, true).unwrap();
    let _: CortexStepOutput = evict_trace_ctx
        .step(&cols_0_1, None, modulator, true)
        .unwrap();
    assert_eq!(evict_trace_ctx.stats().get_active_traces(), 1);
}

#[test]
fn cortex_batch_prune_interleaved_postings_traces_and_non_pow2_punish() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(1);
    c_cfg.set_min_threshold(1);
    c_cfg.set_activation_threshold(1);
    c_cfg.set_max_synapses_per_segment(4);
    c_cfg.set_connected_threshold(100);
    c_cfg.set_prune_threshold(10);
    c_cfg.set_permanence_increment(4);
    c_cfg.set_permanence_decrement(0);
    c_cfg.set_predicted_decrement(0);
    let mut state: CortexState = CortexState::default();
    state.set_next_segment_id(6);
    state.set_distal_segments(vec![
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(10, 20)]),
        DendriticSegment::new(2, 1, SegmentKind::Distal, 0, vec![Synapse::new(10, 200)]),
        DendriticSegment::new(3, 2, SegmentKind::Distal, 0, vec![Synapse::new(10, 20)]),
        DendriticSegment::new(4, 3, SegmentKind::Distal, 0, vec![Synapse::new(10, 200)]),
    ]);
    state.set_apical_segments(vec![DendriticSegment::new(
        5,
        0,
        SegmentKind::Apical,
        0,
        vec![Synapse::new(7, 20)],
    )]);
    let mut cortex: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, state).unwrap();
    let col_10: Sdr = Sdr::from_bits(64, vec![10]).unwrap();
    let cols_0_1_2: Sdr = Sdr::from_bits(64, vec![0, 1, 2]).unwrap();
    let _: CortexStepOutput = cortex.step(&col_10, None, modulator, false).unwrap();
    let _: CortexStepOutput = cortex.step(&cols_0_1_2, None, modulator, true).unwrap();
    assert_eq!(cortex.apply_reward(1), 0);
    assert_eq!(cortex.stats().get_active_traces(), 3);
    let _: CortexStepOutput = cortex.step(&col_10, None, modulator, false).unwrap();
    let report: CortexPruneReport = cortex.homeostatic_prune(50, 15, 150, 15);
    assert_eq!(report.get_segments_pruned(), 3);
    assert_eq!(report.get_synapses_pruned(), 3);
    assert_eq!(report.get_synapses_downscaled(), 3);
    assert_eq!(cortex.stats().get_distal_segments(), 2);
    assert_eq!(cortex.stats().get_apical_segments(), 0);
    assert_eq!(cortex.stats().get_active_traces(), 1);
    let pred_after: CortexStepOutput = cortex.step(&col_10, None, modulator, false).unwrap();
    assert_eq!(pred_after.get_predictive_sdr().get_bits(), &vec![1, 3]);
    let mut non_pow2_cfg: CortexConfig = CortexConfig::default();
    non_pow2_cfg.set_cells_per_column(3);
    non_pow2_cfg.set_min_threshold(1);
    non_pow2_cfg.set_activation_threshold(1);
    non_pow2_cfg.set_max_synapses_per_segment(4);
    non_pow2_cfg.set_max_segments(2);
    non_pow2_cfg.set_connected_threshold(50);
    non_pow2_cfg.set_predicted_decrement(30);
    non_pow2_cfg.set_prune_threshold(10);
    let mut np_state: CortexState = CortexState::default();
    np_state.set_next_segment_id(3);
    np_state.set_distal_segments(vec![
        DendriticSegment::new(1, 3, SegmentKind::Distal, 0, vec![Synapse::new(12, 100)]),
        DendriticSegment::new(2, 6, SegmentKind::Distal, 0, vec![Synapse::new(12, 85)]),
    ]);
    let mut np_ctx: Cortex = Cortex::from_state(sdr_cfg, non_pow2_cfg, m_cfg, np_state).unwrap();
    let col_4: Sdr = Sdr::from_bits(64, vec![4]).unwrap();
    let col_2: Sdr = Sdr::from_bits(64, vec![2]).unwrap();
    let col_5: Sdr = Sdr::from_bits(64, vec![5]).unwrap();
    let col_9: Sdr = Sdr::from_bits(64, vec![9]).unwrap();
    let _: CortexStepOutput = np_ctx.step(&col_4, None, modulator, false).unwrap();
    let _: CortexStepOutput = np_ctx.step(&col_2, None, modulator, true).unwrap();
    let _: CortexStepOutput = np_ctx.step(&col_5, None, modulator, false).unwrap();
    let _: CortexStepOutput = np_ctx.step(&col_9, None, modulator, true).unwrap();
    let np_ids: Vec<u32> = np_ctx
        .to_state()
        .get_distal_segments()
        .iter()
        .map(|seg: &DendriticSegment| seg.get_id())
        .collect();
    assert_eq!(np_ids, vec![2, 3]);
    let mut fanout_cfg: CortexConfig = CortexConfig::default();
    fanout_cfg.set_predicted_decrement(1);
    let mut fanout_ctx: Cortex =
        Cortex::with_config(SdrConfig::default(), fanout_cfg, m_cfg, DEFAULT_SEED).unwrap();
    let mut fanout_cfg_two: CortexConfig = CortexConfig::default();
    fanout_cfg_two.set_predicted_decrement(2);
    let mut default_fanout: Cortex =
        Cortex::with_config(SdrConfig::default(), fanout_cfg_two, m_cfg, DEFAULT_SEED).unwrap();
    let mut rng: SeededRng = SeededRng::new(777);
    let cue: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let mut targets: Vec<Sdr> = Vec::new();
    for _ in 0..10_usize {
        targets.push(Sdr::random_block_code(2_048, 64, &mut rng).unwrap());
    }
    let familiar: NeuromodulatorState = NeuromodulatorState::new(0, 0, 0);
    for _ in 0..6_usize {
        for tgt in &targets {
            fanout_ctx.reset_sequence();
            let _: CortexStepOutput = fanout_ctx.step(&cue, None, familiar, true).unwrap();
            let _: CortexStepOutput = fanout_ctx.step(tgt, None, familiar, true).unwrap();
            default_fanout.reset_sequence();
            let _: CortexStepOutput = default_fanout.step(&cue, None, familiar, true).unwrap();
            let _: CortexStepOutput = default_fanout.step(tgt, None, familiar, true).unwrap();
        }
    }
    fanout_ctx.reset_sequence();
    let pred_one: CortexStepOutput = fanout_ctx.step(&cue, None, familiar, false).unwrap();
    default_fanout.reset_sequence();
    let pred_two: CortexStepOutput = default_fanout.step(&cue, None, familiar, false).unwrap();
    let hits_one: usize = targets
        .iter()
        .filter(|tgt: &&Sdr| tgt.containment_bps(pred_one.get_predictive_sdr()) == BPS_SCALE)
        .count();
    let hits_two: usize = targets
        .iter()
        .filter(|tgt: &&Sdr| tgt.containment_bps(pred_two.get_predictive_sdr()) == BPS_SCALE)
        .count();
    assert_eq!(hits_one, 10);
    assert_eq!(hits_two, 0);
}
