use super::*;

#[test]
fn cortex_state_round_trip_matches_mid_sequence_deterministically() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let c_cfg: CortexConfig = CortexConfig::default();
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let mut cortex: Cortex = Cortex::with_config(sdr_cfg, c_cfg, m_cfg, 77).unwrap();
    let mut rng: SeededRng = SeededRng::from_seed(77);
    let a: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let b: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let c: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    for _ in 0..2_usize {
        cortex.reset_sequence();
        let _: CortexStepOutput = cortex.step(&a, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&b, None, modulator, true).unwrap();
        let _: CortexStepOutput = cortex.step(&c, None, modulator, true).unwrap();
    }
    cortex.reset_sequence();
    let _: CortexStepOutput = cortex.step(&a, None, modulator, true).unwrap();
    let snapshot: CortexState = cortex.to_state();
    let mut restored: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, snapshot.clone()).unwrap();
    assert_eq!(restored.to_state(), snapshot);
    let out_orig: CortexStepOutput = cortex.step(&b, None, modulator, true).unwrap();
    let out_rest: CortexStepOutput = restored.step(&b, None, modulator, true).unwrap();
    assert_eq!(out_orig, out_rest);
    assert_eq!(cortex.to_state(), restored.to_state());
}

#[test]
fn cortex_from_state_rejects_corrupt_and_out_of_range_records() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let c_cfg: CortexConfig = CortexConfig::default();
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let mut wrong_kind: CortexState = CortexState::default();
    wrong_kind.set_next_segment_id(2);
    wrong_kind.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Apical,
        0,
        vec![Synapse::new(1, 100)],
    )]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, wrong_kind),
        Err(EngramError::CorruptData(_))
    ));
    let mut bad_cell: CortexState = CortexState::default();
    bad_cell.set_next_segment_id(2);
    bad_cell.set_distal_segments(vec![DendriticSegment::new(
        1,
        16_384,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(1, 100)],
    )]);
    assert_eq!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, bad_cell),
        Err(EngramError::CellOutOfRange {
            cell: 16_384,
            total: 16_384,
        })
    );
    let mut bad_apical_pre: CortexState = CortexState::default();
    bad_apical_pre.set_next_segment_id(2);
    bad_apical_pre.set_apical_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Apical,
        0,
        vec![Synapse::new(2_048, 100)],
    )]);
    assert_eq!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, bad_apical_pre),
        Err(EngramError::BitOutOfRange {
            bit: 2_048,
            width: 2_048,
        })
    );
    let mut dup_syn: CortexState = CortexState::default();
    dup_syn.set_next_segment_id(2);
    dup_syn.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(5, 100), Synapse::new(5, 110)],
    )]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, dup_syn),
        Err(EngramError::CorruptData(_))
    ));
    let mut dup_id: CortexState = CortexState::default();
    dup_id.set_next_segment_id(3);
    dup_id.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(5, 100)],
    )]);
    dup_id.set_apical_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Apical,
        0,
        vec![Synapse::new(5, 100)],
    )]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, dup_id),
        Err(EngramError::CorruptData(_))
    ));
    let mut bad_next: CortexState = CortexState::default();
    bad_next.set_next_segment_id(1);
    bad_next.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(5, 100)],
    )]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, bad_next),
        Err(EngramError::CorruptData(_))
    ));
    let mut bad_prev: CortexState = CortexState::default();
    bad_prev.set_prev_active_cells(vec![10, 5]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, bad_prev),
        Err(EngramError::CorruptData(_))
    ));
    let mut empty_seg: CortexState = CortexState::default();
    empty_seg.set_next_segment_id(2);
    empty_seg.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        Vec::new(),
    )]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, empty_seg),
        Err(EngramError::CorruptData(_))
    ));
}

#[test]
fn cortex_from_state_enforces_max_segments_per_cell_per_kind() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_max_segments_per_cell(2);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let mut at_cap: CortexState = CortexState::default();
    at_cap.set_next_segment_id(5);
    at_cap.set_distal_segments(vec![
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(1, 100)]),
        DendriticSegment::new(2, 0, SegmentKind::Distal, 0, vec![Synapse::new(2, 100)]),
    ]);
    at_cap.set_apical_segments(vec![
        DendriticSegment::new(3, 0, SegmentKind::Apical, 0, vec![Synapse::new(1, 100)]),
        DendriticSegment::new(4, 0, SegmentKind::Apical, 0, vec![Synapse::new(2, 100)]),
    ]);
    assert!(Cortex::from_state(sdr_cfg, c_cfg, m_cfg, at_cap.clone()).is_ok());
    let mut over_distal: CortexState = at_cap.clone();
    over_distal.set_next_segment_id(6);
    over_distal
        .get_mut_distal_segments()
        .push(DendriticSegment::new(
            5,
            0,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(3, 100)],
        ));
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, over_distal),
        Err(EngramError::CorruptData(_))
    ));
    let mut over_apical: CortexState = at_cap;
    over_apical.set_next_segment_id(6);
    over_apical
        .get_mut_apical_segments()
        .push(DendriticSegment::new(
            5,
            0,
            SegmentKind::Apical,
            0,
            vec![Synapse::new(3, 100)],
        ));
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, over_apical),
        Err(EngramError::CorruptData(_))
    ));
}

#[test]
fn cortex_from_state_rejects_additional_bounds_and_duplicate_distal_ids() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(2);
    c_cfg.set_max_segments(1);
    c_cfg.set_max_synapses_per_segment(2);
    c_cfg.set_min_threshold(1);
    c_cfg.set_activation_threshold(1);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let total_cells: u16 = 128;
    let mut too_many: CortexState = CortexState::default();
    too_many.set_next_segment_id(3);
    too_many.set_distal_segments(vec![
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(1, 100)]),
        DendriticSegment::new(2, 1, SegmentKind::Distal, 0, vec![Synapse::new(2, 100)]),
    ]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, too_many),
        Err(EngramError::CorruptData(_))
    ));
    c_cfg.set_max_segments(8);
    let mut dup_distal: CortexState = CortexState::default();
    dup_distal.set_next_segment_id(3);
    dup_distal.set_distal_segments(vec![
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(1, 100)]),
        DendriticSegment::new(1, 1, SegmentKind::Distal, 0, vec![Synapse::new(2, 100)]),
    ]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, dup_distal),
        Err(EngramError::CorruptData(_))
    ));
    let mut low_bias: CortexState = CortexState::default();
    low_bias.set_next_segment_id(2);
    low_bias.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        -101,
        vec![Synapse::new(1, 100)],
    )]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, low_bias),
        Err(EngramError::CorruptData(_))
    ));
    let mut high_bias: CortexState = CortexState::default();
    high_bias.set_next_segment_id(2);
    high_bias.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        101,
        vec![Synapse::new(1, 100)],
    )]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, high_bias),
        Err(EngramError::CorruptData(_))
    ));
    let mut too_many_syn: CortexState = CortexState::default();
    too_many_syn.set_next_segment_id(2);
    too_many_syn.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![
            Synapse::new(1, 100),
            Synapse::new(2, 100),
            Synapse::new(3, 100),
        ],
    )]);
    assert!(matches!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, too_many_syn),
        Err(EngramError::CorruptData(_))
    ));
    let mut bad_distal_pre: CortexState = CortexState::default();
    bad_distal_pre.set_next_segment_id(2);
    bad_distal_pre.set_distal_segments(vec![DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(total_cells, 100)],
    )]);
    assert_eq!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, bad_distal_pre),
        Err(EngramError::CellOutOfRange {
            cell: total_cells,
            total: total_cells,
        })
    );
    let mut bad_prev_oob: CortexState = CortexState::default();
    bad_prev_oob.set_prev_active_cells(vec![total_cells]);
    assert_eq!(
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, bad_prev_oob),
        Err(EngramError::CellOutOfRange {
            cell: total_cells,
            total: total_cells,
        })
    );
}

#[test]
fn cortex_partial_eq_covers_every_canonical_field_and_slot_layout() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut c_cfg: CortexConfig = CortexConfig::default();
    c_cfg.set_cells_per_column(2);
    c_cfg.set_max_synapses_per_segment(10);
    c_cfg.set_min_threshold(1);
    c_cfg.set_activation_threshold(2);
    c_cfg.set_apical_bonus_cap(1);
    let m_cfg: NeuromodConfig = NeuromodConfig::default();
    let modulator: NeuromodulatorState = NeuromodulatorState::default();
    let base: Cortex = Cortex::with_config(sdr_cfg, c_cfg, m_cfg, 1).unwrap();
    assert_eq!(base, base.clone());
    let diff_sdr: Cortex =
        Cortex::with_config(SdrConfig::new(128, 16, 8), c_cfg, m_cfg, 1).unwrap();
    assert_ne!(base, diff_sdr);
    let mut other_c_cfg: CortexConfig = c_cfg;
    other_c_cfg.set_max_segments(100);
    let diff_cfg: Cortex = Cortex::with_config(sdr_cfg, other_c_cfg, m_cfg, 1).unwrap();
    assert_ne!(base, diff_cfg);
    let mut other_m_cfg: NeuromodConfig = m_cfg;
    other_m_cfg.set_max_traces(10);
    let diff_mod: Cortex = Cortex::with_config(sdr_cfg, c_cfg, other_m_cfg, 1).unwrap();
    assert_ne!(base, diff_mod);
    let diff_rng: Cortex = Cortex::with_config(sdr_cfg, c_cfg, m_cfg, 2).unwrap();
    assert_ne!(base, diff_rng);
    let mut s_next: CortexState = base.to_state();
    s_next.set_next_segment_id(2);
    assert_ne!(
        base,
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_next).unwrap()
    );
    let mut s_step: CortexState = base.to_state();
    s_step.set_step_count(1);
    assert_ne!(
        base,
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_step).unwrap()
    );
    let mut s_act: CortexState = base.to_state();
    s_act.set_prev_active_cells(vec![0]);
    assert_ne!(
        base,
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_act).unwrap()
    );
    let mut s_win: CortexState = base.to_state();
    s_win.set_prev_winner_cells(vec![0]);
    assert_ne!(
        base,
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_win).unwrap()
    );
    let mut s_pred: CortexState = base.to_state();
    s_pred.set_prev_predictive_cells(vec![0]);
    assert_ne!(
        base,
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_pred).unwrap()
    );
    let col_0: Sdr = Sdr::from_bits(64, vec![0]).unwrap();
    let col_1: Sdr = Sdr::from_bits(64, vec![1]).unwrap();
    let mut with_trace: Cortex = Cortex::with_config(sdr_cfg, c_cfg, m_cfg, 1).unwrap();
    let _: CortexStepOutput = with_trace.step(&col_0, None, modulator, true).unwrap();
    let _: CortexStepOutput = with_trace.step(&col_1, None, modulator, true).unwrap();
    let mut no_trace: Cortex = with_trace.clone();
    no_trace.clear_traces();
    assert_ne!(with_trace, no_trace);
    let seg_a: DendriticSegment =
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(8, 200)]);
    let seg_b: DendriticSegment =
        DendriticSegment::new(2, 0, SegmentKind::Distal, 0, vec![Synapse::new(8, 200)]);
    let seg_a_diff: DendriticSegment =
        DendriticSegment::new(1, 0, SegmentKind::Distal, 0, vec![Synapse::new(8, 150)]);
    let mut s_empty: CortexState = CortexState::default();
    s_empty.set_next_segment_id(3);
    let mut s_one_a: CortexState = s_empty.clone();
    s_one_a.set_distal_segments(vec![seg_a.clone()]);
    let mut s_one_b: CortexState = s_empty.clone();
    s_one_b.set_distal_segments(vec![seg_b]);
    let mut s_one_a_diff: CortexState = s_empty.clone();
    s_one_a_diff.set_distal_segments(vec![seg_a_diff]);
    let c_empty: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_empty).unwrap();
    let c_one_a: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_one_a).unwrap();
    let c_one_b: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_one_b).unwrap();
    let c_one_a_diff: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_one_a_diff).unwrap();
    assert_ne!(c_empty, c_one_a);
    assert_ne!(c_one_a, c_one_b);
    assert_ne!(c_one_a, c_one_a_diff);
    let mut s_hole: CortexState = CortexState::default();
    s_hole.set_next_segment_id(3);
    s_hole.set_distal_segments(vec![
        DendriticSegment::new(1, 1, SegmentKind::Distal, 0, vec![Synapse::new(2, 10)]),
        DendriticSegment::new(2, 0, SegmentKind::Distal, 0, vec![Synapse::new(8, 200)]),
    ]);
    let mut holed: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_hole).unwrap();
    let _: CortexPruneReport = holed.homeostatic_prune(20, 0, 200, 12);
    let packed: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, holed.to_state()).unwrap();
    assert_eq!(holed, packed);
    let col_4: Sdr = Sdr::from_bits(64, vec![4]).unwrap();
    let ctx: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap();
    let ap_seg: DendriticSegment = DendriticSegment::new(
        2,
        0,
        SegmentKind::Apical,
        0,
        vec![
            Synapse::new(0, 200),
            Synapse::new(1, 200),
            Synapse::new(2, 200),
            Synapse::new(3, 200),
        ],
    );
    let seg_3: DendriticSegment = DendriticSegment::new(
        3,
        0,
        SegmentKind::Distal,
        15,
        vec![Synapse::new(8, 150), Synapse::new(9, 150)],
    );
    let mut s_act_a: CortexState = CortexState::default();
    s_act_a.set_next_segment_id(4);
    s_act_a.set_distal_segments(vec![seg_a.clone(), seg_3]);
    s_act_a.set_apical_segments(vec![ap_seg.clone()]);
    let mut act_a: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_act_a).unwrap();
    let _: CortexStepOutput = act_a.step(&col_4, None, modulator, false).unwrap();
    let _: CortexPruneReport = act_a.homeostatic_prune(255, 0, 255, 160);
    let mut s_act_b: CortexState = CortexState::default();
    s_act_b.set_next_segment_id(4);
    s_act_b.set_distal_segments(vec![seg_a]);
    s_act_b.set_apical_segments(vec![ap_seg]);
    let mut act_b: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_act_b).unwrap();
    let _: CortexStepOutput = act_b.step(&col_4, Some(&ctx), modulator, false).unwrap();
    assert_eq!(act_b, act_b.clone());
    let act_b_reloaded: Cortex =
        Cortex::from_state(sdr_cfg, c_cfg, m_cfg, act_b.to_state()).unwrap();
    assert_ne!(act_b, act_b_reloaded);
    assert_eq!(act_a.to_state(), act_b.to_state());
    assert_eq!(
        act_a.get_last_predicted_columns(),
        act_b.get_last_predicted_columns()
    );
    assert_ne!(act_a, act_b);
    let m_seg: DendriticSegment = DendriticSegment::new(
        1,
        0,
        SegmentKind::Distal,
        0,
        vec![Synapse::new(8, 100), Synapse::new(9, 100)],
    );
    let ctx_8: DendriticSegment =
        DendriticSegment::new(2, 8, SegmentKind::Distal, 0, vec![Synapse::new(0, 50)]);
    let ctx_9: DendriticSegment =
        DendriticSegment::new(3, 9, SegmentKind::Distal, 0, vec![Synapse::new(0, 50)]);
    let mut s_match_a: CortexState = CortexState::default();
    s_match_a.set_next_segment_id(4);
    s_match_a.set_distal_segments(vec![m_seg.clone()]);
    let mut match_a: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_match_a).unwrap();
    let _: CortexStepOutput = match_a.step(&col_4, None, modulator, false).unwrap();
    let mut s_match_b: CortexState = CortexState::default();
    s_match_b.set_next_segment_id(4);
    s_match_b.set_distal_segments(vec![m_seg, ctx_8, ctx_9]);
    let mut match_b: Cortex = Cortex::from_state(sdr_cfg, c_cfg, m_cfg, s_match_b).unwrap();
    let _: CortexStepOutput = match_b.step(&col_4, None, modulator, false).unwrap();
    let _: CortexPruneReport = match_b.homeostatic_prune(255, 0, 255, 80);
    assert_eq!(match_a.to_state(), match_b.to_state());
    assert_ne!(match_a, match_b);
}
