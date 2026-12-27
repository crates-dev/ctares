use super::*;

/// Default construction using [`BrainConfig::default`] (`2048 / 32 / 64`).
impl Default for EngramBrain {
    /// Creates an empty brain with the default configuration preset.
    #[inline(always)]
    fn default() -> Self {
        Self::build_preset(BrainConfig::default())
    }
}

/// Compares two [`EngramBrain`] instances by canonical state, ignoring derived and transient indices.
impl PartialEq for EngramBrain {
    /// Returns `true` when canonical brain state matches, ignoring `text_token_index`, `text_episode_lex`, and `prev_prev_cue`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other brain instance to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether both brains carry identical canonical state.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        (
            self.get_config(),
            self.get_encoder(),
            self.get_lexicon(),
            self.get_cortex(),
            self.get_hippocampus(),
            self.get_neocortex(),
            self.get_modulator(),
            self.get_step_count(),
        ) == (
            other.get_config(),
            other.get_encoder(),
            other.get_lexicon(),
            other.get_cortex(),
            other.get_hippocampus(),
            other.get_neocortex(),
            other.get_modulator(),
            other.get_step_count(),
        ) && (
            self.get_rng_state(),
            self.get_reward_baseline_bps(),
            self.try_get_last_episode_id(),
            self.try_get_last_cue_sdr(),
            self.try_get_apical_sdr(),
            self.get_lexicon_index(),
            self.get_lexicon_sdrs(),
        ) == (
            other.get_rng_state(),
            other.get_reward_baseline_bps(),
            other.try_get_last_episode_id(),
            other.try_get_last_cue_sdr(),
            other.try_get_apical_sdr(),
            other.get_lexicon_index(),
            other.get_lexicon_sdrs(),
        )
    }
}

/// Lifecycle, online learning, prediction, querying, feedback, sleep, and inspection for [`EngramBrain`].
impl EngramBrain {
    /// Creates an empty brain using the default configuration preset (`2048 / 32 / 64`).
    ///
    /// # Returns
    ///
    /// - `Self` - Default [`EngramBrain`] instance.
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
    /// Creates an empty brain using the compact preset (`1024 / 32 / 32`, `4` cells per column).
    #[inline(always)]
    #[must_use]
    pub fn compact() -> Self {
        Self::build_preset(BrainConfig::compact())
    }

    /// Creates an empty brain using the rich preset (`4096 / 64 / 64`, `8` cells per column).
    #[inline(always)]
    #[must_use]
    pub fn rich() -> Self {
        Self::build_preset(BrainConfig::rich())
    }

    /// Creates an empty brain after validating all invariants of `config`.
    ///
    /// # Arguments
    ///
    /// - `BrainConfig` - Top-level configuration governing all subsystems.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Validated brain instance or `Err(EngramError::InvalidConfig(_))`.
    pub fn with_config(config: BrainConfig) -> Result<Self, EngramError> {
        config.validate()?;
        let sdr_cfg: SdrConfig = *config.get_sdr();
        let cortex: Cortex = Cortex::with_config(
            sdr_cfg,
            *config.get_cortex(),
            *config.get_neuromod(),
            config.get_seed(),
        )?;
        let hippocampus: Hippocampus =
            Hippocampus::with_config(sdr_cfg, *config.get_hippocampus())?;
        let neocortex: Neocortex = Neocortex::with_config(sdr_cfg, *config.get_neocortex())?;
        Ok(Self::from_parts(config, cortex, hippocampus, neocortex))
    }

    /// Decodes a canonical `.eng` binary snapshot and rebuilds all transient indices and bundles.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw `.eng` binary byte slice.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Restored brain instance or a codec/invariant error.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EngramError> {
        let DecodedBrainParts {
            config,
            step_count,
            rng_state,
            reward_baseline_bps,
            modulator,
            last_episode_id,
            lexicon,
            hippocampus,
            mut neocortex,
            cortex,
        }: DecodedBrainParts = EngramCodec::decode_to_brain_parts(bytes)?;
        let sdr_cfg: SdrConfig = *config.get_sdr();
        let width: u16 = sdr_cfg.get_width();
        let encoder: SdrEncoder = SdrEncoder::new(sdr_cfg, *config.get_encoder());
        let mut lexicon_index: InvertedBitIndex = InvertedBitIndex::with_width(width);
        let mut lexicon_sdrs: Vec<Sdr> = Vec::with_capacity(lexicon.len());
        let mut text_acc: Option<TextFeatureAcc> = None;
        for entry in lexicon.get_entries() {
            let sdr: Sdr = match entry.get_mode() {
                EncodingMode::Text => {
                    let acc: &mut TextFeatureAcc =
                        text_acc.get_or_insert_with(|| encoder.new_text_acc());
                    encoder.encode_text_with_acc(entry.get_text(), acc)
                }
                mode => Self::encode_mode(&encoder, entry.get_text(), mode),
            };
            lexicon_index.insert(entry.get_id(), &sdr);
            lexicon_sdrs.push(sdr);
        }
        neocortex.rebuild_bundles_from_slice(&lexicon_sdrs);
        let last_cue_sdr: Option<Sdr> = last_episode_id.and_then(|id: u32| {
            hippocampus
                .get(id)
                .map(|ep: &Episode| ep.get_pattern().clone())
        });
        let mut brain: Self = Self {
            config,
            encoder,
            lexicon,
            cortex,
            hippocampus,
            neocortex,
            modulator,
            step_count,
            rng_state,
            reward_baseline_bps,
            last_episode_id,
            last_cue_sdr,
            apical_sdr: None,
            lexicon_index,
            lexicon_sdrs,
            text_token_index: HashMap::new(),
            text_episode_lex: HashMap::new(),
            prev_prev_cue: None,
        };
        brain.sync_relation_roles();
        brain.rebuild_text_token_index();
        Ok(brain)
    }

    /// Serializes this brain into its canonical, checksum-protected `.eng` binary representation.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, EngramError>` - Encoded `.eng` bytes or a codec error.
    #[inline(always)]
    pub fn to_bytes(&self) -> Result<Vec<u8>, EngramError> {
        EngramCodec::encode_brain(self)
    }

    /// Saves this brain to `path` in canonical `.eng` binary format.
    ///
    /// # Arguments
    ///
    /// - `P` - Destination filesystem path.
    ///
    /// # Returns
    ///
    /// - `Result<usize, EngramError>` - Number of bytes written to disk.
    pub fn save_file<P>(&self, path: P) -> Result<usize, EngramError>
    where
        P: AsRef<Path>,
    {
        let bytes: Vec<u8> = self.to_bytes()?;
        let len: usize = bytes.len();
        fs::write(path, bytes)?;
        Ok(len)
    }

    /// Loads and validates a brain from a `.eng` file on disk.
    ///
    /// # Arguments
    ///
    /// - `P` - Source filesystem path.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Restored brain instance or an I/O/codec error.
    pub fn load_file<P>(path: P) -> Result<Self, EngramError>
    where
        P: AsRef<Path>,
    {
        let max_file_len: usize = ENGRAM_HEADER_LEN.saturating_add(MAX_PAYLOAD_LEN);
        let read_limit: u64 = max_file_len.saturating_add(1) as u64;
        let file: File = File::open(path)?;
        let mut reader: Take<File> = file.take(read_limit);
        let mut bytes: Vec<u8> = Vec::new();
        let _: usize = reader.read_to_end(&mut bytes)?;
        if bytes.len() > max_file_len {
            return Err(EngramError::PayloadTooLarge(
                bytes.len().saturating_sub(ENGRAM_HEADER_LEN),
            ));
        }
        Self::from_bytes(&bytes)
    }

    /// Clears transient sequence context, active CA1 chaining link, and cortical traces.
    pub fn reset_sequence(&mut self) {
        self.get_mut_cortex().reset_sequence();
        self.set_last_episode_id(None);
        self.set_last_cue_sdr(None);
        self.set_prev_prev_cue(None);
    }

    /// Sets or clears the optional top-down apical context tag applied on temporal cortical steps.
    ///
    /// # Arguments
    ///
    /// - `Option<&str>` - Context phrase/tag (`None` clears apical feedback).
    pub fn set_apical_context(&mut self, context: Option<&str>) {
        let encoded: Option<Sdr> = context.map(|raw: &str| {
            let trimmed: &str = raw.trim();
            if trimmed.contains(char::is_whitespace) {
                self.get_encoder().encode_text(trimmed)
            } else {
                self.get_encoder().encode_symbol(trimmed)
            }
        });
        self.set_apical_sdr(encoded);
    }

    /// Observes a single symbol in the temporal stream with online learning enabled.
    ///
    /// # Arguments
    ///
    /// - `&str` - Symbol text (trimmed and lowercased before interning).
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Step telemetry including novelty and surprise.
    pub fn observe_symbol(&mut self, symbol: &str) -> Result<ObservationReport, EngramError> {
        self.step_symbol(symbol, true)
    }

    /// Steps a single symbol through the temporal stream, optionally enabling online learning.
    ///
    /// # Arguments
    ///
    /// - `&str` - Symbol text (trimmed and lowercased).
    /// - `bool` - When `true`, interns the symbol, records an episode, and updates the cortex.
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Step telemetry including novelty and surprise.
    pub fn step_symbol(
        &mut self,
        symbol: &str,
        learn: bool,
    ) -> Result<ObservationReport, EngramError> {
        let norm: Cow<'_, str> = Self::normalize_symbol_cow(symbol);
        let (pattern, payload): (Sdr, EpisodePayload) = if learn {
            let id: u32 = self.intern_entry(&norm, EncodingMode::Symbol);
            let sdr: Sdr = self.cached_sdr(id);
            (sdr, EpisodePayload::Symbol(id))
        } else {
            let sdr: Sdr = self.get_encoder().encode_symbol(&norm);
            (sdr, EpisodePayload::Raw)
        };
        self.step_temporal(pattern, payload, learn)
    }

    /// Observes a text utterance in the temporal stream with online learning enabled.
    ///
    /// # Arguments
    ///
    /// - `&str` - Text utterance (outer whitespace trimmed).
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Step telemetry including novelty and surprise.
    pub fn observe_text(&mut self, text: &str) -> Result<ObservationReport, EngramError> {
        let trimmed: &str = text.trim();
        let id: u32 = self.intern_entry(trimmed, EncodingMode::Text);
        let pattern: Sdr = self.cached_sdr(id);
        self.step_temporal(pattern, EpisodePayload::Text(id), true)
    }

    /// Observes a channel-tagged scalar reading (in milli-units) in the temporal stream.
    ///
    /// # Arguments
    ///
    /// - `&str` - Scalar channel identifier.
    /// - `i64` - Signed scalar value scaled by `1_000`.
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Step telemetry including novelty and surprise.
    pub fn observe_scalar(
        &mut self,
        channel: &str,
        value_milli: i64,
    ) -> Result<ObservationReport, EngramError> {
        self.step_scalar(channel, value_milli, true)
    }

    /// Steps a channel-tagged scalar reading (in milli-units), optionally enabling learning.
    ///
    /// # Arguments
    ///
    /// - `&str` - Scalar channel identifier.
    /// - `i64` - Signed scalar value scaled by `1_000`.
    /// - `bool` - When `true`, interns the channel, records an episode, and updates the cortex.
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Step telemetry including novelty and surprise.
    pub fn step_scalar(
        &mut self,
        channel: &str,
        value_milli: i64,
        learn: bool,
    ) -> Result<ObservationReport, EngramError> {
        let norm: Cow<'_, str> = Self::normalize_symbol_cow(channel);
        let res: i64 = self
            .get_config()
            .get_encoder()
            .get_default_scalar_resolution_milli();
        let pattern: Sdr = self
            .get_encoder()
            .encode_channel_scalar(&norm, value_milli, res);
        let payload: EpisodePayload = if learn {
            let channel_id: u32 = self.intern_entry(&norm, EncodingMode::ScalarChannel);
            EpisodePayload::Scalar {
                channel: channel_id,
                value_milli,
            }
        } else {
            EpisodePayload::Raw
        };
        self.step_temporal(pattern, payload, learn)
    }

    /// Observes a raw SDR in the temporal stream with online learning enabled.
    ///
    /// # Arguments
    ///
    /// - `Sdr` - Sparse distributed representation matching `sdr_config.width`.
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Step telemetry or width mismatch error.
    pub fn observe_sdr(&mut self, pattern: Sdr) -> Result<ObservationReport, EngramError> {
        self.step_sdr(pattern, true)
    }

    /// Steps a raw SDR through the temporal stream, optionally enabling online learning.
    ///
    /// # Arguments
    ///
    /// - `Sdr` - Sparse distributed representation matching `sdr_config.width`.
    /// - `bool` - When `true`, records an episode and updates cortical weights.
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Step telemetry or width mismatch error.
    pub fn step_sdr(
        &mut self,
        pattern: Sdr,
        learn: bool,
    ) -> Result<ObservationReport, EngramError> {
        self.step_temporal(pattern, EpisodePayload::Raw, learn)
    }

    /// Records a relational triple `(subject, relation, object)` without stepping the temporal cortex.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject symbol.
    /// - `&str` - Relation symbol.
    /// - `&str` - Object symbol.
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Observation summary with episodic novelty.
    pub fn observe_triple(
        &mut self,
        subject: &str,
        relation: &str,
        object: &str,
    ) -> Result<ObservationReport, EngramError> {
        let s_norm: Cow<'_, str> = Self::normalize_symbol_cow(subject);
        let r_norm: Cow<'_, str> = Self::normalize_symbol_cow(relation);
        let o_norm: Cow<'_, str> = Self::normalize_symbol_cow(object);
        if s_norm.is_empty() || r_norm.is_empty() || o_norm.is_empty() {
            return Ok(ObservationReport::default());
        }
        let s_id: u32 = self.intern_entry(&s_norm, EncodingMode::Symbol);
        let r_id: u32 = self.intern_entry(&r_norm, EncodingMode::Symbol);
        let o_id: u32 = self.intern_entry(&o_norm, EncodingMode::Symbol);
        let triple_sdr: Sdr = {
            let sdrs: &[Sdr] = self.get_lexicon_sdrs().as_slice();
            self.get_encoder().encode_triple_sdrs(
                &sdrs[s_id as usize],
                &sdrs[r_id as usize],
                &sdrs[o_id as usize],
            )
        };
        let next_step: u64 = self.get_step_count().saturating_add(1);
        let draft: EpisodeDraft = EpisodeDraft::new(
            next_step,
            triple_sdr,
            None,
            EpisodePayload::Triple {
                subject: s_id,
                relation: r_id,
                object: o_id,
            },
            None,
            BPS_HALF,
        );
        let (outcome, evicted): (RecordOutcome, Option<(u32, Option<u32>)>) =
            self.get_mut_hippocampus().record_with_evicted(draft)?;
        if evicted.is_some() {
            self.handle_evicted(evicted);
            self.sanitize_last_episode();
        }
        let width: u16 = self.get_config().get_sdr().get_width();
        let block_size: u16 = self.get_config().get_sdr().get_block_size();
        let key: FactTriple = (s_id, r_id, o_id);
        let (neo, sdrs): (&mut Neocortex, &[Sdr]) = self.get_mut_neocortex_and_lexicon_sdrs();
        let fact: FactInput = FactInput::new(
            s_id,
            r_id,
            o_id,
            None,
            None,
            OBSERVED_FACT_BPS,
            FactStatus::Observed,
        );
        let _: bool = neo.record_fact(fact);
        if !neo.get_bundled_facts().contains(&key) {
            let _: bool = neo
                .get_mut_bundles()
                .entry(r_id)
                .or_insert_with(|| SparseBundle::with_geometry(width, block_size))
                .add_bound_pair(&sdrs[s_id as usize], &sdrs[o_id as usize], block_size);
            let _: bool = neo.get_mut_bundled_facts().insert(key);
        }
        self.set_step_count(next_step);
        self.get_mut_modulator()
            .set_ach_bps(outcome.get_novelty_bps());
        let mut report: ObservationReport = ObservationReport::default();
        report
            .set_step(next_step)
            .set_episode_id(Some(outcome.get_episode_id()))
            .set_novelty_bps(outcome.get_novelty_bps())
            .set_modulator(*self.get_modulator());
        Ok(report)
    }

    /// Records a supervised labelled SDR example in the hippocampus without stepping the cortex.
    ///
    /// # Arguments
    ///
    /// - `Sdr` - Feature SDR matching `sdr_config.width`.
    /// - `&str` - Class label (trimmed and lowercased before interning).
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Observation summary or width mismatch error.
    pub fn observe_labelled_sdr(
        &mut self,
        pattern: Sdr,
        class_label: &str,
    ) -> Result<ObservationReport, EngramError> {
        let width: u16 = self.get_config().get_sdr().get_width();
        if pattern.get_width() != width {
            return Err(EngramError::DimensionMismatch {
                expected: width,
                actual: pattern.get_width(),
            });
        }
        let norm: Cow<'_, str> = Self::normalize_symbol_cow(class_label);
        let label_id: u32 = self.intern_entry(&norm, EncodingMode::Symbol);
        let next_step: u64 = self.get_step_count().saturating_add(1);
        let draft: EpisodeDraft = EpisodeDraft::new(
            next_step,
            pattern,
            None,
            EpisodePayload::Labelled {
                label: Some(label_id),
                class_id: label_id,
            },
            None,
            BPS_HALF,
        );
        let (outcome, evicted): (RecordOutcome, Option<(u32, Option<u32>)>) =
            self.get_mut_hippocampus().record_with_evicted(draft)?;
        if evicted.is_some() {
            self.handle_evicted(evicted);
            self.sanitize_last_episode();
        }
        self.set_step_count(next_step);
        self.get_mut_modulator()
            .set_ach_bps(outcome.get_novelty_bps());
        let mut report: ObservationReport = ObservationReport::default();
        report
            .set_step(next_step)
            .set_episode_id(Some(outcome.get_episode_id()))
            .set_novelty_bps(outcome.get_novelty_bps())
            .set_modulator(*self.get_modulator());
        Ok(report)
    }

    /// Encodes `text` and records it as a supervised labelled example under `class_label`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text utterance.
    /// - `&str` - Class label.
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Observation summary.
    pub fn observe_labelled_text(
        &mut self,
        text: &str,
        class_label: &str,
    ) -> Result<ObservationReport, EngramError> {
        let pattern: Sdr = self.get_encoder().encode_text(text.trim());
        self.observe_labelled_sdr(pattern, class_label)
    }

    /// Removes a single episode from the hippocampus, syncing any linked semantic triple or text index entry.
    ///
    /// # Arguments
    ///
    /// - `u32` - Episode identifier to remove.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the episode existed and was removed.
    pub fn forget_episode(&mut self, episode_id: u32) -> bool {
        let Some(payload) = self
            .get_hippocampus()
            .get(episode_id)
            .map(|ep: &Episode| ep.get_payload())
        else {
            return false;
        };
        let _: bool = self.get_mut_hippocampus().remove(episode_id);
        match payload {
            EpisodePayload::Triple {
                subject,
                relation,
                object,
            } => {
                let (neo, sdrs): (&mut Neocortex, &[Sdr]) =
                    self.get_mut_neocortex_and_lexicon_sdrs();
                let _: bool = neo.remove_fact(
                    subject,
                    relation,
                    object,
                    sdrs.get(subject as usize),
                    sdrs.get(object as usize),
                );
            }
            EpisodePayload::Text(text_id) => {
                self.unindex_text_episode(episode_id, text_id);
            }
            EpisodePayload::Raw
            | EpisodePayload::Symbol(_)
            | EpisodePayload::Scalar { .. }
            | EpisodePayload::Labelled { .. } => {}
        }
        self.sanitize_last_episode();
        true
    }

    /// Removes a semantic triple from the neocortex, its sparse bundle, and any matching hippocampal episodes.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject symbol (trimmed and lowercased before lookup).
    /// - `&str` - Relation symbol (trimmed and lowercased before lookup).
    /// - `&str` - Object symbol (trimmed and lowercased before lookup).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if a neocortical fact or at least one matching triple episode was removed.
    pub fn forget_fact(&mut self, subject: &str, relation: &str, object: &str) -> bool {
        let s_norm: Cow<'_, str> = Self::normalize_symbol_cow(subject);
        let r_norm: Cow<'_, str> = Self::normalize_symbol_cow(relation);
        let o_norm: Cow<'_, str> = Self::normalize_symbol_cow(object);
        let Some(s_id) = self
            .get_lexicon()
            .lookup_with_mode(&s_norm, EncodingMode::Symbol)
        else {
            return false;
        };
        let Some(r_id) = self
            .get_lexicon()
            .lookup_with_mode(&r_norm, EncodingMode::Symbol)
        else {
            return false;
        };
        let Some(o_id) = self
            .get_lexicon()
            .lookup_with_mode(&o_norm, EncodingMode::Symbol)
        else {
            return false;
        };
        let removed_fact: bool = {
            let (neo, sdrs): (&mut Neocortex, &[Sdr]) = self.get_mut_neocortex_and_lexicon_sdrs();
            neo.remove_fact(
                s_id,
                r_id,
                o_id,
                Some(&sdrs[s_id as usize]),
                Some(&sdrs[o_id as usize]),
            )
        };
        let removed_episodes: u32 = self
            .get_mut_hippocampus()
            .remove_matching_triples(s_id, r_id, o_id);
        if removed_episodes > 0 {
            self.sanitize_last_episode();
        }
        removed_fact || removed_episodes > 0
    }

    /// Returns ranked next-state predictions combining cortical depolarization and CA1 chains.
    ///
    /// # Arguments
    ///
    /// - `usize` - Maximum number of predictions to return.
    ///
    /// # Returns
    ///
    /// - `Vec<Prediction>` - Predictions sorted by descending confidence, then ascending text.
    #[must_use]
    pub fn predict(&self, top_k: usize) -> Vec<Prediction> {
        if top_k == 0 {
            return Vec::new();
        }
        let mut entries: Vec<(&str, u16, u16)> = Vec::new();
        let pred_sdr: &Sdr = self.get_cortex().get_last_predictive_sdr();
        let pred_cols: &Vec<PredictedColumn> = self.get_cortex().get_last_predicted_columns();
        if !pred_sdr.is_empty() {
            let target_active: u64 = u64::from(self.get_config().get_sdr().get_target_active());
            let min_overlap: u32 = ((u64::from(PRED_MIN_CONTAINMENT_BPS) * target_active)
                .div_ceil(u64::from(BPS_SCALE)))
            .max(1) as u32;
            let overlaps: Vec<BitOverlap> = self
                .get_lexicon_index()
                .query_overlaps_min(pred_sdr, min_overlap);
            for hit in overlaps {
                let id: u32 = hit.get_id();
                let entry: &LexiconEntry = &self.get_lexicon().get_entries()[id as usize];
                if entry.get_mode() != EncodingMode::Symbol {
                    continue;
                }
                let entry_bits: &[u16] = self.get_lexicon_sdrs()[id as usize].get_bits().as_slice();
                let containment: u16 = ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE))
                    / (entry_bits.len() as u64)) as u16;
                let mut col_sum: u32 = 0;
                let mut col_hits: u32 = 0;
                let mut i: usize = 0;
                let mut j: usize = 0;
                while i < entry_bits.len() && j < pred_cols.len() {
                    let bit: u16 = entry_bits[i];
                    let col: u16 = pred_cols[j].get_column();
                    if bit == col {
                        col_sum = col_sum.saturating_add(u32::from(pred_cols[j].get_score_bps()));
                        col_hits = col_hits.saturating_add(1);
                        i += 1;
                        j += 1;
                    } else if bit < col {
                        i += 1;
                    } else {
                        j += 1;
                    }
                }
                let mean_score: u32 = col_sum.checked_div(col_hits).unwrap_or(0);
                let cortex_bps: u16 =
                    ((u32::from(containment) * mean_score) / u32::from(BPS_SCALE)) as u16;
                if cortex_bps > 0 {
                    entries.push((entry.get_text().as_str(), cortex_bps, 0));
                }
            }
        }
        if let Some(cue) = self.try_get_last_cue_sdr().as_ref() {
            let hits: Vec<EpisodeMatch> = self.get_hippocampus().recall(
                cue,
                self.try_get_prev_prev_cue().as_ref(),
                PRED_EPISODIC_LIMIT,
                PRED_EPISODIC_MIN_SIM_BPS,
            );
            let episodes: &BTreeMap<u32, Episode> = self.get_hippocampus().get_episodes();
            for matched in hits {
                let ep: &Episode = &episodes[&matched.get_episode_id()];
                let Some(next_id) = ep.try_get_next_episode() else {
                    continue;
                };
                let next_ep: &Episode = &episodes[&next_id];
                let Some(label) = self.predictable_episode_label(next_ep) else {
                    continue;
                };
                let reward_adj: i32 = (next_ep.get_reward_sum_bps() / PRED_EPISODIC_REWARD_DIV)
                    .clamp(-PRED_EPISODIC_REWARD_CAP, PRED_EPISODIC_REWARD_CAP);
                let raw_ep: u32 =
                    (PRED_EPISODIC_BASE + reward_adj).clamp(0, i32::from(BPS_SCALE)) as u32;
                let ep_bps: u16 =
                    ((raw_ep * u32::from(matched.get_score_bps())) / u32::from(BPS_SCALE)) as u16;
                entries.push((label, 0, ep_bps));
            }
        }
        if entries.is_empty() {
            return Vec::new();
        }
        entries.sort_unstable_by_key(|&(text, _, _): &(&str, u16, u16)| text);
        let mut merged: Vec<(&str, u16, u16, u16)> = Vec::with_capacity(entries.len());
        let mut idx: usize = 0;
        while idx < entries.len() {
            let text: &str = entries[idx].0;
            let mut c_bps: u16 = entries[idx].1;
            let mut e_bps: u16 = entries[idx].2;
            idx += 1;
            while idx < entries.len() && entries[idx].0 == text {
                c_bps = c_bps.max(entries[idx].1);
                e_bps = e_bps.max(entries[idx].2);
                idx += 1;
            }
            let conf: u16 = if c_bps > 0 && e_bps > 0 {
                let hi: u32 = u32::from(c_bps.max(e_bps));
                let lo: u32 = u32::from(c_bps.min(e_bps));
                let bps: u32 = u32::from(BPS_SCALE);
                (hi + ((bps - hi) * lo) / (PRED_BLEND_DIV * bps)) as u16
            } else if c_bps > 0 {
                c_bps
            } else {
                e_bps
            };
            merged.push((text, conf, c_bps, e_bps));
        }
        merged.sort_unstable_by(
            |left: &(&str, u16, u16, u16), right: &(&str, u16, u16, u16)| {
                (Reverse(left.1), Reverse(left.2), Reverse(left.3), left.0).cmp(&(
                    Reverse(right.1),
                    Reverse(right.2),
                    Reverse(right.3),
                    right.0,
                ))
            },
        );
        merged.truncate(top_k);
        merged
            .into_iter()
            .map(|(text, conf, c_bps, e_bps): (&str, u16, u16, u16)| {
                Prediction::new(text.to_string(), conf, c_bps, e_bps)
            })
            .collect()
    }

    /// Returns a copy of the cortex's current predictive column SDR.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Predicted active column indices for the next time step.
    #[inline(always)]
    #[must_use]
    pub fn predict_sdr(&self) -> Sdr {
        self.get_cortex().get_last_predictive_sdr().clone()
    }

    /// Recalls top-`k` hippocampal episodes matching a raw SDR cue.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Cue pattern SDR.
    /// - `usize` - Maximum number of recall hits to return.
    ///
    /// # Returns
    ///
    /// - `Vec<QueryAnswer>` - Matching episodic recall answers sorted by descending confidence.
    #[must_use]
    pub fn recall_sdr(&self, cue: &Sdr, top_k: usize) -> Vec<QueryAnswer> {
        if top_k == 0 {
            return Vec::new();
        }
        let min_bps: u16 = self.get_config().get_hippocampus().get_min_recall_bps();
        let hits: Vec<EpisodeMatch> = self.get_hippocampus().recall(cue, None, top_k, min_bps);
        let episodes: &BTreeMap<u32, Episode> = self.get_hippocampus().get_episodes();
        let mut answers: Vec<QueryAnswer> = Vec::with_capacity(hits.len());
        for matched in hits {
            let ep: &Episode = &episodes[&matched.get_episode_id()];
            answers.push(self.format_episode_answer(ep, matched.get_score_bps()));
        }
        answers
    }

    /// Recalls top-`k` hippocampal episodes for each raw SDR cue in `cues` using three-tier dispatch and automatic CPU fallback.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of primary cue pattern SDRs.
    /// - `Option<&Sdr>` - Optional shared contextual cue pattern SDR.
    /// - `usize` - Maximum number of hits to return per cue.
    /// - `u16` - Minimum blended score in basis points required for inclusion.
    /// - `&DispatchPolicy` - Threshold policy governing CPU 1T, CPU MT, and GPU dispatch.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend; automatically falls back to CPU when unavailable.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<EpisodeMatch>>` - Ranked episodic matches per cue in input order.
    #[inline(always)]
    #[must_use]
    pub fn recall_sdr_batch(
        &self,
        cues: &[&Sdr],
        context: Option<&Sdr>,
        top_k: usize,
        min_score_bps: u16,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> Vec<Vec<EpisodeMatch>> {
        self.get_hippocampus().recall_batch(
            cues,
            context,
            top_k,
            min_score_bps,
            policy,
            accelerator,
        )
    }

    /// Encodes `query` as text and recalls matching hippocampal episodes fused with the inverted token index.
    ///
    /// # Arguments
    ///
    /// - `&str` - Text query cue.
    /// - `usize` - Maximum number of recall hits to return.
    ///
    /// # Returns
    ///
    /// - `Vec<QueryAnswer>` - Matching episodic recall answers sorted by descending confidence.
    #[must_use]
    pub fn recall_text(&self, query: &str, top_k: usize) -> Vec<QueryAnswer> {
        let trimmed: &str = query.trim();
        let cue: Sdr = self.get_encoder().encode_text(trimmed);
        self.recall_text_with_matches(trimmed, &cue, top_k).0
    }

    /// Encodes a batch of text queries with reused encoder scratch and runs batched episodic + token-index recall.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of text queries.
    /// - `usize` - Maximum number of recall hits to return per query.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<QueryAnswer>>` - Ranked recall answers per query in input order.
    #[must_use]
    pub fn recall_text_batch(&self, queries: &[&str], top_k: usize) -> Vec<Vec<QueryAnswer>> {
        if queries.is_empty() {
            return Vec::new();
        }
        if top_k == 0 {
            return vec![Vec::new(); queries.len()];
        }
        let encoder: &SdrEncoder = self.get_encoder();
        let mut acc: TextFeatureAcc = encoder.new_text_acc();
        let trimmed: Vec<&str> = queries.iter().map(|q: &&str| q.trim()).collect();
        let cues: Vec<Sdr> = trimmed
            .iter()
            .map(|text: &&str| encoder.encode_text_with_acc(text, &mut acc))
            .collect();
        let cue_refs: Vec<&Sdr> = cues.iter().collect();
        let min_bps: u16 = self.get_config().get_hippocampus().get_min_recall_bps();
        let compute_mode: ComputeMode = self.get_config().get_compute_mode();
        let policy: DispatchPolicy = DispatchPolicy::with_mode(compute_mode);
        let sdr_batches: Vec<Vec<EpisodeMatch>> = self.get_hippocampus().recall_batch(
            &cue_refs,
            None,
            top_k,
            min_bps,
            &policy,
            default_accelerator_for_mode(compute_mode),
        );
        let mut token_hashes: Vec<u64> = Vec::new();
        let mut out: Vec<Vec<QueryAnswer>> = Vec::with_capacity(queries.len());
        for (text, sdr_hits) in trimmed.into_iter().zip(sdr_batches) {
            out.push(
                self.fuse_text_recall(text, sdr_hits, top_k, &mut token_hashes)
                    .0,
            );
        }
        out
    }

    /// Classifies a feature SDR by combining consolidated neocortical assemblies and hippocampal k-NN.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query feature SDR.
    /// - `usize` - Maximum number of ranked class predictions to return.
    ///
    /// # Returns
    ///
    /// - `Vec<ClassificationResult>` - Ranked classes sorted by descending confidence.
    #[must_use]
    pub fn classify_sdr(&self, cue: &Sdr, top_k: usize) -> Vec<ClassificationResult> {
        let width: u16 = self.get_config().get_sdr().get_width();
        if top_k == 0 || cue.is_empty() || cue.get_width() != width {
            return Vec::new();
        }
        let mut merged: HashMap<&str, (u16, bool)> = HashMap::new();
        let neo_limit: usize = top_k.saturating_mul(2).saturating_add(8);
        let neo_hits: Vec<ConceptMatch> = self.get_neocortex().classify(cue, neo_limit);
        let lex_entries: &[LexiconEntry] = self.get_lexicon().get_entries().as_slice();
        for hit in neo_hits {
            let cid: u32 = hit.try_get_label_id().unwrap_or(0);
            let label: &str = lex_entries[cid as usize].get_text().as_str();
            let candidate: (u16, bool) = (hit.get_score_bps(), true);
            let entry: &mut (u16, bool) = merged.entry(label).or_insert((0, false));
            if candidate > *entry {
                *entry = candidate;
            }
        }
        let ep_hits: Vec<(u32, u16)> = self.get_hippocampus().recall_labelled(
            cue,
            CLASSIFY_RECALL_LIMIT,
            CLASSIFY_MIN_RECALL_BPS,
        );
        let mut votes: HashMap<u32, Vec<u16>> = HashMap::new();
        for (key_id, score_bps) in ep_hits {
            votes.entry(key_id).or_default().push(score_bps);
        }
        for (label_id, mut scores) in votes {
            scores.sort_unstable_by_key(|&score: &u16| Reverse(score));
            let take_count: usize = scores.len().min(CLASSIFY_TOP_VOTES);
            let mut num: u64 = 0;
            let mut den: u64 = 0;
            for &score in scores.iter().take(take_count) {
                let val: u64 = u64::from(score);
                num = num.saturating_add(val * val);
                den = den.saturating_add(val);
            }
            let mean: u32 = num.checked_div(den).unwrap_or(0) as u32;
            let extra_votes: u32 = scores.len().min(CLASSIFY_VOTE_CAP).saturating_sub(1) as u32;
            let combined: u16 = mean
                .saturating_add(extra_votes.saturating_mul(CLASSIFY_SUPPORT_BONUS))
                .min(u32::from(BPS_SCALE)) as u16;
            if let Some(label) = self.get_lexicon().resolve(label_id) {
                let candidate: (u16, bool) = (combined, false);
                let entry: &mut (u16, bool) = merged.entry(label).or_insert((0, false));
                if candidate > *entry {
                    *entry = candidate;
                }
            }
        }
        let mut ranked: Vec<(&str, u16, bool)> = merged
            .into_iter()
            .map(|(label, (score, from_neo)): (&str, (u16, bool))| (label, score, from_neo))
            .collect();
        ranked.sort_unstable_by_key(|&(label, score, from_neo): &(&str, u16, bool)| {
            (Reverse(score), Reverse(from_neo), label)
        });
        ranked.truncate(top_k);
        ranked
            .into_iter()
            .map(|(label, score, from_neo): (&str, u16, bool)| {
                ClassificationResult::new(label.to_string(), score, from_neo)
            })
            .collect()
    }

    /// Encodes `text` and returns ranked class assignments.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text to classify.
    /// - `usize` - Maximum number of ranked classes to return.
    ///
    /// # Returns
    ///
    /// - `Vec<ClassificationResult>` - Ranked classes sorted by descending confidence.
    #[must_use]
    pub fn classify_text(&self, text: &str, top_k: usize) -> Vec<ClassificationResult> {
        let cue: Sdr = self.get_encoder().encode_text(text.trim());
        self.classify_sdr(&cue, top_k)
    }

    /// Encodes a batch of texts using shared encoder scratch and returns ranked classes for each text.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of input texts to classify.
    /// - `usize` - Maximum number of ranked classes to return per text.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<ClassificationResult>>` - Ranked class predictions per input text in order.
    #[must_use]
    pub fn classify_text_batch(
        &self,
        texts: &[&str],
        top_k: usize,
    ) -> Vec<Vec<ClassificationResult>> {
        if texts.is_empty() {
            return Vec::new();
        }
        if top_k == 0 {
            return vec![Vec::new(); texts.len()];
        }
        let encoder: &SdrEncoder = self.get_encoder();
        let mut acc: TextFeatureAcc = encoder.new_text_acc();
        let mut out: Vec<Vec<ClassificationResult>> = Vec::with_capacity(texts.len());
        for text in texts {
            let cue: Sdr = encoder.encode_text_with_acc(text.trim(), &mut acc);
            out.push(self.classify_sdr(&cue, top_k));
        }
        out
    }

    /// Queries direct and multi-hop neocortical semantic facts matching an optional triple mask.
    ///
    /// # Arguments
    ///
    /// - `Option<&str>` - Optional subject filter (`None` acts as wildcard).
    /// - `Option<&str>` - Optional relation filter (`None` acts as wildcard).
    /// - `Option<&str>` - Optional object filter (`None` acts as wildcard).
    /// - `usize` - Maximum number of answers to return.
    ///
    /// # Returns
    ///
    /// - `Vec<QueryAnswer>` - Matching direct or inferred answers with derivation explanations.
    #[must_use]
    pub fn query_relation(
        &self,
        subject: Option<&str>,
        relation: Option<&str>,
        object: Option<&str>,
        top_k: usize,
    ) -> Vec<QueryAnswer> {
        if top_k == 0 {
            return Vec::new();
        }
        let s_id: Option<u32> = match subject {
            Some(raw) => {
                let norm: Cow<'_, str> = Self::normalize_symbol_cow(raw);
                let Some(found) = self
                    .get_lexicon()
                    .lookup_with_mode(&norm, EncodingMode::Symbol)
                else {
                    return Vec::new();
                };
                Some(found)
            }
            None => None,
        };
        let r_id: Option<u32> = match relation {
            Some(raw) => {
                let norm: Cow<'_, str> = Self::normalize_symbol_cow(raw);
                let Some(found) = self
                    .get_lexicon()
                    .lookup_with_mode(&norm, EncodingMode::Symbol)
                else {
                    return Vec::new();
                };
                Some(found)
            }
            None => None,
        };
        let o_id: Option<u32> = match object {
            Some(raw) => {
                let norm: Cow<'_, str> = Self::normalize_symbol_cow(raw);
                let Some(found) = self
                    .get_lexicon()
                    .lookup_with_mode(&norm, EncodingMode::Symbol)
                else {
                    return Vec::new();
                };
                Some(found)
            }
            None => None,
        };
        self.query_relation_ids(s_id, r_id, o_id, top_k)
    }

    /// Queries direct and multi-hop neocortical semantic facts using pre-resolved symbol identifiers.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Optional subject symbol identifier.
    /// - `Option<u32>` - Optional relation symbol identifier.
    /// - `Option<u32>` - Optional object symbol identifier.
    /// - `usize` - Maximum number of answers to return.
    ///
    /// # Returns
    ///
    /// - `Vec<QueryAnswer>` - Matching direct or inferred answers with derivation explanations.
    fn query_relation_ids(
        &self,
        s_id: Option<u32>,
        r_id: Option<u32>,
        o_id: Option<u32>,
        top_k: usize,
    ) -> Vec<QueryAnswer> {
        let max_hops: u8 = self.get_config().get_neocortex().get_max_query_hops();
        let matches: Vec<RelationMatch> =
            self.get_neocortex().query_facts(s_id, r_id, o_id, max_hops);
        let mut answers: Vec<QueryAnswer> = Vec::with_capacity(matches.len().min(top_k));
        for matched in matches.into_iter().take(top_k) {
            let s_txt: &str = self
                .get_lexicon()
                .resolve(matched.get_subject())
                .unwrap_or(QUERY_WILDCARD);
            let r_txt: &str = self
                .get_lexicon()
                .resolve(matched.get_relation())
                .unwrap_or(QUERY_WILDCARD);
            let o_txt: &str = self
                .get_lexicon()
                .resolve(matched.get_object())
                .unwrap_or(QUERY_WILDCARD);
            let text: String = if s_id.is_some() && r_id.is_some() && o_id.is_none() {
                o_txt.to_string()
            } else if s_id.is_none() && r_id.is_some() && o_id.is_some() {
                s_txt.to_string()
            } else if s_id.is_some() && r_id.is_none() && o_id.is_some() {
                r_txt.to_string()
            } else {
                format!("{s_txt} {r_txt} {o_txt}")
            };
            let is_hyp: bool = matched.get_status() == FactStatus::Hypothesis;
            let source: AnswerSource = if matched.get_hops() == 1 && !is_hyp {
                AnswerSource::SemanticFact
            } else {
                AnswerSource::InferredFact
            };
            let explanation: String = self.format_derivation_path(matched.get_path());
            answers.push(QueryAnswer::new(
                text,
                matched.get_confidence_bps(),
                source,
                is_hyp,
                explanation,
            ));
        }
        answers
    }

    /// Solves an analogy query `a : b :: c : ?` via relational matching and SBC vector algebra.
    ///
    /// # Arguments
    ///
    /// - `&str` - First term `a` of the reference pair.
    /// - `&str` - Second term `b` of the reference pair.
    /// - `&str` - Probe term `c` whose counterpart is sought.
    /// - `usize` - Maximum number of ranked completions to return.
    ///
    /// # Returns
    ///
    /// - `Vec<AnalogyResult>` - Ranked analogy completions sorted by descending confidence.
    #[must_use]
    pub fn analogy(&self, a: &str, b: &str, c: &str, top_k: usize) -> Vec<AnalogyResult> {
        if top_k == 0 {
            return Vec::new();
        }
        let a_norm: Cow<'_, str> = Self::normalize_symbol_cow(a);
        let b_norm: Cow<'_, str> = Self::normalize_symbol_cow(b);
        let c_norm: Cow<'_, str> = Self::normalize_symbol_cow(c);
        let excluded: [&str; 3] = [a_norm.as_ref(), b_norm.as_ref(), c_norm.as_ref()];
        let mut results: BTreeMap<String, AnalogyResult> = BTreeMap::new();
        let id_a: Option<u32> = self
            .get_lexicon()
            .lookup_with_mode(&a_norm, EncodingMode::Symbol);
        let id_b: Option<u32> = self
            .get_lexicon()
            .lookup_with_mode(&b_norm, EncodingMode::Symbol);
        let id_c: Option<u32> = self
            .get_lexicon()
            .lookup_with_mode(&c_norm, EncodingMode::Symbol);
        let block_size: u16 = self.get_config().get_sdr().get_block_size();
        let c_sdr: Sdr = self.get_encoder().encode_symbol(&c_norm);
        if let (Some(a_u), Some(b_u), Some(c_u)) = (id_a, id_b, id_c) {
            let rel_hits: Vec<RelationMatch> =
                self.get_neocortex()
                    .analogy_relations(a_u, b_u, c_u, top_k.saturating_mul(2));
            for hit in rel_hits {
                let answer: &str = self.get_lexicon().get_entries()[hit.get_object() as usize]
                    .get_text()
                    .as_str();
                if excluded.contains(&answer) {
                    continue;
                }
                let rel_name: String = self
                    .get_lexicon()
                    .resolve(hit.get_relation())
                    .unwrap_or(QUERY_WILDCARD)
                    .to_string();
                let candidate: AnalogyResult = AnalogyResult::new(
                    answer.to_string(),
                    rel_name,
                    hit.get_confidence_bps(),
                    false,
                );
                Self::insert_best_analogy(&mut results, candidate);
            }
        }
        if results.len() < top_k
            && let (Some(a_u), Some(b_u)) = (id_a, id_b)
        {
            let direct_rels: Vec<RelationMatch> =
                self.get_neocortex()
                    .query_facts(Some(a_u), None, Some(b_u), 1);
            for rel_match in direct_rels {
                let r_id: u32 = rel_match.get_relation();
                let Some(bundle) = self.get_neocortex().get_bundle(r_id) else {
                    continue;
                };
                let rel_name: String = self
                    .get_lexicon()
                    .resolve(r_id)
                    .unwrap_or(QUERY_WILDCARD)
                    .to_string();
                let unbound: Sdr = bundle
                    .unbind_to_sdr(&c_sdr, block_size)
                    .permute_blocks(-1, block_size);
                let hits: Vec<BitOverlap> = self.get_lexicon_index().query_overlaps(&unbound);
                for hit in hits {
                    let cand_id: u32 = hit.get_id();
                    let entry: &LexiconEntry = &self.get_lexicon().get_entries()[cand_id as usize];
                    if entry.get_mode() != EncodingMode::Symbol
                        || excluded.contains(&entry.get_text().as_str())
                    {
                        continue;
                    }
                    let cand_sdr: &Sdr = &self.get_lexicon_sdrs()[cand_id as usize];
                    let score: u16 = self
                        .get_neocortex()
                        .score_bundle_object(r_id, &c_sdr, cand_sdr);
                    if score >= ANALOGY_MIN_VECTOR_BPS {
                        let candidate: AnalogyResult = AnalogyResult::new(
                            entry.get_text().clone(),
                            rel_name.clone(),
                            score,
                            true,
                        );
                        Self::insert_best_analogy(&mut results, candidate);
                    }
                }
            }
        }
        let a_sdr: Sdr = self.get_encoder().encode_symbol(&a_norm);
        let b_sdr: Sdr = self.get_encoder().encode_symbol(&b_norm);
        let target: Sdr = c_sdr.bind(&b_sdr.unbind(&a_sdr, block_size), block_size);
        let hits: Vec<BitOverlap> = self.get_lexicon_index().query_overlaps(&target);
        for hit in hits {
            let cand_id: u32 = hit.get_id();
            let entry: &LexiconEntry = &self.get_lexicon().get_entries()[cand_id as usize];
            if entry.get_mode() != EncodingMode::Symbol
                || excluded.contains(&entry.get_text().as_str())
            {
                continue;
            }
            let cand_sdr: &Sdr = &self.get_lexicon_sdrs()[cand_id as usize];
            let score: u16 = cand_sdr.similarity_bps(&target);
            if score >= ANALOGY_MIN_VECTOR_BPS {
                let candidate: AnalogyResult =
                    AnalogyResult::new(entry.get_text().clone(), String::new(), score, true);
                Self::insert_best_analogy(&mut results, candidate);
            }
        }
        let mut ranked: Vec<AnalogyResult> = results.into_values().collect();
        ranked.sort_by(|left: &AnalogyResult, right: &AnalogyResult| {
            (
                left.get_via_vector_algebra(),
                Reverse(left.get_confidence_bps()),
                left.get_answer(),
            )
                .cmp(&(
                    right.get_via_vector_algebra(),
                    Reverse(right.get_confidence_bps()),
                    right.get_answer(),
                ))
        });
        ranked.truncate(top_k);
        ranked
    }

    /// Answers a wildcard triple (`s r ?`) or free-form lexical query across memory subsystems.
    ///
    /// # Arguments
    ///
    /// - `&str` - Query string or three-token wildcard triple pattern.
    /// - `usize` - Maximum number of provenance-tagged answers to return.
    ///
    /// # Returns
    ///
    /// - `Vec<QueryAnswer>` - Deduplicated answers sorted by descending confidence.
    #[inline(always)]
    #[must_use]
    pub fn ask(&self, query: &str, top_k: usize) -> Vec<QueryAnswer> {
        self.ask_with_recall(query, top_k).0
    }

    /// Answers a batch of natural-language or structured queries in input order.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of query strings.
    /// - `usize` - Maximum number of ranked answers to return per query.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<QueryAnswer>>` - Ranked deduplicated answers per query.
    #[must_use]
    pub fn ask_batch(&self, queries: &[&str], top_k: usize) -> Vec<Vec<QueryAnswer>> {
        queries
            .iter()
            .map(|query: &&str| self.ask(query, top_k))
            .collect()
    }

    /// Evaluates `query` under [`GroundedQuery::strict`], abstaining when closed-world evidence is insufficient.
    ///
    /// # Arguments
    ///
    /// - `&str` - Natural-language or wildcard triple query.
    ///
    /// # Returns
    ///
    /// - `GroundVerdict` - Grounded verdict with citations or an explicit abstention.
    #[inline(always)]
    #[must_use]
    pub fn ask_grounded(&self, query: &str) -> GroundVerdict {
        GroundedQuery::strict().answer(self, query)
    }

    /// Verifies a triple claim `(subject, relation, object)` under [`GroundedQuery::strict`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject symbol of the claim.
    /// - `&str` - Relation symbol of the claim.
    /// - `&str` - Object symbol of the claim.
    ///
    /// # Returns
    ///
    /// - `GroundVerdict` - Grounded verdict when supported under strict policy, otherwise an abstention.
    #[inline(always)]
    #[must_use]
    pub fn check_claim(&self, subject: &str, relation: &str, object: &str) -> GroundVerdict {
        GroundedQuery::strict().check_claim(self, subject, relation, object)
    }

    /// Answers `query` while also returning the fused episodic recall hits from a single `encode_text` pass.
    ///
    /// # Arguments
    ///
    /// - `&str` - Query string or three-token wildcard triple pattern.
    /// - `usize` - Maximum number of answers and recall matches to return.
    ///
    /// # Returns
    ///
    /// - `(Vec<QueryAnswer>, Vec<EpisodeMatch>)` - Ranked deduplicated answers paired with fused episodic recall hits.
    #[must_use]
    pub(crate) fn ask_with_recall(
        &self,
        query: &str,
        top_k: usize,
    ) -> (Vec<QueryAnswer>, Vec<EpisodeMatch>) {
        if top_k == 0 {
            return (Vec::new(), Vec::new());
        }
        let trimmed: &str = query.trim();
        if trimmed.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut parts: [&str; 4] = [""; 4];
        let mut part_count: usize = 0;
        let mut wildcards: usize = 0;
        for tok in trimmed.split_whitespace() {
            if part_count == 4 {
                break;
            }
            parts[part_count] = tok;
            part_count += 1;
            if tok == QUERY_WILDCARD {
                wildcards += 1;
            }
        }
        if part_count == 3 && wildcards == 1 {
            let s_opt: Option<&str> = if parts[0] == QUERY_WILDCARD {
                None
            } else {
                Some(parts[0])
            };
            let r_opt: Option<&str> = if parts[1] == QUERY_WILDCARD {
                None
            } else {
                Some(parts[1])
            };
            let o_opt: Option<&str> = if parts[2] == QUERY_WILDCARD {
                None
            } else {
                Some(parts[2])
            };
            return (self.query_relation(s_opt, r_opt, o_opt, top_k), Vec::new());
        }
        let mut answers: BTreeMap<(AnswerSource, String), QueryAnswer> = BTreeMap::new();
        self.collect_relational_answers(trimmed, top_k, &mut answers);
        let query_sdr: Sdr = self.get_encoder().encode_text(trimmed);
        let (recall_answers, recall_matches): (Vec<QueryAnswer>, Vec<EpisodeMatch>) =
            self.recall_text_with_matches(trimmed, &query_sdr, top_k);
        for ans in recall_answers {
            Self::insert_best_answer(&mut answers, ans);
        }
        let concepts: Vec<ConceptMatch> =
            self.get_neocortex()
                .match_concepts(&query_sdr, top_k, CONCEPT_MATCH_MIN_BPS);
        for concept in concepts {
            if let Some(label_id) = concept.try_get_label_id() {
                let label: &str = self.get_lexicon().get_entries()[label_id as usize]
                    .get_text()
                    .as_str();
                let ans: QueryAnswer = QueryAnswer::new(
                    label.to_string(),
                    concept.get_score_bps(),
                    AnswerSource::Concept,
                    false,
                    EXPL_CONCEPT_MATCH.to_string(),
                );
                Self::insert_best_answer(&mut answers, ans);
            }
        }
        for cls in self.classify_sdr(&query_sdr, top_k) {
            let ans: QueryAnswer = QueryAnswer::new(
                cls.get_label().clone(),
                cls.get_confidence_bps(),
                AnswerSource::Concept,
                false,
                EXPL_CONCEPT_MATCH.to_string(),
            );
            Self::insert_best_answer(&mut answers, ans);
        }
        let mut ranked: Vec<QueryAnswer> = answers.into_values().collect();
        ranked.sort_by(|left: &QueryAnswer, right: &QueryAnswer| {
            (
                Reverse(left.get_confidence_bps()),
                Reverse(Self::source_priority(left.get_source())),
                left.get_text(),
            )
                .cmp(&(
                    Reverse(right.get_confidence_bps()),
                    Reverse(Self::source_priority(right.get_source())),
                    right.get_text(),
                ))
        });
        ranked.truncate(top_k);
        (ranked, recall_matches)
    }

    /// Applies signed reward feedback, computing dopamine RPE and updating eligibility traces.
    ///
    /// # Arguments
    ///
    /// - `i16` - External reward in signed basis points (clamped to `-10_000..=10_000`).
    ///
    /// # Returns
    ///
    /// - `FeedbackReport` - Baseline shift, reward prediction error, and synapse update count.
    pub fn feedback(&mut self, reward_bps: i16) -> FeedbackReport {
        let limit: i16 = BPS_SCALE as i16;
        let reward: i16 = reward_bps.clamp(-limit, limit);
        let baseline_before: i16 = self.get_reward_baseline_bps();
        let rpe_i32: i32 = (i32::from(reward) - i32::from(baseline_before))
            .clamp(-i32::from(BPS_SCALE), i32::from(BPS_SCALE));
        let rpe: i16 = rpe_i32 as i16;
        let alpha: i32 = i32::from(self.get_config().get_neuromod().get_reward_ema_alpha_bps());
        let baseline_after: i16 =
            (i32::from(baseline_before) + (rpe_i32 * alpha) / i32::from(BPS_SCALE))
                .clamp(-i32::from(BPS_SCALE), i32::from(BPS_SCALE)) as i16;
        self.set_reward_baseline_bps(baseline_after);
        self.get_mut_modulator().set_da_bps(rpe);
        let synapses_updated: u32 = self.get_mut_cortex().apply_reward(rpe);
        if let Some(ep_id) = self.try_get_last_episode_id() {
            let _: bool = self.get_mut_hippocampus().apply_reward(ep_id, rpe);
        }
        FeedbackReport::new(
            reward,
            baseline_before,
            baseline_after,
            rpe,
            synapses_updated,
        )
    }

    /// Runs an offline NREM + REM sleep consolidation cycle to compress and abstract memory.
    ///
    /// # Arguments
    ///
    /// - `SleepConfig` - Parameters governing NREM replay, pruning, and REM rule induction.
    ///
    /// # Returns
    ///
    /// - `Result<SleepReport, EngramError>` - Consolidation counts and before/after `.eng` byte sizes.
    pub fn sleep(&mut self, config: SleepConfig) -> Result<SleepReport, EngramError> {
        SleepEngine::run(self, config)
    }

    /// Returns a complete structural, serialized `.eng` byte-breakdown, and RAM telemetry snapshot.
    ///
    /// # Returns
    ///
    /// - `Result<BrainStats, EngramError>` - Aggregated telemetry across all subsystems.
    pub fn inspect(&self) -> Result<BrainStats, EngramError> {
        let codec: CodecBreakdown = EngramCodec::measure_brain(self)?;
        let cortex: CortexStats = self.get_cortex().stats();
        let hippocampus: HippocampusStats = self.get_hippocampus().stats();
        let neocortex: NeocortexStats = self.get_neocortex().stats();
        let mut sdr_cache_ram: usize = self.get_lexicon_sdrs().capacity() * size_of::<Sdr>();
        for sdr in self.get_lexicon_sdrs() {
            sdr_cache_ram =
                sdr_cache_ram.saturating_add(sdr.get_bits().capacity() * size_of::<u16>());
        }
        let mut text_idx_ram: usize = self.get_text_episode_lex().len().saturating_mul(
            TEXT_INDEX_ENTRY_OVERHEAD
                .saturating_add(size_of::<u32>())
                .saturating_add(size_of::<u32>()),
        );
        for list in self.get_text_token_index().values() {
            text_idx_ram = text_idx_ram
                .saturating_add(TEXT_INDEX_ENTRY_OVERHEAD)
                .saturating_add(size_of::<u64>())
                .saturating_add(size_of::<Vec<u32>>())
                .saturating_add(list.capacity() * size_of::<u32>());
        }
        let ram: usize = size_of::<Self>()
            .saturating_add(self.get_lexicon().estimated_ram_bytes())
            .saturating_add(self.get_lexicon_index().estimated_ram_bytes())
            .saturating_add(sdr_cache_ram)
            .saturating_add(text_idx_ram)
            .saturating_add(cortex.get_estimated_ram_bytes())
            .saturating_add(hippocampus.get_estimated_ram_bytes())
            .saturating_add(neocortex.get_estimated_ram_bytes());
        let mut stats: BrainStats = BrainStats::default();
        stats
            .set_step_count(self.get_step_count())
            .set_lexicon_count(self.get_lexicon().len() as u32)
            .set_modulator(*self.get_modulator())
            .set_cortex(cortex)
            .set_hippocampus(hippocampus)
            .set_neocortex(neocortex)
            .set_codec(codec)
            .set_estimated_ram_bytes(ram);
        Ok(stats)
    }

    /// Assembles a fresh brain from validated configuration and initialized subsystem stores.
    ///
    /// # Arguments
    ///
    /// - `BrainConfig` - Validated top-level configuration governing all subsystems.
    /// - `Cortex` - Initialized cortical predictive-coding engine.
    /// - `Hippocampus` - Initialized episodic hippocampal store.
    /// - `Neocortex` - Initialized semantic neocortical store.
    #[inline]
    fn from_parts(
        config: BrainConfig,
        cortex: Cortex,
        hippocampus: Hippocampus,
        neocortex: Neocortex,
    ) -> Self {
        let sdr_cfg: SdrConfig = *config.get_sdr();
        let encoder: SdrEncoder = SdrEncoder::new(sdr_cfg, *config.get_encoder());
        let modulator: NeuromodulatorState = NeuromodulatorState::new(
            config.get_neuromod().get_initial_ach_bps(),
            config.get_neuromod().get_initial_ne_bps(),
            0,
        );
        let width: u16 = sdr_cfg.get_width();
        Self {
            config,
            encoder,
            lexicon: Lexicon::new(),
            cortex,
            hippocampus,
            neocortex,
            modulator,
            step_count: 0,
            rng_state: config.get_seed(),
            reward_baseline_bps: 0,
            last_episode_id: None,
            last_cue_sdr: None,
            apical_sdr: None,
            lexicon_index: InvertedBitIndex::with_width(width),
            lexicon_sdrs: Vec::new(),
            text_token_index: HashMap::new(),
            text_episode_lex: HashMap::new(),
            prev_prev_cue: None,
        }
    }

    /// Builds a brain from a compile-time validated preset configuration.
    ///
    /// # Arguments
    ///
    /// - `BrainConfig` - Preset configuration guaranteed to satisfy [`BrainConfig::validate`].
    #[inline(always)]
    fn build_preset(config: BrainConfig) -> Self {
        let sdr_cfg: SdrConfig = *config.get_sdr();
        let cortex: Cortex = Cortex::new_unchecked(
            sdr_cfg,
            *config.get_cortex(),
            *config.get_neuromod(),
            config.get_seed(),
        );
        let hippocampus: Hippocampus =
            Hippocampus::new_unchecked(sdr_cfg, *config.get_hippocampus());
        let neocortex: Neocortex = Neocortex::new_unchecked(sdr_cfg, *config.get_neocortex());
        Self::from_parts(config, cortex, hippocampus, neocortex)
    }

    /// Normalizes a symbol without allocating when `raw` is already trimmed lowercase ASCII.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw identifier string.
    ///
    /// # Returns
    ///
    /// - `Cow<'_, str>` - Borrowed slice when already normalized, otherwise owned normalized string.
    #[inline(always)]
    fn normalize_symbol_cow(raw: &str) -> Cow<'_, str> {
        let trimmed: &str = raw.trim();
        if trimmed
            .bytes()
            .all(|byte: u8| byte.is_ascii() && !byte.is_ascii_uppercase())
        {
            Cow::Borrowed(trimmed)
        } else {
            Cow::Owned(trimmed.to_lowercase())
        }
    }

    /// Encodes a `(text, mode)` pair directly without allocating an intermediate [`LexiconEntry`].
    ///
    /// # Arguments
    ///
    /// - `&SdrEncoder` - Encoder instance.
    /// - `&str` - Pre-normalized entry text.
    /// - `EncodingMode` - Encoding mode tag.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Encoded sparse block code.
    #[inline(always)]
    fn encode_mode(encoder: &SdrEncoder, text: &str, mode: EncodingMode) -> Sdr {
        match mode {
            EncodingMode::Symbol | EncodingMode::ScalarChannel => encoder.encode_symbol(text),
            EncodingMode::Text => encoder.encode_text(text),
            EncodingMode::Category => encoder.encode_category(EMPTY_NS, text),
        }
    }

    /// Interns an entry into the lexicon and updates the inverted decode index and role hints.
    ///
    /// # Arguments
    ///
    /// - `&str` - Pre-normalized entry text.
    /// - `EncodingMode` - Encoding mode tag.
    ///
    /// # Returns
    ///
    /// - `u32` - Existing or newly allocated lexicon identifier.
    fn intern_entry(&mut self, text: &str, mode: EncodingMode) -> u32 {
        let prev_len: usize = self.get_lexicon().len();
        let id: u32 = self.get_mut_lexicon().intern(text, mode);
        if self.get_lexicon().len() > prev_len {
            let sdr: Sdr = Self::encode_mode(self.get_encoder(), text, mode);
            self.get_mut_lexicon_index().insert(id, &sdr);
            self.get_mut_lexicon_sdrs().push(sdr);
            if mode == EncodingMode::Symbol
                && (INHERITANCE_RELATIONS.contains(&text) || TRANSITIVE_RELATIONS.contains(&text))
            {
                self.sync_relation_roles();
            }
        }
        id
    }

    /// Returns the cached SDR for `id` from the lexicon SDR cache.
    ///
    /// # Arguments
    ///
    /// - `u32` - Existing lexicon identifier within `0..lexicon.len()`.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Cached encoded SDR.
    #[inline(always)]
    fn cached_sdr(&self, id: u32) -> Sdr {
        self.get_lexicon_sdrs()[id as usize].clone()
    }

    /// Synchronizes default inheritance and transitive relation IDs already present in the lexicon.
    fn sync_relation_roles(&mut self) {
        let mut inheritance: Vec<u32> = Vec::new();
        for name in INHERITANCE_RELATIONS {
            if let Some(id) = self
                .get_lexicon()
                .lookup_with_mode(name, EncodingMode::Symbol)
            {
                inheritance.push(id);
            }
        }
        let mut transitive: Vec<u32> = Vec::new();
        for name in TRANSITIVE_RELATIONS {
            if let Some(id) = self
                .get_lexicon()
                .lookup_with_mode(name, EncodingMode::Symbol)
            {
                transitive.push(id);
            }
        }
        self.get_mut_neocortex()
            .set_relation_roles(inheritance, transitive);
    }

    /// Returns disjoint borrows of the mutable neocortex and cached lexicon SDR slice.
    ///
    /// # Returns
    ///
    /// - `(&mut Neocortex, &[Sdr])` - Mutable neocortex reference paired with cached lexicon SDRs.
    #[inline(always)]
    pub(crate) fn get_mut_neocortex_and_lexicon_sdrs(&mut self) -> (&mut Neocortex, &[Sdr]) {
        (&mut self.neocortex, self.lexicon_sdrs.as_slice())
    }

    /// Returns disjoint borrows of the mutable cortex and optional apical context SDR.
    ///
    /// # Returns
    ///
    /// - `(&mut Cortex, Option<&Sdr>)` - Mutable cortex reference paired with borrowed apical context.
    #[inline(always)]
    fn get_mut_cortex_and_apical(&mut self) -> (&mut Cortex, Option<&Sdr>) {
        (&mut self.cortex, self.apical_sdr.as_ref())
    }

    /// Returns disjoint borrows of the mutable cortex and immutable hippocampus.
    ///
    /// # Returns
    ///
    /// - `(&mut Cortex, &Hippocampus)` - Mutable cortex reference paired with immutable hippocampus.
    #[inline(always)]
    pub(crate) fn get_mut_cortex_and_hippocampus(&mut self) -> (&mut Cortex, &Hippocampus) {
        (&mut self.cortex, &self.hippocampus)
    }

    /// Returns disjoint borrows of the mutable neocortex and immutable hippocampus.
    ///
    /// # Returns
    ///
    /// - `(&mut Neocortex, &Hippocampus)` - Mutable neocortex reference paired with immutable hippocampus.
    #[inline(always)]
    pub(crate) fn get_mut_neocortex_and_hippocampus(&mut self) -> (&mut Neocortex, &Hippocampus) {
        (&mut self.neocortex, &self.hippocampus)
    }

    /// Queries live `EpisodePayload::Text` episodes matching `tokens` via the inverted token-hash index.
    ///
    /// # Arguments
    ///
    /// - `&[String]` - Lowercase index tokens to look up.
    /// - `bool` - When `true`, requires every unique query token to match (AND intersection); otherwise unions with IDF scoring.
    /// - `usize` - Maximum number of `(episode_id, text_lexicon_id, idf_score_bps)` matches to return.
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, u32, u16)>` - Deterministic matches sorted by descending score then ascending episode ID.
    #[must_use]
    pub(crate) fn find_text_episodes_by_tokens(
        &self,
        tokens: &[String],
        require_all: bool,
        limit: usize,
    ) -> Vec<(u32, u32, u16)> {
        let mut hashes: Vec<u64> = tokens
            .iter()
            .map(|tok: &String| SeededRng::hash_str(INDEX_HASH_SEED, tok))
            .collect();
        hashes.sort_unstable();
        hashes.dedup();
        self.find_text_episodes_by_hashes(&hashes, require_all, limit)
    }

    /// Queries live `EpisodePayload::Text` episodes matching sorted unique token `hashes`.
    ///
    /// # Arguments
    ///
    /// - `&[u64]` - Sorted deduplicated FNV-1a-64 token hashes.
    /// - `bool` - When `true`, requires every hash to match (AND intersection); otherwise unions with IDF scoring.
    /// - `usize` - Maximum number of `(episode_id, text_lexicon_id, idf_score_bps)` matches to return.
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, u32, u16)>` - Deterministic matches sorted by descending score then ascending episode ID.
    fn find_text_episodes_by_hashes(
        &self,
        hashes: &[u64],
        require_all: bool,
        limit: usize,
    ) -> Vec<(u32, u32, u16)> {
        let total_docs: u64 = self.get_text_episode_lex().len() as u64;
        if hashes.is_empty() || total_docs == 0 {
            return Vec::new();
        }
        let index: &HashMap<u64, Vec<u32>> = self.get_text_token_index();
        let mut lists: Vec<&[u32]> = Vec::with_capacity(hashes.len());
        let mut total_query_idf: u64 = 0;
        for &hash in hashes {
            if let Some(list) = index.get(&hash) {
                total_query_idf =
                    total_query_idf.saturating_add(Self::idf_weight(total_docs, list.len() as u64));
                lists.push(list.as_slice());
            } else if require_all {
                return Vec::new();
            } else {
                total_query_idf = total_query_idf.saturating_add(Self::idf_weight(total_docs, 1));
            }
        }
        if lists.is_empty() {
            return Vec::new();
        }
        let text_lex: &HashMap<u32, u32> = self.get_text_episode_lex();
        if require_all {
            lists.sort_unstable_by_key(|list: &&[u32]| list.len());
            let mut candidates: Vec<u32> = lists[0].to_vec();
            for other in &lists[1..] {
                candidates = Self::intersect_sorted_u32(&candidates, other);
                if candidates.is_empty() {
                    return Vec::new();
                }
            }
            candidates.truncate(limit);
            return candidates
                .into_iter()
                .map(|ep_id: u32| (ep_id, text_lex[&ep_id], BPS_SCALE))
                .collect();
        }
        let mut min_id: u32 = u32::MAX;
        let mut max_id: u32 = 0;
        for list in &lists {
            min_id = min_id.min(list[0]);
            max_id = max_id.max(list[list.len() - 1]);
        }
        let span: u64 = u64::from(max_id - min_id) + 1;
        let mut scored: Vec<(u32, u16)> = if span <= TEXT_INDEX_STACK_SPAN as u64 {
            let mut acc: [u32; TEXT_INDEX_STACK_SPAN] = [0; TEXT_INDEX_STACK_SPAN];
            Self::score_dense_text_hits(
                &lists,
                min_id,
                &mut acc[..span as usize],
                total_docs,
                total_query_idf,
            )
        } else if span <= TEXT_INDEX_DENSE_MAX_SPAN as u64 {
            let mut acc: Vec<u32> = vec![0; span as usize];
            Self::score_dense_text_hits(&lists, min_id, &mut acc, total_docs, total_query_idf)
        } else {
            let mut acc: HashMap<u32, u64> = HashMap::new();
            for list in &lists {
                let weight: u64 = Self::idf_weight(total_docs, list.len() as u64);
                for &ep_id in *list {
                    let slot: &mut u64 = acc.entry(ep_id).or_insert(0);
                    *slot = slot.saturating_add(weight);
                }
            }
            let bps: u64 = u64::from(BPS_SCALE);
            acc.into_iter()
                .map(|(ep_id, matched): (u32, u64)| {
                    let score: u16 =
                        ((matched.saturating_mul(bps)) / total_query_idf).min(bps) as u16;
                    (ep_id, score)
                })
                .collect()
        };
        if scored.len() > limit {
            scored.select_nth_unstable_by_key(limit, |&(id, sc): &(u32, u16)| (Reverse(sc), id));
            scored.truncate(limit);
        }
        scored.sort_unstable_by_key(|&(id, sc): &(u32, u16)| (Reverse(sc), id));
        scored
            .into_iter()
            .map(|(ep_id, score): (u32, u16)| (ep_id, text_lex[&ep_id], score))
            .collect()
    }

    /// Intersects two strictly ascending `u32` posting slices using advancing exponential galloping.
    ///
    /// # Arguments
    ///
    /// - `&[u32]` - Shorter sorted candidate list.
    /// - `&[u32]` - Longer sorted posting list to gallop across.
    ///
    /// # Returns
    ///
    /// - `Vec<u32>` - Sorted intersection preserving ascending order.
    fn intersect_sorted_u32(candidates: &[u32], other: &[u32]) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::with_capacity(candidates.len());
        let mut pos: usize = 0;
        let other_len: usize = other.len();
        for &target in candidates {
            if pos >= other_len {
                break;
            }
            if other[pos] < target {
                let mut step: usize = 1;
                let mut lo: usize = pos;
                while lo + step < other_len && other[lo + step] < target {
                    lo += step;
                    step <<= 1;
                }
                let hi: usize = (lo + step).min(other_len);
                pos = lo + other[lo..hi].partition_point(|&val: &u32| val < target);
            }
            if pos < other_len && other[pos] == target {
                out.push(target);
                pos += 1;
            }
        }
        out
    }

    /// Accumulates union IDF scores into a zero-initialized dense slice indexed by `ep_id - min_id`.
    ///
    /// # Arguments
    ///
    /// - `&[&[u32]]` - Non-empty sorted posting slices matching query tokens.
    /// - `u32` - Minimum episode identifier present across `lists`.
    /// - `&mut [u32]` - Zeroed dense accumulator slice covering `0..=(max_id - min_id)`.
    /// - `u64` - Total live text episode count (`>= 1`).
    /// - `u64` - Total query IDF denominator (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, u16)>` - Unsorted `(episode_id, normalized_score_bps)` pairs for all touched episodes.
    fn score_dense_text_hits(
        lists: &[&[u32]],
        min_id: u32,
        acc: &mut [u32],
        total_docs: u64,
        total_query_idf: u64,
    ) -> Vec<(u32, u16)> {
        let mut touched: Vec<u32> = Vec::new();
        for &list in lists {
            let weight: u32 = Self::idf_weight(total_docs, list.len() as u64) as u32;
            for &ep_id in list {
                let slot: usize = (ep_id - min_id) as usize;
                let prev: u32 = acc[slot];
                if prev == 0 {
                    touched.push(ep_id);
                }
                acc[slot] = prev.saturating_add(weight);
            }
        }
        let bps: u64 = u64::from(BPS_SCALE);
        touched
            .into_iter()
            .map(|ep_id: u32| {
                let matched: u64 = u64::from(acc[(ep_id - min_id) as usize]);
                let score: u16 = ((matched.saturating_mul(bps)) / total_query_idf).min(bps) as u16;
                (ep_id, score)
            })
            .collect()
    }

    /// Computes deterministic integer IDF weight `((total_docs + 1) / df).max(1).ilog2() + 1`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Total live text episode count (`>= 1`).
    /// - `u64` - Document frequency of the token (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `u64` - Positive integer inverse-document-frequency weight.
    #[inline(always)]
    fn idf_weight(total_docs: u64, df: u64) -> u64 {
        u64::from(((total_docs + 1) / df).max(1).ilog2()) + 1
    }

    /// Inserts a newly resident text episode (with strictly ascending `episode_id`) into `text_token_index`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Newly inserted episode identifier.
    /// - `u32` - Lexicon identifier of the episode's `Text` payload.
    fn index_text_episode(&mut self, episode_id: u32, text_id: u32) {
        let mut hashes: Vec<u64> = Vec::new();
        self.index_text_episode_with_buf(episode_id, text_id, &mut hashes);
    }

    /// Inserts a newly resident text episode into `text_token_index` reusing `hashes`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Newly inserted episode identifier.
    /// - `u32` - Lexicon identifier of the episode's `Text` payload.
    /// - `&mut Vec<u64>` - Reusable hash scratch buffer.
    fn index_text_episode_with_buf(
        &mut self,
        episode_id: u32,
        text_id: u32,
        hashes: &mut Vec<u64>,
    ) {
        let text: &str = self.get_lexicon().resolve(text_id).unwrap_or(EMPTY_NS);
        SdrEncoder::extract_index_token_hashes_into(text, hashes);
        let index: &mut HashMap<u64, Vec<u32>> = self.get_mut_text_token_index();
        for &hash in hashes.iter() {
            index.entry(hash).or_default().push(episode_id);
        }
        let _: Option<u32> = self.get_mut_text_episode_lex().insert(episode_id, text_id);
    }

    /// Removes a deleted or evicted text episode from `text_token_index`, pruning empty posting lists.
    ///
    /// # Arguments
    ///
    /// - `u32` - Removed episode identifier.
    /// - `u32` - Lexicon identifier of the removed episode's `Text` payload.
    pub(crate) fn unindex_text_episode(&mut self, episode_id: u32, text_id: u32) {
        let mut hashes: Vec<u64> = Vec::new();
        let text: &str = self.get_lexicon().resolve(text_id).unwrap_or(EMPTY_NS);
        SdrEncoder::extract_index_token_hashes_into(text, &mut hashes);
        let index: &mut HashMap<u64, Vec<u32>> = self.get_mut_text_token_index();
        for hash in hashes {
            let mut remove_key: bool = false;
            index.entry(hash).and_modify(|list: &mut Vec<u32>| {
                list.retain(|&id: &u32| id != episode_id);
                remove_key = list.is_empty();
            });
            if remove_key {
                let _: Option<Vec<u32>> = index.remove(&hash);
            }
        }
        let _: Option<u32> = self.get_mut_text_episode_lex().remove(&episode_id);
    }

    /// Rebuilds `text_token_index` and `text_episode_lex` from all live `Text` episodes in ascending ID order.
    fn rebuild_text_token_index(&mut self) {
        let text_eps: Vec<(u32, u32)> = self
            .get_hippocampus()
            .get_episodes()
            .values()
            .filter_map(|ep: &Episode| match ep.get_payload() {
                EpisodePayload::Text(text_id) => Some((ep.get_id(), text_id)),
                _ => None,
            })
            .collect();
        self.get_mut_text_token_index().clear();
        self.get_mut_text_episode_lex().clear();
        let mut hashes: Vec<u64> = Vec::new();
        for (ep_id, text_id) in text_eps {
            self.index_text_episode_with_buf(ep_id, text_id, &mut hashes);
        }
    }

    /// Removes any evicted `Text` episode reported by [`Hippocampus::record_with_evicted`] from `text_token_index`.
    ///
    /// # Arguments
    ///
    /// - `Option<(u32, Option<u32>)>` - Optional evicted `(episode_id, text_lexicon_id)` metadata.
    fn handle_evicted(&mut self, evicted: Option<(u32, Option<u32>)>) {
        if let Some((ev_id, Some(text_id))) = evicted {
            self.unindex_text_episode(ev_id, text_id);
        }
    }

    /// Returns `true` when `symbol_id` appears as the relation of at least one stored semantic fact.
    ///
    /// # Arguments
    ///
    /// - `u32` - Symbol lexicon identifier.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `symbol_id` is an active relation predicate in `neocortex`.
    #[inline(always)]
    fn is_known_relation(&self, symbol_id: u32) -> bool {
        self.get_neocortex()
            .get_facts_by_rel()
            .range((symbol_id, 0, 0)..=(symbol_id, u32::MAX, u32::MAX))
            .next()
            .is_some()
    }

    /// Collects order-preserving, negation-safe relational triple matches for a free-form query.
    ///
    /// # Arguments
    ///
    /// - `&str` - Trimmed query text.
    /// - `usize` - Maximum number of matches requested per relational mask.
    /// - `&mut BTreeMap<(AnswerSource, String), QueryAnswer>` - Destination deduplicated answer map.
    fn collect_relational_answers(
        &self,
        trimmed: &str,
        top_k: usize,
        answers: &mut BTreeMap<(AnswerSource, String), QueryAnswer>,
    ) {
        if SdrEncoder::text_has_negation(trimmed) {
            return;
        }
        let mut of_targets: Vec<String> = Vec::new();
        let mut prev_was_of: bool = false;
        for raw in trimmed.split_whitespace() {
            if prev_was_of {
                of_targets.extend(SdrEncoder::extract_grounding_terms(raw));
            }
            prev_was_of = raw.eq_ignore_ascii_case(QUERY_PREP_OF);
        }
        let mut seen_tokens: Vec<String> = Vec::new();
        let mut covered_cjk: Vec<char> = Vec::new();
        let mut unknown_count: usize = 0;
        let mut known: Vec<(usize, u32, bool, bool)> = Vec::new();
        for tok in SdrEncoder::extract_grounding_terms(trimmed) {
            if seen_tokens.contains(&tok) {
                continue;
            }
            let char_count: usize = tok.chars().count();
            if char_count == 1
                && tok
                    .chars()
                    .next()
                    .is_some_and(|ch: char| covered_cjk.contains(&ch))
            {
                seen_tokens.push(tok);
                continue;
            }
            let pos: usize = seen_tokens.len();
            if let Some(id) = self
                .get_lexicon()
                .lookup_with_mode(&tok, EncodingMode::Symbol)
            {
                if char_count >= 2 && tok.chars().all(SdrEncoder::is_cjk_char) {
                    covered_cjk.extend(tok.chars());
                }
                if known.len() < ASK_TOKEN_PAIR_CAP {
                    let after_of: bool = of_targets.contains(&tok);
                    known.push((pos, id, self.is_known_relation(id), after_of));
                }
            } else {
                unknown_count += 1;
            }
            seen_tokens.push(tok);
        }
        let has_rel: bool = known
            .iter()
            .any(|&(_, _, is_rel, _): &(usize, u32, bool, bool)| is_rel);
        if !has_rel {
            if known.len() == 2 {
                for ans in self.query_relation_ids(Some(known[0].1), None, Some(known[1].1), top_k)
                {
                    Self::insert_best_answer(answers, ans);
                }
            }
            return;
        }
        if unknown_count > 0 {
            return;
        }
        let mut has_bracketed_rel: bool = false;
        for &(r_pos, r_id, is_rel, _) in &known {
            if !is_rel {
                continue;
            }
            let has_before: bool = known
                .iter()
                .any(|&(p, _, ir, _): &(usize, u32, bool, bool)| !ir && p < r_pos);
            let has_after: bool = known
                .iter()
                .any(|&(p, _, ir, _): &(usize, u32, bool, bool)| !ir && p > r_pos);
            if has_before && has_after {
                has_bracketed_rel = true;
                for &(s_pos, s_id, s_rel, _) in &known {
                    if s_rel || s_pos >= r_pos {
                        continue;
                    }
                    for &(o_pos, o_id, o_rel, _) in &known {
                        if o_rel || o_pos <= r_pos {
                            continue;
                        }
                        for ans in
                            self.query_relation_ids(Some(s_id), Some(r_id), Some(o_id), top_k)
                        {
                            Self::insert_best_answer(answers, ans);
                        }
                    }
                }
            }
        }
        if !has_bracketed_rel {
            for &(pos_a, id_a, rel_a, _) in &known {
                for &(pos_b, id_b, rel_b, after_of_b) in &known {
                    if pos_a >= pos_b || rel_a == rel_b {
                        continue;
                    }
                    let (s_id, r_id, o_id): (Option<u32>, Option<u32>, Option<u32>) = if !rel_a {
                        (Some(id_a), Some(id_b), None)
                    } else if after_of_b {
                        (Some(id_b), Some(id_a), None)
                    } else {
                        (None, Some(id_a), Some(id_b))
                    };
                    for ans in self.query_relation_ids(s_id, r_id, o_id, top_k) {
                        Self::insert_best_answer(answers, ans);
                    }
                }
            }
        }
    }

    /// Fuses SDR episodic recall with `find_text_episodes_by_tokens`, keeping the max score per episode ID.
    ///
    /// # Arguments
    ///
    /// - `&str` - Trimmed query text.
    /// - `&Sdr` - Pre-encoded text query SDR.
    /// - `usize` - Maximum number of fused hits to return.
    ///
    /// # Returns
    ///
    /// - `(Vec<QueryAnswer>, Vec<EpisodeMatch>)` - Formatted answers paired with raw merged [`EpisodeMatch`] hits.
    fn recall_text_with_matches(
        &self,
        trimmed: &str,
        cue: &Sdr,
        top_k: usize,
    ) -> (Vec<QueryAnswer>, Vec<EpisodeMatch>) {
        if top_k == 0 {
            return (Vec::new(), Vec::new());
        }
        let min_bps: u16 = self.get_config().get_hippocampus().get_min_recall_bps();
        let sdr_hits: Vec<EpisodeMatch> = self.get_hippocampus().recall(cue, None, top_k, min_bps);
        let mut token_hashes: Vec<u64> = Vec::new();
        self.fuse_text_recall(trimmed, sdr_hits, top_k, &mut token_hashes)
    }

    /// Merges hippocampal SDR recall hits with lexical token-index IDF hits using reusable `token_hashes`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Trimmed query text.
    /// - `Vec<EpisodeMatch>` - Pre-computed hippocampal SDR hits for this query.
    /// - `usize` - Maximum number of fused recall hits to return (`>= 1`).
    /// - `&mut Vec<u64>` - Reusable token-hash scratch buffer.
    ///
    /// # Returns
    ///
    /// - `(Vec<QueryAnswer>, Vec<EpisodeMatch>)` - Formatted answers paired with raw merged [`EpisodeMatch`] hits.
    fn fuse_text_recall(
        &self,
        trimmed: &str,
        sdr_hits: Vec<EpisodeMatch>,
        top_k: usize,
        token_hashes: &mut Vec<u64>,
    ) -> (Vec<QueryAnswer>, Vec<EpisodeMatch>) {
        SdrEncoder::extract_index_token_hashes_into(trimmed, token_hashes);
        let token_limit: usize = top_k.max(RECALL_TOKEN_MIN_LIMIT);
        let token_hits: Vec<(u32, u32, u16)> =
            self.find_text_episodes_by_hashes(token_hashes, false, token_limit);
        let mut merged: HashMap<u32, (u16, u16, u16)> = HashMap::new();
        for hit in sdr_hits {
            let _: Option<(u16, u16, u16)> = merged.insert(
                hit.get_episode_id(),
                (
                    hit.get_score_bps(),
                    hit.get_cue_bps(),
                    hit.get_context_bps(),
                ),
            );
        }
        for (ep_id, _, idf_score) in token_hits {
            merged
                .entry(ep_id)
                .and_modify(|entry: &mut (u16, u16, u16)| {
                    if idf_score > entry.0 {
                        entry.0 = idf_score;
                    }
                })
                .or_insert((idf_score, 0, 0));
        }
        let mut matches: Vec<EpisodeMatch> = merged
            .into_iter()
            .map(
                |(ep_id, (score, cue_bps, ctx_bps)): (u32, (u16, u16, u16))| {
                    EpisodeMatch::new(ep_id, score, cue_bps, ctx_bps)
                },
            )
            .collect();
        matches.sort_unstable_by_key(|matched: &EpisodeMatch| {
            (
                Reverse(matched.get_score_bps()),
                Reverse(matched.get_cue_bps()),
                Reverse(matched.get_context_bps()),
                matched.get_episode_id(),
            )
        });
        matches.truncate(top_k);
        let episodes: &BTreeMap<u32, Episode> = self.get_hippocampus().get_episodes();
        let answers: Vec<QueryAnswer> = matches
            .iter()
            .map(|matched: &EpisodeMatch| {
                self.format_episode_answer(
                    &episodes[&matched.get_episode_id()],
                    matched.get_score_bps(),
                )
            })
            .collect();
        (answers, matches)
    }

    /// Formats a recalled episode as a [`QueryAnswer`], tagging `Labelled` payloads as [`AnswerSource::Concept`].
    ///
    /// # Arguments
    ///
    /// - `&Episode` - Recalled episode.
    /// - `u16` - Recall confidence score in basis points.
    ///
    /// # Returns
    ///
    /// - `QueryAnswer` - Provenance-tagged episodic or concept recall answer.
    fn format_episode_answer(&self, episode: &Episode, score_bps: u16) -> QueryAnswer {
        let source: AnswerSource = match episode.get_payload() {
            EpisodePayload::Labelled { .. } => AnswerSource::Concept,
            EpisodePayload::Raw
            | EpisodePayload::Symbol(_)
            | EpisodePayload::Text(_)
            | EpisodePayload::Triple { .. }
            | EpisodePayload::Scalar { .. } => AnswerSource::Episode,
        };
        QueryAnswer::new(
            self.format_episode_text(episode),
            score_bps,
            source,
            false,
            EXPL_EPISODE_RECALL.to_string(),
        )
    }

    /// Clears `last_episode_id` if the referenced episode was evicted from the hippocampus.
    #[inline(always)]
    fn sanitize_last_episode(&mut self) {
        let valid: Option<u32> = self
            .try_get_last_episode_id()
            .filter(|id: &u32| self.get_hippocampus().get(*id).is_some());
        self.set_last_episode_id(valid);
    }

    /// Executes a temporal observation step across hippocampus, neuromodulators, and cortex.
    ///
    /// # Arguments
    ///
    /// - `Sdr` - Encoded input SDR matching `sdr_config.width`.
    /// - `EpisodePayload` - Structured payload recorded when `learn == true`.
    /// - `bool` - Whether to persist the episode and adapt cortical weights.
    ///
    /// # Returns
    ///
    /// - `Result<ObservationReport, EngramError>` - Step telemetry or width mismatch error.
    fn step_temporal(
        &mut self,
        pattern: Sdr,
        payload: EpisodePayload,
        learn: bool,
    ) -> Result<ObservationReport, EngramError> {
        let width: u16 = self.get_config().get_sdr().get_width();
        if pattern.get_width() != width {
            return Err(EngramError::DimensionMismatch {
                expected: width,
                actual: pattern.get_width(),
            });
        }
        let prev_ep: Option<u32> = self
            .try_get_last_episode_id()
            .filter(|id: &u32| self.get_hippocampus().get(*id).is_some());
        let (episode_id, novelty_bps, step_num): (Option<u32>, u16, u64) = if learn {
            let next_step: u64 = self.get_step_count().saturating_add(1);
            let draft_ctx: Option<Sdr> = self.try_get_last_cue_sdr().clone();
            let draft: EpisodeDraft = EpisodeDraft::new(
                next_step,
                pattern.clone(),
                draft_ctx,
                payload,
                prev_ep,
                BPS_HALF,
            );
            let (outcome, evicted): (RecordOutcome, Option<(u32, Option<u32>)>) =
                self.get_mut_hippocampus().record_with_evicted(draft)?;
            self.handle_evicted(evicted);
            if !outcome.get_reconsolidated()
                && let EpisodePayload::Text(text_id) = payload
            {
                self.index_text_episode(outcome.get_episode_id(), text_id);
            }
            self.get_mut_modulator()
                .set_ach_bps(outcome.get_novelty_bps());
            (
                Some(outcome.get_episode_id()),
                outcome.get_novelty_bps(),
                next_step,
            )
        } else {
            let hits: Vec<EpisodeMatch> =
                self.get_hippocampus()
                    .recall(&pattern, self.try_get_last_cue_sdr().as_ref(), 1, 0);
            let best_cue: u16 = hits
                .first()
                .map_or(0, |hit: &EpisodeMatch| hit.get_cue_bps());
            (
                None,
                BPS_SCALE.saturating_sub(best_cue),
                self.get_step_count(),
            )
        };
        let modulator_before: NeuromodulatorState = *self.get_modulator();
        let (surprise_bps, burst_column_count, active_cell_count): (u16, u16, usize) = {
            let (cortex, apical): (&mut Cortex, Option<&Sdr>) = self.get_mut_cortex_and_apical();
            cortex.step_summary(&pattern, apical, modulator_before, learn)
        };
        if learn {
            self.get_mut_modulator().set_ne_bps(surprise_bps);
            self.set_last_episode_id(episode_id);
            self.set_step_count(step_num);
        }
        let prev_cue: Option<Sdr> = take(self.get_mut_last_cue_sdr());
        self.set_prev_prev_cue(prev_cue);
        self.set_last_cue_sdr(Some(pattern));
        let is_anomaly: bool = surprise_bps >= self.get_config().get_anomaly_threshold_bps();
        let mut report: ObservationReport = ObservationReport::default();
        report
            .set_step(step_num)
            .set_episode_id(episode_id)
            .set_novelty_bps(novelty_bps)
            .set_surprise_bps(surprise_bps)
            .set_is_anomaly(is_anomaly)
            .set_active_cell_count(active_cell_count as u32)
            .set_burst_column_count(burst_column_count)
            .set_modulator(*self.get_modulator());
        Ok(report)
    }

    /// Extracts a human-readable symbol or text label from an episode for sequence prediction.
    ///
    /// # Arguments
    ///
    /// - `&Episode` - Candidate successor episode.
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - Resolved label for `Symbol` or `Text` payloads.
    fn predictable_episode_label(&self, episode: &Episode) -> Option<&str> {
        match episode.get_payload() {
            EpisodePayload::Symbol(id) | EpisodePayload::Text(id) => self.get_lexicon().resolve(id),
            EpisodePayload::Raw
            | EpisodePayload::Triple { .. }
            | EpisodePayload::Scalar { .. }
            | EpisodePayload::Labelled { .. } => None,
        }
    }

    /// Formats an episode payload as human-readable text for recall answers.
    ///
    /// # Arguments
    ///
    /// - `&Episode` - Episode to render.
    ///
    /// # Returns
    ///
    /// - `String` - Formatted textual representation.
    fn format_episode_text(&self, episode: &Episode) -> String {
        match episode.get_payload() {
            EpisodePayload::Raw => LABEL_RAW_SDR.to_string(),
            EpisodePayload::Symbol(id) | EpisodePayload::Text(id) => self
                .get_lexicon()
                .resolve(id)
                .unwrap_or(QUERY_WILDCARD)
                .to_string(),
            EpisodePayload::Triple {
                subject,
                relation,
                object,
            } => {
                let s: &str = self
                    .get_lexicon()
                    .resolve(subject)
                    .unwrap_or(QUERY_WILDCARD);
                let r: &str = self
                    .get_lexicon()
                    .resolve(relation)
                    .unwrap_or(QUERY_WILDCARD);
                let o: &str = self.get_lexicon().resolve(object).unwrap_or(QUERY_WILDCARD);
                format!("{s} {r} {o}")
            }
            EpisodePayload::Scalar {
                channel,
                value_milli,
            } => {
                let ch: &str = self
                    .get_lexicon()
                    .resolve(channel)
                    .unwrap_or(QUERY_WILDCARD);
                format!("{ch}={value_milli}")
            }
            EpisodePayload::Labelled { label, class_id } => {
                let key: u32 = label.unwrap_or(class_id);
                self.get_lexicon()
                    .resolve(key)
                    .unwrap_or(QUERY_WILDCARD)
                    .to_string()
            }
        }
    }

    /// Renders a relational derivation path as a semicolon-separated chain of labeled edges.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32, u32)]` - Ordered `(subject, relation, object)` identifier triples.
    ///
    /// # Returns
    ///
    /// - `String` - Human-readable derivation path.
    fn format_derivation_path(&self, path: &[(u32, u32, u32)]) -> String {
        let mut out: String = String::new();
        for (idx, &(s_id, r_id, o_id)) in path.iter().enumerate() {
            if idx > 0 {
                out.push_str("; ");
            }
            let s: &str = self.get_lexicon().resolve(s_id).unwrap_or(QUERY_WILDCARD);
            let r: &str = self.get_lexicon().resolve(r_id).unwrap_or(QUERY_WILDCARD);
            let o: &str = self.get_lexicon().resolve(o_id).unwrap_or(QUERY_WILDCARD);
            let _: fmt::Result = fmt::Write::write_fmt(&mut out, format_args!("{s} -[{r}]-> {o}"));
        }
        out
    }

    /// Inserts an analogy candidate if its answer is absent or has a strictly higher ranking key.
    ///
    /// # Arguments
    ///
    /// - `&mut BTreeMap<String, AnalogyResult>` - Map keyed by candidate answer text.
    /// - `AnalogyResult` - Candidate analogy completion.
    fn insert_best_analogy(map: &mut BTreeMap<String, AnalogyResult>, candidate: AnalogyResult) {
        let key: String = candidate.get_answer().clone();
        let replace: bool = match map.get(&key) {
            None => true,
            Some(existing) => {
                (
                    !candidate.get_via_vector_algebra(),
                    candidate.get_confidence_bps(),
                ) > (
                    !existing.get_via_vector_algebra(),
                    existing.get_confidence_bps(),
                )
            }
        };
        if replace {
            let _: Option<AnalogyResult> = map.insert(key, candidate);
        }
    }

    /// Inserts a query answer if `(source, text)` is absent or has higher confidence.
    ///
    /// # Arguments
    ///
    /// - `&mut BTreeMap<(AnswerSource, String), QueryAnswer>` - Map keyed by `(source, text)`.
    /// - `QueryAnswer` - Candidate answer.
    fn insert_best_answer(
        map: &mut BTreeMap<(AnswerSource, String), QueryAnswer>,
        candidate: QueryAnswer,
    ) {
        let key: (AnswerSource, String) = (candidate.get_source(), candidate.get_text().clone());
        let replace: bool = match map.get(&key) {
            None => true,
            Some(existing) => candidate.get_confidence_bps() > existing.get_confidence_bps(),
        };
        if replace {
            let _: Option<QueryAnswer> = map.insert(key, candidate);
        }
    }

    /// Returns a deterministic tie-break priority favoring direct semantic facts over broader matches.
    ///
    /// # Arguments
    ///
    /// - `AnswerSource` - Subsystem provenance tag.
    ///
    /// # Returns
    ///
    /// - `u8` - Higher values win equal-confidence ties.
    #[inline(always)]
    fn source_priority(source: AnswerSource) -> u8 {
        BRAIN_SOURCE_PRIORITIES
            .iter()
            .find(|&&(kind, _): &&(AnswerSource, u8)| kind == source)
            .map_or(0, |&(_, prio): &(AnswerSource, u8)| prio)
    }
}
