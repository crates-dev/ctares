use super::*;

/// Canonical `.eng` encoding, decoding, header inspection, and section breakdown methods.
impl EngramCodec {
    /// Parses and validates only the 16-byte `.eng` snapshot header prefix.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice containing at least 16 header bytes.
    ///
    /// # Returns
    ///
    /// - `EngramResult<CodecHeader>` - Validated header or format/length error.
    pub fn read_header(bytes: &[u8]) -> EngramResult<CodecHeader> {
        if bytes.len() < ENGRAM_HEADER_LEN {
            return Err(EngramError::UnexpectedEof);
        }
        let mut reader: CodecReader<'_> = CodecReader::from_slice(&bytes[..ENGRAM_HEADER_LEN]);
        let magic: &[u8] = reader.read_exact(ENGRAM_MAGIC.len())?;
        if magic != ENGRAM_MAGIC {
            return Err(EngramError::InvalidMagic);
        }
        let version: u16 = reader.read_u16_le()?;
        if version != ENGRAM_VERSION {
            return Err(EngramError::UnsupportedVersion(version));
        }
        let flags: u16 = reader.read_u16_le()?;
        if flags != ENGRAM_FLAGS {
            return Err(EngramError::UnsupportedFlags(flags));
        }
        let payload_len: u32 = reader.read_u32_le()?;
        if (payload_len as usize) > MAX_PAYLOAD_LEN {
            return Err(EngramError::PayloadTooLarge(payload_len as usize));
        }
        let crc32: u32 = reader.read_u32_le()?;
        Ok(CodecHeader::new(version, flags, payload_len, crc32))
    }

    /// Validates, canonicalizes, and encodes a [`BrainSnapshot`] into canonical `.eng` bytes.
    ///
    /// # Arguments
    ///
    /// - `&BrainSnapshot` - Snapshot to validate and serialize.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Vec<u8>>` - Canonical binary `.eng` buffer or validation error.
    pub fn encode(snapshot: &BrainSnapshot) -> EngramResult<Vec<u8>> {
        let config: &BrainConfig = snapshot.get_config();
        config.validate()?;
        let modulator: &NeuromodulatorState = snapshot.get_modulator();
        Self::validate_modulator(modulator)?;
        Self::validate_reward_baseline(snapshot.get_reward_baseline_bps())?;
        let lexicon: Lexicon = Lexicon::from_entries(snapshot.get_lexicon().get_entries().clone())?;
        let sdr_cfg: SdrConfig = *config.get_sdr();
        let hip_store: Hippocampus = Hippocampus::from_state(
            sdr_cfg,
            *config.get_hippocampus(),
            snapshot.get_hippocampus().clone(),
        )?;
        let neo_store: Neocortex = Neocortex::from_state(
            sdr_cfg,
            *config.get_neocortex(),
            snapshot.get_neocortex().clone(),
        )?;
        let cortex_store: Cortex = Cortex::from_state(
            sdr_cfg,
            *config.get_cortex(),
            *config.get_neuromod(),
            snapshot.get_cortex().clone(),
        )?;
        let hip_state: HippocampusState = hip_store.to_state();
        let neo_state: NeocortexState = neo_store.to_state();
        let cortex_state: CortexState = cortex_store.to_state();
        let last_ep: Option<u32> = snapshot.get_last_episode_id();
        Self::validate_cross_refs(
            lexicon.len() as u32,
            last_ep,
            &hip_store,
            &hip_state,
            &neo_state,
        )?;
        let width: u16 = sdr_cfg.get_width();
        let total_cells: u32 =
            u32::from(width) * u32::from(config.get_cortex().get_cells_per_column());
        let seg_count: usize = cortex_state
            .get_distal_segments()
            .len()
            .saturating_add(cortex_state.get_apical_segments().len());
        let est_cap: usize = EST_BASE_PAYLOAD_BYTES
            .saturating_add(lexicon.len().saturating_mul(EST_LEXICON_ENTRY_BYTES))
            .saturating_add(
                hip_state
                    .get_episodes()
                    .len()
                    .saturating_mul(EST_RECORD_BYTES),
            )
            .saturating_add(
                neo_state
                    .get_concepts()
                    .len()
                    .saturating_mul(EST_RECORD_BYTES),
            )
            .saturating_add(neo_state.get_facts().len().saturating_mul(EST_FACT_BYTES))
            .saturating_add(seg_count.saturating_mul(EST_SEGMENT_BYTES))
            .min(MAX_PAYLOAD_LEN);
        let mut payload: CodecWriter = CodecWriter::with_capacity(est_cap);
        Self::write_config(&mut payload, config);
        payload.write_u64_varint(snapshot.get_step_count());
        payload.write_u64_le(snapshot.get_rng_state());
        payload.write_i16_zigzag(snapshot.get_reward_baseline_bps());
        payload.write_u16_varint(modulator.get_ach_bps());
        payload.write_u16_varint(modulator.get_ne_bps());
        payload.write_i16_zigzag(modulator.get_da_bps());
        payload.write_bool(last_ep.is_some());
        if let Some(ep_id) = last_ep {
            payload.write_u32_varint(ep_id);
        }
        Self::write_lexicon(&mut payload, &lexicon);
        Self::write_hippocampus(&mut payload, &hip_state, width)?;
        Self::write_neocortex(&mut payload, &neo_state, width)?;
        Self::write_cortex(&mut payload, &cortex_state, total_cells)?;
        let payload_bytes: Vec<u8> = payload.into_bytes();
        if payload_bytes.len() > MAX_PAYLOAD_LEN {
            return Err(EngramError::PayloadTooLarge(payload_bytes.len()));
        }
        let mut out: CodecWriter =
            CodecWriter::with_capacity(ENGRAM_HEADER_LEN + payload_bytes.len());
        out.write_bytes(&ENGRAM_MAGIC);
        out.write_u16_le(ENGRAM_VERSION);
        out.write_u16_le(ENGRAM_FLAGS);
        out.write_u32_le(payload_bytes.len() as u32);
        let crc: u32 = Crc32::checksum_pair(&out.get_buffer()[..HEADER_CRC_OFFSET], &payload_bytes);
        out.write_u32_le(crc);
        out.write_bytes(&payload_bytes);
        Ok(out.into_bytes())
    }

    /// Validates header, CRC32, framing, and all structural invariants, returning a canonical snapshot.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Complete `.eng` snapshot byte slice.
    ///
    /// # Returns
    ///
    /// - `EngramResult<BrainSnapshot>` - Validated snapshot with rebuilt derived state, or error.
    pub fn decode(bytes: &[u8]) -> EngramResult<BrainSnapshot> {
        let (snapshot, _): (BrainSnapshot, CodecBreakdown) = Self::decode_with_breakdown(bytes)?;
        Ok(snapshot)
    }

    /// Validates an `.eng` snapshot and returns its exact per-section byte-size breakdown.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Complete `.eng` snapshot byte slice.
    ///
    /// # Returns
    ///
    /// - `EngramResult<CodecBreakdown>` - Exact byte breakdown summing to `bytes.len()`, or error.
    pub fn inspect(bytes: &[u8]) -> EngramResult<CodecBreakdown> {
        let (_, breakdown): (BrainSnapshot, CodecBreakdown) = Self::decode_with_breakdown(bytes)?;
        Ok(breakdown)
    }

    /// Shared validated decoding routine producing both the snapshot and its section breakdown.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Complete `.eng` snapshot byte slice.
    ///
    /// # Returns
    ///
    /// - `EngramResult<(BrainSnapshot, CodecBreakdown)>` - Validated snapshot and breakdown.
    fn decode_with_breakdown(bytes: &[u8]) -> EngramResult<(BrainSnapshot, CodecBreakdown)> {
        let header: CodecHeader = Self::read_header(bytes)?;
        let expected_total: usize = ENGRAM_HEADER_LEN + (header.get_payload_len() as usize);
        if bytes.len() < expected_total {
            return Err(EngramError::UnexpectedEof);
        }
        if bytes.len() > expected_total {
            return Err(EngramError::TrailingBytes(bytes.len() - expected_total));
        }
        let payload: &[u8] = &bytes[ENGRAM_HEADER_LEN..expected_total];
        let actual_crc: u32 = Crc32::checksum_pair(&bytes[..HEADER_CRC_OFFSET], payload);
        if actual_crc != header.get_crc32() {
            return Err(EngramError::ChecksumMismatch {
                expected: header.get_crc32(),
                actual: actual_crc,
            });
        }
        let mut reader: CodecReader<'_> = CodecReader::from_slice(payload);
        let config_start: usize = reader.get_offset();
        let config: BrainConfig = Self::read_config(&mut reader)?;
        config.validate()?;
        let state_start: usize = reader.get_offset();
        let step_count: u64 = reader.read_u64_varint()?;
        let rng_state: u64 = reader.read_u64_le()?;
        let reward_baseline_bps: i16 = reader.read_i16_zigzag()?;
        Self::validate_reward_baseline(reward_baseline_bps)?;
        let ach_bps: u16 = reader.read_u16_varint()?;
        let ne_bps: u16 = reader.read_u16_varint()?;
        let da_bps: i16 = reader.read_i16_zigzag()?;
        let modulator: NeuromodulatorState = NeuromodulatorState::new(ach_bps, ne_bps, da_bps);
        Self::validate_modulator(&modulator)?;
        let has_last_ep: bool = reader.read_bool()?;
        let last_episode_id: Option<u32> = if has_last_ep {
            Some(reader.read_u32_varint()?)
        } else {
            None
        };
        let lexicon_start: usize = reader.get_offset();
        let lexicon: Lexicon = Self::read_lexicon(&mut reader)?;
        let sdr_cfg: SdrConfig = *config.get_sdr();
        let width: u16 = sdr_cfg.get_width();
        let hip_start: usize = reader.get_offset();
        let raw_hip: HippocampusState = Self::read_hippocampus(&mut reader, width)?;
        let neo_start: usize = reader.get_offset();
        let raw_neo: NeocortexState = Self::read_neocortex(&mut reader, width)?;
        let cortex_start: usize = reader.get_offset();
        let raw_cortex: CortexState = Self::read_cortex(&mut reader, width, config.get_cortex())?;
        let end_offset: usize = reader.get_offset();
        reader.finish()?;
        let hip_store: Hippocampus =
            Hippocampus::from_state(sdr_cfg, *config.get_hippocampus(), raw_hip)?;
        let neo_store: Neocortex =
            Neocortex::from_state(sdr_cfg, *config.get_neocortex(), raw_neo)?;
        let cortex_store: Cortex = Cortex::from_state(
            sdr_cfg,
            *config.get_cortex(),
            *config.get_neuromod(),
            raw_cortex,
        )?;
        let hip_state: HippocampusState = hip_store.to_state();
        let neo_state: NeocortexState = neo_store.to_state();
        let cortex_state: CortexState = cortex_store.to_state();
        Self::validate_cross_refs(
            lexicon.len() as u32,
            last_episode_id,
            &hip_store,
            &hip_state,
            &neo_state,
        )?;
        let mut snapshot: BrainSnapshot = BrainSnapshot::default();
        snapshot
            .set_config(config)
            .set_step_count(step_count)
            .set_rng_state(rng_state)
            .set_reward_baseline_bps(reward_baseline_bps)
            .set_modulator(modulator)
            .set_last_episode_id(last_episode_id)
            .set_lexicon(lexicon)
            .set_hippocampus(hip_state)
            .set_neocortex(neo_state)
            .set_cortex(cortex_state);
        let mut breakdown: CodecBreakdown = CodecBreakdown::default();
        breakdown
            .set_header_bytes(ENGRAM_HEADER_LEN as u32)
            .set_config_bytes((state_start - config_start) as u32)
            .set_state_bytes((lexicon_start - state_start) as u32)
            .set_lexicon_bytes((hip_start - lexicon_start) as u32)
            .set_hippocampus_bytes((neo_start - hip_start) as u32)
            .set_neocortex_bytes((cortex_start - neo_start) as u32)
            .set_cortex_bytes((end_offset - cortex_start) as u32)
            .set_total_bytes(expected_total as u32);
        Ok((snapshot, breakdown))
    }

    /// Validates that neuromodulator levels lie within canonical basis-point bounds.
    ///
    /// # Arguments
    ///
    /// - `&NeuromodulatorState` - Neuromodulator state to check.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` when within range.
    #[inline(always)]
    fn validate_modulator(modulator: &NeuromodulatorState) -> EngramResult<()> {
        let max_signed: i16 = BPS_SCALE as i16;
        let da: i16 = modulator.get_da_bps();
        if modulator.get_ach_bps() > BPS_SCALE
            || modulator.get_ne_bps() > BPS_SCALE
            || da < -max_signed
            || da > max_signed
        {
            return Err(EngramError::CorruptData(ERR_MODULATOR.to_string()));
        }
        Ok(())
    }

    /// Validates that `reward_baseline_bps` lies within canonical signed basis-point bounds.
    ///
    /// # Arguments
    ///
    /// - `i16` - Reward baseline in signed basis points to check.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` when within `-10_000..=10_000`.
    #[inline(always)]
    fn validate_reward_baseline(reward_baseline_bps: i16) -> EngramResult<()> {
        let max_signed: i16 = BPS_SCALE as i16;
        if reward_baseline_bps < -max_signed || reward_baseline_bps > max_signed {
            return Err(EngramError::CorruptData(ERR_REWARD_BASE.to_string()));
        }
        Ok(())
    }

    /// Validates a lexicon symbol identifier against `lex_len`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Candidate lexicon identifier.
    /// - `u32` - Exclusive lexicon length bound.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` or [`EngramError::UnknownSymbol`].
    #[inline(always)]
    fn check_symbol(id: u32, lex_len: u32) -> EngramResult<()> {
        if id < lex_len {
            Ok(())
        } else {
            Err(EngramError::UnknownSymbol(id))
        }
    }

    /// Verifies cross-store episode and lexicon references across the snapshot.
    ///
    /// # Arguments
    ///
    /// - `u32` - Exclusive lexicon identifier bound.
    /// - `Option<u32>` - Optional `last_episode_id`.
    /// - `&Hippocampus` - Validated hippocampus store.
    /// - `&HippocampusState` - Canonical hippocampus state.
    /// - `&NeocortexState` - Canonical neocortex state.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` or missing-reference error.
    fn validate_cross_refs(
        lex_len: u32,
        last_episode_id: Option<u32>,
        hip_store: &Hippocampus,
        hip_state: &HippocampusState,
        neo_state: &NeocortexState,
    ) -> EngramResult<()> {
        if let Some(ep_id) = last_episode_id
            && hip_store.get(ep_id).is_none()
        {
            return Err(EngramError::UnknownEpisode(ep_id));
        }
        for episode in hip_state.get_episodes() {
            match *episode.get_payload() {
                EpisodePayload::Raw => {}
                EpisodePayload::Symbol(id) | EpisodePayload::Text(id) => {
                    Self::check_symbol(id, lex_len)?;
                }
                EpisodePayload::Triple {
                    subject,
                    relation,
                    object,
                } => {
                    Self::check_symbol(subject, lex_len)?;
                    Self::check_symbol(relation, lex_len)?;
                    Self::check_symbol(object, lex_len)?;
                }
                EpisodePayload::Scalar { channel, .. } => {
                    Self::check_symbol(channel, lex_len)?;
                }
                EpisodePayload::Labelled { label, .. } => {
                    if let Some(id) = label {
                        Self::check_symbol(id, lex_len)?;
                    }
                }
            }
        }
        for concept in neo_state.get_concepts() {
            if let Some(id) = concept.get_label_id() {
                Self::check_symbol(id, lex_len)?;
            }
        }
        for fact in neo_state.get_facts() {
            Self::check_symbol(fact.get_subject(), lex_len)?;
            Self::check_symbol(fact.get_relation(), lex_len)?;
            Self::check_symbol(fact.get_object(), lex_len)?;
        }
        for rule in neo_state.get_rules() {
            Self::check_symbol(rule.get_first_rel(), lex_len)?;
            Self::check_symbol(rule.get_second_rel(), lex_len)?;
            Self::check_symbol(rule.get_inferred_rel(), lex_len)?;
        }
        Ok(())
    }

    /// Serializes a validated [`BrainConfig`] into `writer`.
    ///
    /// # Arguments
    ///
    /// - `&mut CodecWriter` - Destination writer.
    /// - `&BrainConfig` - Configuration to serialize.
    fn write_config(writer: &mut CodecWriter, config: &BrainConfig) {
        let sdr: &SdrConfig = config.get_sdr();
        let enc: &EncoderConfig = config.get_encoder();
        let ctx: &CortexConfig = config.get_cortex();
        let hip: &HippocampusConfig = config.get_hippocampus();
        let neo: &NeocortexConfig = config.get_neocortex();
        let nm: &NeuromodConfig = config.get_neuromod();
        writer.write_u64_le(config.get_seed());
        writer.write_u16_varint(sdr.get_width());
        writer.write_u16_varint(sdr.get_target_active());
        writer.write_u16_varint(sdr.get_block_size());
        writer.write_u64_le(enc.get_seed());
        writer.write_bool(enc.get_use_bigrams());
        writer.write_bool(enc.get_use_char_ngrams());
        writer.write_u8(enc.get_char_ngram_len());
        writer.write_bool(enc.get_multiscale_scalar());
        writer.write_i64_zigzag(enc.get_default_scalar_resolution_milli());
        writer.write_u16_varint(ctx.get_cells_per_column());
        writer.write_u8(ctx.get_initial_permanence());
        writer.write_u8(ctx.get_connected_threshold());
        writer.write_u8(ctx.get_permanence_increment());
        writer.write_u8(ctx.get_permanence_decrement());
        writer.write_u8(ctx.get_predicted_decrement());
        writer.write_u8(ctx.get_prune_threshold());
        writer.write_u16_varint(ctx.get_max_synapses_per_segment());
        writer.write_u16_varint(ctx.get_activation_threshold());
        writer.write_u16_varint(ctx.get_min_threshold());
        writer.write_u16_varint(ctx.get_max_segments_per_cell());
        writer.write_u32_varint(ctx.get_max_segments());
        writer.write_u16_varint(ctx.get_apical_bonus_cap());
        writer.write_u32_varint(hip.get_max_episodes());
        writer.write_u16_varint(hip.get_reconsolidate_similarity_bps());
        writer.write_u16_varint(hip.get_reconsolidate_context_bps());
        writer.write_u16_varint(hip.get_cue_weight_bps());
        writer.write_u16_varint(hip.get_context_weight_bps());
        writer.write_u16_varint(hip.get_min_recall_bps());
        writer.write_u16_varint(neo.get_supervised_vigilance_bps());
        writer.write_u16_varint(neo.get_unsupervised_vigilance_bps());
        writer.write_u16_varint(neo.get_max_support_bits());
        writer.write_u32_varint(neo.get_max_concepts());
        writer.write_u8(neo.get_weight_halve_threshold());
        writer.write_u8(neo.get_max_query_hops());
        writer.write_u16_varint(nm.get_initial_ach_bps());
        writer.write_u16_varint(nm.get_initial_ne_bps());
        writer.write_u16_varint(nm.get_reward_ema_alpha_bps());
        writer.write_u32_varint(nm.get_max_traces());
        writer.write_u16_varint(nm.get_trace_decay_bps());
        writer.write_u16_varint(nm.get_min_trace_strength_bps());
        writer.write_u16_varint(nm.get_consolidation_ach_bps());
        writer.write_u16_varint(nm.get_consolidation_ne_bps());
        writer.write_u16_varint(config.get_anomaly_threshold_bps());
    }

    /// Deserializes a [`BrainConfig`] from `reader`.
    ///
    /// # Arguments
    ///
    /// - `&mut CodecReader<'_>` - Source reader.
    ///
    /// # Returns
    ///
    /// - `EngramResult<BrainConfig>` - Decoded configuration or error.
    fn read_config(reader: &mut CodecReader<'_>) -> EngramResult<BrainConfig> {
        let seed: u64 = reader.read_u64_le()?;
        let sdr: SdrConfig = SdrConfig::new(
            reader.read_u16_varint()?,
            reader.read_u16_varint()?,
            reader.read_u16_varint()?,
        );
        let mut encoder: EncoderConfig = EncoderConfig::default();
        encoder
            .set_seed(reader.read_u64_le()?)
            .set_use_bigrams(reader.read_bool()?)
            .set_use_char_ngrams(reader.read_bool()?)
            .set_char_ngram_len(reader.read_u8()?)
            .set_multiscale_scalar(reader.read_bool()?)
            .set_default_scalar_resolution_milli(reader.read_i64_zigzag()?);
        let mut cortex: CortexConfig = CortexConfig::default();
        cortex
            .set_cells_per_column(reader.read_u16_varint()?)
            .set_initial_permanence(reader.read_u8()?)
            .set_connected_threshold(reader.read_u8()?)
            .set_permanence_increment(reader.read_u8()?)
            .set_permanence_decrement(reader.read_u8()?)
            .set_predicted_decrement(reader.read_u8()?)
            .set_prune_threshold(reader.read_u8()?)
            .set_max_synapses_per_segment(reader.read_u16_varint()?)
            .set_activation_threshold(reader.read_u16_varint()?)
            .set_min_threshold(reader.read_u16_varint()?)
            .set_max_segments_per_cell(reader.read_u16_varint()?)
            .set_max_segments(reader.read_u32_varint()?)
            .set_apical_bonus_cap(reader.read_u16_varint()?);
        let mut hippocampus: HippocampusConfig = HippocampusConfig::default();
        hippocampus
            .set_max_episodes(reader.read_u32_varint()?)
            .set_reconsolidate_similarity_bps(reader.read_u16_varint()?)
            .set_reconsolidate_context_bps(reader.read_u16_varint()?)
            .set_cue_weight_bps(reader.read_u16_varint()?)
            .set_context_weight_bps(reader.read_u16_varint()?)
            .set_min_recall_bps(reader.read_u16_varint()?);
        let mut neocortex: NeocortexConfig = NeocortexConfig::default();
        neocortex
            .set_supervised_vigilance_bps(reader.read_u16_varint()?)
            .set_unsupervised_vigilance_bps(reader.read_u16_varint()?)
            .set_max_support_bits(reader.read_u16_varint()?)
            .set_max_concepts(reader.read_u32_varint()?)
            .set_weight_halve_threshold(reader.read_u8()?)
            .set_max_query_hops(reader.read_u8()?);
        let mut neuromod: NeuromodConfig = NeuromodConfig::default();
        neuromod
            .set_initial_ach_bps(reader.read_u16_varint()?)
            .set_initial_ne_bps(reader.read_u16_varint()?)
            .set_reward_ema_alpha_bps(reader.read_u16_varint()?)
            .set_max_traces(reader.read_u32_varint()?)
            .set_trace_decay_bps(reader.read_u16_varint()?)
            .set_min_trace_strength_bps(reader.read_u16_varint()?)
            .set_consolidation_ach_bps(reader.read_u16_varint()?)
            .set_consolidation_ne_bps(reader.read_u16_varint()?);
        let anomaly_threshold_bps: u16 = reader.read_u16_varint()?;
        let mut config: BrainConfig = BrainConfig::default();
        config
            .set_seed(seed)
            .set_sdr(sdr)
            .set_encoder(encoder)
            .set_cortex(cortex)
            .set_hippocampus(hippocampus)
            .set_neocortex(neocortex)
            .set_neuromod(neuromod)
            .set_anomaly_threshold_bps(anomaly_threshold_bps);
        Ok(config)
    }

    /// Serializes a validated [`Lexicon`] in contiguous ID order `0..len`.
    ///
    /// # Arguments
    ///
    /// - `&mut CodecWriter` - Destination writer.
    /// - `&Lexicon` - Lexicon to serialize.
    fn write_lexicon(writer: &mut CodecWriter, lexicon: &Lexicon) {
        let entries: &Vec<LexiconEntry> = lexicon.get_entries();
        writer.write_usize_varint(entries.len());
        for entry in entries {
            writer.write_u8(entry.get_mode().to_tag());
            writer.write_str(entry.get_text());
        }
    }

    /// Deserializes and validates a [`Lexicon`].
    ///
    /// # Arguments
    ///
    /// - `&mut CodecReader<'_>` - Source reader.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Lexicon>` - Validated lexicon or error.
    fn read_lexicon(reader: &mut CodecReader<'_>) -> EngramResult<Lexicon> {
        let count: usize = reader.read_usize_varint(MAX_PAYLOAD_LEN)?;
        if count > reader.remaining() / MIN_LEXICON_ENTRY_BYTES {
            return Err(EngramError::UnexpectedEof);
        }
        let mut entries: Vec<LexiconEntry> = Vec::with_capacity(count.min(MAX_INITIAL_CAPACITY));
        for idx in 0..count {
            let mode: EncodingMode = EncodingMode::from_tag(reader.read_u8()?)?;
            let max_str: usize = reader.remaining();
            let text: String = reader.read_str(max_str)?;
            entries.push(LexiconEntry::new(idx as u32, text, mode));
        }
        Lexicon::from_entries(entries)
    }

    /// Serializes canonical ascending [`HippocampusState`].
    ///
    /// # Arguments
    ///
    /// - `&mut CodecWriter` - Destination writer.
    /// - `&HippocampusState` - Canonical state sorted by ascending episode ID.
    /// - `u16` - Configured SDR width.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` or validation error.
    fn write_hippocampus(
        writer: &mut CodecWriter,
        state: &HippocampusState,
        width: u16,
    ) -> EngramResult<()> {
        let episodes: &Vec<Episode> = state.get_episodes();
        let limit: u32 = u32::from(width);
        writer.write_u32_varint(state.get_next_id());
        writer.write_usize_varint(episodes.len());
        let mut prev_id: u32 = 0;
        for (idx, ep) in episodes.iter().enumerate() {
            let id: u32 = ep.get_id();
            let delta: u32 = if idx == 0 { id } else { id - prev_id };
            prev_id = id;
            writer.write_u32_varint(delta);
            writer.write_u64_varint(ep.get_timestamp());
            let ctx: &Option<Sdr> = ep.try_get_context();
            let prev_ep: Option<u32> = ep.get_prev_episode();
            let next_ep: Option<u32> = ep.get_next_episode();
            let payload: EpisodePayload = *ep.get_payload();
            let mut flags: u8 = payload.to_tag() << EP_TAG_SHIFT;
            if ctx.is_some() {
                flags |= EP_HAS_CTX;
            }
            if prev_ep.is_some() {
                flags |= EP_HAS_PREV;
            }
            if next_ep.is_some() {
                flags |= EP_HAS_NEXT;
            }
            if ep.get_consolidated() {
                flags |= EP_CONSOLIDATED;
            }
            writer.write_u8(flags);
            writer.write_u16_varint(ep.get_salience_bps());
            writer.write_i64_zigzag(i64::from(ep.get_reward_sum_bps()));
            writer.write_u32_varint(ep.get_recall_count());
            writer.write_u32_varint(ep.get_replay_count());
            writer.write_delta_u16(ep.get_pattern().get_bits(), limit)?;
            if let Some(ctx_sdr) = ctx {
                writer.write_delta_u16(ctx_sdr.get_bits(), limit)?;
            }
            if let Some(prev_val) = prev_ep {
                writer.write_u32_varint(prev_val);
            }
            if let Some(next_val) = next_ep {
                writer.write_u32_varint(next_val);
            }
            match payload {
                EpisodePayload::Raw => {}
                EpisodePayload::Symbol(sym) | EpisodePayload::Text(sym) => {
                    writer.write_u32_varint(sym);
                }
                EpisodePayload::Triple {
                    subject,
                    relation,
                    object,
                } => {
                    writer.write_u32_varint(subject);
                    writer.write_u32_varint(relation);
                    writer.write_u32_varint(object);
                }
                EpisodePayload::Scalar {
                    channel,
                    value_milli,
                } => {
                    writer.write_u32_varint(channel);
                    writer.write_i64_zigzag(value_milli);
                }
                EpisodePayload::Labelled { label, class_id } => {
                    writer.write_bool(label.is_some());
                    if let Some(label_id) = label {
                        writer.write_u32_varint(label_id);
                    }
                    writer.write_u32_varint(class_id);
                }
            }
        }
        Ok(())
    }

    /// Deserializes raw [`HippocampusState`] preserving strict ID monotonicity.
    ///
    /// # Arguments
    ///
    /// - `&mut CodecReader<'_>` - Source reader.
    /// - `u16` - Configured SDR width.
    ///
    /// # Returns
    ///
    /// - `EngramResult<HippocampusState>` - Decoded state or error.
    fn read_hippocampus(
        reader: &mut CodecReader<'_>,
        width: u16,
    ) -> EngramResult<HippocampusState> {
        let next_id: u32 = reader.read_u32_varint()?;
        let count: usize = reader.read_usize_varint(MAX_PAYLOAD_LEN)?;
        if count > reader.remaining() / MIN_EPISODE_BYTES {
            return Err(EngramError::UnexpectedEof);
        }
        let max_bits: usize = usize::from(width);
        let limit: u32 = u32::from(width);
        let mut episodes: Vec<Episode> = Vec::with_capacity(count.min(MAX_INITIAL_CAPACITY));
        let mut current_id: u32 = 0;
        for idx in 0..count {
            let delta: u32 = reader.read_u32_varint()?;
            current_id = if idx == 0 {
                delta
            } else {
                if delta == 0 {
                    return Err(EngramError::CorruptData(ERR_ID_ORDER.to_string()));
                }
                current_id
                    .checked_add(delta)
                    .ok_or_else(|| EngramError::CorruptData(ERR_ID_OVERFLOW.to_string()))?
            };
            let timestamp: u64 = reader.read_u64_varint()?;
            let flags: u8 = reader.read_u8()?;
            let salience_bps: u16 = reader.read_u16_varint()?;
            let reward_i64: i64 = reader.read_i64_zigzag()?;
            let reward_sum_bps: i32 = i32::try_from(reward_i64)
                .map_err(|_| EngramError::CorruptData(ERR_REWARD_I32.to_string()))?;
            let recall_count: u32 = reader.read_u32_varint()?;
            let replay_count: u32 = reader.read_u32_varint()?;
            let pattern_bits: Vec<u16> = reader.read_delta_u16(max_bits, limit)?;
            let pattern: Sdr = Sdr::from_bits(width, pattern_bits)?;
            let context: Option<Sdr> = if (flags & EP_HAS_CTX) != 0 {
                let ctx_bits: Vec<u16> = reader.read_delta_u16(max_bits, limit)?;
                Some(Sdr::from_bits(width, ctx_bits)?)
            } else {
                None
            };
            let prev_episode: Option<u32> = if (flags & EP_HAS_PREV) != 0 {
                Some(reader.read_u32_varint()?)
            } else {
                None
            };
            let next_episode: Option<u32> = if (flags & EP_HAS_NEXT) != 0 {
                Some(reader.read_u32_varint()?)
            } else {
                None
            };
            let payload_tag: u8 = flags >> EP_TAG_SHIFT;
            let payload: EpisodePayload = match payload_tag {
                PAYLOAD_RAW => EpisodePayload::Raw,
                PAYLOAD_SYMBOL => EpisodePayload::Symbol(reader.read_u32_varint()?),
                PAYLOAD_TEXT => EpisodePayload::Text(reader.read_u32_varint()?),
                PAYLOAD_TRIPLE => EpisodePayload::Triple {
                    subject: reader.read_u32_varint()?,
                    relation: reader.read_u32_varint()?,
                    object: reader.read_u32_varint()?,
                },
                PAYLOAD_SCALAR => EpisodePayload::Scalar {
                    channel: reader.read_u32_varint()?,
                    value_milli: reader.read_i64_zigzag()?,
                },
                PAYLOAD_LABELLED => {
                    let has_label: bool = reader.read_bool()?;
                    let label: Option<u32> = if has_label {
                        Some(reader.read_u32_varint()?)
                    } else {
                        None
                    };
                    let class_id: u32 = reader.read_u32_varint()?;
                    EpisodePayload::Labelled { label, class_id }
                }
                _ => return Err(EngramError::CorruptData(ERR_PAYLOAD_TAG.to_string())),
            };
            let mut ep: Episode = Episode::default();
            ep.set_id(current_id)
                .set_timestamp(timestamp)
                .set_pattern(pattern)
                .set_context(context)
                .set_payload(payload)
                .set_prev_episode(prev_episode)
                .set_next_episode(next_episode)
                .set_salience_bps(salience_bps)
                .set_reward_sum_bps(reward_sum_bps)
                .set_recall_count(recall_count)
                .set_replay_count(replay_count)
                .set_consolidated((flags & EP_CONSOLIDATED) != 0);
            episodes.push(ep);
        }
        Ok(HippocampusState::new(next_id, episodes))
    }

    /// Serializes canonical [`NeocortexState`] (omitting rebuildable prototypes and child lists).
    ///
    /// # Arguments
    ///
    /// - `&mut CodecWriter` - Destination writer.
    /// - `&NeocortexState` - Canonical sorted state.
    /// - `u16` - Configured SDR width.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` or validation error.
    fn write_neocortex(
        writer: &mut CodecWriter,
        state: &NeocortexState,
        width: u16,
    ) -> EngramResult<()> {
        let limit: u32 = u32::from(width);
        let concepts: &Vec<ConceptAssembly> = state.get_concepts();
        writer.write_u32_varint(state.get_next_concept_id());
        writer.write_usize_varint(concepts.len());
        let mut prev_id: u32 = 0;
        for (idx, concept) in concepts.iter().enumerate() {
            let id: u32 = concept.get_id();
            let delta: u32 = if idx == 0 { id } else { id - prev_id };
            prev_id = id;
            writer.write_u32_varint(delta);
            writer.write_u8(concept.get_level());
            let label_id: Option<u32> = concept.get_label_id();
            let parent_id: Option<u32> = concept.get_parent_id();
            let mut flags: u8 = 0;
            if label_id.is_some() {
                flags |= CON_HAS_LABEL;
            }
            if parent_id.is_some() {
                flags |= CON_HAS_PARENT;
            }
            writer.write_u8(flags);
            if let Some(lbl) = label_id {
                writer.write_u32_varint(lbl);
            }
            if let Some(par) = parent_id {
                writer.write_u32_varint(par);
            }
            writer.write_u32_varint(concept.get_member_count());
            writer.write_u32_varint(concept.get_activation_count());
            writer.write_u16_varint(concept.get_strength_bps());
            let support: &Vec<BitWeight> = concept.get_bit_support();
            let bits: Vec<u16> = support.iter().map(BitWeight::get_bit).collect();
            writer.write_delta_u16(&bits, limit)?;
            for entry in support {
                writer.write_u8(entry.get_weight());
            }
        }
        let facts: &Vec<SemanticFact> = state.get_facts();
        writer.write_usize_varint(facts.len());
        let mut prev_subject: u32 = 0;
        for (idx, fact) in facts.iter().enumerate() {
            let subject: u32 = fact.get_subject();
            let delta: u32 = if idx == 0 {
                subject
            } else {
                subject - prev_subject
            };
            prev_subject = subject;
            writer.write_u32_varint(delta);
            writer.write_u32_varint(fact.get_relation());
            writer.write_u32_varint(fact.get_object());
            writer.write_u16_varint(fact.get_confidence_bps());
            writer.write_u32_varint(fact.get_support());
            writer.write_u8(fact.get_status().to_tag());
        }
        let rules: &Vec<LearnedRule> = state.get_rules();
        writer.write_usize_varint(rules.len());
        let mut prev_first: u32 = 0;
        for (idx, rule) in rules.iter().enumerate() {
            let first: u32 = rule.get_first_rel();
            let delta: u32 = if idx == 0 { first } else { first - prev_first };
            prev_first = first;
            writer.write_u32_varint(delta);
            writer.write_u32_varint(rule.get_second_rel());
            writer.write_u32_varint(rule.get_inferred_rel());
            writer.write_u32_varint(rule.get_support());
            writer.write_u16_varint(rule.get_confidence_bps());
        }
        Ok(())
    }

    /// Deserializes raw [`NeocortexState`] before `Neocortex::from_state` validation/rebuild.
    ///
    /// # Arguments
    ///
    /// - `&mut CodecReader<'_>` - Source reader.
    /// - `u16` - Configured SDR width.
    ///
    /// # Returns
    ///
    /// - `EngramResult<NeocortexState>` - Decoded state or error.
    fn read_neocortex(reader: &mut CodecReader<'_>, width: u16) -> EngramResult<NeocortexState> {
        let next_concept_id: u32 = reader.read_u32_varint()?;
        let concept_count: usize = reader.read_usize_varint(MAX_PAYLOAD_LEN)?;
        if concept_count > reader.remaining() / MIN_CONCEPT_BYTES {
            return Err(EngramError::UnexpectedEof);
        }
        let max_bits: usize = usize::from(width);
        let limit: u32 = u32::from(width);
        let mut concepts: Vec<ConceptAssembly> =
            Vec::with_capacity(concept_count.min(MAX_INITIAL_CAPACITY));
        let mut current_id: u32 = 0;
        for idx in 0..concept_count {
            let delta: u32 = reader.read_u32_varint()?;
            current_id = if idx == 0 {
                delta
            } else {
                if delta == 0 {
                    return Err(EngramError::CorruptData(ERR_ID_ORDER.to_string()));
                }
                current_id
                    .checked_add(delta)
                    .ok_or_else(|| EngramError::CorruptData(ERR_ID_OVERFLOW.to_string()))?
            };
            let level: u8 = reader.read_u8()?;
            let flags: u8 = reader.read_u8()?;
            if (flags & !CON_FLAGS_MASK) != 0 {
                return Err(EngramError::CorruptData(ERR_CONCEPT_FLAGS.to_string()));
            }
            let label_id: Option<u32> = if (flags & CON_HAS_LABEL) != 0 {
                Some(reader.read_u32_varint()?)
            } else {
                None
            };
            let parent_id: Option<u32> = if (flags & CON_HAS_PARENT) != 0 {
                Some(reader.read_u32_varint()?)
            } else {
                None
            };
            let member_count: u32 = reader.read_u32_varint()?;
            let activation_count: u32 = reader.read_u32_varint()?;
            let strength_bps: u16 = reader.read_u16_varint()?;
            let bits: Vec<u16> = reader.read_delta_u16(max_bits, limit)?;
            let weights: &[u8] = reader.read_exact(bits.len())?;
            let bit_support: Vec<BitWeight> = bits
                .into_iter()
                .zip(weights.iter().copied())
                .map(|(bit, weight): (u16, u8)| BitWeight::new(bit, weight))
                .collect();
            let mut concept: ConceptAssembly = ConceptAssembly::default();
            concept
                .set_id(current_id)
                .set_level(level)
                .set_label_id(label_id)
                .set_parent_id(parent_id)
                .set_bit_support(bit_support)
                .set_member_count(member_count)
                .set_activation_count(activation_count)
                .set_strength_bps(strength_bps);
            concepts.push(concept);
        }
        let fact_count: usize = reader.read_usize_varint(MAX_PAYLOAD_LEN)?;
        if fact_count > reader.remaining() / MIN_FACT_BYTES {
            return Err(EngramError::UnexpectedEof);
        }
        let mut facts: Vec<SemanticFact> = Vec::with_capacity(fact_count.min(MAX_INITIAL_CAPACITY));
        let mut current_subject: u32 = 0;
        let mut prev_fact_key: Option<(u32, u32, u32)> = None;
        for idx in 0..fact_count {
            let delta: u32 = reader.read_u32_varint()?;
            current_subject = if idx == 0 {
                delta
            } else {
                current_subject
                    .checked_add(delta)
                    .ok_or_else(|| EngramError::CorruptData(ERR_ID_OVERFLOW.to_string()))?
            };
            let relation: u32 = reader.read_u32_varint()?;
            let object: u32 = reader.read_u32_varint()?;
            let key: (u32, u32, u32) = (current_subject, relation, object);
            if let Some(prev_key) = prev_fact_key
                && key <= prev_key
            {
                return Err(EngramError::CorruptData(ERR_ID_ORDER.to_string()));
            }
            prev_fact_key = Some(key);
            let confidence_bps: u16 = reader.read_u16_varint()?;
            let support: u32 = reader.read_u32_varint()?;
            let status: FactStatus = FactStatus::from_tag(reader.read_u8()?)?;
            facts.push(SemanticFact::new(
                current_subject,
                relation,
                object,
                confidence_bps,
                support,
                status,
            ));
        }
        let rule_count: usize = reader.read_usize_varint(MAX_PAYLOAD_LEN)?;
        if rule_count > reader.remaining() / MIN_RULE_BYTES {
            return Err(EngramError::UnexpectedEof);
        }
        let mut rules: Vec<LearnedRule> = Vec::with_capacity(rule_count.min(MAX_INITIAL_CAPACITY));
        let mut current_first: u32 = 0;
        let mut prev_rule_key: Option<(u32, u32, u32)> = None;
        for idx in 0..rule_count {
            let delta: u32 = reader.read_u32_varint()?;
            current_first = if idx == 0 {
                delta
            } else {
                current_first
                    .checked_add(delta)
                    .ok_or_else(|| EngramError::CorruptData(ERR_ID_OVERFLOW.to_string()))?
            };
            let second_rel: u32 = reader.read_u32_varint()?;
            let inferred_rel: u32 = reader.read_u32_varint()?;
            let key: (u32, u32, u32) = (current_first, second_rel, inferred_rel);
            if let Some(prev_key) = prev_rule_key
                && key <= prev_key
            {
                return Err(EngramError::CorruptData(ERR_ID_ORDER.to_string()));
            }
            prev_rule_key = Some(key);
            let support: u32 = reader.read_u32_varint()?;
            let confidence_bps: u16 = reader.read_u16_varint()?;
            rules.push(LearnedRule::new(
                current_first,
                second_rel,
                inferred_rel,
                support,
                confidence_bps,
            ));
        }
        Ok(NeocortexState::new(next_concept_id, concepts, facts, rules))
    }

    /// Serializes canonical [`CortexState`] with a lossless deduplicated presynaptic motif pool.
    ///
    /// # Arguments
    ///
    /// - `&mut CodecWriter` - Destination writer.
    /// - `&CortexState` - Canonical state with segments sorted by `(cell, id)`.
    /// - `u32` - Total addressable cortical cell count (`width * cells_per_column`).
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` or validation error.
    fn write_cortex(
        writer: &mut CodecWriter,
        state: &CortexState,
        total_cells: u32,
    ) -> EngramResult<()> {
        writer.write_u32_varint(state.get_next_segment_id());
        writer.write_u64_varint(state.get_step_count());
        writer.write_u64_le(state.get_rng_state());
        let distal: &Vec<DendriticSegment> = state.get_distal_segments();
        let apical: &Vec<DendriticSegment> = state.get_apical_segments();
        let mut total_synapses: usize = 0;
        let mut unique_motifs: BTreeSet<Vec<u16>> = BTreeSet::new();
        for seg in distal.iter().chain(apical.iter()) {
            let motif: Vec<u16> = seg
                .get_synapses()
                .iter()
                .map(Synapse::get_presynaptic)
                .collect();
            total_synapses = total_synapses.saturating_add(motif.len());
            if total_synapses > MAX_DECODED_SYNAPSES {
                return Err(EngramError::CorruptData(ERR_SYNAPSE_BUDGET.to_string()));
            }
            unique_motifs.insert(motif);
        }
        let mut motif_ids: BTreeMap<Vec<u16>, u32> = BTreeMap::new();
        writer.write_usize_varint(unique_motifs.len());
        for (idx, motif) in unique_motifs.into_iter().enumerate() {
            writer.write_delta_u16(&motif, total_cells)?;
            motif_ids.insert(motif, idx as u32);
        }
        Self::write_segment_list(writer, distal, &motif_ids);
        Self::write_segment_list(writer, apical, &motif_ids);
        writer.write_delta_u16(state.get_prev_active_cells(), total_cells)?;
        writer.write_delta_u16(state.get_prev_winner_cells(), total_cells)?;
        writer.write_delta_u16(state.get_prev_predictive_cells(), total_cells)?;
        Ok(())
    }

    /// Serializes a segment list sorted by `(cell, id)` referencing `motif_ids`.
    ///
    /// # Arguments
    ///
    /// - `&mut CodecWriter` - Destination writer.
    /// - `&[DendriticSegment]` - Sorted segment slice.
    /// - `&BTreeMap<Vec<u16>, u32>` - Canonical motif-to-ID pool map.
    fn write_segment_list(
        writer: &mut CodecWriter,
        segments: &[DendriticSegment],
        motif_ids: &BTreeMap<Vec<u16>, u32>,
    ) {
        writer.write_usize_varint(segments.len());
        let mut prev_cell: u16 = 0;
        for (idx, seg) in segments.iter().enumerate() {
            let cell: u16 = seg.get_cell();
            let cell_delta: u16 = if idx == 0 { cell } else { cell - prev_cell };
            prev_cell = cell;
            let synapses: &Vec<Synapse> = seg.get_synapses();
            let motif: Vec<u16> = synapses.iter().map(Synapse::get_presynaptic).collect();
            let motif_id: u32 = motif_ids[&motif];
            writer.write_u32_varint(seg.get_id());
            writer.write_u16_varint(cell_delta);
            writer.write_u32_varint(motif_id);
            writer.write_i8(seg.get_value_bias());
            let first_perm: u8 = synapses[0].get_permanence();
            let is_uniform: bool = synapses
                .iter()
                .all(|syn: &Synapse| syn.get_permanence() == first_perm);
            if is_uniform {
                writer.write_u8(PERM_UNIFORM);
                writer.write_u8(first_perm);
            } else {
                writer.write_u8(PERM_RAW);
                for syn in synapses {
                    writer.write_u8(syn.get_permanence());
                }
            }
        }
    }

    /// Deserializes raw [`CortexState`] before `Cortex::from_state` validation and index rebuild.
    ///
    /// # Arguments
    ///
    /// - `&mut CodecReader<'_>` - Source reader.
    /// - `u16` - Configured SDR width.
    /// - `&CortexConfig` - Validated cortical configuration enforcing structural bounds.
    ///
    /// # Returns
    ///
    /// - `EngramResult<CortexState>` - Decoded state or error.
    fn read_cortex(
        reader: &mut CodecReader<'_>,
        width: u16,
        cortex_cfg: &CortexConfig,
    ) -> EngramResult<CortexState> {
        let total_cells: u32 = u32::from(width) * u32::from(cortex_cfg.get_cells_per_column());
        let max_cells: usize = total_cells as usize;
        let max_segments: usize = cortex_cfg.get_max_segments() as usize;
        let max_synapses: usize = usize::from(cortex_cfg.get_max_synapses_per_segment());
        let next_segment_id: u32 = reader.read_u32_varint()?;
        let step_count: u64 = reader.read_u64_varint()?;
        let rng_state: u64 = reader.read_u64_le()?;
        let motif_count: usize = reader.read_usize_varint(MAX_PAYLOAD_LEN)?;
        if motif_count > reader.remaining() / MIN_MOTIF_BYTES {
            return Err(EngramError::UnexpectedEof);
        }
        if motif_count > max_segments {
            return Err(EngramError::CorruptData(ERR_CODEC_TOO_MANY_SEG.to_string()));
        }
        let mut motifs: Vec<Vec<u16>> = Vec::with_capacity(motif_count.min(MAX_INITIAL_CAPACITY));
        let mut motif_synapses: usize = 0;
        for _ in 0..motif_count {
            let motif_cap: usize = max_synapses.min(MAX_DECODED_SYNAPSES - motif_synapses);
            let motif: Vec<u16> = reader.read_delta_u16(motif_cap, total_cells)?;
            if motif.is_empty() {
                return Err(EngramError::CorruptData(ERR_EMPTY_SEGMENT.to_string()));
            }
            motif_synapses += motif.len();
            if let Some(prev) = motifs.last()
                && motif <= *prev
            {
                return Err(EngramError::CorruptData(ERR_ID_ORDER.to_string()));
            }
            motifs.push(motif);
        }
        let mut used_motifs: Vec<bool> = vec![false; motifs.len()];
        let mut budget: (usize, usize) = (max_segments, 0);
        let distal: Vec<DendriticSegment> = Self::read_segment_list(
            reader,
            SegmentKind::Distal,
            &motifs,
            &mut used_motifs,
            cortex_cfg,
            width,
            &mut budget,
        )?;
        let apical: Vec<DendriticSegment> = Self::read_segment_list(
            reader,
            SegmentKind::Apical,
            &motifs,
            &mut used_motifs,
            cortex_cfg,
            width,
            &mut budget,
        )?;
        if used_motifs.iter().any(|&used: &bool| !used) {
            return Err(EngramError::CorruptData(ERR_UNUSED_MOTIF.to_string()));
        }
        let prev_active: Vec<u16> = reader.read_delta_u16(max_cells, total_cells)?;
        let prev_winner: Vec<u16> = reader.read_delta_u16(max_cells, total_cells)?;
        let prev_predictive: Vec<u16> = reader.read_delta_u16(max_cells, total_cells)?;
        let mut state: CortexState = CortexState::default();
        state
            .set_next_segment_id(next_segment_id)
            .set_step_count(step_count)
            .set_rng_state(rng_state)
            .set_distal_segments(distal)
            .set_apical_segments(apical)
            .set_prev_active_cells(prev_active)
            .set_prev_winner_cells(prev_winner)
            .set_prev_predictive_cells(prev_predictive);
        Ok(state)
    }

    /// Deserializes a segment list of a given [`SegmentKind`] referencing `motifs`.
    ///
    /// # Arguments
    ///
    /// - `&mut CodecReader<'_>` - Source reader.
    /// - `SegmentKind` - Segment compartment kind for every decoded entry.
    /// - `&[Vec<u16>]` - Decoded presynaptic motif pool.
    /// - `&mut [bool]` - Per-motif usage flags updated for each referenced motif.
    /// - `&CortexConfig` - Validated cortical configuration enforcing structural bounds.
    /// - `u16` - Configured SDR width.
    /// - `&mut (usize, usize)` - Remaining segment allowance and cumulative decoded synapse count.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Vec<DendriticSegment>>` - Decoded segments or error.
    fn read_segment_list(
        reader: &mut CodecReader<'_>,
        kind: SegmentKind,
        motifs: &[Vec<u16>],
        used_motifs: &mut [bool],
        cortex_cfg: &CortexConfig,
        width: u16,
        budget: &mut (usize, usize),
    ) -> EngramResult<Vec<DendriticSegment>> {
        let count: usize = reader.read_usize_varint(MAX_PAYLOAD_LEN)?;
        if count > reader.remaining() / MIN_SEGMENT_BYTES {
            return Err(EngramError::UnexpectedEof);
        }
        let (remaining_segments, decoded_synapses): (usize, usize) = *budget;
        if count > remaining_segments {
            return Err(EngramError::CorruptData(ERR_CODEC_TOO_MANY_SEG.to_string()));
        }
        let total_cells: u32 = u32::from(width) * u32::from(cortex_cfg.get_cells_per_column());
        let max_per_cell: usize = usize::from(cortex_cfg.get_max_segments_per_cell());
        let mut total_synapses: usize = decoded_synapses;
        let mut segments: Vec<DendriticSegment> =
            Vec::with_capacity(count.min(MAX_INITIAL_CAPACITY));
        let mut current_cell: u16 = 0;
        let mut cell_seg_count: usize = 0;
        let mut prev_key: Option<(u16, u32)> = None;
        for idx in 0..count {
            let id: u32 = reader.read_u32_varint()?;
            let cell_delta: u16 = reader.read_u16_varint()?;
            current_cell = if idx == 0 {
                cell_delta
            } else {
                current_cell
                    .checked_add(cell_delta)
                    .ok_or_else(|| EngramError::CorruptData(ERR_ID_OVERFLOW.to_string()))?
            };
            if u32::from(current_cell) >= total_cells {
                return Err(EngramError::CellOutOfRange {
                    cell: current_cell,
                    total: total_cells as u16,
                });
            }
            if idx == 0 || cell_delta > 0 {
                cell_seg_count = 1;
            } else {
                cell_seg_count += 1;
            }
            if cell_seg_count > max_per_cell {
                return Err(EngramError::CorruptData(ERR_CODEC_CELL_SEG_CAP.to_string()));
            }
            let key: (u16, u32) = (current_cell, id);
            if let Some(prev) = prev_key
                && key <= prev
            {
                return Err(EngramError::CorruptData(ERR_ID_ORDER.to_string()));
            }
            prev_key = Some(key);
            let motif_id: u32 = reader.read_u32_varint()?;
            let motif_idx: usize = motif_id as usize;
            let motif: &Vec<u16> = motifs
                .get(motif_idx)
                .ok_or(EngramError::UnknownMotif(motif_id))?;
            let last_pre: u16 = motif[motif.len() - 1];
            if kind == SegmentKind::Apical && last_pre >= width {
                return Err(EngramError::BitOutOfRange {
                    bit: last_pre,
                    width,
                });
            }
            let next_synapses: usize = total_synapses.saturating_add(motif.len());
            if next_synapses > MAX_DECODED_SYNAPSES {
                return Err(EngramError::CorruptData(ERR_SYNAPSE_BUDGET.to_string()));
            }
            total_synapses = next_synapses;
            used_motifs[motif_idx] = true;
            let value_bias: i8 = reader.read_i8()?;
            let perm_flag: u8 = reader.read_u8()?;
            let synapses: Vec<Synapse> = match perm_flag {
                PERM_UNIFORM => {
                    let perm: u8 = reader.read_u8()?;
                    motif
                        .iter()
                        .map(|&pre: &u16| Synapse::new(pre, perm))
                        .collect()
                }
                PERM_RAW => {
                    let perms: &[u8] = reader.read_exact(motif.len())?;
                    if perms.iter().all(|&p: &u8| p == perms[0]) {
                        return Err(EngramError::CorruptData(ERR_PERM_CANON.to_string()));
                    }
                    motif
                        .iter()
                        .copied()
                        .zip(perms.iter().copied())
                        .map(|(pre, perm): (u16, u8)| Synapse::new(pre, perm))
                        .collect()
                }
                _ => return Err(EngramError::CorruptData(ERR_PERM_FLAG.to_string())),
            };
            segments.push(DendriticSegment::new(
                id,
                current_cell,
                kind,
                value_bias,
                synapses,
            ));
        }
        *budget = (remaining_segments - count, total_synapses);
        Ok(segments)
    }
}
