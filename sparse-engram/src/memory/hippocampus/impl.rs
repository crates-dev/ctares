use super::*;

/// Defaults [`Hippocampus`] to validated default SDR and hippocampal configurations.
impl Default for Hippocampus {
    /// Creates an empty hippocampus initialized with default validated configurations.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty hippocampus ready to record and index episodes.
    #[inline(always)]
    fn default() -> Self {
        Self::new_unchecked(SdrConfig::default(), HippocampusConfig::default())
    }
}

/// Compares two [`Hippocampus`] instances by canonical configuration, counters, and episodes.
impl PartialEq for Hippocampus {
    /// Returns `true` when canonical hippocampal state matches, ignoring stale lazy-heap entries.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other hippocampus instance to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether both stores contain identical canonical state.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        (
            self.get_sdr_config(),
            self.get_config(),
            self.get_next_id(),
            self.get_max_timestamp(),
            self.get_episodes(),
        ) == (
            other.get_sdr_config(),
            other.get_config(),
            other.get_next_id(),
            other.get_max_timestamp(),
            other.get_episodes(),
        )
    }
}

/// Marks [`Hippocampus`] canonical equality as reflexive, symmetric, and transitive.
impl Eq for Hippocampus {}

/// Construction, episodic recording, recall, replay, pruning, and serialization for [`Hippocampus`].
impl Hippocampus {
    /// Creates an empty hippocampus after validating the SDR and hippocampal configurations.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Fixed SDR geometry (`width > 0`, divisible by `block_size`, `width / block_size == target_active`).
    /// - `HippocampusConfig` - Capacity (`max_episodes >= 1`), reconsolidation, and recall blending settings.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Empty hippocampus or [`EngramError::InvalidConfig`].
    pub fn with_config(
        sdr_config: SdrConfig,
        config: HippocampusConfig,
    ) -> Result<Self, EngramError> {
        Self::validate_configs(&sdr_config, &config)?;
        Ok(Self::new_unchecked(sdr_config, config))
    }

    /// Creates an empty hippocampus from already-validated configurations without re-checking invariants.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Validated fixed SDR geometry.
    /// - `HippocampusConfig` - Validated capacity, reconsolidation, and recall blending settings.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty hippocampus instance.
    #[inline]
    pub(crate) fn new_unchecked(sdr_config: SdrConfig, config: HippocampusConfig) -> Self {
        Self {
            index: InvertedBitIndex::with_width(sdr_config.get_width()),
            sdr_config,
            config,
            next_id: 0,
            max_timestamp: 0,
            episodes: BTreeMap::new(),
            episode_meta: Vec::new(),
            young_heap: BinaryHeap::new(),
            aged_heap: BinaryHeap::new(),
            age_queue: BinaryHeap::new(),
        }
    }

    /// Restores a hippocampus from a canonical snapshot, validating invariants and rebuilding indices.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Fixed SDR geometry enforced on every episode pattern and context.
    /// - `HippocampusConfig` - Capacity and scoring parameters.
    /// - `HippocampusState` - Snapshot whose episodes must have unique IDs `< next_id` and symmetric chain links.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Restored hippocampus or a validation error.
    pub fn from_state(
        sdr_config: SdrConfig,
        config: HippocampusConfig,
        mut state: HippocampusState,
    ) -> Result<Self, EngramError> {
        Self::validate_configs(&sdr_config, &config)?;
        let raw_episodes: Vec<Episode> = take(state.get_mut_episodes());
        if raw_episodes.len() > config.get_max_episodes() as usize {
            return Err(EngramError::CorruptData(ERR_TOO_MANY_EPISODES.to_string()));
        }
        let width: u16 = sdr_config.get_width();
        let next_id: u32 = state.get_next_id();
        let mut episodes: BTreeMap<u32, Episode> = BTreeMap::new();
        let mut episode_meta: Vec<u32> = Vec::new();
        let mut index: InvertedBitIndex = InvertedBitIndex::with_width(width);
        let mut max_timestamp: u64 = 0;
        for episode in raw_episodes {
            let id: u32 = episode.get_id();
            if id >= next_id {
                return Err(EngramError::CorruptData(ERR_NEXT_ID_TOO_SMALL.to_string()));
            }
            if episode.get_salience_bps() > BPS_SCALE {
                return Err(EngramError::CorruptData(ERR_BPS_OUT_OF_RANGE.to_string()));
            }
            let pattern_width: u16 = episode.get_pattern().get_width();
            if pattern_width != width {
                return Err(EngramError::DimensionMismatch {
                    expected: width,
                    actual: pattern_width,
                });
            }
            if let Some(ctx) = episode.get_context() {
                let ctx_width: u16 = ctx.get_width();
                if ctx_width != width {
                    return Err(EngramError::DimensionMismatch {
                        expected: width,
                        actual: ctx_width,
                    });
                }
            }
            if episodes.contains_key(&id) {
                return Err(EngramError::CorruptData(ERR_DUPLICATE_EPISODE.to_string()));
            }
            max_timestamp = max_timestamp.max(episode.get_timestamp());
            index.insert(id, episode.get_pattern());
            Self::set_episode_meta_entry(
                &mut episode_meta,
                id,
                episode.get_pattern().len(),
                episode.get_context().is_some(),
            );
            let _: Option<Episode> = episodes.insert(id, episode);
        }
        Self::validate_links(&episodes)?;
        let mut hippo: Self = Self {
            sdr_config,
            config,
            next_id,
            max_timestamp,
            episodes,
            episode_meta,
            index,
            young_heap: BinaryHeap::new(),
            aged_heap: BinaryHeap::new(),
            age_queue: BinaryHeap::new(),
        };
        hippo.rebuild_evict_heaps();
        Ok(hippo)
    }

    /// Exports a canonical snapshot with episodes sorted by ascending identifier.
    ///
    /// # Returns
    ///
    /// - `HippocampusState` - Deterministic serializable hippocampal state.
    #[must_use]
    pub fn to_state(&self) -> HippocampusState {
        let episodes: Vec<Episode> = self.get_episodes().values().cloned().collect();
        HippocampusState::new(self.get_next_id(), episodes)
    }

    /// Records an episode draft in one shot, reconsolidating matching traces or evicting if at capacity.
    ///
    /// # Arguments
    ///
    /// - `EpisodeDraft` - Candidate episode pattern, optional context, payload, link, and salience.
    ///
    /// # Returns
    ///
    /// - `Result<RecordOutcome, EngramError>` - Recording summary or width/link/overflow error.
    #[inline(always)]
    pub fn record(&mut self, draft: EpisodeDraft) -> Result<RecordOutcome, EngramError> {
        let (outcome, _): (RecordOutcome, Option<EvictedEpisode>) =
            self.record_with_evicted(draft)?;
        Ok(outcome)
    }

    /// Records an episode draft and returns both the [`RecordOutcome`] and any evicted episode metadata.
    ///
    /// # Arguments
    ///
    /// - `EpisodeDraft` - Candidate episode pattern, optional context, payload, link, and salience.
    ///
    /// # Returns
    ///
    /// - `Result<(RecordOutcome, Option<EvictedEpisode>), EngramError>` - Recording outcome paired with any evicted `(episode_id, text_lexicon_id)`.
    pub(crate) fn record_with_evicted(
        &mut self,
        mut draft: EpisodeDraft,
    ) -> Result<(RecordOutcome, Option<EvictedEpisode>), EngramError> {
        let width: u16 = self.get_sdr_config().get_width();
        let pattern: Sdr = take(draft.get_mut_pattern());
        if pattern.get_width() != width {
            return Err(EngramError::DimensionMismatch {
                expected: width,
                actual: pattern.get_width(),
            });
        }
        let context: Option<Sdr> = take(draft.get_mut_context());
        if let Some(ctx) = context.as_ref()
            && ctx.get_width() != width
        {
            return Err(EngramError::DimensionMismatch {
                expected: width,
                actual: ctx.get_width(),
            });
        }
        let mut prev_episode: Option<u32> = draft.try_get_prev_episode();
        if let Some(prev_id) = prev_episode
            && !self.get_episodes().contains_key(&prev_id)
        {
            return Err(EngramError::UnknownEpisode(prev_id));
        }
        let salience_bps: u16 = draft.get_salience_bps().min(BPS_SCALE);
        let timestamp: u64 = draft.get_timestamp();
        let payload: EpisodePayload = draft.get_payload();
        let (best_sim_bps, recon_target): (u16, Option<u32>) =
            self.find_reconsolidation_target(&pattern, context.as_ref(), payload);
        let novelty_bps: u16 = BPS_SCALE.saturating_sub(best_sim_bps);
        let new_max_ts: u64 = self.get_max_timestamp().max(timestamp);
        if let Some(target_id) = recon_target {
            *self.get_mut_max_timestamp() = new_max_ts;
            self.reconsolidate_episode(target_id, timestamp, salience_bps, prev_episode);
            return Ok((
                RecordOutcome::new(target_id, novelty_bps, true, false),
                None,
            ));
        }
        let id: u32 = self.get_next_id();
        let next_id: u32 = id
            .checked_add(1)
            .ok_or_else(|| EngramError::CorruptData(ERR_EPISODE_ID_OVERFLOW.to_string()))?;
        *self.get_mut_max_timestamp() = new_max_ts;
        let max_episodes: usize = self.get_config().get_max_episodes() as usize;
        let evicted: Option<(u32, Option<u32>)> = if self.get_episodes().len() >= max_episodes {
            let victim_id: u32 = self.select_eviction_victim();
            let evicted_text: Option<u32> =
                Self::text_lexicon_id(self.get_episodes()[&victim_id].get_payload());
            if prev_episode == Some(victim_id) {
                prev_episode = None;
            }
            let _: bool = self.remove_episode_internal(victim_id);
            Some((victim_id, evicted_text))
        } else {
            None
        };
        *self.get_mut_next_id() = next_id;
        if let Some(prev_id) = prev_episode {
            self.attach_chain_link(prev_id, id);
        }
        self.get_mut_index().insert(id, &pattern);
        let pat_len: usize = pattern.len();
        let has_ctx: bool = context.is_some();
        let mut episode: Episode = Episode::default();
        episode
            .set_id(id)
            .set_timestamp(timestamp)
            .set_pattern(pattern)
            .set_context(context)
            .set_payload(payload)
            .set_prev_episode(prev_episode)
            .set_salience_bps(salience_bps);
        Self::set_episode_meta_entry(self.get_mut_episode_meta(), id, pat_len, has_ctx);
        let _: Option<Episode> = self.get_mut_episodes().insert(id, episode);
        self.push_evict_entry(id, true);
        Ok((
            RecordOutcome::new(id, novelty_bps, false, evicted.is_some()),
            evicted,
        ))
    }

    /// Retrieves top-`k` episodes matching `cue` and optional `context`, blending scores when both contexts exist.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Primary cue pattern.
    /// - `Option<&Sdr>` - Optional contextual cue pattern.
    /// - `usize` - Maximum number of hits to return.
    /// - `u16` - Minimum blended score in basis points required for inclusion.
    ///
    /// # Returns
    ///
    /// - `Vec<EpisodeMatch>` - Ranked hits sorted by descending score, cue similarity, context similarity, then ascending ID.
    #[must_use]
    pub fn recall(
        &self,
        cue: &Sdr,
        context: Option<&Sdr>,
        top_k: usize,
        min_score_bps: u16,
    ) -> Vec<EpisodeMatch> {
        let width: u16 = self.get_sdr_config().get_width();
        if top_k == 0 || cue.is_empty() || cue.get_width() != width || min_score_bps > BPS_SCALE {
            return Vec::new();
        }
        if let Some(ctx) = context
            && ctx.get_width() != width
        {
            return Vec::new();
        }
        let cue_len: usize = cue.len();
        let min_overlap: u32 = self.recall_min_overlap(cue_len, context.is_some(), min_score_bps);
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps_min(cue, min_overlap);
        self.score_recall_overlaps(
            cue_len,
            min_overlap,
            context,
            top_k,
            min_score_bps,
            overlaps,
        )
    }

    /// Retrieves top-`k` episodes for each cue in `cues`, dispatching via `policy` with automatic CPU fallback.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of primary cue patterns (empty or mismatched-width cues yield empty result lists).
    /// - `Option<&Sdr>` - Optional shared contextual cue pattern applied across the batch.
    /// - `usize` - Maximum number of hits to return per cue.
    /// - `u16` - Minimum blended score in basis points required for inclusion.
    /// - `&DispatchPolicy` - Three-tier threshold policy governing CPU 1T, CPU MT, and GPU dispatch.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend; automatically falls back to CPU when unavailable.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<EpisodeMatch>>` - Ranked hits per cue matching [`Self::recall`] identically.
    #[must_use]
    pub fn recall_batch(
        &self,
        cues: &[&Sdr],
        context: Option<&Sdr>,
        top_k: usize,
        min_score_bps: u16,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> Vec<Vec<EpisodeMatch>> {
        let mut results: Vec<Vec<EpisodeMatch>> = vec![Vec::new(); cues.len()];
        let width: u16 = self.get_sdr_config().get_width();
        if top_k == 0 || cues.is_empty() || min_score_bps > BPS_SCALE {
            return results;
        }
        if let Some(ctx) = context
            && ctx.get_width() != width
        {
            return results;
        }
        let has_context: bool = context.is_some();
        let mut valid_cues: Vec<&Sdr> = Vec::with_capacity(cues.len());
        let mut valid_meta: Vec<(usize, usize, u32)> = Vec::with_capacity(cues.len());
        let mut batch_min_ov: u32 = u32::MAX;
        for (idx, cue) in cues.iter().enumerate() {
            if !cue.is_empty() && cue.get_width() == width {
                let cue_len: usize = cue.len();
                let cue_min_ov: u32 = self.recall_min_overlap(cue_len, has_context, min_score_bps);
                batch_min_ov = batch_min_ov.min(cue_min_ov);
                valid_cues.push(cue);
                valid_meta.push((idx, cue_len, cue_min_ov));
            }
        }
        if valid_cues.is_empty() {
            return results;
        }
        let (mut raw_rows, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            self.get_index().query_overlaps_batch_with_backend(
                &valid_cues,
                batch_min_ov as usize,
                policy,
                accelerator,
            );
        if backend == ComputeBackend::Gpu && !self.gpu_rows_match_episodes(&raw_rows) {
            raw_rows = self.get_index().query_overlaps_batch(
                &valid_cues,
                batch_min_ov as usize,
                policy,
                None,
            );
        }
        for ((orig_idx, cue_len, cue_min_ov), overlaps) in valid_meta.into_iter().zip(raw_rows) {
            results[orig_idx] = self.score_recall_overlaps(
                cue_len,
                cue_min_ov,
                context,
                top_k,
                min_score_bps,
                overlaps,
            );
        }
        results
    }

    /// Verifies that every GPU-returned hit refers to a live episode with overlap within its pattern length.
    ///
    /// # Arguments
    ///
    /// - `&[Vec<BitOverlap>]` - Validated per-cue overlap rows returned by an accelerator.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when all referenced episodes exist and every overlap fits the episode's active-bit count.
    fn gpu_rows_match_episodes(&self, rows: &[Vec<BitOverlap>]) -> bool {
        let episodes: &BTreeMap<u32, Episode> = self.get_episodes();
        for row in rows {
            for hit in row {
                let Some(ep) = episodes.get(&hit.get_id()) else {
                    return false;
                };
                if (hit.get_overlap() as usize) > ep.get_pattern().len() {
                    return false;
                }
            }
        }
        true
    }

    /// Computes the conservative minimum raw overlap required before scoring candidates for a cue of length `cue_len`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Active bit count of the primary cue.
    /// - `bool` - Whether a query context SDR is supplied.
    /// - `u16` - Minimum blended score in basis points.
    ///
    /// # Returns
    ///
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    fn recall_min_overlap(&self, cue_len: usize, has_context: bool, min_score_bps: u16) -> u32 {
        let cue_weight: u32 = u32::from(self.get_config().get_cue_weight_bps());
        let ctx_weight: u32 = u32::from(self.get_config().get_context_weight_bps());
        let mut min_overlap: u32 = (cue_len as u32).min(MIN_OVERLAP_CAP);
        if !has_context && min_score_bps > 0 {
            min_overlap = min_overlap.max(Self::min_cue_overlap(cue_len, min_score_bps));
        } else if has_context && u32::from(min_score_bps) > ctx_weight {
            let needed_cue_bps: u64 = ((u64::from(min_score_bps) - u64::from(ctx_weight))
                * u64::from(BPS_SCALE))
            .div_ceil(u64::from(cue_weight));
            let needed: u32 =
                ((needed_cue_bps * (cue_len as u64)).div_ceil(u64::from(BPS_SCALE))).max(1) as u32;
            min_overlap = min_overlap.max(needed);
        }
        min_overlap
    }

    /// Records packed pattern-length and context-presence metadata for live episode `id`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u32>` - Dense metadata vector indexed by episode identifier.
    /// - `u32` - Episode identifier.
    /// - `usize` - Active-bit count of the episode pattern.
    /// - `bool` - Whether the episode stores a context SDR.
    fn set_episode_meta_entry(meta: &mut Vec<u32>, id: u32, pat_len: usize, has_ctx: bool) {
        let idx: usize = id as usize;
        if idx >= EPISODE_META_MAX_ID {
            return;
        }
        if idx >= meta.len() {
            meta.resize(idx + 1, 0);
        }
        let packed: u32 = EPISODE_LIVE_FLAG
            | ((pat_len as u32) & EPISODE_PAT_LEN_MASK)
            | if has_ctx { EPISODE_HAS_CTX_FLAG } else { 0 };
        meta[idx] = packed;
    }

    /// Clears packed metadata for removed episode `id` if present in `episode_meta`.
    ///
    /// # Arguments
    ///
    /// - `&mut [u32]` - Dense metadata slice indexed by episode identifier.
    /// - `u32` - Removed episode identifier.
    fn clear_episode_meta_entry(meta: &mut [u32], id: u32) {
        let idx: usize = id as usize;
        if idx < meta.len() {
            meta[idx] = 0;
        }
    }

    /// Scores and ranks raw inverted-index overlap hits for a single recall cue into top-`k` [`EpisodeMatch`] items.
    ///
    /// # Arguments
    ///
    /// - `usize` - Active bit count of the primary cue.
    /// - `u32` - Per-cue inclusive minimum raw overlap required.
    /// - `Option<&Sdr>` - Optional contextual cue pattern.
    /// - `usize` - Maximum number of matches to retain.
    /// - `u16` - Minimum blended score in basis points required for inclusion.
    /// - `Vec<BitOverlap>` - Candidate overlap hits from the inverted index.
    ///
    /// # Returns
    ///
    /// - `Vec<EpisodeMatch>` - Deterministically sorted top-`k` episode matches.
    fn score_recall_overlaps(
        &self,
        cue_len: usize,
        min_overlap: u32,
        context: Option<&Sdr>,
        top_k: usize,
        min_score_bps: u16,
        overlaps: Vec<BitOverlap>,
    ) -> Vec<EpisodeMatch> {
        let cue_weight: u32 = u32::from(self.get_config().get_cue_weight_bps());
        let ctx_weight: u32 = u32::from(self.get_config().get_context_weight_bps());
        let episodes: &BTreeMap<u32, Episode> = self.get_episodes();
        let meta: &[u32] = self.get_episode_meta().as_slice();
        let mut matches: Vec<EpisodeMatch> = Vec::with_capacity(overlaps.len());
        for hit in overlaps {
            if hit.get_overlap() < min_overlap {
                continue;
            }
            let id: u32 = hit.get_id();
            let packed: u32 = meta.get(id as usize).copied().unwrap_or(0);
            if packed != 0 && (context.is_none() || (packed & EPISODE_HAS_CTX_FLAG) == 0) {
                let pat_len: usize = (packed & EPISODE_PAT_LEN_MASK) as usize;
                let denom: u64 = cue_len.max(pat_len) as u64;
                let cue_bps: u16 =
                    ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE)) / denom) as u16;
                if cue_bps >= min_score_bps {
                    matches.push(EpisodeMatch::new(id, cue_bps, cue_bps, 0));
                }
                continue;
            }
            let ep: &Episode = &episodes[&id];
            let denom: u64 = cue_len.max(ep.get_pattern().len()) as u64;
            let cue_bps: u16 =
                ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE)) / denom) as u16;
            let (score_bps, ctx_bps): (u16, u16) = match (context, ep.get_context()) {
                (Some(q_ctx), Some(e_ctx)) => {
                    let sim: u16 = q_ctx.similarity_bps(e_ctx);
                    let blended: u32 = (u32::from(cue_bps) * cue_weight
                        + u32::from(sim) * ctx_weight)
                        / u32::from(BPS_SCALE);
                    (blended as u16, sim)
                }
                _ => (cue_bps, 0),
            };
            if score_bps >= min_score_bps {
                matches.push(EpisodeMatch::new(id, score_bps, cue_bps, ctx_bps));
            }
        }
        if matches.len() > top_k {
            let _: (&mut [EpisodeMatch], &mut EpisodeMatch, &mut [EpisodeMatch]) =
                matches.select_nth_unstable_by_key(top_k, Self::recall_sort_key);
            matches.truncate(top_k);
        }
        matches.sort_unstable_by_key(Self::recall_sort_key);
        matches
    }

    /// Retrieves top-`k` supervised `Labelled` episode `(label_or_class_id, score_bps)` pairs without crowding out from other payloads.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Non-empty primary cue pattern of matching width.
    /// - `usize` - Maximum number of labelled hits to return.
    /// - `u16` - Minimum cue similarity in basis points required for inclusion.
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, u16)>` - Ranked `(label_or_class_id, score_bps)` hits sorted by descending score then ascending episode ID.
    #[must_use]
    pub(crate) fn recall_labelled(
        &self,
        cue: &Sdr,
        top_k: usize,
        min_score_bps: u16,
    ) -> Vec<(u32, u16)> {
        let cue_len: usize = cue.len();
        let min_overlap: u32 = Self::min_cue_overlap(cue_len, min_score_bps);
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps_min(cue, min_overlap);
        let episodes: &BTreeMap<u32, Episode> = self.get_episodes();
        let mut ranked: Vec<(Reverse<u16>, u32, u32)> = Vec::new();
        for hit in overlaps {
            let ep: &Episode = &episodes[&hit.get_id()];
            let EpisodePayload::Labelled { label, class_id } = ep.get_payload() else {
                continue;
            };
            let denom: u64 = cue_len.max(ep.get_pattern().len()) as u64;
            let score_bps: u16 =
                ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE)) / denom) as u16;
            if score_bps >= min_score_bps {
                ranked.push((Reverse(score_bps), ep.get_id(), label.unwrap_or(class_id)));
            }
        }
        ranked.sort_unstable();
        ranked.truncate(top_k);
        ranked
            .into_iter()
            .map(|(Reverse(score_bps), _, key_id): (Reverse<u16>, u32, u32)| (key_id, score_bps))
            .collect()
    }

    /// Returns a reference to the stored episode with the given identifier, if present.
    ///
    /// # Arguments
    ///
    /// - `u32` - Episode identifier to look up.
    ///
    /// # Returns
    ///
    /// - `Option<&Episode>` - Borrowed episode or `None`.
    #[inline(always)]
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&Episode> {
        self.get_episodes().get(&id)
    }

    /// Increments the recall count of an episode using saturating arithmetic.
    ///
    /// # Arguments
    ///
    /// - `u32` - Episode identifier to touch.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the episode existed and was updated.
    pub fn touch_recall(&mut self, id: u32) -> bool {
        let updated: bool = if let Some(ep) = self.get_mut_episodes().get_mut(&id) {
            let next: u32 = ep.get_recall_count().saturating_add(1);
            let _: &mut Episode = ep.set_recall_count(next);
            true
        } else {
            false
        };
        if updated {
            self.push_evict_entry(id, false);
        }
        updated
    }

    /// Adds a signed reward delta in basis points to an episode's cumulative reward.
    ///
    /// # Arguments
    ///
    /// - `u32` - Episode identifier to update.
    /// - `i16` - Signed reward delta in basis points.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the episode existed and was updated.
    pub fn apply_reward(&mut self, id: u32, delta_bps: i16) -> bool {
        let updated: bool = if let Some(ep) = self.get_mut_episodes().get_mut(&id) {
            let next: i32 = ep.get_reward_sum_bps().saturating_add(i32::from(delta_bps));
            let _: &mut Episode = ep.set_reward_sum_bps(next);
            true
        } else {
            false
        };
        if updated {
            self.push_evict_entry(id, false);
        }
        updated
    }

    /// Increments an episode's replay counter and optionally marks it consolidated.
    ///
    /// # Arguments
    ///
    /// - `u32` - Episode identifier to update.
    /// - `bool` - When `true`, marks `consolidated = true` without clearing prior consolidation.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the episode existed and was updated.
    pub fn mark_replayed(&mut self, id: u32, consolidated: bool) -> bool {
        let mut became_consolidated: bool = false;
        let updated: bool = if let Some(ep) = self.get_mut_episodes().get_mut(&id) {
            let next: u32 = ep.get_replay_count().saturating_add(1);
            let _: &mut Episode = ep.set_replay_count(next);
            if consolidated && !ep.get_consolidated() {
                let _: &mut Episode = ep.set_consolidated(true);
                became_consolidated = true;
            }
            true
        } else {
            false
        };
        if became_consolidated {
            self.push_evict_entry(id, false);
        }
        updated
    }

    /// Selects up to `limit` episode identifiers ordered for NREM replay priority.
    ///
    /// # Arguments
    ///
    /// - `usize` - Maximum number of episode identifiers to return.
    ///
    /// # Returns
    ///
    /// - `Vec<u32>` - Candidate IDs ordered unconsolidated-first, then highest salience, absolute reward, fewest replays, and lowest ID.
    #[inline(always)]
    #[must_use]
    pub fn top_replay_candidates(&self, limit: usize) -> Vec<u32> {
        self.rank_replay_candidates(limit, false)
    }

    /// Selects up to `limit` unconsolidated episode identifiers ordered for NREM replay priority.
    ///
    /// # Arguments
    ///
    /// - `usize` - Maximum number of unconsolidated episode identifiers to return.
    ///
    /// # Returns
    ///
    /// - `Vec<u32>` - Unconsolidated candidate IDs ordered by replay priority.
    #[inline(always)]
    #[must_use]
    pub(crate) fn top_unconsolidated_replay_candidates(&self, limit: usize) -> Vec<u32> {
        self.rank_replay_candidates(limit, true)
    }

    /// Returns sorted identifiers of temporal chain heads (`prev_episode == None && next_episode.is_some()`).
    ///
    /// # Arguments
    ///
    /// - `bool` - When `true`, restricts output to unconsolidated chain heads.
    ///
    /// # Returns
    ///
    /// - `Vec<u32>` - Ascending chain head episode identifiers.
    #[must_use]
    pub fn chain_heads(&self, unconsolidated_only: bool) -> Vec<u32> {
        self.get_episodes()
            .values()
            .filter(|ep: &&Episode| {
                ep.try_get_prev_episode().is_none()
                    && ep.try_get_next_episode().is_some()
                    && (!unconsolidated_only || !ep.get_consolidated())
            })
            .map(|ep: &Episode| ep.get_id())
            .collect()
    }

    /// Returns all retained episode identifiers in ascending order.
    ///
    /// # Returns
    ///
    /// - `Vec<u32>` - Sorted episode identifiers.
    #[inline(always)]
    #[must_use]
    pub fn episode_ids(&self) -> Vec<u32> {
        self.get_episodes().keys().copied().collect()
    }

    /// Removes a single episode by identifier without bridging neighbor temporal links or reusing its ID.
    ///
    /// # Arguments
    ///
    /// - `u32` - Identifier of the episode to remove.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the episode existed and was removed.
    #[inline(always)]
    pub fn remove(&mut self, episode_id: u32) -> bool {
        self.remove_episode_internal(episode_id)
    }

    /// Removes all stored `EpisodePayload::Triple` episodes matching `(subject, relation, object)`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Subject symbol identifier.
    /// - `u32` - Relation symbol identifier.
    /// - `u32` - Object symbol identifier.
    ///
    /// # Returns
    ///
    /// - `u32` - Number of matching triple episodes removed.
    pub fn remove_matching_triples(&mut self, subject: u32, relation: u32, object: u32) -> u32 {
        let expected: EpisodePayload = EpisodePayload::Triple {
            subject,
            relation,
            object,
        };
        let targets: Vec<u32> = self
            .get_episodes()
            .values()
            .filter(|ep: &&Episode| ep.get_payload() == expected)
            .map(|ep: &Episode| ep.get_id())
            .collect();
        let mut removed: u32 = 0;
        for id in targets {
            let _: bool = self.remove(id);
            removed = removed.saturating_add(1);
        }
        removed
    }

    /// Removes consolidated episodes and clears any neighbor links pointing to removed episodes.
    ///
    /// # Arguments
    ///
    /// - `bool` - When `true`, prunes all consolidated episodes including chained ones; when `false`, preserves chained episodes.
    ///
    /// # Returns
    ///
    /// - `u32` - Number of episodes pruned.
    #[inline(always)]
    pub fn prune_consolidated(&mut self, prune_chained: bool) -> u32 {
        self.prune_consolidated_with_ids(prune_chained).len() as u32
    }

    /// Removes consolidated episodes, clears neighbor links, and returns pruned `(episode_id, text_lexicon_id)` pairs.
    ///
    /// # Arguments
    ///
    /// - `bool` - When `true`, prunes all consolidated episodes including chained ones; when `false`, preserves chained episodes.
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, Option<u32>)>` - Ascending list of removed episode identifiers paired with any text lexicon ID.
    pub(crate) fn prune_consolidated_with_ids(
        &mut self,
        prune_chained: bool,
    ) -> Vec<(u32, Option<u32>)> {
        let targets: Vec<u32> = self
            .get_episodes()
            .values()
            .filter(|ep: &&Episode| {
                if !ep.get_consolidated() {
                    return false;
                }
                let is_chained: bool =
                    ep.try_get_prev_episode().is_some() || ep.try_get_next_episode().is_some();
                prune_chained || !is_chained
            })
            .map(|ep: &Episode| ep.get_id())
            .collect();
        let mut pruned: Vec<(u32, Option<u32>)> = Vec::with_capacity(targets.len());
        let batch_threshold: usize = 16;
        if targets.len() > batch_threshold {
            let id_set: BTreeSet<u32> = targets.into_iter().collect();
            let mut neighbors: Vec<(Option<u32>, Option<u32>)> = Vec::with_capacity(id_set.len());
            self.get_mut_episodes()
                .retain(|&id: &u32, ep: &mut Episode| {
                    if id_set.contains(&id) {
                        pruned.push((id, Self::text_lexicon_id(ep.get_payload())));
                        neighbors.push((ep.try_get_prev_episode(), ep.try_get_next_episode()));
                        false
                    } else {
                        true
                    }
                });
            for (prev, next) in neighbors {
                self.unlink_neighbors(prev, next);
            }
            for &id in &id_set {
                Self::clear_episode_meta_entry(self.get_mut_episode_meta(), id);
            }
            self.get_mut_index().remove_batch(&id_set);
            self.maybe_compact_evict_heaps();
        } else {
            for id in targets {
                let text_id: Option<u32> =
                    Self::text_lexicon_id(self.get_episodes()[&id].get_payload());
                let _: bool = self.remove_episode_internal(id);
                pruned.push((id, text_id));
            }
        }
        pruned
    }

    /// Computes episode counts and approximate resident memory usage.
    ///
    /// # Returns
    ///
    /// - `HippocampusStats` - Current store summary.
    #[must_use]
    pub fn stats(&self) -> HippocampusStats {
        let episodes: &BTreeMap<u32, Episode> = self.get_episodes();
        let mut consolidated_count: u32 = 0;
        let mut chained_count: u32 = 0;
        let mut bytes: usize = size_of::<Self>()
            + self.get_index().estimated_ram_bytes()
            + self.get_young_heap().capacity() * size_of::<YoungEvictEntry>()
            + self.get_aged_heap().capacity() * size_of::<AgedEvictEntry>()
            + self.get_age_queue().capacity() * size_of::<AgeQueueEntry>();
        for ep in episodes.values() {
            if ep.get_consolidated() {
                consolidated_count = consolidated_count.saturating_add(1);
            }
            if ep.try_get_prev_episode().is_some() || ep.try_get_next_episode().is_some() {
                chained_count = chained_count.saturating_add(1);
            }
            let pat_bytes: usize = ep.get_pattern().get_bits().capacity() * size_of::<u16>();
            let ctx_bytes: usize = ep
                .get_context()
                .map_or(0, |ctx: &Sdr| ctx.get_bits().capacity() * size_of::<u16>());
            bytes += size_of::<u32>()
                + size_of::<Episode>()
                + BTREE_ENTRY_OVERHEAD
                + pat_bytes
                + ctx_bytes;
        }
        HippocampusStats::new(
            episodes.len() as u32,
            consolidated_count,
            chained_count,
            bytes,
        )
    }

    /// Computes the minimum raw bit overlap needed for a cue of `cue_len` to reach `min_score_bps`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Active bit count of the query cue.
    /// - `u16` - Minimum cue similarity threshold in basis points.
    ///
    /// # Returns
    ///
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    #[inline(always)]
    fn min_cue_overlap(cue_len: usize, min_score_bps: u16) -> u32 {
        ((u64::from(min_score_bps) * (cue_len as u64)).div_ceil(u64::from(BPS_SCALE))).max(1) as u32
    }

    /// Returns the deterministic ranking key for an [`EpisodeMatch`].
    ///
    /// # Arguments
    ///
    /// - `&EpisodeMatch` - Candidate recall match.
    ///
    /// # Returns
    ///
    /// - `RecallSortKey` - Ordering tuple preferring score, cue similarity, context similarity, and lowest ID.
    #[inline(always)]
    fn recall_sort_key(matched: &EpisodeMatch) -> RecallSortKey {
        (
            Reverse(matched.get_score_bps()),
            Reverse(matched.get_cue_bps()),
            Reverse(matched.get_context_bps()),
            matched.get_episode_id(),
        )
    }

    /// Selects up to `limit` replay candidates, optionally excluding already-consolidated episodes.
    ///
    /// # Arguments
    ///
    /// - `usize` - Maximum number of episode identifiers to return.
    /// - `bool` - When `true`, skips episodes with `consolidated == true`.
    ///
    /// # Returns
    ///
    /// - `Vec<u32>` - Sorted replay candidate identifiers.
    fn rank_replay_candidates(&self, limit: usize, unconsolidated_only: bool) -> Vec<u32> {
        if limit == 0 {
            return Vec::new();
        }
        let mut ranked: Vec<&Episode> = self
            .get_episodes()
            .values()
            .filter(|ep: &&Episode| !unconsolidated_only || !ep.get_consolidated())
            .collect();
        if ranked.len() > limit {
            let _: (&mut [&Episode], &mut &Episode, &mut [&Episode]) =
                ranked.select_nth_unstable_by_key(limit, Self::replay_sort_key);
            ranked.truncate(limit);
        }
        ranked.sort_unstable_by_key(Self::replay_sort_key);
        ranked.into_iter().map(|ep: &Episode| ep.get_id()).collect()
    }

    /// Returns the deterministic replay priority key for an [`Episode`].
    ///
    /// # Arguments
    ///
    /// - `&&Episode` - Candidate episode reference.
    ///
    /// # Returns
    ///
    /// - `ReplaySortKey` - Ordering tuple preferring unconsolidated, salient, high-reward, lightly replayed episodes.
    #[inline(always)]
    fn replay_sort_key(ep: &&Episode) -> ReplaySortKey {
        (
            ep.get_consolidated(),
            Reverse(ep.get_salience_bps()),
            Reverse(ep.get_reward_sum_bps().unsigned_abs()),
            ep.get_replay_count(),
            ep.get_id(),
        )
    }

    /// Validates SDR and hippocampal configuration invariants.
    ///
    /// # Arguments
    ///
    /// - `&SdrConfig` - SDR geometry to validate.
    /// - `&HippocampusConfig` - Hippocampal parameters to validate.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` when valid or [`EngramError::InvalidConfig`].
    fn validate_configs(sdr: &SdrConfig, cfg: &HippocampusConfig) -> Result<(), EngramError> {
        let width: u16 = sdr.get_width();
        let block_size: u16 = sdr.get_block_size();
        let target: u16 = sdr.get_target_active();
        if width == 0
            || width > MAX_SDR_WIDTH
            || block_size == 0
            || target == 0
            || !width.is_multiple_of(block_size)
            || width / block_size != target
        {
            return Err(EngramError::InvalidConfig(
                ERR_INVALID_SDR_CONFIG.to_string(),
            ));
        }
        if cfg.get_max_episodes() == 0 {
            return Err(EngramError::InvalidConfig(
                ERR_MAX_EPISODES_ZERO.to_string(),
            ));
        }
        let bps_values: [u16; 5] = [
            cfg.get_reconsolidate_similarity_bps(),
            cfg.get_reconsolidate_context_bps(),
            cfg.get_cue_weight_bps(),
            cfg.get_context_weight_bps(),
            cfg.get_min_recall_bps(),
        ];
        for val in bps_values {
            if val > BPS_SCALE {
                return Err(EngramError::InvalidConfig(ERR_BPS_OUT_OF_RANGE.to_string()));
            }
        }
        let weight_sum: u32 =
            u32::from(cfg.get_cue_weight_bps()) + u32::from(cfg.get_context_weight_bps());
        if weight_sum != u32::from(BPS_SCALE) {
            return Err(EngramError::InvalidConfig(
                ERR_RECALL_WEIGHT_SUM.to_string(),
            ));
        }
        Ok(())
    }

    /// Validates that every `prev_episode` and `next_episode` link is non-self, present, and symmetric.
    ///
    /// # Arguments
    ///
    /// - `&BTreeMap<u32, Episode>` - Episode table to verify.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` or link validation error.
    fn validate_links(episodes: &BTreeMap<u32, Episode>) -> Result<(), EngramError> {
        for (&id, ep) in episodes {
            if let Some(prev_id) = ep.try_get_prev_episode() {
                if prev_id == id {
                    return Err(EngramError::CorruptData(ERR_SELF_LINK.to_string()));
                }
                let prev_ep: &Episode = episodes
                    .get(&prev_id)
                    .ok_or(EngramError::UnknownEpisode(prev_id))?;
                if prev_ep.try_get_next_episode() != Some(id) {
                    return Err(EngramError::CorruptData(ERR_ASYMMETRIC_LINK.to_string()));
                }
            }
            if let Some(next_id) = ep.try_get_next_episode() {
                if next_id == id {
                    return Err(EngramError::CorruptData(ERR_SELF_LINK.to_string()));
                }
                let next_ep: &Episode = episodes
                    .get(&next_id)
                    .ok_or(EngramError::UnknownEpisode(next_id))?;
                if next_ep.try_get_prev_episode() != Some(id) {
                    return Err(EngramError::CorruptData(ERR_ASYMMETRIC_LINK.to_string()));
                }
            }
        }
        Ok(())
    }

    /// Computes maximum similarity across existing episodes and the best reconsolidation candidate.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Incoming episode pattern.
    /// - `Option<&Sdr>` - Optional incoming context pattern.
    /// - `EpisodePayload` - Incoming payload.
    ///
    /// # Returns
    ///
    /// - `(u16, Option<u32>)` - Best pattern similarity and optional candidate ID to reconsolidate.
    fn find_reconsolidation_target(
        &self,
        pattern: &Sdr,
        context: Option<&Sdr>,
        payload: EpisodePayload,
    ) -> (u16, Option<u32>) {
        let pattern_len: usize = pattern.len();
        if pattern_len == 0 {
            return (0, None);
        }
        let min_sim: u16 = self.get_config().get_reconsolidate_similarity_bps();
        let min_ctx: u16 = self.get_config().get_reconsolidate_context_bps();
        let pattern_denom: u64 = pattern_len as u64;
        let bps: u64 = u64::from(BPS_SCALE);
        let min_recon_ov: usize =
            ((u64::from(min_sim) * pattern_denom).div_ceil(bps)).max(1) as usize;
        let (max_ov, overlaps): (usize, Vec<BitOverlap>) =
            self.get_index().query_max_and_min(pattern, min_recon_ov);
        if max_ov == 0 {
            return (0, None);
        }
        let episodes: &BTreeMap<u32, Episode> = self.get_episodes();
        let mut best_sim: u16 = 0;
        let mut best_candidate: Option<(u16, u16, u32)> = None;
        for hit in overlaps {
            let shared: u64 = u64::from(hit.get_overlap());
            let ep: &Episode = &episodes[&hit.get_id()];
            let denom: u64 = pattern_len.max(ep.get_pattern().len()) as u64;
            let sim: u16 = ((shared * bps) / denom) as u16;
            if sim > best_sim {
                best_sim = sim;
            }
            if sim < min_sim || ep.get_payload() != payload {
                continue;
            }
            let ctx_sim: Option<u16> = match (context, ep.get_context()) {
                (None, None) => Some(BPS_SCALE),
                (Some(a), Some(b)) => {
                    let s: u16 = a.similarity_bps(b);
                    if s >= min_ctx { Some(s) } else { None }
                }
                _ => None,
            };
            if let Some(c_sim) = ctx_sim {
                let cand: (u16, u16, u32) = (sim, c_sim, ep.get_id());
                let replace: bool = match best_candidate {
                    None => true,
                    Some((bs, bc, bid)) => {
                        (Reverse(sim), Reverse(c_sim), ep.get_id())
                            < (Reverse(bs), Reverse(bc), bid)
                    }
                };
                if replace {
                    best_candidate = Some(cand);
                }
            }
        }
        let cap_ov: usize = max_ov.min(min_recon_ov.saturating_sub(1));
        let needed_ov: usize = ((u64::from(best_sim) * pattern_denom) / bps) as usize + 1;
        if needed_ov <= cap_ov {
            let tier: Vec<BitOverlap> = self.get_index().query_overlaps_min(pattern, cap_ov as u32);
            Self::update_best_sim(
                &tier,
                episodes,
                self.get_episode_meta().as_slice(),
                pattern_len,
                &mut best_sim,
            );
            let next_needed: usize = ((u64::from(best_sim) * pattern_denom) / bps) as usize + 1;
            if next_needed < cap_ov {
                let lower: Vec<BitOverlap> = self
                    .get_index()
                    .query_overlaps_min(pattern, next_needed as u32);
                Self::update_best_sim(
                    &lower,
                    episodes,
                    self.get_episode_meta().as_slice(),
                    pattern_len,
                    &mut best_sim,
                );
            }
        }
        (
            best_sim,
            best_candidate.map(|(_, _, id): (u16, u16, u32)| id),
        )
    }

    /// Scans descending-overlap index hits to raise `best_sim` with exact uneven-length early exit.
    ///
    /// # Arguments
    ///
    /// - `&[BitOverlap]` - Overlap hits sorted by descending shared bit count.
    /// - `&BTreeMap<u32, Episode>` - Live episode storage keyed by episode identifier.
    /// - `&[u32]` - Compact dense episode metadata table indexed by episode identifier.
    /// - `usize` - Active bit count of the non-empty query pattern.
    /// - `&mut u16` - Running maximum exact similarity in basis points.
    fn update_best_sim(
        hits: &[BitOverlap],
        episodes: &BTreeMap<u32, Episode>,
        episode_meta: &[u32],
        pattern_len: usize,
        best_sim: &mut u16,
    ) {
        let bps: u64 = u64::from(BPS_SCALE);
        let pattern_denom: u64 = pattern_len as u64;
        for hit in hits {
            let shared: u64 = u64::from(hit.get_overlap());
            let upper: u16 = ((shared * bps) / pattern_denom) as u16;
            if upper <= *best_sim {
                break;
            }
            let id: u32 = hit.get_id();
            let packed: u32 = episode_meta.get(id as usize).copied().unwrap_or(0);
            let ep_len: usize = if packed != 0 {
                (packed & EPISODE_PAT_LEN_MASK) as usize
            } else {
                episodes[&id].get_pattern().len()
            };
            let sim: u16 = ((shared * bps) / (pattern_len.max(ep_len) as u64)) as u16;
            if sim > *best_sim {
                *best_sim = sim;
            }
        }
    }

    /// Updates an existing episode in place when a near-identical observation arrives.
    ///
    /// # Arguments
    ///
    /// - `u32` - Existing episode identifier.
    /// - `u64` - Incoming observation timestamp.
    /// - `u16` - Clamped incoming salience in basis points.
    /// - `Option<u32>` - Optional predecessor identifier to attach when both sides are unlinked.
    fn reconsolidate_episode(
        &mut self,
        target_id: u32,
        timestamp: u64,
        salience_bps: u16,
        prev_episode: Option<u32>,
    ) {
        let mut can_link_prev: Option<u32> = None;
        if let Some(prev_id) = prev_episode
            && prev_id != target_id
        {
            let target_unlinked: bool = self.get_episodes()[&target_id]
                .try_get_prev_episode()
                .is_none();
            let prev_unlinked: bool = self.get_episodes()[&prev_id]
                .try_get_next_episode()
                .is_none();
            if target_unlinked && prev_unlinked {
                can_link_prev = Some(prev_id);
            }
        }
        let mut ts_changed: bool = false;
        let mut sal_changed: bool = false;
        self.get_mut_episodes()
            .entry(target_id)
            .and_modify(|ep: &mut Episode| {
                let old_ts: u64 = ep.get_timestamp();
                let old_sal: u16 = ep.get_salience_bps();
                let next_ts: u64 = old_ts.max(timestamp);
                let next_sal: u16 = old_sal.max(salience_bps);
                ts_changed = next_ts != old_ts;
                sal_changed = next_sal != old_sal;
                let _: &mut Episode = ep.set_timestamp(next_ts).set_salience_bps(next_sal);
                if can_link_prev.is_some() {
                    let _: &mut Episode = ep.set_prev_episode(can_link_prev);
                }
            });
        if let Some(prev_id) = can_link_prev {
            self.get_mut_episodes()
                .entry(prev_id)
                .and_modify(|prev_ep: &mut Episode| {
                    let _: &mut Episode = prev_ep.set_next_episode(Some(target_id));
                });
        }
        if ts_changed || sal_changed {
            self.push_evict_entry(target_id, ts_changed);
        }
    }

    /// Returns disjoint borrows of the episode map and lazy eviction heaps.
    ///
    /// # Returns
    ///
    /// - `EvictParts<'_>` - Immutable episode map and mutable young, aged, and promotion heaps.
    #[inline(always)]
    fn get_mut_evict_parts(&mut self) -> EvictParts<'_> {
        (
            &self.episodes,
            &mut self.young_heap,
            &mut self.aged_heap,
            &mut self.age_queue,
        )
    }

    /// Inserts an updated lazy eviction entry for live episode `id` and compacts heaps if oversized.
    ///
    /// # Arguments
    ///
    /// - `u32` - Identifier of an existing episode in `self.episodes`.
    /// - `bool` - Whether to also enqueue `(timestamp, id)` into `age_queue` when young.
    fn push_evict_entry(&mut self, id: u32, push_age: bool) {
        let now: u64 = self.get_max_timestamp();
        let (ts, base): (u64, i64) = {
            let ep: &Episode = &self.get_episodes()[&id];
            (ep.get_timestamp(), Self::base_retention(ep))
        };
        if now.saturating_sub(ts) < AGE_PENALTY_CAP {
            let key: i128 = i128::from(base) + i128::from(ts);
            self.get_mut_young_heap().push(Reverse((key, ts, id)));
            if push_age {
                self.get_mut_age_queue().push(Reverse((ts, id)));
            }
        } else {
            self.get_mut_aged_heap().push(Reverse((base, ts, id)));
        }
        self.maybe_compact_evict_heaps();
    }

    /// Rebuilds the lazy eviction heaps from scratch when stale entries exceed `4 * live.max(64)`.
    fn maybe_compact_evict_heaps(&mut self) {
        let limit: usize = self
            .get_episodes()
            .len()
            .max(HEAP_COMPACT_MIN)
            .saturating_mul(HEAP_COMPACT_FACTOR);
        let total: usize =
            self.get_young_heap().len() + self.get_aged_heap().len() + self.get_age_queue().len();
        if total > limit {
            self.rebuild_evict_heaps();
        }
    }

    /// Clears and repopulates `young_heap`, `aged_heap`, and `age_queue` from all live episodes.
    fn rebuild_evict_heaps(&mut self) {
        let now: u64 = self.get_max_timestamp();
        let (episodes, young_heap, aged_heap, age_queue): EvictParts<'_> =
            self.get_mut_evict_parts();
        young_heap.clear();
        aged_heap.clear();
        age_queue.clear();
        for (&id, ep) in episodes {
            let ts: u64 = ep.get_timestamp();
            let base: i64 = Self::base_retention(ep);
            if now.saturating_sub(ts) < AGE_PENALTY_CAP {
                young_heap.push(Reverse((i128::from(base) + i128::from(ts), ts, id)));
                age_queue.push(Reverse((ts, id)));
            } else {
                aged_heap.push(Reverse((base, ts, id)));
            }
        }
    }

    /// Selects the lowest-retention episode identifier for eviction when full in amortized `O(log N)`.
    ///
    /// # Returns
    ///
    /// - `u32` - Identifier of the episode to evict from the non-empty store.
    fn select_eviction_victim(&mut self) -> u32 {
        let now: u64 = self.get_max_timestamp();
        let (episodes, young_heap, aged_heap, age_queue): EvictParts<'_> =
            self.get_mut_evict_parts();
        while let Some(&Reverse((ts, id))) = age_queue.peek() {
            if now.saturating_sub(ts) < AGE_PENALTY_CAP {
                break;
            }
            let _: Option<AgeQueueEntry> = age_queue.pop();
            if let Some(ep) = episodes.get(&id)
                && ep.get_timestamp() == ts
            {
                aged_heap.push(Reverse((Self::base_retention(ep), ts, id)));
            }
        }
        let young: Option<EvictCandidate> = Self::peek_valid_young(now, episodes, young_heap);
        let aged: Option<EvictCandidate> = Self::peek_valid_aged(episodes, aged_heap);
        young
            .into_iter()
            .chain(aged)
            .min()
            .map_or(0, |(_, _, id): EvictCandidate| id)
    }

    /// Discards stale entries at the top of `young_heap` and returns the best valid young candidate.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current reference `max_timestamp`.
    /// - `&BTreeMap<u32, Episode>` - Live episode table.
    /// - `&mut BinaryHeap<YoungEvictEntry>` - Young-tier eviction min-heap.
    ///
    /// # Returns
    ///
    /// - `Option<EvictCandidate>` - Lowest-retention live young candidate, if any.
    fn peek_valid_young(
        now: u64,
        episodes: &BTreeMap<u32, Episode>,
        young_heap: &mut BinaryHeap<YoungEvictEntry>,
    ) -> Option<EvictCandidate> {
        while let Some(&Reverse((key, ts, id))) = young_heap.peek() {
            if let Some(ep) = episodes.get(&id)
                && ep.get_timestamp() == ts
                && now.saturating_sub(ts) < AGE_PENALTY_CAP
            {
                let base: i64 = Self::base_retention(ep);
                if i128::from(base) + i128::from(ts) == key {
                    let retention: i64 = base - (now.saturating_sub(ts) as i64);
                    return Some((retention, ts, id));
                }
            }
            let _: Option<YoungEvictEntry> = young_heap.pop();
        }
        None
    }

    /// Discards stale entries at the top of `aged_heap` and returns the best valid aged candidate.
    ///
    /// # Arguments
    ///
    /// - `&BTreeMap<u32, Episode>` - Live episode table.
    /// - `&mut BinaryHeap<AgedEvictEntry>` - Aged-tier eviction min-heap.
    ///
    /// # Returns
    ///
    /// - `Option<EvictCandidate>` - Lowest-retention live aged candidate, if any.
    fn peek_valid_aged(
        episodes: &BTreeMap<u32, Episode>,
        aged_heap: &mut BinaryHeap<AgedEvictEntry>,
    ) -> Option<EvictCandidate> {
        while let Some(&Reverse((base, ts, id))) = aged_heap.peek() {
            if let Some(ep) = episodes.get(&id)
                && ep.get_timestamp() == ts
                && Self::base_retention(ep) == base
            {
                return Some((base - (AGE_PENALTY_CAP as i64), ts, id));
            }
            let _: Option<AgedEvictEntry> = aged_heap.pop();
        }
        None
    }

    /// Computes the timestamp-independent base retention score of an episode.
    ///
    /// # Arguments
    ///
    /// - `&Episode` - Episode to score.
    ///
    /// # Returns
    ///
    /// - `i64` - Signed base retention before subtracting the capped age penalty.
    #[inline(always)]
    fn base_retention(ep: &Episode) -> i64 {
        let salience: i64 = i64::from(ep.get_salience_bps());
        let recall_bonus: i64 = i64::from(ep.get_recall_count())
            .saturating_mul(RECALL_BONUS_STEP)
            .min(RECALL_BONUS_CAP);
        let reward_bonus: i64 = (i64::from(ep.get_reward_sum_bps().unsigned_abs())
            / REWARD_BONUS_DIV)
            .min(REWARD_BONUS_CAP);
        let consolidated_penalty: i64 = if ep.get_consolidated() {
            CONSOLIDATED_PENALTY
        } else {
            0
        };
        salience + recall_bonus + reward_bonus - consolidated_penalty
    }

    /// Sets `prev_id.next_episode = Some(new_id)` while clearing any displaced successor's back-link.
    ///
    /// # Arguments
    ///
    /// - `u32` - Predecessor episode identifier.
    /// - `u32` - Newly inserted successor episode identifier.
    fn attach_chain_link(&mut self, prev_id: u32, new_id: u32) {
        let displaced: Option<u32> = self.get_episodes()[&prev_id].try_get_next_episode();
        if let Some(old_next) = displaced {
            self.get_mut_episodes()
                .entry(old_next)
                .and_modify(|old_ep: &mut Episode| {
                    let _: &mut Episode = old_ep.set_prev_episode(None);
                });
        }
        self.get_mut_episodes()
            .entry(prev_id)
            .and_modify(|prev_ep: &mut Episode| {
                let _: &mut Episode = prev_ep.set_next_episode(Some(new_id));
            });
    }

    /// Extracts the lexicon identifier from a `Text` episode payload, if present.
    ///
    /// # Arguments
    ///
    /// - `EpisodePayload` - Payload to inspect.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Text lexicon identifier for `EpisodePayload::Text`, otherwise `None`.
    #[inline(always)]
    fn text_lexicon_id(payload: EpisodePayload) -> Option<u32> {
        match payload {
            EpisodePayload::Text(id) => Some(id),
            EpisodePayload::Raw
            | EpisodePayload::Symbol(_)
            | EpisodePayload::Triple { .. }
            | EpisodePayload::Scalar { .. }
            | EpisodePayload::Labelled { .. } => None,
        }
    }

    /// Clears neighbor links pointing toward a removed episode when those neighbors remain resident.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Optional predecessor episode identifier.
    /// - `Option<u32>` - Optional successor episode identifier.
    fn unlink_neighbors(&mut self, prev: Option<u32>, next: Option<u32>) {
        if let Some(prev_id) = prev {
            self.get_mut_episodes()
                .entry(prev_id)
                .and_modify(|prev_ep: &mut Episode| {
                    let _: &mut Episode = prev_ep.set_next_episode(None);
                });
        }
        if let Some(next_id) = next {
            self.get_mut_episodes()
                .entry(next_id)
                .and_modify(|next_ep: &mut Episode| {
                    let _: &mut Episode = next_ep.set_prev_episode(None);
                });
        }
    }

    /// Removes an episode from storage, the inverted index, and adjacent temporal links.
    ///
    /// # Arguments
    ///
    /// - `u32` - Identifier of the episode to remove.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the episode existed and was removed.
    fn remove_episode_internal(&mut self, id: u32) -> bool {
        let Some(ep) = self.get_mut_episodes().remove(&id) else {
            return false;
        };
        Self::clear_episode_meta_entry(self.get_mut_episode_meta(), id);
        self.get_mut_index().remove(id, ep.get_pattern());
        self.unlink_neighbors(ep.try_get_prev_episode(), ep.try_get_next_episode());
        self.maybe_compact_evict_heaps();
        true
    }
}
