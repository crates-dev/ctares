use super::*;

#[test]
fn codec_empty_snapshot_is_tiny_and_bit_exact() {
    let snapshot: BrainSnapshot = BrainSnapshot::default();
    let bytes: Vec<u8> = EngramCodec::encode(&snapshot).unwrap();
    assert!(bytes.len() <= 256);
    let header: CodecHeader = EngramCodec::read_header(&bytes).unwrap();
    assert_eq!(header.get_version(), ENGRAM_VERSION);
    assert_eq!(header.get_flags(), ENGRAM_FLAGS);
    assert_eq!(
        header.get_payload_len() as usize,
        bytes.len() - ENGRAM_HEADER_LEN
    );
    let breakdown: CodecBreakdown = EngramCodec::inspect(&bytes).unwrap();
    let section_sum: u32 = breakdown.get_header_bytes()
        + breakdown.get_config_bytes()
        + breakdown.get_state_bytes()
        + breakdown.get_lexicon_bytes()
        + breakdown.get_hippocampus_bytes()
        + breakdown.get_neocortex_bytes()
        + breakdown.get_cortex_bytes();
    assert_eq!(section_sum, breakdown.get_total_bytes());
    assert_eq!(breakdown.get_total_bytes() as usize, bytes.len());
    let decoded: BrainSnapshot = EngramCodec::decode(&bytes).unwrap();
    assert_eq!(decoded, snapshot);
    let reencoded: Vec<u8> = EngramCodec::encode(&decoded).unwrap();
    assert_eq!(reencoded, bytes);
}

#[test]
fn codec_rich_snapshot_round_trip_motif_pool_and_every_single_bit_flip() {
    let config: BrainConfig = BrainConfig::compact();
    let width: u16 = config.get_sdr().get_width();
    let mut lexicon: Lexicon = Lexicon::empty();
    let paris: u32 = lexicon.intern("paris", EncodingMode::Symbol);
    let capital_of: u32 = lexicon.intern("capital_of", EncodingMode::Symbol);
    let france: u32 = lexicon.intern("france", EncodingMode::Symbol);
    let temp: u32 = lexicon.intern("temp", EncodingMode::ScalarChannel);
    let note: u32 = lexicon.intern("sunny day", EncodingMode::Text);
    let city_lbl: u32 = lexicon.intern("city", EncodingMode::Category);
    let mut rng: SeededRng = SeededRng::from_seed(99);
    let p0: Sdr = Sdr::random_block_code(width, 32, &mut rng).unwrap();
    let p1: Sdr = Sdr::random_block_code(width, 32, &mut rng).unwrap();
    let p2: Sdr = Sdr::random_block_code(width, 32, &mut rng).unwrap();
    let p3: Sdr = Sdr::random_block_code(width, 32, &mut rng).unwrap();
    let p4: Sdr = Sdr::random_block_code(width, 32, &mut rng).unwrap();
    let p5: Sdr = Sdr::random_block_code(width, 32, &mut rng).unwrap();
    let ctx: Sdr = Sdr::random_block_code(width, 32, &mut rng).unwrap();
    let mut ep0: Episode = Episode::default();
    ep0.set_id(1)
        .set_timestamp(10)
        .set_pattern(p0)
        .set_payload(EpisodePayload::Raw)
        .set_next_episode(Some(2))
        .set_salience_bps(5_000)
        .set_reward_sum_bps(-250);
    let mut ep1: Episode = Episode::default();
    ep1.set_id(2)
        .set_timestamp(11)
        .set_pattern(p1)
        .set_context(Some(ctx))
        .set_payload(EpisodePayload::Symbol(paris))
        .set_prev_episode(Some(1))
        .set_salience_bps(8_000)
        .set_reward_sum_bps(1_250)
        .set_recall_count(3)
        .set_replay_count(2)
        .set_consolidated(true);
    let mut ep2: Episode = Episode::default();
    ep2.set_id(3)
        .set_timestamp(12)
        .set_pattern(p2)
        .set_payload(EpisodePayload::Text(note));
    let mut ep3: Episode = Episode::default();
    ep3.set_id(4)
        .set_timestamp(13)
        .set_pattern(p3)
        .set_payload(EpisodePayload::Triple {
            subject: paris,
            relation: capital_of,
            object: france,
        });
    let mut ep4: Episode = Episode::default();
    ep4.set_id(5)
        .set_timestamp(14)
        .set_pattern(p4)
        .set_payload(EpisodePayload::Scalar {
            channel: temp,
            value_milli: -12_345,
        });
    let mut ep5: Episode = Episode::default();
    ep5.set_id(6)
        .set_timestamp(15)
        .set_pattern(p5)
        .set_payload(EpisodePayload::Labelled {
            label: Some(city_lbl),
            class_id: 7,
        });
    let mut ep6: Episode = Episode::default();
    ep6.set_id(7)
        .set_timestamp(16)
        .set_pattern(Sdr::empty(width))
        .set_payload(EpisodePayload::Labelled {
            label: None,
            class_id: 8,
        });
    let hippocampus: HippocampusState =
        HippocampusState::new(8, vec![ep6, ep0, ep4, ep2, ep1, ep5, ep3]);
    let mut parent_concept: ConceptAssembly = ConceptAssembly::default();
    parent_concept
        .set_id(10)
        .set_level(1)
        .set_bit_support(vec![BitWeight::new(3, 50), BitWeight::new(40, 20)])
        .set_member_count(2)
        .set_strength_bps(7_000);
    let mut child_concept: ConceptAssembly = ConceptAssembly::default();
    child_concept
        .set_id(2)
        .set_level(0)
        .set_label_id(Some(city_lbl))
        .set_parent_id(Some(10))
        .set_bit_support(vec![BitWeight::new(3, 90), BitWeight::new(100, 15)])
        .set_member_count(5)
        .set_activation_count(11)
        .set_strength_bps(9_000);
    let facts: Vec<SemanticFact> = vec![
        SemanticFact::new(
            paris,
            capital_of,
            france,
            9_500,
            4,
            FactStatus::Consolidated,
        ),
        SemanticFact::new(france, capital_of, paris, 3_000, 1, FactStatus::Hypothesis),
    ];
    let rules: Vec<LearnedRule> = vec![LearnedRule::new(
        capital_of, capital_of, capital_of, 3, 7_500,
    )];
    let neocortex: NeocortexState =
        NeocortexState::new(11, vec![parent_concept, child_concept], facts, rules);
    let seg_uniform_a: DendriticSegment = DendriticSegment::new(
        1,
        12,
        SegmentKind::Distal,
        25,
        vec![
            Synapse::new(1, 140),
            Synapse::new(9, 140),
            Synapse::new(20, 140),
        ],
    );
    let seg_uniform_b: DendriticSegment = DendriticSegment::new(
        2,
        12,
        SegmentKind::Distal,
        -15,
        vec![
            Synapse::new(1, 140),
            Synapse::new(9, 140),
            Synapse::new(20, 140),
        ],
    );
    let seg_raw: DendriticSegment = DendriticSegment::new(
        3,
        55,
        SegmentKind::Apical,
        0,
        vec![Synapse::new(4, 110), Synapse::new(18, 210)],
    );
    let mut cortex: CortexState = CortexState::default();
    cortex
        .set_next_segment_id(4)
        .set_step_count(42)
        .set_rng_state(0xCAFE_BABE_1234_5678)
        .set_distal_segments(vec![seg_uniform_b, seg_uniform_a])
        .set_apical_segments(vec![seg_raw])
        .set_prev_active_cells(vec![1, 9, 20])
        .set_prev_winner_cells(vec![1, 9])
        .set_prev_predictive_cells(vec![12]);
    let mut snapshot: BrainSnapshot = BrainSnapshot::default();
    snapshot
        .set_config(config)
        .set_step_count(42)
        .set_rng_state(0x1122_3344_5566_7788)
        .set_reward_baseline_bps(-320)
        .set_modulator(NeuromodulatorState::new(6_100, 4_200, -500))
        .set_last_episode_id(Some(2))
        .set_lexicon(lexicon)
        .set_hippocampus(hippocampus)
        .set_neocortex(neocortex)
        .set_cortex(cortex);
    let bytes: Vec<u8> = EngramCodec::encode(&snapshot).unwrap();
    let decoded: BrainSnapshot = EngramCodec::decode(&bytes).unwrap();
    let reencoded: Vec<u8> = EngramCodec::encode(&decoded).unwrap();
    assert_eq!(reencoded, bytes);
    assert_eq!(decoded.get_last_episode_id(), Some(2));
    assert_eq!(
        decoded.get_neocortex().get_concepts()[0]
            .get_prototype()
            .len(),
        2
    );
    assert_eq!(
        decoded.get_neocortex().get_concepts()[1].get_child_ids(),
        &vec![2]
    );
    for byte_idx in 0..bytes.len() {
        for bit_idx in 0..8 {
            let mut corrupted: Vec<u8> = bytes.clone();
            corrupted[byte_idx] ^= 1u8 << bit_idx;
            assert!(EngramCodec::decode(&corrupted).is_err());
        }
    }
    for cut in 0..bytes.len() {
        assert!(EngramCodec::decode(&bytes[..cut]).is_err());
    }
    let mut with_extra: Vec<u8> = bytes.clone();
    with_extra.push(0);
    assert_eq!(
        EngramCodec::decode(&with_extra),
        Err(EngramError::TrailingBytes(1))
    );
}

#[test]
fn codec_rejects_header_errors_and_dangling_references() {
    let base: Vec<u8> = EngramCodec::encode(&BrainSnapshot::default()).unwrap();
    let mut bad_magic: Vec<u8> = base.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        EngramCodec::read_header(&bad_magic),
        Err(EngramError::InvalidMagic)
    );
    let mut bad_ver: Vec<u8> = base.clone();
    bad_ver[4..6].copy_from_slice(&2u16.to_le_bytes());
    assert_eq!(
        EngramCodec::read_header(&bad_ver),
        Err(EngramError::UnsupportedVersion(2))
    );
    let mut bad_flags: Vec<u8> = base.clone();
    bad_flags[6..8].copy_from_slice(&1u16.to_le_bytes());
    assert_eq!(
        EngramCodec::read_header(&bad_flags),
        Err(EngramError::UnsupportedFlags(1))
    );
    let mut too_big: Vec<u8> = base.clone();
    let over: u32 = (MAX_PAYLOAD_LEN + 1) as u32;
    too_big[8..12].copy_from_slice(&over.to_le_bytes());
    assert_eq!(
        EngramCodec::read_header(&too_big),
        Err(EngramError::PayloadTooLarge(MAX_PAYLOAD_LEN + 1))
    );
    let mut bad_crc: Vec<u8> = base.clone();
    bad_crc[12] ^= 0xFF;
    assert!(matches!(
        EngramCodec::decode(&bad_crc),
        Err(EngramError::ChecksumMismatch { .. })
    ));
    let mut dangling_ep: BrainSnapshot = BrainSnapshot::default();
    dangling_ep.set_last_episode_id(Some(99));
    assert_eq!(
        EngramCodec::encode(&dangling_ep),
        Err(EngramError::UnknownEpisode(99))
    );
    let mut dangling_sym: BrainSnapshot = BrainSnapshot::default();
    let mut ep: Episode = Episode::default();
    ep.set_id(0)
        .set_pattern(Sdr::empty(dangling_sym.get_config().get_sdr().get_width()))
        .set_payload(EpisodePayload::Symbol(5));
    dangling_sym.set_hippocampus(HippocampusState::new(1, vec![ep]));
    assert_eq!(
        EngramCodec::encode(&dangling_sym),
        Err(EngramError::UnknownSymbol(5))
    );
    let mut bad_cfg: BrainSnapshot = BrainSnapshot::default();
    bad_cfg.get_mut_config().set_sdr(SdrConfig::new(0, 0, 0));
    assert!(matches!(
        EngramCodec::encode(&bad_cfg),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut bad_concept: BrainSnapshot = BrainSnapshot::default();
    let mut orphan: ConceptAssembly = ConceptAssembly::default();
    orphan
        .set_id(0)
        .set_level(0)
        .set_parent_id(Some(77))
        .set_bit_support(vec![BitWeight::new(1, 10)]);
    bad_concept.set_neocortex(NeocortexState::new(1, vec![orphan], Vec::new(), Vec::new()));
    assert_eq!(
        EngramCodec::encode(&bad_concept),
        Err(EngramError::UnknownConcept(77))
    );
}

#[test]
fn codec_motif_pool_deduplicates_and_kg_stays_under_budget_and_rejects_bad_motif_utf8() {
    let mut pooled: BrainSnapshot = BrainSnapshot::default();
    let mut distinct: BrainSnapshot = BrainSnapshot::default();
    let mut pooled_segs: Vec<DendriticSegment> = Vec::new();
    let mut distinct_segs: Vec<DendriticSegment> = Vec::new();
    for idx in 0..64u32 {
        let shared_syn: Vec<Synapse> = (0..12u16)
            .map(|k: u16| Synapse::new(k * 7 + 1, 140))
            .collect();
        let unique_syn: Vec<Synapse> = (0..12u16)
            .map(|k: u16| Synapse::new((idx as u16) * 20 + k * 2 + 1, 140))
            .collect();
        pooled_segs.push(DendriticSegment::new(
            idx + 1,
            idx as u16,
            SegmentKind::Distal,
            0,
            shared_syn,
        ));
        distinct_segs.push(DendriticSegment::new(
            idx + 1,
            idx as u16,
            SegmentKind::Distal,
            0,
            unique_syn,
        ));
    }
    pooled
        .get_mut_cortex()
        .set_next_segment_id(65)
        .set_distal_segments(pooled_segs);
    distinct
        .get_mut_cortex()
        .set_next_segment_id(65)
        .set_distal_segments(distinct_segs);
    let pooled_bytes: Vec<u8> = EngramCodec::encode(&pooled).unwrap();
    let distinct_bytes: Vec<u8> = EngramCodec::encode(&distinct).unwrap();
    assert!(pooled_bytes.len() * 2 < distinct_bytes.len());
    let mut kg: BrainSnapshot = BrainSnapshot::default();
    let mut lex: Lexicon = Lexicon::empty();
    let rel: u32 = lex.intern("rel", EncodingMode::Symbol);
    let mut facts: Vec<SemanticFact> = Vec::new();
    for idx in 0..100u32 {
        let s: u32 = lex.intern(&format!("entity_{idx}"), EncodingMode::Symbol);
        let o: u32 = lex.intern(&format!("value_{idx}"), EncodingMode::Symbol);
        facts.push(SemanticFact::new(s, rel, o, 9_000, 1, FactStatus::Observed));
    }
    kg.set_lexicon(lex)
        .set_neocortex(NeocortexState::new(0, Vec::new(), facts, Vec::new()));
    let kg_bytes: Vec<u8> = EngramCodec::encode(&kg).unwrap();
    assert!(kg_bytes.len() <= 8_192);
    let mut bad_utf8: BrainSnapshot = BrainSnapshot::default();
    bad_utf8
        .get_mut_lexicon()
        .intern("ab", EncodingMode::Symbol);
    let mut utf8_bytes: Vec<u8> = EngramCodec::encode(&bad_utf8).unwrap();
    let pos: usize = utf8_bytes
        .windows(2)
        .position(|w: &[u8]| w == b"ab")
        .unwrap();
    utf8_bytes[pos] = 0xFF;
    let new_crc: u32 = Crc32::checksum_pair(&utf8_bytes[..12], &utf8_bytes[16..]);
    utf8_bytes[12..16].copy_from_slice(&new_crc.to_le_bytes());
    assert_eq!(
        EngramCodec::decode(&utf8_bytes),
        Err(EngramError::InvalidUtf8)
    );
    let mut one_seg: BrainSnapshot = BrainSnapshot::default();
    one_seg
        .get_mut_cortex()
        .set_next_segment_id(2)
        .set_distal_segments(vec![DendriticSegment::new(
            1,
            0,
            SegmentKind::Distal,
            0,
            vec![Synapse::new(0, 140)],
        )]);
    let mut motif_bytes: Vec<u8> = EngramCodec::encode(&one_seg).unwrap();
    let tail_idx: usize = motif_bytes.len() - 8;
    motif_bytes[tail_idx] = 9;
    let motif_crc: u32 = Crc32::checksum_pair(&motif_bytes[..12], &motif_bytes[16..]);
    motif_bytes[12..16].copy_from_slice(&motif_crc.to_le_bytes());
    assert_eq!(
        EngramCodec::decode(&motif_bytes),
        Err(EngramError::UnknownMotif(9))
    );
}

fn frame_test_payload(payload: &[u8]) -> Vec<u8> {
    let mut out: CodecWriter = CodecWriter::with_capacity(ENGRAM_HEADER_LEN + payload.len());
    out.write_bytes(&ENGRAM_MAGIC);
    out.write_u16_le(ENGRAM_VERSION);
    out.write_u16_le(ENGRAM_FLAGS);
    out.write_u32_le(payload.len() as u32);
    let crc: u32 = Crc32::checksum_pair(&out.get_buffer()[..12], payload);
    out.write_u32_le(crc);
    out.write_bytes(payload);
    out.into_bytes()
}

fn encoded_prefix_with_config(config: BrainConfig) -> (Vec<u8>, CodecBreakdown) {
    let mut snap: BrainSnapshot = BrainSnapshot::default();
    snap.set_config(config);
    let bytes: Vec<u8> = EngramCodec::encode(&snap).unwrap();
    let breakdown: CodecBreakdown = EngramCodec::inspect(&bytes).unwrap();
    (bytes[ENGRAM_HEADER_LEN..].to_vec(), breakdown)
}

#[test]
fn codec_rejects_oversized_section_counts_and_accepts_minimal_records() {
    let (base_payload, bd): (Vec<u8>, CodecBreakdown) =
        encoded_prefix_with_config(BrainConfig::default());
    let lex_off: usize = (bd.get_config_bytes() + bd.get_state_bytes()) as usize;
    let hip_off: usize = lex_off + (bd.get_lexicon_bytes() as usize);
    let neo_off: usize = hip_off + (bd.get_hippocampus_bytes() as usize);
    let ctx_off: usize = neo_off + (bd.get_neocortex_bytes() as usize);
    let truncated_cases: [(usize, Vec<u8>, usize, usize); 7] = [
        (lex_off, Vec::new(), 10, 19),
        (hip_off, vec![0], 2, 15),
        (neo_off, vec![0], 2, 13),
        (neo_off, vec![0, 0], 2, 11),
        (neo_off, vec![0, 0, 0], 2, 9),
        (ctx_off, vec![0; 10], 10, 19),
        (ctx_off, vec![0; 11], 3, 17),
    ];
    for (offset, prefix, count, trailing_zeros) in truncated_cases {
        let mut w: CodecWriter = CodecWriter::empty();
        w.write_bytes(&base_payload[..offset]);
        w.write_bytes(&prefix);
        w.write_usize_varint(count);
        w.write_bytes(&vec![0_u8; trailing_zeros]);
        let framed: Vec<u8> = frame_test_payload(w.get_buffer());
        assert_eq!(
            EngramCodec::decode(&framed),
            Err(EngramError::UnexpectedEof)
        );
    }
    let mut minimal: BrainSnapshot = BrainSnapshot::default();
    let width: u16 = minimal.get_config().get_sdr().get_width();
    let mut min_ep: Episode = Episode::default();
    min_ep
        .set_id(0)
        .set_timestamp(0)
        .set_pattern(Sdr::empty(width))
        .set_payload(EpisodePayload::Raw)
        .set_salience_bps(0)
        .set_reward_sum_bps(0);
    minimal.set_hippocampus(HippocampusState::new(1, vec![min_ep]));
    let mut min_concept: ConceptAssembly = ConceptAssembly::default();
    min_concept
        .set_id(0)
        .set_level(0)
        .set_prototype(Sdr::empty(width))
        .set_bit_support(Vec::new())
        .set_member_count(0)
        .set_activation_count(0)
        .set_strength_bps(0);
    minimal.set_neocortex(NeocortexState::new(
        1,
        vec![min_concept],
        Vec::new(),
        Vec::new(),
    ));
    let min_bytes: Vec<u8> = EngramCodec::encode(&minimal).unwrap();
    let min_bd: CodecBreakdown = EngramCodec::inspect(&min_bytes).unwrap();
    assert_eq!(min_bd.get_hippocampus_bytes(), 10);
    assert_eq!(min_bd.get_neocortex_bytes(), 11);
    assert_eq!(EngramCodec::decode(&min_bytes).unwrap(), minimal);
    assert_eq!(
        EngramCodec::encode(&BrainSnapshot::default())
            .unwrap()
            .len(),
        134
    );
}

#[test]
fn codec_rejects_motif_amplification_bomb_cortex_caps_and_reward_baseline() {
    let mut tight_cfg: BrainConfig = BrainConfig::default();
    tight_cfg.get_mut_cortex().set_max_segments(16);
    tight_cfg.get_mut_cortex().set_max_synapses_per_segment(16);
    let (tight_payload, tight_bd): (Vec<u8>, CodecBreakdown) =
        encoded_prefix_with_config(tight_cfg);
    let tight_ctx_off: usize = (tight_bd.get_config_bytes()
        + tight_bd.get_state_bytes()
        + tight_bd.get_lexicon_bytes()
        + tight_bd.get_hippocampus_bytes()
        + tight_bd.get_neocortex_bytes()) as usize;
    let mut huge_motif: CodecWriter = CodecWriter::empty();
    huge_motif.write_bytes(&tight_payload[..tight_ctx_off]);
    huge_motif.write_u32_varint(1);
    huge_motif.write_u64_varint(0);
    huge_motif.write_u64_le(0);
    huge_motif.write_usize_varint(1);
    let cells_16k: Vec<u16> = (0..16_384_u16).collect();
    huge_motif.write_delta_u16(&cells_16k, 16_384).unwrap();
    huge_motif.write_usize_varint(1);
    huge_motif.write_u32_varint(0);
    huge_motif.write_u16_varint(0);
    huge_motif.write_u32_varint(0);
    huge_motif.write_i8(0);
    huge_motif.write_u8(0);
    huge_motif.write_u8(140);
    huge_motif.write_bytes(&[0_u8; 4]);
    let huge_framed: Vec<u8> = frame_test_payload(huge_motif.get_buffer());
    assert!(matches!(
        EngramCodec::decode(&huge_framed),
        Err(EngramError::CorruptData(_))
    ));
    let mut bomb_cfg: BrainConfig = BrainConfig::default();
    bomb_cfg
        .get_mut_cortex()
        .set_max_synapses_per_segment(16_384)
        .set_max_segments(1_000)
        .set_max_segments_per_cell(1_000);
    let (bomb_payload, bomb_bd): (Vec<u8>, CodecBreakdown) = encoded_prefix_with_config(bomb_cfg);
    let bomb_ctx_off: usize = (bomb_bd.get_config_bytes()
        + bomb_bd.get_state_bytes()
        + bomb_bd.get_lexicon_bytes()
        + bomb_bd.get_hippocampus_bytes()
        + bomb_bd.get_neocortex_bytes()) as usize;
    let mut bomb: CodecWriter = CodecWriter::empty();
    bomb.write_bytes(&bomb_payload[..bomb_ctx_off]);
    bomb.write_u32_varint(65);
    bomb.write_u64_varint(0);
    bomb.write_u64_le(0);
    bomb.write_usize_varint(1);
    bomb.write_delta_u16(&cells_16k, 16_384).unwrap();
    bomb.write_usize_varint(65);
    for idx in 0..65_u32 {
        bomb.write_u32_varint(idx);
        bomb.write_u16_varint(if idx == 0 { 0 } else { 1 });
        bomb.write_u32_varint(0);
        bomb.write_i8(0);
        bomb.write_u8(0);
        bomb.write_u8(140);
    }
    bomb.write_bytes(&[0_u8; 4]);
    let bomb_framed: Vec<u8> = frame_test_payload(bomb.get_buffer());
    assert!(matches!(
        EngramCodec::decode(&bomb_framed),
        Err(EngramError::CorruptData(_))
    ));
    let mut bomb_snap: BrainSnapshot = BrainSnapshot::default();
    bomb_snap.set_config(bomb_cfg);
    let syn_16k: Vec<Synapse> = (0..16_384_u16).map(|c: u16| Synapse::new(c, 140)).collect();
    let bomb_segs: Vec<DendriticSegment> = (0..65_u32)
        .map(|idx: u32| {
            DendriticSegment::new(idx, idx as u16, SegmentKind::Distal, 0, syn_16k.clone())
        })
        .collect();
    bomb_snap
        .get_mut_cortex()
        .set_next_segment_id(65)
        .set_distal_segments(bomb_segs);
    assert!(matches!(
        EngramCodec::encode(&bomb_snap),
        Err(EngramError::CorruptData(_))
    ));
    let mut cap_cfg: BrainConfig = BrainConfig::default();
    cap_cfg
        .get_mut_cortex()
        .set_max_segments(4)
        .set_max_segments_per_cell(2);
    let (cap_payload, cap_bd): (Vec<u8>, CodecBreakdown) = encoded_prefix_with_config(cap_cfg);
    let cap_ctx_off: usize = (cap_bd.get_config_bytes()
        + cap_bd.get_state_bytes()
        + cap_bd.get_lexicon_bytes()
        + cap_bd.get_hippocampus_bytes()
        + cap_bd.get_neocortex_bytes()) as usize;
    let mut sum_over: CodecWriter = CodecWriter::empty();
    sum_over.write_bytes(&cap_payload[..cap_ctx_off]);
    sum_over.write_u32_varint(5);
    sum_over.write_u64_varint(0);
    sum_over.write_u64_le(0);
    sum_over.write_usize_varint(1);
    sum_over.write_delta_u16(&[0], 16_384).unwrap();
    sum_over.write_usize_varint(3);
    for idx in 0..3_u32 {
        sum_over.write_u32_varint(idx);
        sum_over.write_u16_varint(if idx == 0 { 0 } else { 1 });
        sum_over.write_u32_varint(0);
        sum_over.write_i8(0);
        sum_over.write_u8(0);
        sum_over.write_u8(140);
    }
    sum_over.write_usize_varint(2);
    for idx in 0..2_u32 {
        sum_over.write_u32_varint(3 + idx);
        sum_over.write_u16_varint(if idx == 0 { 0 } else { 1 });
        sum_over.write_u32_varint(0);
        sum_over.write_i8(0);
        sum_over.write_u8(0);
        sum_over.write_u8(140);
    }
    sum_over.write_bytes(&[0_u8; 3]);
    assert!(matches!(
        EngramCodec::decode(&frame_test_payload(sum_over.get_buffer())),
        Err(EngramError::CorruptData(_))
    ));
    let mut cell_over: CodecWriter = CodecWriter::empty();
    cell_over.write_bytes(&cap_payload[..cap_ctx_off]);
    cell_over.write_u32_varint(3);
    cell_over.write_u64_varint(0);
    cell_over.write_u64_le(0);
    cell_over.write_usize_varint(1);
    cell_over.write_delta_u16(&[0], 16_384).unwrap();
    cell_over.write_usize_varint(3);
    for idx in 0..3_u32 {
        cell_over.write_u32_varint(idx);
        cell_over.write_u16_varint(0);
        cell_over.write_u32_varint(0);
        cell_over.write_i8(0);
        cell_over.write_u8(0);
        cell_over.write_u8(140);
    }
    cell_over.write_bytes(&[0_u8; 4]);
    assert!(matches!(
        EngramCodec::decode(&frame_test_payload(cell_over.get_buffer())),
        Err(EngramError::CorruptData(_))
    ));
    let mut apical_oob: CodecWriter = CodecWriter::empty();
    apical_oob.write_bytes(&cap_payload[..cap_ctx_off]);
    apical_oob.write_u32_varint(1);
    apical_oob.write_u64_varint(0);
    apical_oob.write_u64_le(0);
    apical_oob.write_usize_varint(1);
    apical_oob.write_delta_u16(&[2_048], 16_384).unwrap();
    apical_oob.write_usize_varint(0);
    apical_oob.write_usize_varint(1);
    apical_oob.write_u32_varint(0);
    apical_oob.write_u16_varint(0);
    apical_oob.write_u32_varint(0);
    apical_oob.write_i8(0);
    apical_oob.write_u8(0);
    apical_oob.write_u8(140);
    apical_oob.write_bytes(&[0_u8; 3]);
    assert_eq!(
        EngramCodec::decode(&frame_test_payload(apical_oob.get_buffer())),
        Err(EngramError::BitOutOfRange {
            bit: 2_048,
            width: 2_048,
        })
    );
    let mut one_seg_cfg: BrainConfig = BrainConfig::default();
    one_seg_cfg.get_mut_cortex().set_max_segments(1);
    let (one_payload, one_bd): (Vec<u8>, CodecBreakdown) = encoded_prefix_with_config(one_seg_cfg);
    let one_ctx_off: usize = (one_bd.get_config_bytes()
        + one_bd.get_state_bytes()
        + one_bd.get_lexicon_bytes()
        + one_bd.get_hippocampus_bytes()
        + one_bd.get_neocortex_bytes()) as usize;
    let mut too_many_motifs: CodecWriter = CodecWriter::empty();
    too_many_motifs.write_bytes(&one_payload[..one_ctx_off]);
    too_many_motifs.write_u32_varint(0);
    too_many_motifs.write_u64_varint(0);
    too_many_motifs.write_u64_le(0);
    too_many_motifs.write_usize_varint(2);
    too_many_motifs.write_delta_u16(&[0], 16_384).unwrap();
    too_many_motifs.write_delta_u16(&[1], 16_384).unwrap();
    too_many_motifs.write_bytes(&[0_u8; 5]);
    assert!(matches!(
        EngramCodec::decode(&frame_test_payload(too_many_motifs.get_buffer())),
        Err(EngramError::CorruptData(_))
    ));
    let mut ok_neg: BrainSnapshot = BrainSnapshot::default();
    ok_neg.set_reward_baseline_bps(-10_000);
    let ok_neg_bytes: Vec<u8> = EngramCodec::encode(&ok_neg).unwrap();
    assert_eq!(
        EngramCodec::decode(&ok_neg_bytes)
            .unwrap()
            .get_reward_baseline_bps(),
        -10_000
    );
    let mut ok_pos: BrainSnapshot = BrainSnapshot::default();
    ok_pos.set_reward_baseline_bps(10_000);
    assert!(EngramCodec::encode(&ok_pos).is_ok());
    for bad in [-10_001_i16, 10_001_i16, i16::MIN, i16::MAX] {
        let mut snap: BrainSnapshot = BrainSnapshot::default();
        snap.set_reward_baseline_bps(bad);
        assert!(matches!(
            EngramCodec::encode(&snap),
            Err(EngramError::CorruptData(_))
        ));
        let (base_p, base_b): (Vec<u8>, CodecBreakdown) =
            encoded_prefix_with_config(BrainConfig::default());
        let cfg_len: usize = base_b.get_config_bytes() as usize;
        let state_end: usize = cfg_len + (base_b.get_state_bytes() as usize);
        let mut w: CodecWriter = CodecWriter::empty();
        w.write_bytes(&base_p[..cfg_len]);
        w.write_u64_varint(0);
        w.write_u64_le(0x454E_4752_414D_0001);
        w.write_i16_zigzag(bad);
        w.write_u16_varint(5_000);
        w.write_u16_varint(2_000);
        w.write_i16_zigzag(0);
        w.write_bool(false);
        w.write_bytes(&base_p[state_end..]);
        assert!(matches!(
            EngramCodec::decode(&frame_test_payload(w.get_buffer())),
            Err(EngramError::CorruptData(_))
        ));
    }
}

#[test]
fn codec_rejects_dangling_concept_label_and_unreferenced_motifs() {
    let mut bad_lbl_snap: BrainSnapshot = BrainSnapshot::default();
    let mut concept: ConceptAssembly = ConceptAssembly::default();
    concept
        .set_id(0)
        .set_level(0)
        .set_label_id(Some(999))
        .set_bit_support(vec![BitWeight::new(1, 10)]);
    bad_lbl_snap.set_neocortex(NeocortexState::new(
        1,
        vec![concept],
        Vec::new(),
        Vec::new(),
    ));
    assert_eq!(
        EngramCodec::encode(&bad_lbl_snap),
        Err(EngramError::UnknownSymbol(999))
    );
    let (base_p, base_b): (Vec<u8>, CodecBreakdown) =
        encoded_prefix_with_config(BrainConfig::default());
    let neo_off: usize = (base_b.get_config_bytes()
        + base_b.get_state_bytes()
        + base_b.get_lexicon_bytes()
        + base_b.get_hippocampus_bytes()) as usize;
    let ctx_off: usize = neo_off + (base_b.get_neocortex_bytes() as usize);
    let mut bad_lbl_w: CodecWriter = CodecWriter::empty();
    bad_lbl_w.write_bytes(&base_p[..neo_off]);
    bad_lbl_w.write_u32_varint(1);
    bad_lbl_w.write_usize_varint(1);
    bad_lbl_w.write_u32_varint(0);
    bad_lbl_w.write_u8(0);
    bad_lbl_w.write_u8(0x01);
    bad_lbl_w.write_u32_varint(999);
    bad_lbl_w.write_u32_varint(1);
    bad_lbl_w.write_u32_varint(0);
    bad_lbl_w.write_u16_varint(5_000);
    bad_lbl_w.write_delta_u16(&[1], 2_048).unwrap();
    bad_lbl_w.write_u8(10);
    bad_lbl_w.write_usize_varint(0);
    bad_lbl_w.write_usize_varint(0);
    bad_lbl_w.write_bytes(&base_p[ctx_off..]);
    assert_eq!(
        EngramCodec::decode(&frame_test_payload(bad_lbl_w.get_buffer())),
        Err(EngramError::UnknownSymbol(999))
    );
    let mut unused_one: CodecWriter = CodecWriter::empty();
    unused_one.write_bytes(&base_p[..ctx_off]);
    unused_one.write_bytes(&[0_u8; 10]);
    unused_one.write_usize_varint(1);
    unused_one.write_delta_u16(&[0, 1, 2], 16_384).unwrap();
    unused_one.write_bytes(&[0_u8; 5]);
    let unused_framed: Vec<u8> = frame_test_payload(unused_one.get_buffer());
    assert_eq!(unused_framed.len(), 138);
    assert!(matches!(
        EngramCodec::decode(&unused_framed),
        Err(EngramError::CorruptData(_))
    ));
    let mut unused_second: CodecWriter = CodecWriter::empty();
    unused_second.write_bytes(&base_p[..ctx_off]);
    unused_second.write_u32_varint(1);
    unused_second.write_u64_varint(0);
    unused_second.write_u64_le(0);
    unused_second.write_usize_varint(2);
    unused_second.write_delta_u16(&[0], 16_384).unwrap();
    unused_second.write_delta_u16(&[1], 16_384).unwrap();
    unused_second.write_usize_varint(1);
    unused_second.write_u32_varint(0);
    unused_second.write_u16_varint(0);
    unused_second.write_u32_varint(0);
    unused_second.write_i8(0);
    unused_second.write_u8(0);
    unused_second.write_u8(140);
    unused_second.write_bytes(&[0_u8; 4]);
    assert!(matches!(
        EngramCodec::decode(&frame_test_payload(unused_second.get_buffer())),
        Err(EngramError::CorruptData(_))
    ));
    let mut used_both: CodecWriter = CodecWriter::empty();
    used_both.write_bytes(&base_p[..ctx_off]);
    used_both.write_u32_varint(2);
    used_both.write_u64_varint(0);
    used_both.write_u64_le(0);
    used_both.write_usize_varint(2);
    used_both.write_delta_u16(&[0], 16_384).unwrap();
    used_both.write_delta_u16(&[1], 16_384).unwrap();
    used_both.write_usize_varint(1);
    used_both.write_u32_varint(0);
    used_both.write_u16_varint(0);
    used_both.write_u32_varint(0);
    used_both.write_i8(0);
    used_both.write_u8(0);
    used_both.write_u8(140);
    used_both.write_usize_varint(1);
    used_both.write_u32_varint(1);
    used_both.write_u16_varint(0);
    used_both.write_u32_varint(1);
    used_both.write_i8(0);
    used_both.write_u8(0);
    used_both.write_u8(140);
    used_both.write_bytes(&[0_u8; 3]);
    let used_framed: Vec<u8> = frame_test_payload(used_both.get_buffer());
    let decoded: BrainSnapshot = EngramCodec::decode(&used_framed).unwrap();
    assert_eq!(EngramCodec::encode(&decoded).unwrap(), used_framed);
}

#[test]
fn codec_rejects_bad_modulator_oversized_payload_and_roundtrips_multiple_rules() {
    let bad_mods: [NeuromodulatorState; 4] = [
        NeuromodulatorState::new(10_001, 0, 0),
        NeuromodulatorState::new(0, 10_001, 0),
        NeuromodulatorState::new(0, 0, -10_001),
        NeuromodulatorState::new(0, 0, 10_001),
    ];
    for modulator in bad_mods {
        let mut snap: BrainSnapshot = BrainSnapshot::default();
        snap.set_modulator(modulator);
        assert!(matches!(
            EngramCodec::encode(&snap),
            Err(EngramError::CorruptData(ref msg)) if msg.contains("neuromodulator")
        ));
    }
    let mut lexicon: Lexicon = Lexicon::empty();
    let r0: u32 = lexicon.intern("r0", EncodingMode::Symbol);
    let r1: u32 = lexicon.intern("r1", EncodingMode::Symbol);
    let r2: u32 = lexicon.intern("r2", EncodingMode::Symbol);
    let rules: Vec<LearnedRule> = vec![
        LearnedRule::new(r0, r1, r2, 3, 7_000),
        LearnedRule::new(r1, r2, r0, 5, 8_000),
    ];
    let mut multi_snap: BrainSnapshot = BrainSnapshot::default();
    multi_snap
        .set_lexicon(lexicon)
        .set_neocortex(NeocortexState::new(0, Vec::new(), Vec::new(), rules));
    let encoded: Vec<u8> = EngramCodec::encode(&multi_snap).unwrap();
    let decoded: BrainSnapshot = EngramCodec::decode(&encoded).unwrap();
    assert_eq!(decoded, multi_snap);
    let mut huge_lex: Lexicon = Lexicon::empty();
    let _: u32 = huge_lex.intern(&"a".repeat(MAX_PAYLOAD_LEN + 1), EncodingMode::Text);
    let mut huge_snap: BrainSnapshot = BrainSnapshot::default();
    huge_snap.set_lexicon(huge_lex);
    assert!(matches!(
        EngramCodec::encode(&huge_snap),
        Err(EngramError::PayloadTooLarge(_))
    ));
}

fn write_test_episode(w: &mut CodecWriter, delta: u32, flags: u8, reward: i64) {
    w.write_u32_varint(delta);
    w.write_u64_varint(0);
    w.write_u8(flags);
    w.write_u16_varint(0);
    w.write_i64_zigzag(reward);
    w.write_u32_varint(0);
    w.write_u32_varint(0);
    w.write_u8(0);
}

fn write_test_concept(w: &mut CodecWriter, delta: u32, flags: u8) {
    w.write_u32_varint(delta);
    w.write_u8(0);
    w.write_u8(flags);
    w.write_u32_varint(1);
    w.write_u32_varint(0);
    w.write_u16_varint(0);
    w.write_u8(0);
}

fn write_test_segment(
    w: &mut CodecWriter,
    id: u32,
    cell_delta: u16,
    motif_id: u32,
    perm_flag: u8,
    perms: &[u8],
) {
    w.write_u32_varint(id);
    w.write_u16_varint(cell_delta);
    w.write_u32_varint(motif_id);
    w.write_i8(0);
    w.write_u8(perm_flag);
    w.write_bytes(perms);
}

#[test]
fn codec_rejects_malformed_hippocampus_neocortex_and_cortex_streams() {
    let (base_p, base_b): (Vec<u8>, CodecBreakdown) =
        encoded_prefix_with_config(BrainConfig::default());
    let hip_off: usize = (base_b.get_config_bytes()
        + base_b.get_state_bytes()
        + base_b.get_lexicon_bytes()) as usize;
    let neo_off: usize = hip_off + (base_b.get_hippocampus_bytes() as usize);
    let ctx_off: usize = neo_off + (base_b.get_neocortex_bytes() as usize);
    let pad: [u8; 32] = [0_u8; 32];
    let hip_cases: [&[(u32, u8, i64)]; 4] = [
        &[(1, 0, 0), (0, 0, 0)],
        &[(u32::MAX, 0, 0), (1, 0, 0)],
        &[(0, 0, i64::from(i32::MAX) + 1)],
        &[(0, 6 << 4, 0)],
    ];
    let hip_needles: [&str; 4] = ["must increase", "overflow", "reward_sum_bps", "payload tag"];
    for (needle, eps) in hip_needles.into_iter().zip(hip_cases) {
        let mut w: CodecWriter = CodecWriter::empty();
        w.write_bytes(&base_p[..hip_off]);
        w.write_u32_varint(10);
        w.write_usize_varint(eps.len());
        for &(delta, flags, reward) in eps {
            write_test_episode(&mut w, delta, flags, reward);
        }
        w.write_bytes(&base_p[neo_off..]);
        w.write_bytes(&pad);
        assert!(matches!(
            EngramCodec::decode(&frame_test_payload(w.get_buffer())),
            Err(EngramError::CorruptData(ref msg)) if msg.contains(needle)
        ));
    }
    let con_cases: [(&str, &[(u32, u8)]); 3] = [
        ("must increase", &[(1, 0), (0, 0)]),
        ("overflow", &[(u32::MAX, 0), (1, 0)]),
        ("flags", &[(0, 0x04)]),
    ];
    for (needle, cons) in con_cases {
        let mut w: CodecWriter = CodecWriter::empty();
        w.write_bytes(&base_p[..neo_off]);
        w.write_u32_varint(10);
        w.write_usize_varint(cons.len());
        for &(delta, flags) in cons {
            write_test_concept(&mut w, delta, flags);
        }
        w.write_bytes(&pad);
        assert!(matches!(
            EngramCodec::decode(&frame_test_payload(w.get_buffer())),
            Err(EngramError::CorruptData(ref msg)) if msg.contains(needle)
        ));
    }
    let fact_cases: [&[(u32, u32, u32)]; 2] =
        [&[(u32::MAX, 0, 0), (1, 0, 0)], &[(0, 1, 2), (0, 1, 2)]];
    let fact_needles: [&str; 2] = ["overflow", "must increase"];
    for (needle, facts) in fact_needles.into_iter().zip(fact_cases) {
        let mut w: CodecWriter = CodecWriter::empty();
        w.write_bytes(&base_p[..neo_off]);
        w.write_u32_varint(0);
        w.write_usize_varint(0);
        w.write_usize_varint(facts.len());
        for &(delta, rel, obj) in facts {
            w.write_u32_varint(delta);
            w.write_u32_varint(rel);
            w.write_u32_varint(obj);
            w.write_u16_varint(5_000);
            w.write_u32_varint(1);
            w.write_u8(0);
        }
        w.write_bytes(&pad);
        assert!(matches!(
            EngramCodec::decode(&frame_test_payload(w.get_buffer())),
            Err(EngramError::CorruptData(ref msg)) if msg.contains(needle)
        ));
    }
    let rule_cases: [&[(u32, u32, u32)]; 2] =
        [&[(u32::MAX, 0, 0), (1, 0, 0)], &[(0, 1, 2), (0, 1, 2)]];
    let rule_needles: [&str; 2] = ["overflow", "must increase"];
    for (needle, rules) in rule_needles.into_iter().zip(rule_cases) {
        let mut w: CodecWriter = CodecWriter::empty();
        w.write_bytes(&base_p[..neo_off]);
        w.write_u32_varint(0);
        w.write_usize_varint(0);
        w.write_usize_varint(0);
        w.write_usize_varint(rules.len());
        for &(delta, second, inferred) in rules {
            w.write_u32_varint(delta);
            w.write_u32_varint(second);
            w.write_u32_varint(inferred);
            w.write_u32_varint(1);
            w.write_u16_varint(5_000);
        }
        w.write_bytes(&pad);
        assert!(matches!(
            EngramCodec::decode(&frame_test_payload(w.get_buffer())),
            Err(EngramError::CorruptData(ref msg)) if msg.contains(needle)
        ));
    }
    let mut empty_motif: CodecWriter = CodecWriter::empty();
    empty_motif.write_bytes(&base_p[..ctx_off]);
    empty_motif.write_u32_varint(10);
    empty_motif.write_u64_varint(0);
    empty_motif.write_u64_le(0);
    empty_motif.write_usize_varint(1);
    empty_motif.write_u8(0);
    empty_motif.write_bytes(&pad);
    assert!(matches!(
        EngramCodec::decode(&frame_test_payload(empty_motif.get_buffer())),
        Err(EngramError::CorruptData(ref msg)) if msg.contains("no synapses")
    ));
    let mut dup_motif: CodecWriter = CodecWriter::empty();
    dup_motif.write_bytes(&base_p[..ctx_off]);
    dup_motif.write_u32_varint(10);
    dup_motif.write_u64_varint(0);
    dup_motif.write_u64_le(0);
    dup_motif.write_usize_varint(2);
    dup_motif.write_delta_u16(&[1], 16_384).unwrap();
    dup_motif.write_delta_u16(&[0], 16_384).unwrap();
    dup_motif.write_bytes(&pad);
    assert!(matches!(
        EngramCodec::decode(&frame_test_payload(dup_motif.get_buffer())),
        Err(EngramError::CorruptData(ref msg)) if msg.contains("must increase")
    ));
    let mut cell_oor: CodecWriter = CodecWriter::empty();
    cell_oor.write_bytes(&base_p[..ctx_off]);
    cell_oor.write_u32_varint(10);
    cell_oor.write_u64_varint(0);
    cell_oor.write_u64_le(0);
    cell_oor.write_usize_varint(1);
    cell_oor.write_delta_u16(&[0], 16_384).unwrap();
    cell_oor.write_usize_varint(1);
    write_test_segment(&mut cell_oor, 0, 16_384, 0, 0, &[140]);
    cell_oor.write_bytes(&pad);
    assert_eq!(
        EngramCodec::decode(&frame_test_payload(cell_oor.get_buffer())),
        Err(EngramError::CellOutOfRange {
            cell: 16_384,
            total: 16_384,
        })
    );
    let seg_needles: [&str; 4] = [
        "overflow",
        "must increase",
        "non-canonical",
        "permanence flag",
    ];
    let seg_motifs: [&[u16]; 4] = [&[0], &[0], &[0, 1], &[0]];
    let seg_0: [(u32, u16, u8, &[u8]); 2] = [(0, 1, 0, &[140]), (1, u16::MAX, 0, &[140])];
    let seg_1: [(u32, u16, u8, &[u8]); 2] = [(2, 0, 0, &[140]), (1, 0, 0, &[140])];
    let seg_2: [(u32, u16, u8, &[u8]); 1] = [(0, 0, 1, &[140, 140])];
    let seg_3: [(u32, u16, u8, &[u8]); 1] = [(0, 0, 2, &[140])];
    for (idx, segs) in [
        seg_0.as_slice(),
        seg_1.as_slice(),
        seg_2.as_slice(),
        seg_3.as_slice(),
    ]
    .into_iter()
    .enumerate()
    {
        let needle: &str = seg_needles[idx];
        let motif: &[u16] = seg_motifs[idx];
        let mut w: CodecWriter = CodecWriter::empty();
        w.write_bytes(&base_p[..ctx_off]);
        w.write_u32_varint(10);
        w.write_u64_varint(0);
        w.write_u64_le(0);
        w.write_usize_varint(1);
        w.write_delta_u16(motif, 16_384).unwrap();
        w.write_usize_varint(segs.len());
        for &(id, cell_delta, perm_flag, perms) in segs {
            write_test_segment(&mut w, id, cell_delta, 0, perm_flag, perms);
        }
        w.write_bytes(&pad);
        assert!(matches!(
            EngramCodec::decode(&frame_test_payload(w.get_buffer())),
            Err(EngramError::CorruptData(ref msg)) if msg.contains(needle)
        ));
    }
}
