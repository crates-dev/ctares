use super::*;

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
    /// - `EngramResult<Self>` - Empty hippocampus or [`EngramError::InvalidConfig`].
    pub fn with_config(sdr_config: SdrConfig, config: HippocampusConfig) -> EngramResult<Self> {
        Self::validate_configs(&sdr_config, &config)?;
        Ok(Self::new_unchecked(sdr_config, config))
    }

    /// Creates an empty hippocampus from already-validated configurations without re-checking invariants.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Validated fixed SDR geometry.
    /// - `HippocampusConfig` - Validated capacity, reconsolidation, and recall blending settings.
    #[inline]
    pub(crate) fn new_unchecked(sdr_config: SdrConfig, config: HippocampusConfig) -> Self {
        Self {
            index: InvertedBitIndex::with_width(sdr_config.get_width()),
            sdr_config,
            config,
            next_id: 0,
            max_timestamp: 0,
            episodes: BTreeMap::new(),
        }
    }

    /// Restores a hippocampus from a canonical snapshot, validating invariants and rebuilding the index.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Fixed SDR geometry enforced on every episode pattern and context.
    /// - `HippocampusConfig` - Capacity and scoring parameters.
    /// - `HippocampusState` - Snapshot whose episodes must have unique IDs `< next_id` and symmetric chain links.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Restored hippocampus or a validation error.
    pub fn from_state(
        sdr_config: SdrConfig,
        config: HippocampusConfig,
        state: HippocampusState,
    ) -> EngramResult<Self> {
        Self::validate_configs(&sdr_config, &config)?;
        if state.get_episodes().len() > config.get_max_episodes() as usize {
            return Err(EngramError::CorruptData(ERR_TOO_MANY_EPISODES.to_string()));
        }
        let width: u16 = sdr_config.get_width();
        let next_id: u32 = state.get_next_id();
        let mut episodes: BTreeMap<u32, Episode> = BTreeMap::new();
        let mut index: InvertedBitIndex = InvertedBitIndex::with_width(width);
        let mut max_timestamp: u64 = 0;
        for episode in state.get_episodes() {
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
            if let Some(ctx) = episode.try_get_context() {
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
            episodes.insert(id, episode.clone());
        }
        Self::validate_links(&episodes)?;
        Ok(Self {
            sdr_config,
            config,
            next_id,
            max_timestamp,
            episodes,
            index,
        })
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
    /// - `EngramResult<RecordOutcome>` - Recording summary or width/link/overflow error.
    pub fn record(&mut self, draft: EpisodeDraft) -> EngramResult<RecordOutcome> {
        let width: u16 = self.get_sdr_config().get_width();
        let pattern: &Sdr = draft.get_pattern();
        if pattern.get_width() != width {
            return Err(EngramError::DimensionMismatch {
                expected: width,
                actual: pattern.get_width(),
            });
        }
        let context: Option<&Sdr> = draft.try_get_context().as_ref();
        if let Some(ctx) = context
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
        let payload: EpisodePayload = *draft.get_payload();
        let (best_sim_bps, recon_target): (u16, Option<u32>) =
            self.find_reconsolidation_target(pattern, context, payload);
        let novelty_bps: u16 = BPS_SCALE.saturating_sub(best_sim_bps);
        let new_max_ts: u64 = self.get_max_timestamp().max(timestamp);
        *self.get_mut_max_timestamp() = new_max_ts;
        if let Some(target_id) = recon_target {
            self.reconsolidate_episode(target_id, timestamp, salience_bps, prev_episode);
            return Ok(RecordOutcome::new(target_id, novelty_bps, true, false));
        }
        let max_episodes: usize = self.get_config().get_max_episodes() as usize;
        let mut evicted: bool = false;
        while self.get_episodes().len() >= max_episodes {
            let victim_id: u32 = self.select_eviction_victim();
            if prev_episode == Some(victim_id) {
                prev_episode = None;
            }
            let _: bool = self.remove_episode_internal(victim_id);
            evicted = true;
        }
        let id: u32 = self.get_next_id();
        let next_id: u32 = id
            .checked_add(1)
            .ok_or_else(|| EngramError::CorruptData(ERR_EPISODE_ID_OVERFLOW.to_string()))?;
        *self.get_mut_next_id() = next_id;
        if let Some(prev_id) = prev_episode {
            self.attach_chain_link(prev_id, id);
        }
        self.get_mut_index().insert(id, pattern);
        let mut episode: Episode = Episode::default();
        episode
            .set_id(id)
            .set_timestamp(timestamp)
            .set_pattern(pattern.clone())
            .set_context(context.cloned())
            .set_payload(payload)
            .set_prev_episode(prev_episode)
            .set_salience_bps(salience_bps);
        self.get_mut_episodes().insert(id, episode);
        Ok(RecordOutcome::new(id, novelty_bps, false, evicted))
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
        if top_k == 0 || cue.is_empty() || cue.get_width() != width {
            return Vec::new();
        }
        if let Some(ctx) = context
            && ctx.get_width() != width
        {
            return Vec::new();
        }
        let cue_len: usize = cue.len();
        let mut min_overlap: u32 = (cue_len as u32).min(MIN_OVERLAP_CAP);
        if context.is_none() && min_score_bps > 0 {
            let needed: u32 = ((u64::from(min_score_bps) * (cue_len as u64))
                .div_ceil(u64::from(BPS_SCALE)))
            .max(1) as u32;
            min_overlap = min_overlap.max(needed);
        }
        let cue_weight: u32 = u32::from(self.get_config().get_cue_weight_bps());
        let ctx_weight: u32 = u32::from(self.get_config().get_context_weight_bps());
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps_min(cue, min_overlap);
        let episodes: &BTreeMap<u32, Episode> = self.get_episodes();
        let mut matches: Vec<EpisodeMatch> = Vec::with_capacity(overlaps.len());
        for hit in overlaps {
            let ep: &Episode = &episodes[&hit.get_id()];
            let denom: u64 = (cue_len.max(ep.get_pattern().len()) as u64).max(1);
            let cue_bps: u16 =
                ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE)) / denom) as u16;
            let (score_bps, ctx_bps): (u16, u16) = match (context, ep.try_get_context().as_ref()) {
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
                matches.push(EpisodeMatch::new(ep.get_id(), score_bps, cue_bps, ctx_bps));
            }
        }
        matches.sort_unstable_by_key(|m: &EpisodeMatch| {
            (
                Reverse(m.get_score_bps()),
                Reverse(m.get_cue_bps()),
                Reverse(m.get_context_bps()),
                m.get_episode_id(),
            )
        });
        matches.truncate(top_k);
        matches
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
        if let Some(ep) = self.get_mut_episodes().get_mut(&id) {
            let next: u32 = ep.get_recall_count().saturating_add(1);
            ep.set_recall_count(next);
            true
        } else {
            false
        }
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
        if let Some(ep) = self.get_mut_episodes().get_mut(&id) {
            let next: i32 = ep.get_reward_sum_bps().saturating_add(i32::from(delta_bps));
            ep.set_reward_sum_bps(next);
            true
        } else {
            false
        }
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
        if let Some(ep) = self.get_mut_episodes().get_mut(&id) {
            let next: u32 = ep.get_replay_count().saturating_add(1);
            ep.set_replay_count(next);
            if consolidated {
                ep.set_consolidated(true);
            }
            true
        } else {
            false
        }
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
    #[must_use]
    pub fn top_replay_candidates(&self, limit: usize) -> Vec<u32> {
        if limit == 0 {
            return Vec::new();
        }
        let mut ranked: Vec<&Episode> = self.get_episodes().values().collect();
        ranked.sort_unstable_by_key(|ep: &&Episode| {
            (
                ep.get_consolidated(),
                Reverse(ep.get_salience_bps()),
                Reverse(ep.get_reward_sum_bps().unsigned_abs()),
                ep.get_replay_count(),
                ep.get_id(),
            )
        });
        ranked.truncate(limit);
        ranked.into_iter().map(|ep: &Episode| ep.get_id()).collect()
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
            .filter(|ep: &&Episode| *ep.get_payload() == expected)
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
    pub fn prune_consolidated(&mut self, prune_chained: bool) -> u32 {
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
        let mut removed: u32 = 0;
        for id in targets {
            let _: bool = self.remove_episode_internal(id);
            removed = removed.saturating_add(1);
        }
        removed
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
        let mut bytes: usize = size_of::<Self>() + self.get_index().estimated_ram_bytes();
        for ep in episodes.values() {
            if ep.get_consolidated() {
                consolidated_count = consolidated_count.saturating_add(1);
            }
            if ep.try_get_prev_episode().is_some() || ep.try_get_next_episode().is_some() {
                chained_count = chained_count.saturating_add(1);
            }
            let pat_bytes: usize = ep.get_pattern().get_bits().capacity() * size_of::<u16>();
            let ctx_bytes: usize = ep
                .try_get_context()
                .as_ref()
                .map(|ctx: &Sdr| ctx.get_bits().capacity() * size_of::<u16>())
                .unwrap_or(0);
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

    /// Validates SDR and hippocampal configuration invariants.
    ///
    /// # Arguments
    ///
    /// - `&SdrConfig` - SDR geometry to validate.
    /// - `&HippocampusConfig` - Hippocampal parameters to validate.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` when valid or [`EngramError::InvalidConfig`].
    fn validate_configs(sdr: &SdrConfig, cfg: &HippocampusConfig) -> EngramResult<()> {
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
    /// - `EngramResult<()>` - `Ok(())` or link validation error.
    fn validate_links(episodes: &BTreeMap<u32, Episode>) -> EngramResult<()> {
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
        let min_sim: u16 = self.get_config().get_reconsolidate_similarity_bps();
        let min_ctx: u16 = self.get_config().get_reconsolidate_context_bps();
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps(pattern);
        let episodes: &BTreeMap<u32, Episode> = self.get_episodes();
        let pattern_len: usize = pattern.len();
        let pattern_denom: u64 = (pattern_len as u64).max(1);
        let mut best_sim: u16 = 0;
        let mut best_candidate: Option<(u16, u16, u32)> = None;
        for hit in overlaps {
            let shared: u64 = u64::from(hit.get_overlap());
            let upper_bound: u16 = ((shared * u64::from(BPS_SCALE)) / pattern_denom) as u16;
            if upper_bound <= best_sim && upper_bound < min_sim {
                break;
            }
            let ep: &Episode = &episodes[&hit.get_id()];
            let denom: u64 = (pattern_len.max(ep.get_pattern().len()) as u64).max(1);
            let sim: u16 = ((shared * u64::from(BPS_SCALE)) / denom) as u16;
            if sim > best_sim {
                best_sim = sim;
            }
            if sim < min_sim || *ep.get_payload() != payload {
                continue;
            }
            let ctx_sim: Option<u16> = match (context, ep.try_get_context().as_ref()) {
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
        (
            best_sim,
            best_candidate.map(|(_, _, id): (u16, u16, u32)| id),
        )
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
            let target_unlinked: bool = self
                .get_episodes()
                .get(&target_id)
                .map(|ep: &Episode| ep.try_get_prev_episode().is_none())
                .unwrap_or(false);
            let prev_unlinked: bool = self
                .get_episodes()
                .get(&prev_id)
                .map(|ep: &Episode| ep.try_get_next_episode().is_none())
                .unwrap_or(false);
            if target_unlinked && prev_unlinked {
                can_link_prev = Some(prev_id);
            }
        }
        self.get_mut_episodes()
            .entry(target_id)
            .and_modify(|ep: &mut Episode| {
                let next_ts: u64 = ep.get_timestamp().max(timestamp);
                let next_sal: u16 = ep.get_salience_bps().max(salience_bps);
                ep.set_timestamp(next_ts).set_salience_bps(next_sal);
                if can_link_prev.is_some() {
                    ep.set_prev_episode(can_link_prev);
                }
            });
        if let Some(prev_id) = can_link_prev {
            self.get_mut_episodes()
                .entry(prev_id)
                .and_modify(|prev_ep: &mut Episode| {
                    prev_ep.set_next_episode(Some(target_id));
                });
        }
    }

    /// Selects the lowest-retention episode identifier for eviction when full.
    ///
    /// # Returns
    ///
    /// - `u32` - Identifier of the episode to evict from the non-empty store.
    fn select_eviction_victim(&self) -> u32 {
        let now: u64 = self.get_max_timestamp();
        self.get_episodes()
            .values()
            .min_by_key(|ep: &&Episode| {
                let retention: i64 = Self::retention_score(ep, now);
                (retention, ep.get_timestamp(), ep.get_id())
            })
            .map_or(0, |ep: &Episode| ep.get_id())
    }

    /// Computes the signed retention score governing eviction order.
    ///
    /// # Arguments
    ///
    /// - `&Episode` - Episode to score.
    /// - `u64` - Reference maximum timestamp for age decay.
    ///
    /// # Returns
    ///
    /// - `i64` - Retention score (lower is evicted first).
    fn retention_score(ep: &Episode, now: u64) -> i64 {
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
        let age_penalty: i64 = now.saturating_sub(ep.get_timestamp()).min(AGE_PENALTY_CAP) as i64;
        salience + recall_bonus + reward_bonus - consolidated_penalty - age_penalty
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
                    old_ep.set_prev_episode(None);
                });
        }
        self.get_mut_episodes()
            .entry(prev_id)
            .and_modify(|prev_ep: &mut Episode| {
                prev_ep.set_next_episode(Some(new_id));
            });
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
        self.get_mut_index().remove(id, ep.get_pattern());
        if let Some(prev_id) = ep.try_get_prev_episode() {
            self.get_mut_episodes()
                .entry(prev_id)
                .and_modify(|prev_ep: &mut Episode| {
                    prev_ep.set_next_episode(None);
                });
        }
        if let Some(next_id) = ep.try_get_next_episode() {
            self.get_mut_episodes()
                .entry(next_id)
                .and_modify(|next_ep: &mut Episode| {
                    next_ep.set_prev_episode(None);
                });
        }
        true
    }
}
