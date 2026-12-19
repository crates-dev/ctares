use super::*;

fn mean_score_for_sdr(columns: &[PredictedColumn], target: &Sdr) -> u32 {
    let mut total: u32 = 0;
    let mut hits: u32 = 0;
    for &bit in target.get_bits() {
        if let Ok(idx) =
            columns.binary_search_by_key(&bit, |col: &PredictedColumn| col.get_column())
        {
            total += u32::from(columns[idx].get_score_bps());
            hits += 1;
        }
    }
    total.checked_div(hits).unwrap_or(0)
}

#[test]
fn cortex_disambiguates_third_order_sequences_with_sparse_firing() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let mut cortex: Cortex = Cortex::with_config(
        sdr_cfg,
        CortexConfig::default(),
        NeuromodConfig::default(),
        DEFAULT_SEED,
    )
    .unwrap();
    let mut rng: SeededRng = SeededRng::new(7);
    let a: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let b: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let c: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let d: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let x: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let y: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let mut pass_one_burst_cells: usize = 0;
    for pass in 0..3_usize {
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&a, None, modulator, true).unwrap();
        let out_b: CortexStepOutput = cortex.step(&b, None, modulator, true).unwrap();
        if pass == 0 {
            pass_one_burst_cells = out_b.get_active_cells().len();
        }
        let _: CortexStepOutput = cortex.step(&c, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&d, None, modulator, true).unwrap();
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&x, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&b, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&c, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&y, None, modulator, true).unwrap();
    }
    assert_eq!(pass_one_burst_cells, 256);
    cortex.reset_sequence();
    let _: CortexStepOutput = cortex.step(&a, None, modulator, false).unwrap();
    let eval_b: CortexStepOutput = cortex.step(&b, None, modulator, false).unwrap();
    assert_eq!(eval_b.get_surprise_bps(), 0);
    assert!(eval_b.get_active_cells().len() <= 64);
    let eval_c: CortexStepOutput = cortex.step(&c, None, modulator, false).unwrap();
    assert_eq!(eval_c.get_surprise_bps(), 0);
    assert!(eval_c.get_active_cells().len() <= 64);
    assert_eq!(d.containment_bps(eval_c.get_predictive_sdr()), BPS_SCALE);
    assert!(y.containment_bps(eval_c.get_predictive_sdr()) < 2_000);
    cortex.reset_sequence();
    let _: CortexStepOutput = cortex.step(&x, None, modulator, false).unwrap();
    let _: CortexStepOutput = cortex.step(&b, None, modulator, false).unwrap();
    let eval_c_x: CortexStepOutput = cortex.step(&c, None, modulator, false).unwrap();
    assert_eq!(y.containment_bps(eval_c_x.get_predictive_sdr()), BPS_SCALE);
    assert!(d.containment_bps(eval_c_x.get_predictive_sdr()) < 2_000);
    let mut prev_col: Option<u16> = None;
    for col in eval_c_x.get_predicted_columns() {
        if let Some(prev) = prev_col {
            assert!(col.get_column() > prev);
        }
        prev_col = Some(col.get_column());
    }
    let col_ids: Vec<u16> = eval_c_x
        .get_predicted_columns()
        .iter()
        .map(|col: &PredictedColumn| col.get_column())
        .collect();
    assert_eq!(&col_ids, eval_c_x.get_predictive_sdr().get_bits());
}

#[test]
fn cortex_supports_branching_and_apical_context_biasing() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let mut cortex: Cortex = Cortex::with_config(
        sdr_cfg,
        CortexConfig::default(),
        NeuromodConfig::default(),
        DEFAULT_SEED,
    )
    .unwrap();
    let mut rng: SeededRng = SeededRng::new(42);
    let cue: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let opt_b: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let opt_c: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let ctx_1: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let ctx_2: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    for _ in 0..4_usize {
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&cue, Some(&ctx_1), modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&opt_b, Some(&ctx_1), modulator, true).unwrap();
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&cue, Some(&ctx_2), modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&opt_c, Some(&ctx_2), modulator, true).unwrap();
    }
    cortex.reset_sequence();
    let neutral: CortexStepOutput = cortex.step(&cue, None, modulator, false).unwrap();
    assert_eq!(
        opt_b.containment_bps(neutral.get_predictive_sdr()),
        BPS_SCALE
    );
    assert_eq!(
        opt_c.containment_bps(neutral.get_predictive_sdr()),
        BPS_SCALE
    );
    cortex.reset_sequence();
    let biased_1: CortexStepOutput = cortex.step(&cue, Some(&ctx_1), modulator, false).unwrap();
    let b_score_1: u32 = mean_score_for_sdr(biased_1.get_predicted_columns(), &opt_b);
    let c_score_1: u32 = mean_score_for_sdr(biased_1.get_predicted_columns(), &opt_c);
    assert!(b_score_1 > c_score_1);
    cortex.reset_sequence();
    let biased_2: CortexStepOutput = cortex.step(&cue, Some(&ctx_2), modulator, false).unwrap();
    let b_score_2: u32 = mean_score_for_sdr(biased_2.get_predicted_columns(), &opt_b);
    let c_score_2: u32 = mean_score_for_sdr(biased_2.get_predicted_columns(), &opt_c);
    assert!(c_score_2 > b_score_2);
    assert!(cortex.stats().get_apical_segments() > 0);
}

#[test]
fn cortex_locks_onto_continuous_periodic_stream_and_flags_anomalies() {
    let mut cortex: Cortex = Cortex::with_config(
        SdrConfig::default(),
        CortexConfig::default(),
        NeuromodConfig::default(),
        DEFAULT_SEED,
    )
    .unwrap();
    let mut rng: SeededRng = SeededRng::new(314);
    let mut cycle: Vec<Sdr> = Vec::new();
    for _ in 0..8_usize {
        cycle.push(Sdr::random_block_code(2_048, 64, &mut rng).unwrap());
    }
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    for step in 0..32_usize {
        let _: CortexStepOutput = cortex
            .step(&cycle[step % 8], None, modulator, true)
            .unwrap();
    }
    for step in 0..8_usize {
        let out: CortexStepOutput = cortex
            .step(&cycle[step % 8], None, modulator, true)
            .unwrap();
        assert_eq!(out.get_surprise_bps(), 0);
        assert!(out.get_active_cells().len() <= 32);
    }
    let anomaly: CortexStepOutput = cortex.step(&cycle[5], None, modulator, true).unwrap();
    assert!(anomaly.get_surprise_bps() >= 8_000);
    let recovered: CortexStepOutput = cortex.step(&cycle[6], None, modulator, true).unwrap();
    assert_eq!(recovered.get_surprise_bps(), 0);
}

#[test]
fn cortex_disambiguates_six_overlapping_sequences_with_shared_middle() {
    let mut cortex: Cortex = Cortex::with_config(
        SdrConfig::default(),
        CortexConfig::default(),
        NeuromodConfig::default(),
        DEFAULT_SEED,
    )
    .unwrap();
    let mut rng: SeededRng = SeededRng::new(2026);
    let m1: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let m2: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let mut starts: Vec<Sdr> = Vec::new();
    let mut ends: Vec<Sdr> = Vec::new();
    for _ in 0..6_usize {
        starts.push(Sdr::random_block_code(2_048, 64, &mut rng).unwrap());
        ends.push(Sdr::random_block_code(2_048, 64, &mut rng).unwrap());
    }
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    for _ in 0..3_usize {
        for idx in 0..6_usize {
            cortex.reset_sequence();
            let _: CortexStepOutput = cortex.step(&starts[idx], None, modulator, true).unwrap();
            let _: CortexStepOutput = cortex.step(&m1, None, modulator, true).unwrap();
            let _: CortexStepOutput = cortex.step(&m2, None, modulator, true).unwrap();
            let _: CortexStepOutput = cortex.step(&ends[idx], None, modulator, true).unwrap();
        }
    }
    for idx in 0..6_usize {
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&starts[idx], None, modulator, false).unwrap();
        let out_m1: CortexStepOutput = cortex.step(&m1, None, modulator, false).unwrap();
        assert!(out_m1.get_surprise_bps() <= 1_000);
        let out_m2: CortexStepOutput = cortex.step(&m2, None, modulator, false).unwrap();
        assert!(out_m2.get_surprise_bps() <= 1_000);
        assert_eq!(
            ends[idx].containment_bps(out_m2.get_predictive_sdr()),
            BPS_SCALE
        );
        for (other, end_sdr) in ends.iter().enumerate() {
            if other != idx {
                assert!(end_sdr.containment_bps(out_m2.get_predictive_sdr()) < 2_000);
            }
        }
    }
}

#[test]
fn cortex_selects_best_matching_distal_and_apical_segments_and_refresh_edges() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(3);
    c_cfg.set_min_threshold(1);
    c_cfg.set_activation_threshold(5);
    c_cfg.set_max_synapses_per_segment(5);
    c_cfg.set_permanence_increment(20);
    c_cfg.set_permanence_decrement(0);
    c_cfg.set_predicted_decrement(0);
    let mut distal_state: CortexState = CortexState::default();
    distal_state.set_next_segment_id(4);
    distal_state.set_distal_segments(vec![
        DendriticSegment::new(
            1,
            0,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(9, 100), Synapse::new(12, 100)],
        ),
        DendriticSegment::new(2, 1, SegmentKind::Distal, 0, vec![Synapse::new(9, 100)]),
        DendriticSegment::new(
            3,
            2,
            SegmentKind::Distal,
            0,
            vec![
                Synapse::new(9, 100),
                Synapse::new(12, 100),
                Synapse::new(15, 100),
            ],
        ),
    ]);
    let mut distal_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, distal_state).unwrap();
    let cols_3_4_5: Sdr = Sdr::from_bits(64, vec![3, 4, 5]).unwrap();
    let col_0: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let _: CortexStepOutput = distal_ctx
        .step(&cols_3_4_5, Some(&col_0), modulator, false)
        .unwrap();
    let out: CortexStepOutput = distal_ctx.step(&col_0, None, modulator, false).unwrap();
    assert_eq!(out.get_winner_cells(), &vec![2]);
    let empty: Sdr = Sdr::empty(64);
    let cleared: CortexStepOutput = distal_ctx.step(&empty, None, modulator, false).unwrap();
    assert!(cleared.get_predicted_columns().is_empty());
    c_cfg.set_cells_per_column(1);
    let mut ap_state: CortexState = CortexState::default();
    ap_state.set_next_segment_id(4);
    ap_state.set_apical_segments(vec![
        DendriticSegment::new(
            1,
            0,
            SegmentKind::Apical,
            0,
            vec![Synapse::new(0, 100), Synapse::new(1, 100)],
        ),
        DendriticSegment::new(2, 0, SegmentKind::Apical, 0, vec![Synapse::new(0, 100)]),
        DendriticSegment::new(
            3,
            0,
            SegmentKind::Apical,
            0,
            vec![
                Synapse::new(0, 100),
                Synapse::new(1, 100),
                Synapse::new(2, 100),
            ],
        ),
    ]);
    let mut ap_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, ap_state).unwrap();
    let ap_0_1_2: Sdr = Sdr::from_bits(64, vec![0, 1, 2]).unwrap();
    let _: CortexStepOutput = ap_ctx
        .step(&col_0, Some(&ap_0_1_2), modulator, true)
        .unwrap();
    let ap_saved: CortexState = ap_ctx.to_state();
    assert_eq!(
        ap_saved.get_apical_segments()[0].get_synapses()[0].get_permanence(),
        100
    );
    assert_eq!(
        ap_saved.get_apical_segments()[1].get_synapses()[0].get_permanence(),
        100
    );
    assert!(ap_saved.get_apical_segments()[2].get_synapses()[0].get_permanence() > 100);
    let mut winner_only: CortexState = CortexState::default();
    winner_only.set_next_segment_id(2);
    winner_only.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(1, 200)],
    )]);
    winner_only.set_prev_winner_cells(vec![1]);
    let winner_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, winner_only).unwrap();
    assert!(winner_ctx.get_last_predicted_columns().is_empty());
    let mut active_only: CortexState = CortexState::default();
    active_only.set_next_segment_id(2);
    active_only.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(1, 200)],
    )]);
    active_only.set_prev_active_cells(vec![1]);
    let active_ctx: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, active_only).unwrap();
    assert!(active_ctx.get_last_predicted_columns().is_empty());
}

#[test]
fn cortex_apical_scratch_reuse_and_connected_guard_paths() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(1);
    c_cfg.set_min_threshold(1);
    c_cfg.set_activation_threshold(4);
    c_cfg.set_max_synapses_per_segment(10);
    c_cfg.set_connected_threshold(100);
    c_cfg.set_apical_bonus_cap(2);
    let mut state: CortexState = CortexState::default();
    state.set_next_segment_id(7);
    state.set_distal_segments(vec![
        DendriticSegment::new(
            1,
            0,
            SegmentKind::Distal,
            0,
            vec![
                Synapse::new(10, 200),
                Synapse::new(11, 200),
                Synapse::new(12, 200),
            ],
        ),
        DendriticSegment::new(
            2,
            1,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(10, 200), Synapse::new(11, 200)],
        ),
        DendriticSegment::new(3, 2, SegmentKind::Distal, 0, vec![Synapse::new(10, 200)]),
    ]);
    state.set_apical_segments(vec![
        DendriticSegment::new(
            4,
            0,
            SegmentKind::Apical,
            0,
            vec![
                Synapse::new(20, 200),
                Synapse::new(21, 200),
                Synapse::new(22, 200),
                Synapse::new(23, 200),
            ],
        ),
        DendriticSegment::new(
            5,
            0,
            SegmentKind::Apical,
            0,
            vec![
                Synapse::new(20, 200),
                Synapse::new(21, 200),
                Synapse::new(22, 200),
                Synapse::new(23, 200),
                Synapse::new(24, 200),
                Synapse::new(25, 200),
                Synapse::new(26, 200),
                Synapse::new(27, 200),
            ],
        ),
        DendriticSegment::new(
            6,
            0,
            SegmentKind::Apical,
            0,
            vec![Synapse::new(20, 200), Synapse::new(21, 50)],
        ),
    ]);
    let mut cortex: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, state).unwrap();
    let cue: Sdr = Sdr::from_bits(64, vec![10, 11, 12]).unwrap();
    let empty_ap: Sdr = Sdr::empty(64);
    let strong_ap: Sdr = Sdr::from_bits(64, vec![20, 21, 22, 23, 24, 25, 26, 27]).unwrap();
    let weak_ap: Sdr = Sdr::from_bits(64, vec![20, 21, 22, 23]).unwrap();
    let out_empty: CortexStepOutput = cortex
        .step(&cue, Some(&empty_ap), modulator, false)
        .unwrap();
    assert!(out_empty.get_predictive_sdr().is_empty());
    let out_strong: CortexStepOutput = cortex
        .step(&cue, Some(&strong_ap), modulator, false)
        .unwrap();
    assert_eq!(out_strong.get_predictive_sdr().get_bits(), &vec![0]);
    let out_weak: CortexStepOutput = cortex.step(&cue, Some(&weak_ap), modulator, false).unwrap();
    assert_eq!(out_weak.get_predictive_sdr().get_bits(), &vec![0]);
    assert!(
        out_strong.get_predicted_columns()[0].get_score_bps()
            > out_weak.get_predicted_columns()[0].get_score_bps()
    );
    let out_none: CortexStepOutput = cortex.step(&cue, None, modulator, false).unwrap();
    assert!(out_none.get_predictive_sdr().is_empty());
    cortex.reset_sequence();
    let out_again: CortexStepOutput = cortex.step(&cue, Some(&weak_ap), modulator, false).unwrap();
    assert_eq!(out_again.get_predictive_sdr().get_bits(), &vec![0]);
}

#[test]
fn cortex_step_batch_and_predict_batch_parity() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut c_cfg: CortexConfig = CortexConfig::default();
    let _: &mut CortexConfig = c_cfg
        .set_cells_per_column(2)
        .set_activation_threshold(5)
        .set_min_threshold(2)
        .set_apical_bonus_cap(2);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let empty_cortex: Cortex = Cortex::with_config(sdr_cfg, c_cfg, m_cfg, 11).unwrap();
    let pol_1t: DispatchPolicy = DispatchPolicy::cpu_only();
    let (empty_preds, empty_be): (Vec<Sdr>, ComputeBackend) =
        empty_cortex.predict_batch(&[], None, &pol_1t);
    assert!(empty_preds.is_empty());
    assert_eq!(empty_be, ComputeBackend::CpuSingle);
    let (no_distal, _): (Vec<Sdr>, ComputeBackend) =
        empty_cortex.predict_batch(&[&[0_u16, 1]], None, &pol_1t);
    assert!(no_distal[0].is_empty());
    let mut state: CortexState = CortexState::default();
    state.set_next_segment_id(10);
    state.set_distal_segments(vec![
        DendriticSegment::new(
            1,
            0,
            SegmentKind::Distal,
            0,
            vec![
                Synapse::new(20, 200),
                Synapse::new(21, 200),
                Synapse::new(22, 200),
                Synapse::new(23, 200),
                Synapse::new(24, 50),
            ],
        ),
        DendriticSegment::new(
            2,
            2,
            SegmentKind::Distal,
            0,
            vec![
                Synapse::new(20, 200),
                Synapse::new(21, 200),
                Synapse::new(22, 200),
                Synapse::new(23, 200),
            ],
        ),
        DendriticSegment::new(
            3,
            4,
            SegmentKind::Distal,
            0,
            vec![
                Synapse::new(20, 200),
                Synapse::new(21, 200),
                Synapse::new(22, 200),
                Synapse::new(23, 200),
                Synapse::new(25, 200),
            ],
        ),
    ]);
    let mut distal_only_state: CortexState = state.clone();
    distal_only_state.set_apical_segments(Vec::new());
    let distal_only: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, distal_only_state).unwrap();
    state.set_apical_segments(vec![
        DendriticSegment::new(
            4,
            0,
            SegmentKind::Apical,
            0,
            vec![
                Synapse::new(30, 200),
                Synapse::new(31, 200),
                Synapse::new(32, 200),
                Synapse::new(33, 200),
                Synapse::new(35, 200),
                Synapse::new(36, 200),
            ],
        ),
        DendriticSegment::new(
            5,
            0,
            SegmentKind::Apical,
            0,
            vec![
                Synapse::new(30, 200),
                Synapse::new(31, 200),
                Synapse::new(32, 200),
                Synapse::new(33, 200),
                Synapse::new(34, 50),
            ],
        ),
    ]);
    let mut cortex: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, state).unwrap();
    let s1: Sdr = Sdr::from_bits(64, vec![10, 11]).unwrap();
    let s2: Sdr = Sdr::from_bits(64, vec![12, 13]).unwrap();
    let wrong: Sdr = Sdr::from_bits(32, vec![0]).unwrap();
    let batch_ok: Vec<CortexStepOutput> = cortex
        .step_batch(&[&s1, &s2], None, modulator, false)
        .unwrap();
    assert_eq!(batch_ok.len(), 2);
    assert!(
        cortex
            .step_batch(&[&s1, &wrong], None, modulator, false)
            .is_err()
    );
    let strong_ap: Sdr = Sdr::from_bits(64, vec![30, 31, 32, 33, 34, 35, 36]).unwrap();
    let miss_ap: Sdr = Sdr::from_bits(64, vec![40, 41]).unwrap();
    let cells_hit: [u16; 6] = [20, 21, 22, 23, 24, 999];
    let cells_direct: [u16; 5] = [20, 21, 22, 23, 25];
    let cells_sub: [u16; 2] = [20, 21];
    let batch_cells: [&[u16]; 3] = [&cells_hit, &cells_sub, &cells_hit];
    let (p_no_ap_idx, _): (Vec<Sdr>, ComputeBackend) =
        distal_only.predict_batch(&[&cells_direct], Some(&strong_ap), &pol_1t);
    assert_eq!(p_no_ap_idx[0].get_bits(), &vec![2]);
    let (p_none, _): (Vec<Sdr>, ComputeBackend) =
        cortex.predict_batch(&[&cells_hit, &cells_direct], None, &pol_1t);
    assert!(p_none[0].is_empty());
    assert_eq!(p_none[1].get_bits(), &vec![2]);
    let (p_wrong_ap, _): (Vec<Sdr>, ComputeBackend) =
        cortex.predict_batch(&batch_cells, Some(&wrong), &pol_1t);
    assert!(p_wrong_ap[0].is_empty());
    let (p_miss_ap, _): (Vec<Sdr>, ComputeBackend) =
        cortex.predict_batch(&batch_cells, Some(&miss_ap), &pol_1t);
    assert!(p_miss_ap[0].is_empty());
    let (p_ap_1t, be_1t): (Vec<Sdr>, ComputeBackend) =
        cortex.predict_batch(&batch_cells, Some(&strong_ap), &pol_1t);
    assert_eq!(be_1t, ComputeBackend::CpuSingle);
    assert_eq!(p_ap_1t[0].get_bits(), &vec![0]);
    assert!(p_ap_1t[1].is_empty());
    let mut pol_mt: DispatchPolicy = DispatchPolicy::cpu_only();
    let _: &mut DispatchPolicy = pol_mt.set_cortex_cpu_mt_batch_work(1);
    let (p_ap_mt, _): (Vec<Sdr>, ComputeBackend) =
        cortex.predict_batch(&batch_cells, Some(&strong_ap), &pol_mt);
    assert_eq!(p_ap_mt, p_ap_1t);
}
