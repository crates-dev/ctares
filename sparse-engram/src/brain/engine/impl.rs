use super::*;

/// Default construction using [`BrainConfig::default`] (`2048 / 32 / 64`).
impl Default for EngramBrain {
    /// Creates an empty brain with the default configuration preset.
    #[inline(always)]
    fn default() -> Self {
        Self::build_preset(BrainConfig::default())
    }
}

/// Lifecycle, online learning, prediction, querying, feedback, sleep, and inspection for [`EngramBrain`].
impl EngramBrain {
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
    /// - `EngramResult<Self>` - Validated brain instance or `Err(EngramError::InvalidConfig(_))`.
    pub fn with_config(config: BrainConfig) -> EngramResult<Self> {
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
    /// - `EngramResult<Self>` - Restored brain instance or a codec/invariant error.
    pub fn from_bytes(bytes: &[u8]) -> EngramResult<Self> {
        let snapshot: BrainSnapshot = EngramCodec::decode(bytes)?;
        let config: BrainConfig = *snapshot.get_config();
        config.validate()?;
        let sdr_cfg: SdrConfig = *config.get_sdr();
        let width: u16 = sdr_cfg.get_width();
        let encoder: SdrEncoder = SdrEncoder::new(sdr_cfg, *config.get_encoder());
        let lexicon: Lexicon = snapshot.get_lexicon().clone();
        let cortex: Cortex = Cortex::from_state(
            sdr_cfg,
            *config.get_cortex(),
            *config.get_neuromod(),
            snapshot.get_cortex().clone(),
        )?;
        let hippocampus: Hippocampus = Hippocampus::from_state(
            sdr_cfg,
            *config.get_hippocampus(),
            snapshot.get_hippocampus().clone(),
        )?;
        let mut neocortex: Neocortex = Neocortex::from_state(
            sdr_cfg,
            *config.get_neocortex(),
            snapshot.get_neocortex().clone(),
        )?;
        let mut lexicon_index: InvertedBitIndex = InvertedBitIndex::with_width(width);
        let mut lexicon_sdrs: Vec<Sdr> = Vec::with_capacity(lexicon.len());
        for entry in lexicon.get_entries() {
            let sdr: Sdr = encoder.encode_entry(entry);
            lexicon_index.insert(entry.get_id(), &sdr);
            lexicon_sdrs.push(sdr);
        }
        neocortex.rebuild_bundles(|id: u32| lexicon_sdrs.get(id as usize).cloned());
        let last_episode_id: Option<u32> = snapshot.try_get_last_episode_id();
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
            modulator: *snapshot.get_modulator(),
            step_count: snapshot.get_step_count(),
            rng_state: snapshot.get_rng_state(),
            reward_baseline_bps: snapshot.get_reward_baseline_bps(),
            last_episode_id,
            last_cue_sdr,
            apical_sdr: None,
            lexicon_index,
            lexicon_sdrs,
        };
        brain.sync_relation_roles();
        Ok(brain)
    }

    /// Serializes this brain into its canonical, checksum-protected `.eng` binary representation.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Vec<u8>>` - Encoded `.eng` bytes or a codec error.
    pub fn to_bytes(&self) -> EngramResult<Vec<u8>> {
        let last_ep: Option<u32> = self
            .try_get_last_episode_id()
            .filter(|id: &u32| self.get_hippocampus().get(*id).is_some());
        let mut snapshot: BrainSnapshot = BrainSnapshot::default();
        snapshot
            .set_config(*self.get_config())
            .set_step_count(self.get_step_count())
            .set_rng_state(self.get_rng_state())
            .set_reward_baseline_bps(self.get_reward_baseline_bps())
            .set_modulator(*self.get_modulator())
            .set_last_episode_id(last_ep)
            .set_lexicon(self.get_lexicon().clone())
            .set_hippocampus(self.get_hippocampus().to_state())
            .set_neocortex(self.get_neocortex().to_state())
            .set_cortex(self.get_cortex().to_state());
        EngramCodec::encode(&snapshot)
    }

    /// Saves this brain to `path` in canonical `.eng` binary format.
    ///
    /// # Arguments
    ///
    /// - `P` - Destination filesystem path.
    ///
    /// # Returns
    ///
    /// - `EngramResult<usize>` - Number of bytes written to disk.
    pub fn save_file<P>(&self, path: P) -> EngramResult<usize>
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
    /// - `EngramResult<Self>` - Restored brain instance or an I/O/codec error.
    pub fn load_file<P>(path: P) -> EngramResult<Self>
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
    /// - `EngramResult<ObservationReport>` - Step telemetry including novelty and surprise.
    pub fn observe_symbol(&mut self, symbol: &str) -> EngramResult<ObservationReport> {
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
    /// - `EngramResult<ObservationReport>` - Step telemetry including novelty and surprise.
    pub fn step_symbol(&mut self, symbol: &str, learn: bool) -> EngramResult<ObservationReport> {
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
    /// - `EngramResult<ObservationReport>` - Step telemetry including novelty and surprise.
    pub fn observe_text(&mut self, text: &str) -> EngramResult<ObservationReport> {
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
    /// - `EngramResult<ObservationReport>` - Step telemetry including novelty and surprise.
    pub fn observe_scalar(
        &mut self,
        channel: &str,
        value_milli: i64,
    ) -> EngramResult<ObservationReport> {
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
    /// - `EngramResult<ObservationReport>` - Step telemetry including novelty and surprise.
    pub fn step_scalar(
        &mut self,
        channel: &str,
        value_milli: i64,
        learn: bool,
    ) -> EngramResult<ObservationReport> {
        let norm: String = Self::normalize_symbol(channel);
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
    /// - `EngramResult<ObservationReport>` - Step telemetry or width mismatch error.
    pub fn observe_sdr(&mut self, pattern: Sdr) -> EngramResult<ObservationReport> {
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
    /// - `EngramResult<ObservationReport>` - Step telemetry or width mismatch error.
    pub fn step_sdr(&mut self, pattern: Sdr, learn: bool) -> EngramResult<ObservationReport> {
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
    /// - `EngramResult<ObservationReport>` - Observation summary with episodic novelty.
    pub fn observe_triple(
        &mut self,
        subject: &str,
        relation: &str,
        object: &str,
    ) -> EngramResult<ObservationReport> {
        let s_norm: String = Self::normalize_symbol(subject);
        let r_norm: String = Self::normalize_symbol(relation);
        let o_norm: String = Self::normalize_symbol(object);
        let s_id: u32 = self.intern_entry(&s_norm, EncodingMode::Symbol);
        let r_id: u32 = self.intern_entry(&r_norm, EncodingMode::Symbol);
        let o_id: u32 = self.intern_entry(&o_norm, EncodingMode::Symbol);
        let s_sdr: Sdr = self.cached_sdr(s_id);
        let r_sdr: Sdr = self.cached_sdr(r_id);
        let o_sdr: Sdr = self.cached_sdr(o_id);
        let triple_sdr: Sdr = self.get_encoder().encode_triple(&s_sdr, &r_sdr, &o_sdr);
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
        let outcome: RecordOutcome = self.get_mut_hippocampus().record(draft)?;
        if outcome.get_evicted() {
            self.sanitize_last_episode();
        }
        let fact: FactInput = FactInput::new(
            s_id,
            r_id,
            o_id,
            Some(s_sdr),
            Some(o_sdr),
            OBSERVED_FACT_BPS,
            FactStatus::Observed,
        );
        let _: bool = self.get_mut_neocortex().record_fact(fact);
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
    /// - `EngramResult<ObservationReport>` - Observation summary or width mismatch error.
    pub fn observe_labelled_sdr(
        &mut self,
        pattern: Sdr,
        class_label: &str,
    ) -> EngramResult<ObservationReport> {
        let width: u16 = self.get_config().get_sdr().get_width();
        if pattern.get_width() != width {
            return Err(EngramError::DimensionMismatch {
                expected: width,
                actual: pattern.get_width(),
            });
        }
        let norm: String = Self::normalize_symbol(class_label);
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
        let outcome: RecordOutcome = self.get_mut_hippocampus().record(draft)?;
        if outcome.get_evicted() {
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
    /// - `EngramResult<ObservationReport>` - Observation summary.
    pub fn observe_labelled_text(
        &mut self,
        text: &str,
        class_label: &str,
    ) -> EngramResult<ObservationReport> {
        let pattern: Sdr = self.get_encoder().encode_text(text.trim());
        self.observe_labelled_sdr(pattern, class_label)
    }

    /// Removes a single episode from the hippocampus and clears `last_episode_id` if it pointed to it.
    ///
    /// # Arguments
    ///
    /// - `u32` - Episode identifier to remove.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the episode existed and was removed.
    pub fn forget_episode(&mut self, episode_id: u32) -> bool {
        let removed: bool = self.get_mut_hippocampus().remove(episode_id);
        if removed {
            self.sanitize_last_episode();
        }
        removed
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
        let s_norm: String = Self::normalize_symbol(subject);
        let r_norm: String = Self::normalize_symbol(relation);
        let o_norm: String = Self::normalize_symbol(object);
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
        let s_sdr: Sdr = self.cached_sdr(s_id);
        let o_sdr: Sdr = self.cached_sdr(o_id);
        let removed_fact: bool =
            self.get_mut_neocortex()
                .remove_fact(s_id, r_id, o_id, Some(&s_sdr), Some(&o_sdr));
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
            let overlaps: Vec<BitOverlap> = self.get_lexicon_index().query_overlaps(pred_sdr);
            for hit in overlaps {
                let id: u32 = hit.get_id();
                let entry: &LexiconEntry = &self.get_lexicon().get_entries()[id as usize];
                if entry.get_mode() == EncodingMode::ScalarChannel {
                    continue;
                }
                let entry_bits: &[u16] = self.get_lexicon_sdrs()[id as usize].get_bits().as_slice();
                let containment: u16 = ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE))
                    / (entry_bits.len() as u64)) as u16;
                if containment < PRED_MIN_CONTAINMENT_BPS {
                    continue;
                }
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
                None,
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
                ((u32::from(c_bps) * PRED_CORTEX_WEIGHT + u32::from(e_bps) * PRED_EPISODIC_WEIGHT)
                    / u32::from(BPS_SCALE)) as u16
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
            let text: String = self.format_episode_text(ep);
            answers.push(QueryAnswer::new(
                text,
                matched.get_score_bps(),
                AnswerSource::Episode,
                false,
                EXPL_EPISODE_RECALL.to_string(),
            ));
        }
        answers
    }

    /// Encodes `query` as text and recalls matching hippocampal episodes.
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
        let cue: Sdr = self.get_encoder().encode_text(query.trim());
        self.recall_sdr(&cue, top_k)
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
        let mut merged: BTreeMap<String, (u16, bool)> = BTreeMap::new();
        let neo_limit: usize = top_k.saturating_mul(2).saturating_add(8);
        let neo_hits: Vec<ConceptMatch> = self.get_neocortex().classify(cue, neo_limit);
        let lex_entries: &[LexiconEntry] = self.get_lexicon().get_entries().as_slice();
        for hit in neo_hits {
            let cid: u32 = hit.try_get_label_id().unwrap_or(0);
            let label: &str = lex_entries[cid as usize].get_text().as_str();
            let candidate: (u16, bool) = (hit.get_score_bps(), true);
            let entry: &mut (u16, bool) = merged.entry(label.to_string()).or_insert((0, false));
            if candidate > *entry {
                *entry = candidate;
            }
        }
        let ep_hits: Vec<EpisodeMatch> = self.get_hippocampus().recall(
            cue,
            None,
            CLASSIFY_RECALL_LIMIT,
            CLASSIFY_MIN_RECALL_BPS,
        );
        let episodes: &BTreeMap<u32, Episode> = self.get_hippocampus().get_episodes();
        let mut votes: BTreeMap<u32, Vec<u16>> = BTreeMap::new();
        for matched in ep_hits {
            let ep: &Episode = &episodes[&matched.get_episode_id()];
            if let EpisodePayload::Labelled { label, class_id } = *ep.get_payload() {
                let key_id: u32 = label.unwrap_or(class_id);
                votes
                    .entry(key_id)
                    .or_default()
                    .push(matched.get_score_bps());
            }
        }
        for (label_id, mut scores) in votes {
            scores.sort_unstable_by_key(|&score: &u16| Reverse(score));
            let take_count: usize = scores.len().min(CLASSIFY_TOP_VOTES);
            let sum: u32 = scores
                .iter()
                .take(take_count)
                .map(|&score: &u16| u32::from(score))
                .sum();
            let mean: u32 = sum.checked_div(take_count as u32).unwrap_or(0);
            let extra_votes: u32 = scores.len().min(CLASSIFY_VOTE_CAP).saturating_sub(1) as u32;
            let combined: u16 = mean
                .saturating_add(extra_votes.saturating_mul(CLASSIFY_SUPPORT_BONUS))
                .min(u32::from(BPS_SCALE)) as u16;
            if let Some(label) = self.get_lexicon().resolve(label_id) {
                let candidate: (u16, bool) = (combined, false);
                let entry: &mut (u16, bool) = merged.entry(label.to_string()).or_insert((0, false));
                if candidate > *entry {
                    *entry = candidate;
                }
            }
        }
        let mut ranked: Vec<ClassificationResult> = merged
            .into_iter()
            .map(|(label, (score, from_neo)): (String, (u16, bool))| {
                ClassificationResult::new(label, score, from_neo)
            })
            .collect();
        ranked.sort_by(
            |left: &ClassificationResult, right: &ClassificationResult| {
                (
                    Reverse(left.get_confidence_bps()),
                    Reverse(left.get_from_neocortex()),
                    left.get_label(),
                )
                    .cmp(&(
                        Reverse(right.get_confidence_bps()),
                        Reverse(right.get_from_neocortex()),
                        right.get_label(),
                    ))
            },
        );
        ranked.truncate(top_k);
        ranked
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
                let norm: String = Self::normalize_symbol(raw);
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
                let norm: String = Self::normalize_symbol(raw);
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
                let norm: String = Self::normalize_symbol(raw);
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
            let is_hyp: bool = *matched.get_status() == FactStatus::Hypothesis;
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
        let a_norm: String = Self::normalize_symbol(a);
        let b_norm: String = Self::normalize_symbol(b);
        let c_norm: String = Self::normalize_symbol(c);
        let mut excluded: BTreeSet<String> = BTreeSet::new();
        let _: bool = excluded.insert(a_norm.clone());
        let _: bool = excluded.insert(b_norm.clone());
        let _: bool = excluded.insert(c_norm.clone());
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
                if excluded.contains(answer) {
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
                        || excluded.contains(entry.get_text())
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
        if !target.is_empty() {
            let hits: Vec<BitOverlap> = self.get_lexicon_index().query_overlaps(&target);
            for hit in hits {
                let cand_id: u32 = hit.get_id();
                let entry: &LexiconEntry = &self.get_lexicon().get_entries()[cand_id as usize];
                if entry.get_mode() != EncodingMode::Symbol || excluded.contains(entry.get_text()) {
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
    #[must_use]
    pub fn ask(&self, query: &str, top_k: usize) -> Vec<QueryAnswer> {
        if top_k == 0 {
            return Vec::new();
        }
        let trimmed: &str = query.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        let wildcards: usize = parts
            .iter()
            .filter(|&&tok: &&&str| tok == QUERY_WILDCARD)
            .count();
        if parts.len() == 3 && wildcards == 1 {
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
            return self.query_relation(s_opt, r_opt, o_opt, top_k);
        }
        let mut answers: BTreeMap<(AnswerSource, String), QueryAnswer> = BTreeMap::new();
        let tokens: Vec<String> = SdrEncoder::tokenize(trimmed);
        let mut known_symbols: Vec<String> = Vec::new();
        for tok in tokens {
            if self
                .get_lexicon()
                .lookup_with_mode(&tok, EncodingMode::Symbol)
                .is_some()
                && !known_symbols.contains(&tok)
            {
                known_symbols.push(tok);
                if known_symbols.len() >= ASK_TOKEN_PAIR_CAP {
                    break;
                }
            }
        }
        for (i, first) in known_symbols.iter().enumerate() {
            for (j, second) in known_symbols.iter().enumerate() {
                if i == j {
                    continue;
                }
                for ans in self.query_relation(Some(first), Some(second), None, top_k) {
                    Self::insert_best_answer(&mut answers, ans);
                }
                for ans in self.query_relation(None, Some(first), Some(second), top_k) {
                    Self::insert_best_answer(&mut answers, ans);
                }
            }
        }
        for ans in self.recall_text(trimmed, top_k) {
            Self::insert_best_answer(&mut answers, ans);
        }
        let query_sdr: Sdr = self.get_encoder().encode_text(trimmed);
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
        for cls in self.classify_text(trimmed, top_k) {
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
        ranked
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
    /// - `EngramResult<SleepReport>` - Consolidation counts and before/after `.eng` byte sizes.
    pub fn sleep(&mut self, config: SleepConfig) -> EngramResult<SleepReport> {
        SleepEngine::run(self, config)
    }

    /// Returns a complete structural, serialized `.eng` byte-breakdown, and RAM telemetry snapshot.
    ///
    /// # Returns
    ///
    /// - `EngramResult<BrainStats>` - Aggregated telemetry across all subsystems.
    pub fn inspect(&self) -> EngramResult<BrainStats> {
        let bytes: Vec<u8> = self.to_bytes()?;
        let codec: CodecBreakdown = EngramCodec::inspect(&bytes)?;
        let cortex: CortexStats = self.get_cortex().stats();
        let hippocampus: HippocampusStats = self.get_hippocampus().stats();
        let neocortex: NeocortexStats = self.get_neocortex().stats();
        let mut sdr_cache_ram: usize = self.get_lexicon_sdrs().capacity() * size_of::<Sdr>();
        for sdr in self.get_lexicon_sdrs() {
            sdr_cache_ram =
                sdr_cache_ram.saturating_add(sdr.get_bits().capacity() * size_of::<u16>());
        }
        let ram: usize = size_of::<Self>()
            .saturating_add(self.get_lexicon().estimated_ram_bytes())
            .saturating_add(self.get_lexicon_index().estimated_ram_bytes())
            .saturating_add(sdr_cache_ram)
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
            lexicon: Lexicon::empty(),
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

    /// Normalizes a symbol, label, relation, or channel identifier via trim and lowercase.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw identifier string.
    ///
    /// # Returns
    ///
    /// - `String` - Normalized lowercase trimmed identifier.
    #[inline(always)]
    fn normalize_symbol(raw: &str) -> String {
        raw.trim().to_lowercase()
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
            let entry: LexiconEntry = LexiconEntry::new(id, text.to_string(), mode);
            let sdr: Sdr = self.get_encoder().encode_entry(&entry);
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
    /// - `EngramResult<ObservationReport>` - Step telemetry or width mismatch error.
    fn step_temporal(
        &mut self,
        pattern: Sdr,
        payload: EpisodePayload,
        learn: bool,
    ) -> EngramResult<ObservationReport> {
        let width: u16 = self.get_config().get_sdr().get_width();
        if pattern.get_width() != width {
            return Err(EngramError::DimensionMismatch {
                expected: width,
                actual: pattern.get_width(),
            });
        }
        let prev_cue: Option<Sdr> = self.try_get_last_cue_sdr().clone();
        let prev_ep: Option<u32> = self
            .try_get_last_episode_id()
            .filter(|id: &u32| self.get_hippocampus().get(*id).is_some());
        let apical: Option<Sdr> = self.try_get_apical_sdr().clone();
        let (episode_id, novelty_bps, step_num): (Option<u32>, u16, u64) = if learn {
            let next_step: u64 = self.get_step_count().saturating_add(1);
            let draft: EpisodeDraft = EpisodeDraft::new(
                next_step,
                pattern.clone(),
                prev_cue,
                payload,
                prev_ep,
                BPS_HALF,
            );
            let outcome: RecordOutcome = self.get_mut_hippocampus().record(draft)?;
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
                    .recall(&pattern, prev_cue.as_ref(), 1, 0);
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
        let cortex_out: CortexStepOutput =
            self.get_mut_cortex()
                .step(&pattern, apical.as_ref(), modulator_before, learn)?;
        let surprise_bps: u16 = cortex_out.get_surprise_bps();
        if learn {
            self.get_mut_modulator().set_ne_bps(surprise_bps);
            self.set_last_episode_id(episode_id);
            self.set_step_count(step_num);
        }
        self.set_last_cue_sdr(Some(pattern));
        let is_anomaly: bool = surprise_bps >= self.get_config().get_anomaly_threshold_bps();
        let mut report: ObservationReport = ObservationReport::default();
        report
            .set_step(step_num)
            .set_episode_id(episode_id)
            .set_novelty_bps(novelty_bps)
            .set_surprise_bps(surprise_bps)
            .set_is_anomaly(is_anomaly)
            .set_active_cell_count(cortex_out.get_active_cells().len() as u32)
            .set_burst_column_count(cortex_out.get_burst_column_count())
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
        match *episode.get_payload() {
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
        match *episode.get_payload() {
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
