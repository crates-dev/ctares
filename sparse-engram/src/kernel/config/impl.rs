use super::*;

/// Default geometry for [`SdrConfig`] (`2048 / 32 / 64`).
impl Default for SdrConfig {
    /// Returns the default SDR configuration.
    #[inline(always)]
    fn default() -> Self {
        Self::new(DEFAULT_SDR_WIDTH, DEFAULT_SDR_ACTIVE, DEFAULT_BLOCK_SIZE)
    }
}

/// Named geometry presets for [`SdrConfig`].
impl SdrConfig {
    /// Returns the compact SDR geometry preset (`1024 / 32 / 32`).
    ///
    /// # Returns
    ///
    /// - `Self` - Compact [`SdrConfig`] instance.
    #[must_use]
    pub fn compact() -> Self {
        Self::new(COMPACT_SDR_WIDTH, COMPACT_SDR_ACTIVE, COMPACT_BLOCK_SIZE)
    }
}

/// Default settings for [`EncoderConfig`].
impl Default for EncoderConfig {
    /// Returns the default encoder configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            seed: DEFAULT_SEED,
            use_bigrams: true,
            use_char_ngrams: true,
            char_ngram_len: DEFAULT_CHAR_NGRAM,
            multiscale_scalar: true,
            default_scalar_resolution_milli: DEFAULT_SCALAR_RES,
        }
    }
}

/// Default settings for [`CortexConfig`].
impl Default for CortexConfig {
    /// Returns the default cortical configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            cells_per_column: DEFAULT_CELLS_PER_COL,
            initial_permanence: DEFAULT_INITIAL_PERM,
            connected_threshold: DEFAULT_CONNECTED_PERM,
            permanence_increment: DEFAULT_PERM_INCREMENT,
            permanence_decrement: DEFAULT_PERM_DECREMENT,
            predicted_decrement: DEFAULT_PRED_DECREMENT,
            prune_threshold: DEFAULT_PRUNE_PERM,
            max_synapses_per_segment: DEFAULT_MAX_SYNAPSES,
            activation_threshold: DEFAULT_ACTIVATION_THR,
            min_threshold: DEFAULT_MIN_THRESHOLD,
            max_segments_per_cell: DEFAULT_CELL_SEGMENTS,
            max_segments: DEFAULT_MAX_SEGMENTS,
            apical_bonus_cap: DEFAULT_APICAL_CAP,
        }
    }
}

/// Default settings for [`HippocampusConfig`].
impl Default for HippocampusConfig {
    /// Returns the default hippocampal configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            max_episodes: DEFAULT_MAX_EPISODES,
            reconsolidate_similarity_bps: DEFAULT_RECON_SIM_BPS,
            reconsolidate_context_bps: DEFAULT_RECON_CTX_BPS,
            cue_weight_bps: DEFAULT_CUE_WEIGHT,
            context_weight_bps: DEFAULT_CONTEXT_WEIGHT,
            min_recall_bps: DEFAULT_MIN_RECALL_BPS,
        }
    }
}

/// Default settings for [`NeocortexConfig`].
impl Default for NeocortexConfig {
    /// Returns the default neocortical configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            supervised_vigilance_bps: DEFAULT_SUP_VIGILANCE,
            unsupervised_vigilance_bps: DEFAULT_UNSUP_VIGILANCE,
            max_support_bits: DEFAULT_MAX_SUPPORT,
            max_concepts: DEFAULT_MAX_CONCEPTS,
            weight_halve_threshold: DEFAULT_WEIGHT_HALVE,
            max_query_hops: DEFAULT_MAX_HOPS,
        }
    }
}

/// Default settings for [`NeuromodConfig`].
impl Default for NeuromodConfig {
    /// Returns the default neuromodulator configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            initial_ach_bps: DEFAULT_ACH_BPS,
            initial_ne_bps: DEFAULT_NE_BPS,
            reward_ema_alpha_bps: DEFAULT_REWARD_EMA_BPS,
            max_traces: DEFAULT_MAX_TRACES,
            trace_decay_bps: DEFAULT_TRACE_DECAY_BPS,
            min_trace_strength_bps: DEFAULT_MIN_TRACE_BPS,
            consolidation_ach_bps: DEFAULT_CONSOL_ACH_BPS,
            consolidation_ne_bps: DEFAULT_CONSOL_NE_BPS,
        }
    }
}

/// Default settings for [`SleepConfig`].
impl Default for SleepConfig {
    /// Returns the default sleep consolidation configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            nrem_cycles: DEFAULT_NREM_CYCLES,
            replay_batch_size: DEFAULT_REPLAY_BATCH,
            merge_similarity_bps: DEFAULT_MERGE_SIM_BPS,
            l1_vigilance_bps: DEFAULT_L1_VIGILANCE,
            l2_vigilance_bps: DEFAULT_L2_VIGILANCE,
            downscale_threshold: DEFAULT_DOWNSCALE_THR,
            downscale_delta: DEFAULT_DOWNSCALE_DELTA,
            prune_threshold: DEFAULT_PRUNE_PERM,
            prune_consolidated_episodes: true,
            rem_enabled: true,
            rule_min_support: DEFAULT_RULE_SUPPORT,
            rule_min_precision_bps: DEFAULT_RULE_PREC_BPS,
            max_new_hypotheses: DEFAULT_MAX_HYPOTHESES,
            min_hypothesis_bps: DEFAULT_MIN_HYP_BPS,
        }
    }
}

/// Default preset for [`BrainConfig`].
impl Default for BrainConfig {
    /// Returns the balanced default brain configuration (`2048 / 32 / 64`, `8` cells/column).
    #[inline(always)]
    fn default() -> Self {
        Self {
            seed: DEFAULT_SEED,
            sdr: SdrConfig::default(),
            encoder: EncoderConfig::default(),
            cortex: CortexConfig::default(),
            hippocampus: HippocampusConfig::default(),
            neocortex: NeocortexConfig::default(),
            neuromod: NeuromodConfig::default(),
            anomaly_threshold_bps: ANOMALY_THRESHOLD_BPS,
            compute_mode: ComputeMode::Auto,
        }
    }
}

/// Named presets and invariant validation for [`BrainConfig`].
impl BrainConfig {
    /// Creates a new configuration initialized with the balanced default preset.
    ///
    /// # Returns
    ///
    /// - `Self` - Default [`BrainConfig`] instance.
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a default [`BrainConfig`] configured with the requested [`ComputeMode`].
    ///
    /// # Arguments
    ///
    /// - `ComputeMode` - Execution mode governing CPU/GPU backend dispatch.
    ///
    /// # Returns
    ///
    /// - `Self` - Default [`BrainConfig`] using `mode`.
    #[inline(always)]
    #[must_use]
    pub fn with_compute_mode(mode: ComputeMode) -> Self {
        let mut config: Self = Self::default();
        let _: &mut Self = config.set_compute_mode(mode);
        config
    }

    /// Returns the compact preset (`1024 / 32 / 32`, `4` cells per column).
    #[inline(always)]
    #[must_use]
    pub fn compact() -> Self {
        let mut config: Self = Self::default();
        config.set_sdr(SdrConfig::new(
            COMPACT_SDR_WIDTH,
            COMPACT_SDR_ACTIVE,
            COMPACT_BLOCK_SIZE,
        ));
        config
            .get_mut_cortex()
            .set_cells_per_column(COMPACT_CELLS_PER_COL);
        config
    }

    /// Returns the rich preset (`4096 / 64 / 64`, `8` cells per column, `128` max support bits).
    #[inline(always)]
    #[must_use]
    pub fn rich() -> Self {
        let mut config: Self = Self::default();
        config.set_sdr(SdrConfig::new(
            RICH_SDR_WIDTH,
            RICH_SDR_ACTIVE,
            RICH_BLOCK_SIZE,
        ));
        config
            .get_mut_cortex()
            .set_cells_per_column(RICH_CELLS_PER_COL);
        config
            .get_mut_neocortex()
            .set_max_support_bits(RICH_MAX_SUPPORT);
        config
    }

    /// Validates all structural, overflow, and fixed-point range invariants.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` when valid, or `Err(EngramError::InvalidConfig(_))`.
    pub fn validate(&self) -> Result<(), EngramError> {
        let sdr: &SdrConfig = self.get_sdr();
        let cortex: &CortexConfig = self.get_cortex();
        let encoder: &EncoderConfig = self.get_encoder();
        let hippocampus: &HippocampusConfig = self.get_hippocampus();
        let neocortex: &NeocortexConfig = self.get_neocortex();
        let neuromod: &NeuromodConfig = self.get_neuromod();
        Self::require(
            sdr.get_width() >= MIN_SDR_WIDTH && sdr.get_width() <= MAX_SDR_WIDTH,
            ERR_SDR_WIDTH,
        )?;
        Self::require(sdr.get_block_size() >= MIN_BLOCK_SIZE, ERR_BLOCK_SIZE)?;
        Self::require(sdr.get_target_active() >= MIN_SDR_ACTIVE, ERR_TARGET_MIN)?;
        Self::require(
            sdr.get_width().is_multiple_of(sdr.get_block_size()),
            ERR_BLOCK_MULT,
        )?;
        Self::require(
            sdr.get_width() / sdr.get_block_size() == sdr.get_target_active(),
            ERR_TARGET_EQ,
        )?;
        Self::require(cortex.get_cells_per_column() >= 1, ERR_CELLS_ZERO)?;
        let total_cells: u32 =
            u32::from(sdr.get_width()) * u32::from(cortex.get_cells_per_column());
        Self::require(total_cells <= u32::from(MAX_CELLS), ERR_CELL_LIMIT)?;
        Self::require(cortex.get_max_synapses_per_segment() >= 1, ERR_MAX_SYN)?;
        Self::require(
            u32::from(cortex.get_max_synapses_per_segment()) <= total_cells,
            ERR_MAX_SYN_CELLS,
        )?;
        Self::require(
            cortex.get_min_threshold() <= cortex.get_activation_threshold(),
            ERR_MIN_ACT,
        )?;
        Self::require(
            cortex.get_activation_threshold() <= cortex.get_max_synapses_per_segment(),
            ERR_ACT_MAX,
        )?;
        Self::require(
            cortex.get_prune_threshold() <= cortex.get_connected_threshold(),
            ERR_PRUNE_THR,
        )?;
        Self::require(cortex.get_max_segments_per_cell() >= 1, ERR_CELL_SEGS)?;
        Self::require(cortex.get_max_segments() >= 1, ERR_MAX_SEGS)?;
        Self::require(
            cortex.get_max_segments() <= MAX_CORTEX_SEGMENTS,
            ERR_MAX_SEGS_CAP,
        )?;
        Self::require(encoder.get_char_ngram_len() >= 1, ERR_CHAR_NGRAM)?;
        Self::require(
            encoder.get_default_scalar_resolution_milli() > 0,
            ERR_SCALAR_RES,
        )?;
        Self::require(hippocampus.get_max_episodes() >= 1, ERR_MAX_EPISODES)?;
        Self::require_bps(hippocampus.get_reconsolidate_similarity_bps())?;
        Self::require_bps(hippocampus.get_reconsolidate_context_bps())?;
        Self::require_bps(hippocampus.get_cue_weight_bps())?;
        Self::require_bps(hippocampus.get_context_weight_bps())?;
        Self::require_bps(hippocampus.get_min_recall_bps())?;
        let recall_sum: u32 = u32::from(hippocampus.get_cue_weight_bps())
            + u32::from(hippocampus.get_context_weight_bps());
        Self::require(recall_sum == u32::from(BPS_SCALE), ERR_RECALL_SUM)?;
        Self::require(neocortex.get_max_concepts() >= 1, ERR_MAX_CONCEPTS)?;
        Self::require(neocortex.get_max_support_bits() >= 1, ERR_MAX_SUPPORT)?;
        Self::require_bps(neocortex.get_supervised_vigilance_bps())?;
        Self::require_bps(neocortex.get_unsupervised_vigilance_bps())?;
        Self::require(neocortex.get_weight_halve_threshold() >= 2, ERR_HALVE_THR)?;
        Self::require(neocortex.get_max_query_hops() >= 1, ERR_MAX_HOPS)?;
        Self::require_bps(neuromod.get_initial_ach_bps())?;
        Self::require_bps(neuromod.get_initial_ne_bps())?;
        Self::require_bps(neuromod.get_reward_ema_alpha_bps())?;
        Self::require_bps(neuromod.get_trace_decay_bps())?;
        Self::require_bps(neuromod.get_min_trace_strength_bps())?;
        Self::require_bps(neuromod.get_consolidation_ach_bps())?;
        Self::require_bps(neuromod.get_consolidation_ne_bps())?;
        Self::require_bps(self.get_anomaly_threshold_bps())
    }

    /// Returns an `InvalidConfig` error when `condition` is false.
    ///
    /// # Arguments
    ///
    /// - `bool` - Invariant predicate to assert.
    /// - `&str` - Static diagnostic message emitted on failure.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` if `condition` holds.
    #[inline(always)]
    fn require(condition: bool, message: &str) -> Result<(), EngramError> {
        if condition {
            Ok(())
        } else {
            Err(EngramError::InvalidConfig(message.to_string()))
        }
    }

    /// Checks that a basis-point value does not exceed `BPS_SCALE`.
    ///
    /// # Arguments
    ///
    /// - `u16` - Basis-point value to validate.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` when `value <= BPS_SCALE`.
    #[inline(always)]
    fn require_bps(value: u16) -> Result<(), EngramError> {
        Self::require(value <= BPS_SCALE, ERR_BPS_RANGE)
    }
}
