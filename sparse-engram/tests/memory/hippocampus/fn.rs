use super::*;

#[test]
fn hippocampus_rejects_invalid_configs() {
    let valid_sdr: SdrConfig = SdrConfig::new(64, 8, 8);
    let valid_cfg: HippocampusConfig = HippocampusConfig::default();
    assert!(Hippocampus::with_config(valid_sdr, valid_cfg).is_ok());
    assert!(matches!(
        Hippocampus::with_config(SdrConfig::new(0, 8, 8), valid_cfg),
        Err(EngramError::InvalidConfig(_))
    ));
    assert!(matches!(
        Hippocampus::with_config(SdrConfig::new(64, 8, 0), valid_cfg),
        Err(EngramError::InvalidConfig(_))
    ));
    assert!(matches!(
        Hippocampus::with_config(SdrConfig::new(64, 7, 8), valid_cfg),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_max: HippocampusConfig = valid_cfg;
    bad_max.set_max_episodes(0);
    assert!(matches!(
        Hippocampus::with_config(valid_sdr, bad_max),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_weights: HippocampusConfig = valid_cfg;
    bad_weights.set_cue_weight_bps(6_000);
    bad_weights.set_context_weight_bps(3_000);
    assert!(matches!(
        Hippocampus::with_config(valid_sdr, bad_weights),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_bps: HippocampusConfig = valid_cfg;
    bad_bps.set_min_recall_bps(10_001);
    assert!(matches!(
        Hippocampus::with_config(valid_sdr, bad_bps),
        Err(EngramError::InvalidConfig(_))
    ));
}

#[test]
fn hippocampus_one_shot_recall_exact_masked_and_corrupted() {
    let sdr_cfg: SdrConfig = SdrConfig::default();
    let cfg: HippocampusConfig = HippocampusConfig::default();
    let mut hippo: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let mut rng: SeededRng = SeededRng::new(42);
    let mut patterns: Vec<Sdr> = Vec::new();
    let mut ids: Vec<u32> = Vec::new();
    for idx in 0..100_u32 {
        let pat: Sdr =
            Sdr::random_block_code(sdr_cfg.get_width(), sdr_cfg.get_block_size(), &mut rng)
                .unwrap();
        let draft: EpisodeDraft = EpisodeDraft::new(
            u64::from(idx),
            pat.clone(),
            None,
            EpisodePayload::Labelled {
                label: Some(idx),
                class_id: idx,
            },
            None,
            6_000,
        );
        let outcome: RecordOutcome = hippo.record(draft).unwrap();
        assert!(!outcome.get_reconsolidated());
        assert!(!outcome.get_evicted());
        patterns.push(pat);
        ids.push(outcome.get_episode_id());
    }
    let mut exact_ok: u32 = 0;
    let mut masked_ok: u32 = 0;
    let mut corrupt_ok: u32 = 0;
    for idx in 0..100_usize {
        let pat: &Sdr = &patterns[idx];
        let expected_id: u32 = ids[idx];
        let exact: Vec<EpisodeMatch> = hippo.recall(pat, None, 1, cfg.get_min_recall_bps());
        if exact.first().map(|m: &EpisodeMatch| m.get_episode_id()) == Some(expected_id) {
            exact_ok += 1;
        }
        let masked: Sdr = pat.subsample(19, &mut rng);
        let m_hits: Vec<EpisodeMatch> = hippo.recall(&masked, None, 1, cfg.get_min_recall_bps());
        if m_hits.first().map(|m: &EpisodeMatch| m.get_episode_id()) == Some(expected_id) {
            masked_ok += 1;
        }
        let corrupt: Sdr = pat.corrupt_blocks(10, sdr_cfg.get_block_size(), &mut rng);
        let c_hits: Vec<EpisodeMatch> = hippo.recall(&corrupt, None, 1, cfg.get_min_recall_bps());
        if c_hits.first().map(|m: &EpisodeMatch| m.get_episode_id()) == Some(expected_id) {
            corrupt_ok += 1;
        }
    }
    assert!(exact_ok >= 99);
    assert!(masked_ok >= 95);
    assert!(corrupt_ok >= 95);
}

#[test]
fn hippocampus_reconsolidation_context_blend_and_overlap_guard() {
    let sdr_cfg: SdrConfig = SdrConfig::new(512, 16, 32);
    let mut hippo: Hippocampus =
        Hippocampus::with_config(sdr_cfg, HippocampusConfig::default()).unwrap();
    let mut rng: SeededRng = SeededRng::new(7);
    let pat: Sdr = Sdr::random_block_code(512, 32, &mut rng).unwrap();
    let ctx_a: Sdr = Sdr::random_block_code(512, 32, &mut rng).unwrap();
    let ctx_b: Sdr = Sdr::random_block_code(512, 32, &mut rng).unwrap();
    let first: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            1,
            pat.clone(),
            Some(ctx_a.clone()),
            EpisodePayload::Symbol(10),
            None,
            4_000,
        ))
        .unwrap();
    assert_eq!(first.get_novelty_bps(), BPS_SCALE);
    assert!(!first.get_reconsolidated());
    let ctx_a_close: Sdr = ctx_a.corrupt_blocks(2, 32, &mut rng);
    let recon: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            5,
            pat.clone(),
            Some(ctx_a_close),
            EpisodePayload::Symbol(10),
            None,
            7_500,
        ))
        .unwrap();
    assert!(recon.get_reconsolidated());
    assert_eq!(recon.get_episode_id(), first.get_episode_id());
    let stored: &Episode = hippo.get(first.get_episode_id()).unwrap();
    assert_eq!(stored.get_timestamp(), 5);
    assert_eq!(stored.get_salience_bps(), 7_500);
    let diff_payload: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            6,
            pat.clone(),
            Some(ctx_a.clone()),
            EpisodePayload::Symbol(11),
            None,
            5_000,
        ))
        .unwrap();
    assert!(!diff_payload.get_reconsolidated());
    let diff_ctx: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            7,
            pat.clone(),
            Some(ctx_b.clone()),
            EpisodePayload::Symbol(10),
            None,
            5_000,
        ))
        .unwrap();
    assert!(!diff_ctx.get_reconsolidated());
    let hits_b: Vec<EpisodeMatch> = hippo.recall(&pat, Some(&ctx_b), 3, 0);
    assert_eq!(hits_b[0].get_episode_id(), diff_ctx.get_episode_id());
    assert_eq!(hits_b[0].get_score_bps(), BPS_SCALE);
    let mut sparse_bits: Vec<u16> = vec![pat.get_bits()[0], pat.get_bits()[1]];
    let mut filler: u16 = 0;
    while sparse_bits.len() < 4 {
        if !pat.contains(filler) {
            sparse_bits.push(filler);
        }
        filler += 1;
    }
    let low_overlap: Sdr = Sdr::from_unsorted(512, sparse_bits).unwrap();
    assert!(hippo.recall(&low_overlap, None, 5, 0).is_empty());
    assert!(hippo.recall(&Sdr::empty(512), None, 5, 0).is_empty());
    assert!(hippo.recall(&pat, None, 0, 0).is_empty());
    assert!(hippo.recall(&Sdr::empty(64), None, 5, 0).is_empty());
    assert!(matches!(
        hippo.record(EpisodeDraft::new(
            8,
            Sdr::empty(64),
            None,
            EpisodePayload::Raw,
            None,
            1_000
        )),
        Err(EngramError::DimensionMismatch {
            expected: 512,
            actual: 64
        })
    ));
}

#[test]
fn hippocampus_chains_eviction_replay_pruning_and_state_roundtrip() {
    let sdr_cfg: SdrConfig = SdrConfig::new(256, 16, 16);
    let mut cfg: HippocampusConfig = HippocampusConfig::default();
    cfg.set_max_episodes(4);
    let mut hippo: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let mut rng: SeededRng = SeededRng::new(99);
    let p0: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p1: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p2: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p3: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p4: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    assert!(matches!(
        hippo.record(EpisodeDraft::new(
            1,
            p0.clone(),
            None,
            EpisodePayload::Raw,
            Some(999),
            5_000
        )),
        Err(EngramError::UnknownEpisode(999))
    ));
    let r0: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            1,
            p0,
            None,
            EpisodePayload::Symbol(1),
            None,
            8_000,
        ))
        .unwrap();
    let r1: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            2,
            p1,
            None,
            EpisodePayload::Symbol(2),
            Some(r0.get_episode_id()),
            2_000,
        ))
        .unwrap();
    let r2: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            3,
            p2,
            None,
            EpisodePayload::Symbol(3),
            Some(r1.get_episode_id()),
            9_000,
        ))
        .unwrap();
    let r3: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            4,
            p3,
            None,
            EpisodePayload::Symbol(4),
            None,
            3_000,
        ))
        .unwrap();
    assert_eq!(hippo.chain_heads(false), vec![r0.get_episode_id()]);
    assert_eq!(hippo.chain_heads(true), vec![r0.get_episode_id()]);
    assert!(hippo.apply_reward(r2.get_episode_id(), 8_000));
    assert!(hippo.touch_recall(r0.get_episode_id()));
    assert!(hippo.mark_replayed(r1.get_episode_id(), true));
    let top: Vec<u32> = hippo.top_replay_candidates(2);
    assert_eq!(top, vec![r2.get_episode_id(), r0.get_episode_id()]);
    let r4: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            10,
            p4,
            None,
            EpisodePayload::Symbol(5),
            None,
            7_000,
        ))
        .unwrap();
    assert!(r4.get_evicted());
    assert!(hippo.get(r1.get_episode_id()).is_none());
    assert_eq!(
        hippo
            .get(r0.get_episode_id())
            .unwrap()
            .try_get_next_episode(),
        None
    );
    assert_eq!(
        hippo
            .get(r2.get_episode_id())
            .unwrap()
            .try_get_prev_episode(),
        None
    );
    assert!(hippo.mark_replayed(r3.get_episode_id(), true));
    assert_eq!(hippo.prune_consolidated(false), 1);
    assert!(hippo.get(r3.get_episode_id()).is_none());
    let state: HippocampusState = hippo.to_state();
    let restored: Hippocampus = Hippocampus::from_state(sdr_cfg, cfg, state.clone()).unwrap();
    assert_eq!(restored.to_state(), state);
    assert_eq!(restored.episode_ids(), vec![0, 2, 4]);
    let stats: HippocampusStats = restored.stats();
    assert_eq!(stats.get_episode_count(), 3);
    assert!(stats.get_estimated_ram_bytes() > 0);
}

#[test]
fn hippocampus_prune_chained_and_rejects_corrupt_state() {
    let sdr_cfg: SdrConfig = SdrConfig::new(128, 8, 16);
    let cfg: HippocampusConfig = HippocampusConfig::default();
    let mut hippo: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let p0: Sdr = Sdr::from_bits(128, vec![0, 16, 32]).unwrap();
    let p1: Sdr = Sdr::from_bits(128, vec![1, 17, 33]).unwrap();
    let p2: Sdr = Sdr::from_bits(128, vec![2, 18, 34]).unwrap();
    let id0: u32 = hippo
        .record(EpisodeDraft::new(
            1,
            p0.clone(),
            None,
            EpisodePayload::Raw,
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let id1: u32 = hippo
        .record(EpisodeDraft::new(
            2,
            p1.clone(),
            None,
            EpisodePayload::Raw,
            Some(id0),
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let id2: u32 = hippo
        .record(EpisodeDraft::new(
            3,
            p2,
            None,
            EpisodePayload::Raw,
            Some(id1),
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    assert!(hippo.mark_replayed(id1, true));
    assert_eq!(hippo.prune_consolidated(false), 0);
    assert_eq!(hippo.prune_consolidated(true), 1);
    assert_eq!(hippo.get(id0).unwrap().try_get_next_episode(), None);
    assert_eq!(hippo.get(id2).unwrap().try_get_prev_episode(), None);
    let mut bad_next: Episode = Episode::default();
    bad_next.set_id(5);
    bad_next.set_pattern(p0.clone());
    assert!(matches!(
        Hippocampus::from_state(
            sdr_cfg,
            cfg,
            HippocampusState::new(5, vec![bad_next.clone()])
        ),
        Err(EngramError::CorruptData(_))
    ));
    assert!(matches!(
        Hippocampus::from_state(
            sdr_cfg,
            cfg,
            HippocampusState::new(6, vec![bad_next.clone(), bad_next.clone()])
        ),
        Err(EngramError::CorruptData(_))
    ));
    let mut bad_width: Episode = Episode::default();
    bad_width.set_id(0);
    bad_width.set_pattern(Sdr::empty(64));
    assert!(matches!(
        Hippocampus::from_state(sdr_cfg, cfg, HippocampusState::new(1, vec![bad_width])),
        Err(EngramError::DimensionMismatch {
            expected: 128,
            actual: 64
        })
    ));
    let mut self_link: Episode = Episode::default();
    self_link.set_id(0);
    self_link.set_pattern(p0.clone());
    self_link.set_prev_episode(Some(0));
    assert!(matches!(
        Hippocampus::from_state(sdr_cfg, cfg, HippocampusState::new(1, vec![self_link])),
        Err(EngramError::CorruptData(_))
    ));
    let mut dangling: Episode = Episode::default();
    dangling.set_id(0);
    dangling.set_pattern(p0.clone());
    dangling.set_next_episode(Some(9));
    assert!(matches!(
        Hippocampus::from_state(sdr_cfg, cfg, HippocampusState::new(10, vec![dangling])),
        Err(EngramError::UnknownEpisode(9))
    ));
    let mut asym_a: Episode = Episode::default();
    asym_a.set_id(0);
    asym_a.set_pattern(p0);
    asym_a.set_next_episode(Some(1));
    let mut asym_b: Episode = Episode::default();
    asym_b.set_id(1);
    asym_b.set_pattern(p1);
    assert!(matches!(
        Hippocampus::from_state(sdr_cfg, cfg, HippocampusState::new(2, vec![asym_a, asym_b])),
        Err(EngramError::CorruptData(_))
    ));
    let mut cap_cfg: HippocampusConfig = cfg;
    cap_cfg.set_max_episodes(1);
    let mut ep_a: Episode = Episode::default();
    ep_a.set_id(0);
    ep_a.set_pattern(Sdr::empty(128));
    let mut ep_b: Episode = Episode::default();
    ep_b.set_id(1);
    ep_b.set_pattern(Sdr::empty(128));
    assert!(matches!(
        Hippocampus::from_state(sdr_cfg, cap_cfg, HippocampusState::new(2, vec![ep_a, ep_b])),
        Err(EngramError::CorruptData(_))
    ));
}

#[test]
fn hippocampus_remove_unlinks_without_bridging_and_keeps_next_id() {
    let sdr_cfg: SdrConfig = SdrConfig::new(256, 16, 16);
    let cfg: HippocampusConfig = HippocampusConfig::default();
    let mut hippo: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let mut rng: SeededRng = SeededRng::new(314);
    let p0: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p1: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p2: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p3: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p4: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let id0: u32 = hippo
        .record(EpisodeDraft::new(
            1,
            p0.clone(),
            None,
            EpisodePayload::Symbol(10),
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let id1: u32 = hippo
        .record(EpisodeDraft::new(
            2,
            p1.clone(),
            None,
            EpisodePayload::Symbol(11),
            Some(id0),
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let id2: u32 = hippo
        .record(EpisodeDraft::new(
            3,
            p2,
            None,
            EpisodePayload::Symbol(12),
            Some(id1),
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let id3: u32 = hippo
        .record(EpisodeDraft::new(
            4,
            p3,
            None,
            EpisodePayload::Symbol(13),
            Some(id2),
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    assert!(!hippo.remove(99));
    assert!(hippo.remove(id1));
    assert!(!hippo.remove(id1));
    assert!(hippo.get(id1).is_none());
    assert!(hippo.recall(&p1, None, 5, 5_000).is_empty());
    assert_eq!(hippo.get(id0).unwrap().try_get_next_episode(), None);
    assert_eq!(hippo.get(id2).unwrap().try_get_prev_episode(), None);
    assert_eq!(hippo.get(id2).unwrap().try_get_next_episode(), Some(id3));
    assert_eq!(hippo.stats().get_episode_count(), 3);
    assert_eq!(hippo.stats().get_chained_count(), 2);
    assert!(Hippocampus::from_state(sdr_cfg, cfg, hippo.to_state()).is_ok());
    assert!(hippo.remove(id3));
    assert_eq!(hippo.get(id2).unwrap().try_get_next_episode(), None);
    assert_eq!(hippo.stats().get_chained_count(), 0);
    assert!(Hippocampus::from_state(sdr_cfg, cfg, hippo.to_state()).is_ok());
    let id4: u32 = hippo
        .record(EpisodeDraft::new(
            5,
            p4,
            None,
            EpisodePayload::Symbol(14),
            Some(id2),
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    assert_eq!(id4, 4);
    assert!(hippo.remove(id2));
    assert_eq!(hippo.get(id4).unwrap().try_get_prev_episode(), None);
    assert!(Hippocampus::from_state(sdr_cfg, cfg, hippo.to_state()).is_ok());
    assert!(hippo.remove(id0));
    assert!(hippo.remove(id4));
    assert_eq!(hippo.stats().get_episode_count(), 0);
    assert_eq!(hippo.to_state().get_next_id(), 5);
    assert!(Hippocampus::from_state(sdr_cfg, cfg, hippo.to_state()).is_ok());
    let id5: u32 = hippo
        .record(EpisodeDraft::new(
            6,
            p0,
            None,
            EpisodePayload::Symbol(15),
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    assert_eq!(id5, 5);
}

#[test]
fn hippocampus_remove_matching_triples_clears_matching_only() {
    let sdr_cfg: SdrConfig = SdrConfig::new(256, 16, 16);
    let cfg: HippocampusConfig = HippocampusConfig::default();
    let mut hippo: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let mut rng: SeededRng = SeededRng::new(271);
    let p_a: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p_b: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p_other: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let p_sym: Sdr = Sdr::random_block_code(256, 16, &mut rng).unwrap();
    let _: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            1,
            p_a,
            None,
            EpisodePayload::Triple {
                subject: 1,
                relation: 2,
                object: 3,
            },
            None,
            5_000,
        ))
        .unwrap();
    let _: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            2,
            p_b,
            None,
            EpisodePayload::Triple {
                subject: 1,
                relation: 2,
                object: 3,
            },
            None,
            5_000,
        ))
        .unwrap();
    let keep_triple: u32 = hippo
        .record(EpisodeDraft::new(
            3,
            p_other,
            None,
            EpisodePayload::Triple {
                subject: 1,
                relation: 2,
                object: 4,
            },
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let keep_sym: u32 = hippo
        .record(EpisodeDraft::new(
            4,
            p_sym,
            None,
            EpisodePayload::Symbol(1),
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    assert_eq!(hippo.remove_matching_triples(1, 2, 3), 2);
    assert_eq!(hippo.remove_matching_triples(1, 2, 3), 0);
    assert_eq!(hippo.stats().get_episode_count(), 2);
    assert!(hippo.get(keep_triple).is_some());
    assert!(hippo.get(keep_sym).is_some());
    assert!(Hippocampus::from_state(sdr_cfg, cfg, hippo.to_state()).is_ok());
}

#[test]
fn hippocampus_config_and_state_validation_edges() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let cfg: HippocampusConfig = HippocampusConfig::default();
    assert!(matches!(
        Hippocampus::with_config(SdrConfig::new(u16::MAX, 8, 8), cfg),
        Err(EngramError::InvalidConfig(_))
    ));
    assert!(matches!(
        Hippocampus::with_config(SdrConfig::new(64, 0, 8), cfg),
        Err(EngramError::InvalidConfig(_))
    ));
    assert!(matches!(
        Hippocampus::with_config(SdrConfig::new(64, 10, 6), cfg),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_sal: Episode = Episode::default();
    bad_sal
        .set_id(0)
        .set_pattern(Sdr::empty(64))
        .set_salience_bps(BPS_SCALE + 1);
    assert!(matches!(
        Hippocampus::from_state(sdr_cfg, cfg, HippocampusState::new(1, vec![bad_sal])),
        Err(EngramError::CorruptData(_))
    ));
    let mut bad_ctx: Episode = Episode::default();
    bad_ctx
        .set_id(0)
        .set_pattern(Sdr::empty(64))
        .set_context(Some(Sdr::empty(16)));
    assert!(matches!(
        Hippocampus::from_state(sdr_cfg, cfg, HippocampusState::new(1, vec![bad_ctx])),
        Err(EngramError::DimensionMismatch {
            expected: 64,
            actual: 16
        })
    ));
    let mut ep0: Episode = Episode::default();
    ep0.set_id(0).set_pattern(Sdr::empty(64));
    let mut ep1: Episode = Episode::default();
    ep1.set_id(1)
        .set_pattern(Sdr::empty(64))
        .set_prev_episode(Some(0));
    assert!(matches!(
        Hippocampus::from_state(sdr_cfg, cfg, HippocampusState::new(2, vec![ep0, ep1])),
        Err(EngramError::CorruptData(_))
    ));
    let mut self_next: Episode = Episode::default();
    self_next
        .set_id(0)
        .set_pattern(Sdr::empty(64))
        .set_next_episode(Some(0));
    assert!(matches!(
        Hippocampus::from_state(sdr_cfg, cfg, HippocampusState::new(1, vec![self_next])),
        Err(EngramError::CorruptData(_))
    ));
    let mut maxed: Hippocampus =
        Hippocampus::from_state(sdr_cfg, cfg, HippocampusState::new(u32::MAX, Vec::new())).unwrap();
    let draft: EpisodeDraft =
        EpisodeDraft::new(1, Sdr::empty(64), None, EpisodePayload::Raw, None, 5_000);
    assert!(matches!(
        maxed.record(draft),
        Err(EngramError::CorruptData(_))
    ));
}

#[test]
fn hippocampus_record_recall_and_reconsolidation_edges() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut one_cfg: HippocampusConfig = HippocampusConfig::default();
    one_cfg.set_max_episodes(1);
    let mut tiny: Hippocampus = Hippocampus::with_config(sdr_cfg, one_cfg).unwrap();
    let p_a: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 32, 40, 48, 56]).unwrap();
    let p_b: Sdr = Sdr::from_bits(64, vec![1, 9, 17, 25, 33, 41, 49, 57]).unwrap();
    let p_c: Sdr = Sdr::from_bits(64, vec![2, 10, 18, 26, 34, 42, 50, 58]).unwrap();
    let wrong: Sdr = Sdr::from_bits(16, vec![0]).unwrap();
    assert!(matches!(
        tiny.record(EpisodeDraft::new(
            1,
            p_a.clone(),
            Some(wrong.clone()),
            EpisodePayload::Raw,
            None,
            5_000
        )),
        Err(EngramError::DimensionMismatch {
            expected: 64,
            actual: 16
        })
    ));
    let first: RecordOutcome = tiny
        .record(EpisodeDraft::new(
            1,
            p_a.clone(),
            None,
            EpisodePayload::Symbol(1),
            None,
            5_000,
        ))
        .unwrap();
    let second: RecordOutcome = tiny
        .record(EpisodeDraft::new(
            2,
            p_b.clone(),
            None,
            EpisodePayload::Symbol(2),
            Some(first.get_episode_id()),
            5_000,
        ))
        .unwrap();
    assert!(second.get_evicted());
    assert_eq!(
        tiny.get(second.get_episode_id())
            .unwrap()
            .try_get_prev_episode(),
        None
    );
    assert!(tiny.recall(&wrong, None, 4, 0).is_empty());
    assert!(tiny.recall(&p_b, Some(&wrong), 4, 0).is_empty());
    assert!(!tiny.touch_recall(999));
    assert!(!tiny.apply_reward(999, 100));
    assert!(!tiny.mark_replayed(999, true));
    assert!(tiny.top_replay_candidates(0).is_empty());
    assert!(tiny.mark_replayed(second.get_episode_id(), true));
    assert_eq!(tiny.stats().get_consolidated_count(), 1);
    let mut cfg: HippocampusConfig = HippocampusConfig::default();
    cfg.set_reconsolidate_similarity_bps(BPS_SCALE);
    cfg.set_reconsolidate_context_bps(5_000);
    let mut hippo: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let ctx_a: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 32, 40, 48, 56]).unwrap();
    let ctx_b: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 25, 33, 41, 49, 57]).unwrap();
    let ctx_prefer_b: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 32, 41, 49, 57]).unwrap();
    let ctx_prefer_a: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 32, 40, 49, 57]).unwrap();
    let id_a: u32 = hippo
        .record(EpisodeDraft::new(
            1,
            p_a.clone(),
            Some(ctx_a.clone()),
            EpisodePayload::Symbol(10),
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let id_b: u32 = hippo
        .record(EpisodeDraft::new(
            2,
            p_a.clone(),
            Some(ctx_b),
            EpisodePayload::Symbol(10),
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let no_ctx: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            3,
            p_a.clone(),
            None,
            EpisodePayload::Symbol(10),
            None,
            5_000,
        ))
        .unwrap();
    assert!(!no_ctx.get_reconsolidated());
    let hit_b: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            4,
            p_a.clone(),
            Some(ctx_prefer_b),
            EpisodePayload::Symbol(10),
            None,
            6_000,
        ))
        .unwrap();
    assert!(hit_b.get_reconsolidated());
    assert_eq!(hit_b.get_episode_id(), id_b);
    let hit_a: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            5,
            p_a.clone(),
            Some(ctx_prefer_a),
            EpisodePayload::Symbol(10),
            Some(id_a),
            6_000,
        ))
        .unwrap();
    assert!(hit_a.get_reconsolidated());
    assert_eq!(hit_a.get_episode_id(), id_a);
    assert_eq!(hippo.get(id_a).unwrap().try_get_prev_episode(), None);
    let id_c: u32 = hippo
        .record(EpisodeDraft::new(
            6,
            p_b.clone(),
            None,
            EpisodePayload::Symbol(20),
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let id_d: u32 = hippo
        .record(EpisodeDraft::new(
            7,
            p_c.clone(),
            None,
            EpisodePayload::Symbol(21),
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    let linked: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            8,
            p_b,
            None,
            EpisodePayload::Symbol(20),
            Some(id_a),
            5_000,
        ))
        .unwrap();
    assert!(linked.get_reconsolidated());
    assert_eq!(linked.get_episode_id(), id_c);
    assert_eq!(hippo.get(id_c).unwrap().try_get_prev_episode(), Some(id_a));
    assert_eq!(hippo.get(id_a).unwrap().try_get_next_episode(), Some(id_c));
    let busy_prev: RecordOutcome = hippo
        .record(EpisodeDraft::new(
            9,
            p_c,
            None,
            EpisodePayload::Symbol(21),
            Some(id_a),
            5_000,
        ))
        .unwrap();
    assert!(busy_prev.get_reconsolidated());
    assert_eq!(busy_prev.get_episode_id(), id_d);
    assert_eq!(hippo.get(id_d).unwrap().try_get_prev_episode(), None);
}

#[test]
fn hippocampus_default_equality_context_recall_and_lazy_eviction() {
    let mut def: Hippocampus = Hippocampus::default();
    let mut rng: SeededRng = SeededRng::new(5151);
    let pat: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let ctx: Sdr = Sdr::random_block_code(2_048, 64, &mut rng).unwrap();
    let id0: u32 = def
        .record(EpisodeDraft::new(
            1,
            pat.clone(),
            Some(ctx.clone()),
            EpisodePayload::Labelled {
                label: Some(1),
                class_id: 1,
            },
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    assert_eq!(def.recall(&pat, None, 1, 5_000)[0].get_episode_id(), id0);
    assert!(def.touch_recall(id0));
    assert!(def.apply_reward(id0, 500));
    assert!(def.mark_replayed(id0, true));
    assert!(def.mark_replayed(id0, true));
    let restored: Hippocampus = Hippocampus::from_state(
        SdrConfig::default(),
        HippocampusConfig::default(),
        def.to_state(),
    )
    .unwrap();
    assert_eq!(def, restored);
    assert_ne!(def, Hippocampus::default());
    assert!(def.recall(&pat, Some(&ctx), 1, BPS_SCALE + 1).is_empty());
    assert_eq!(def.recall(&pat, Some(&ctx), 1, 8_000).len(), 1);
    assert_eq!(def.recall(&pat, Some(&ctx), 1, 1_000).len(), 1);
    let mut cfg: HippocampusConfig = HippocampusConfig::default();
    cfg.set_max_episodes(3);
    cfg.set_reconsolidate_similarity_bps(BPS_SCALE);
    let sdr_cfg: SdrConfig = SdrConfig::new(256, 16, 16);
    let mut hip: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let mut pats: Vec<Sdr> = Vec::new();
    for _ in 0..8_usize {
        pats.push(Sdr::random_block_code(256, 16, &mut rng).unwrap());
    }
    let e0: u32 = hip
        .record(EpisodeDraft::new(
            1,
            pats[0].clone(),
            None,
            EpisodePayload::Symbol(0),
            None,
            4_000,
        ))
        .unwrap()
        .get_episode_id();
    let e1: u32 = hip
        .record(EpisodeDraft::new(
            2,
            pats[1].clone(),
            None,
            EpisodePayload::Symbol(1),
            None,
            4_000,
        ))
        .unwrap()
        .get_episode_id();
    let e2: u32 = hip
        .record(EpisodeDraft::new(
            10_000,
            pats[2].clone(),
            None,
            EpisodePayload::Symbol(2),
            None,
            5_000,
        ))
        .unwrap()
        .get_episode_id();
    assert!(hip.touch_recall(e0));
    let recon_aged: RecordOutcome = hip
        .record(EpisodeDraft::new(
            10_005,
            pats[1].clone(),
            None,
            EpisodePayload::Symbol(1),
            None,
            4_000,
        ))
        .unwrap();
    assert!(recon_aged.get_reconsolidated());
    let e3: u32 = hip
        .record(EpisodeDraft::new(
            10_010,
            pats[3].clone(),
            None,
            EpisodePayload::Symbol(3),
            None,
            1_000,
        ))
        .unwrap()
        .get_episode_id();
    assert!(hip.get(e0).is_none());
    assert!(hip.get(e1).is_some());
    assert!(hip.get(e2).is_some());
    assert!(hip.get(e3).is_some());
    let e4: u32 = hip
        .record(EpisodeDraft::new(
            0,
            pats[4].clone(),
            None,
            EpisodePayload::Symbol(4),
            None,
            2_000,
        ))
        .unwrap()
        .get_episode_id();
    assert!(hip.get(e3).is_none());
    assert!(hip.get(e4).is_some());
    for _ in 0..300_u32 {
        assert!(hip.touch_recall(e4));
    }
    let e5: u32 = hip
        .record(EpisodeDraft::new(
            20_000,
            pats[5].clone(),
            None,
            EpisodePayload::Symbol(5),
            None,
            9_000,
        ))
        .unwrap()
        .get_episode_id();
    assert!(hip.get(e5).is_some());
    let round: Hippocampus = Hippocampus::from_state(sdr_cfg, cfg, hip.to_state()).unwrap();
    assert_eq!(hip, round);
    let mut big: Hippocampus =
        Hippocampus::with_config(sdr_cfg, HippocampusConfig::default()).unwrap();
    let base: Sdr = Sdr::from_bits(256, (0..16_u16).map(|i: u16| i * 16).collect()).unwrap();
    for idx in 0..6_u32 {
        let _: RecordOutcome = big
            .record(EpisodeDraft::new(
                u64::from(idx),
                base.clone(),
                None,
                EpisodePayload::Symbol(idx),
                None,
                5_000,
            ))
            .unwrap();
    }
    assert_eq!(big.recall(&base, None, 2, 0).len(), 2);
}

#[test]
fn hippocampus_batch_prune_and_uneven_reconsolidation_novelty() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut cfg: HippocampusConfig = HippocampusConfig::default();
    cfg.set_reconsolidate_similarity_bps(9_200);
    let mut hip: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let empty_out: RecordOutcome = hip
        .record(EpisodeDraft::new(
            1,
            Sdr::empty(64),
            None,
            EpisodePayload::Raw,
            None,
            5_000,
        ))
        .unwrap();
    assert_eq!(empty_out.get_novelty_bps(), BPS_SCALE);
    let long_pat: Sdr = Sdr::from_bits(
        64,
        vec![
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        ],
    )
    .unwrap();
    let med_pat: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 40, 41, 42, 43, 44]).unwrap();
    let low_pat: Sdr = Sdr::from_bits(64, vec![0, 1, 50, 51, 52, 53, 54, 55]).unwrap();
    let query_pat: Sdr = Sdr::from_bits(64, vec![0, 1, 2, 3, 56, 57, 58, 59]).unwrap();
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            2,
            long_pat,
            None,
            EpisodePayload::Symbol(1),
            None,
            5_000,
        ))
        .unwrap();
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            3,
            med_pat,
            None,
            EpisodePayload::Symbol(2),
            None,
            5_000,
        ))
        .unwrap();
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            4,
            low_pat,
            None,
            EpisodePayload::Symbol(3),
            None,
            5_000,
        ))
        .unwrap();
    let uneven_out: RecordOutcome = hip
        .record(EpisodeDraft::new(
            5,
            query_pat,
            None,
            EpisodePayload::Symbol(4),
            None,
            5_000,
        ))
        .unwrap();
    assert!(!uneven_out.get_reconsolidated());
    assert_eq!(uneven_out.get_novelty_bps(), 6_250);
    let sup_pat: Sdr = Sdr::from_bits(64, (0..16_u16).collect()).unwrap();
    let sub_pat: Sdr = Sdr::from_bits(64, (0..8_u16).collect()).unwrap();
    let mut sub_hip: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let _: RecordOutcome = sub_hip
        .record(EpisodeDraft::new(
            1,
            sup_pat,
            None,
            EpisodePayload::Symbol(1),
            None,
            5_000,
        ))
        .unwrap();
    let sub_out: RecordOutcome = sub_hip
        .record(EpisodeDraft::new(
            2,
            sub_pat,
            None,
            EpisodePayload::Symbol(1),
            None,
            5_000,
        ))
        .unwrap();
    assert!(!sub_out.get_reconsolidated());
    assert_eq!(sub_out.get_novelty_bps(), 5_000);
    let mut batch_hip: Hippocampus = Hippocampus::with_config(sdr_cfg, cfg).unwrap();
    let mut rng: SeededRng = SeededRng::new(7);
    let mut prev: Option<u32> = None;
    for idx in 0..20_u32 {
        let pat: Sdr = Sdr::random_block_code(64, 8, &mut rng).unwrap();
        let payload: EpisodePayload = if idx == 0 {
            EpisodePayload::Text(10)
        } else {
            EpisodePayload::Symbol(idx)
        };
        let ep_id: u32 = batch_hip
            .record(EpisodeDraft::new(
                u64::from(idx),
                pat,
                None,
                payload,
                prev,
                5_000,
            ))
            .unwrap()
            .get_episode_id();
        if idx < 18 {
            assert!(batch_hip.mark_replayed(ep_id, true));
        }
        prev = Some(ep_id);
    }
    let pruned: u32 = batch_hip.prune_consolidated(true);
    assert_eq!(pruned, 18);
    assert_eq!(batch_hip.stats().get_episode_count(), 2);
    let survivor: &Episode = batch_hip.get(18).unwrap();
    assert_eq!(survivor.try_get_prev_episode(), None);
    assert_eq!(survivor.try_get_next_episode(), Some(19));
    assert!(Hippocampus::from_state(sdr_cfg, cfg, batch_hip.to_state()).is_ok());
}

#[test]
fn hippocampus_draft_context_and_stale_lazy_heap_edges() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 4, 16);
    let mut h_cfg: HippocampusConfig = HippocampusConfig::default();
    h_cfg.set_max_episodes(2);
    let mut hip: Hippocampus = Hippocampus::with_config(sdr_cfg, h_cfg).unwrap();
    let p0: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24]).unwrap();
    let p1: Sdr = Sdr::from_bits(64, vec![1, 9, 17, 25]).unwrap();
    let p2: Sdr = Sdr::from_bits(64, vec![2, 10, 18, 26]).unwrap();
    let p3: Sdr = Sdr::from_bits(64, vec![3, 11, 19, 27]).unwrap();
    let ctx: Sdr = Sdr::from_bits(64, vec![4, 12, 20, 28]).unwrap();
    let empty_draft: EpisodeDraft = EpisodeDraft::default();
    assert!(empty_draft.get_context().is_none());
    let mut d0: EpisodeDraft = EpisodeDraft::new(
        10,
        p0.clone(),
        Some(ctx.clone()),
        EpisodePayload::Raw,
        None,
        5_000,
    );
    assert_eq!(d0.get_context(), Some(&ctx));
    let out0: RecordOutcome = hip.record(d0.clone()).unwrap();
    d0.set_timestamp(5).set_salience_bps(4_000);
    let _: RecordOutcome = hip.record(d0.clone()).unwrap();
    d0.set_timestamp(10).set_salience_bps(9_000);
    let _: RecordOutcome = hip.record(d0.clone()).unwrap();
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            11,
            p1.clone(),
            None,
            EpisodePayload::Raw,
            None,
            8_000,
        ))
        .unwrap();
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            12,
            p2.clone(),
            None,
            EpisodePayload::Raw,
            None,
            8_500,
        ))
        .unwrap();
    assert!(hip.remove(out0.get_episode_id()));
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            20,
            p1.clone(),
            None,
            EpisodePayload::Raw,
            None,
            2_000,
        ))
        .unwrap();
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            10_000,
            p3.clone(),
            None,
            EpisodePayload::Raw,
            None,
            9_500,
        ))
        .unwrap();
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            10_000,
            p1.clone(),
            None,
            EpisodePayload::Raw,
            None,
            9_900,
        ))
        .unwrap();
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            10_001,
            p0.clone(),
            None,
            EpisodePayload::Raw,
            None,
            9_800,
        ))
        .unwrap();
    let _: RecordOutcome = hip
        .record(EpisodeDraft::new(
            10_002,
            p2.clone(),
            None,
            EpisodePayload::Raw,
            None,
            9_700,
        ))
        .unwrap();
    assert_eq!(hip.stats().get_episode_count(), 2);
    let mut aged_hip: Hippocampus = Hippocampus::with_config(sdr_cfg, h_cfg).unwrap();
    let _: RecordOutcome = aged_hip
        .record(EpisodeDraft::new(
            1,
            p0.clone(),
            None,
            EpisodePayload::Raw,
            None,
            1_000,
        ))
        .unwrap();
    let _: RecordOutcome = aged_hip
        .record(EpisodeDraft::new(
            1,
            p1.clone(),
            None,
            EpisodePayload::Raw,
            None,
            5_000,
        ))
        .unwrap();
    let _: RecordOutcome = aged_hip
        .record(EpisodeDraft::new(
            6_000,
            p2.clone(),
            None,
            EpisodePayload::Raw,
            None,
            8_000,
        ))
        .unwrap();
    let _: RecordOutcome = aged_hip
        .record(EpisodeDraft::new(
            1,
            p1.clone(),
            None,
            EpisodePayload::Raw,
            None,
            9_000,
        ))
        .unwrap();
    let _: RecordOutcome = aged_hip
        .record(EpisodeDraft::new(
            6_001,
            p3.clone(),
            None,
            EpisodePayload::Raw,
            None,
            8_500,
        ))
        .unwrap();
    let _: RecordOutcome = aged_hip
        .record(EpisodeDraft::new(
            6_002,
            p1.clone(),
            None,
            EpisodePayload::Raw,
            None,
            9_500,
        ))
        .unwrap();
    let _: RecordOutcome = aged_hip
        .record(EpisodeDraft::new(
            6_003,
            p0.clone(),
            None,
            EpisodePayload::Raw,
            None,
            8_800,
        ))
        .unwrap();
    assert_eq!(aged_hip.stats().get_episode_count(), 2);
    let mut aged_ts_hip: Hippocampus = Hippocampus::with_config(sdr_cfg, h_cfg).unwrap();
    let _: RecordOutcome = aged_ts_hip
        .record(EpisodeDraft::new(
            1,
            p0,
            None,
            EpisodePayload::Raw,
            None,
            1_000,
        ))
        .unwrap();
    let _: RecordOutcome = aged_ts_hip
        .record(EpisodeDraft::new(
            1,
            p1.clone(),
            None,
            EpisodePayload::Raw,
            None,
            9_000,
        ))
        .unwrap();
    let _: RecordOutcome = aged_ts_hip
        .record(EpisodeDraft::new(
            6_000,
            p2,
            None,
            EpisodePayload::Raw,
            None,
            8_000,
        ))
        .unwrap();
    let _: RecordOutcome = aged_ts_hip
        .record(EpisodeDraft::new(
            6_001,
            p1,
            None,
            EpisodePayload::Raw,
            None,
            9_500,
        ))
        .unwrap();
    let _: RecordOutcome = aged_ts_hip
        .record(EpisodeDraft::new(
            6_002,
            p3,
            None,
            EpisodePayload::Raw,
            None,
            8_500,
        ))
        .unwrap();
    assert_eq!(aged_ts_hip.stats().get_episode_count(), 2);
    let mut empty_batch: Hippocampus =
        Hippocampus::with_config(SdrConfig::new(64, 8, 8), HippocampusConfig::default()).unwrap();
    for idx in 0..18_u32 {
        let ep_id: u32 = empty_batch
            .record(EpisodeDraft::new(
                u64::from(idx),
                Sdr::empty(64),
                None,
                EpisodePayload::Symbol(idx),
                None,
                5_000,
            ))
            .unwrap()
            .get_episode_id();
        assert!(empty_batch.mark_replayed(ep_id, true));
    }
    assert_eq!(empty_batch.prune_consolidated(true), 18);
    assert_eq!(empty_batch.stats().get_episode_count(), 0);
    let mut ovf_hip: Hippocampus = Hippocampus::from_state(
        SdrConfig::new(64, 8, 8),
        HippocampusConfig::default(),
        HippocampusState::new(u32::MAX, Vec::new()),
    )
    .unwrap();
    let before: Hippocampus = ovf_hip.clone();
    assert!(matches!(
        ovf_hip.record(EpisodeDraft::new(
            999_999,
            Sdr::from_bits(64, vec![0, 1, 2, 3]).unwrap(),
            None,
            EpisodePayload::Raw,
            None,
            5_000,
        )),
        Err(EngramError::CorruptData(_))
    ));
    assert_eq!(ovf_hip, before);
}

#[test]
fn hippocampus_episode_meta_high_id_fallback_and_recall_parity() {
    let sdr_cfg: SdrConfig = SdrConfig::new(64, 8, 8);
    let mut h_cfg: HippocampusConfig = HippocampusConfig::default();
    h_cfg.set_reconsolidate_similarity_bps(9_500);
    let p_hi: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 32, 40, 48, 56]).unwrap();
    let p_lo: Sdr = Sdr::from_bits(64, vec![1, 9, 17, 25, 33, 41, 49, 57]).unwrap();
    let ctx: Sdr = Sdr::from_bits(64, vec![2, 10, 18, 26, 34, 42, 50, 58]).unwrap();
    let mut ep_hi: Episode = Episode::default();
    ep_hi
        .set_id(300_000)
        .set_timestamp(10)
        .set_pattern(p_hi.clone())
        .set_payload(EpisodePayload::Symbol(7));
    let mut ep_lo: Episode = Episode::default();
    ep_lo
        .set_id(1)
        .set_timestamp(11)
        .set_pattern(p_lo.clone())
        .set_context(Some(ctx.clone()))
        .set_payload(EpisodePayload::Symbol(8));
    let mut hip: Hippocampus = Hippocampus::from_state(
        sdr_cfg,
        h_cfg,
        HippocampusState::new(300_001, vec![ep_lo, ep_hi]),
    )
    .unwrap();
    let hits_no_ctx: Vec<EpisodeMatch> = hip.recall(&p_hi, None, 4, 5_000);
    assert_eq!(hits_no_ctx.len(), 1);
    assert_eq!(hits_no_ctx[0].get_episode_id(), 300_000);
    let hits_with_ctx: Vec<EpisodeMatch> = hip.recall(&p_lo, Some(&ctx), 4, 5_000);
    assert_eq!(hits_with_ctx.len(), 1);
    assert_eq!(hits_with_ctx[0].get_episode_id(), 1);
    let p_near: Sdr = Sdr::from_bits(64, vec![0, 8, 16, 24, 32, 40, 48, 57]).unwrap();
    let rec: RecordOutcome = hip
        .record(EpisodeDraft::new(
            20,
            p_near,
            None,
            EpisodePayload::Symbol(9),
            None,
            5_000,
        ))
        .unwrap();
    assert!(!rec.get_reconsolidated());
    assert_eq!(rec.get_episode_id(), 300_001);
    assert!(hip.remove(300_000));
    assert!(hip.remove(300_001));
    assert_eq!(hip.stats().get_episode_count(), 1);
}
