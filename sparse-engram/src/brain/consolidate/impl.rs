use super::*;

/// Offline active systems consolidation cycle (NREM replay + homeostasis + REM induction).
impl SleepEngine {
    /// Executes one full NREM/REM sleep consolidation cycle on `brain`.
    ///
    /// # Arguments
    ///
    /// - `&mut EngramBrain` - Target brain instance to consolidate in place.
    /// - `SleepConfig` - Parameters governing NREM replay, pruning, and REM inference.
    ///
    /// # Returns
    ///
    /// - `Result<SleepReport, EngramError>` - Telemetry covering replay, pruning, and byte compression.
    pub(crate) fn run(
        brain: &mut EngramBrain,
        sleep: SleepConfig,
    ) -> Result<SleepReport, EngramError> {
        let bytes_before: u32 = EngramCodec::measure_brain(brain)?.get_total_bytes();
        let consol_ach: u16 = brain
            .get_config()
            .get_neuromod()
            .get_consolidation_ach_bps();
        let consol_ne: u16 = brain.get_config().get_neuromod().get_consolidation_ne_bps();
        let consol_mod: NeuromodulatorState = NeuromodulatorState::new(consol_ach, consol_ne, 0);
        let batch_size: usize = sleep.get_replay_batch_size() as usize;
        let cycles: u16 = sleep.get_nrem_cycles();
        let mut episodes_replayed: u32 = 0;
        let mut episodes_consolidated: u32 = 0;
        for _ in 0..cycles {
            let candidates: Vec<u32> = brain
                .get_hippocampus()
                .top_unconsolidated_replay_candidates(batch_size);
            for ep_id in candidates {
                let payload: EpisodePayload =
                    brain.get_hippocampus().get_episodes()[&ep_id].get_payload();
                match payload {
                    EpisodePayload::Labelled { label, class_id } => {
                        let label_id: u32 = label.unwrap_or(class_id);
                        if (label_id as usize) < brain.get_lexicon().len() {
                            let (neo, hippo): (&mut Neocortex, &Hippocampus) =
                                brain.get_mut_neocortex_and_hippocampus();
                            let _: (u32, bool) = neo.absorb_labelled(
                                hippo.get_episodes()[&ep_id].get_pattern(),
                                label_id,
                            );
                            let _: bool = brain.get_mut_hippocampus().mark_replayed(ep_id, true);
                            episodes_replayed = episodes_replayed.saturating_add(1);
                            episodes_consolidated = episodes_consolidated.saturating_add(1);
                        }
                    }
                    EpisodePayload::Triple {
                        subject,
                        relation,
                        object,
                    } => {
                        let fact: FactInput = FactInput::new(
                            subject,
                            relation,
                            object,
                            None,
                            None,
                            CONSOLIDATED_FACT_BPS,
                            FactStatus::Consolidated,
                        );
                        let _: bool = brain.get_mut_neocortex().record_fact(fact);
                        let _: bool = brain.get_mut_hippocampus().mark_replayed(ep_id, true);
                        episodes_replayed = episodes_replayed.saturating_add(1);
                        episodes_consolidated = episodes_consolidated.saturating_add(1);
                    }
                    EpisodePayload::Raw
                    | EpisodePayload::Symbol(_)
                    | EpisodePayload::Text(_)
                    | EpisodePayload::Scalar { .. } => {}
                }
            }
            let heads: Vec<u32> = brain.get_hippocampus().chain_heads(true);
            for head_id in heads {
                let chain: Vec<(u32, bool, bool)> = Self::collect_chain(brain, head_id);
                let verified: bool = {
                    let (cortex, hippo): (&mut Cortex, &Hippocampus) =
                        brain.get_mut_cortex_and_hippocampus();
                    let episodes: &BTreeMap<u32, Episode> = hippo.get_episodes();
                    cortex.reset_sequence();
                    for &(ep_id, _, _) in &chain {
                        let _: (u16, u16, usize) = cortex.step_summary(
                            episodes[&ep_id].get_pattern(),
                            None,
                            consol_mod,
                            true,
                        );
                    }
                    cortex.reset_sequence();
                    let mut ok: bool = true;
                    for (idx, &(ep_id, _, _)) in chain.iter().enumerate() {
                        let (surprise_bps, _, _): (u16, u16, usize) = cortex.step_summary(
                            episodes[&ep_id].get_pattern(),
                            None,
                            consol_mod,
                            false,
                        );
                        if idx > 0 && surprise_bps > CONSOLIDATION_SURPRISE_BPS {
                            ok = false;
                            break;
                        }
                    }
                    ok
                };
                for (ep_id, already_consolidated, is_text) in chain {
                    let should_consolidate: bool = verified && !is_text;
                    let _: bool = brain
                        .get_mut_hippocampus()
                        .mark_replayed(ep_id, should_consolidate);
                    episodes_replayed = episodes_replayed.saturating_add(1);
                    if should_consolidate && !already_consolidated {
                        episodes_consolidated = episodes_consolidated.saturating_add(1);
                    }
                }
            }
        }
        brain.get_mut_cortex().reset_sequence();
        brain.get_mut_cortex().clear_traces();
        brain.set_last_episode_id(None);
        brain.set_last_cue_sdr(None);
        brain.set_prev_prev_cue(None);
        let compute_mode: ComputeMode = brain.get_config().get_compute_mode();
        let policy: DispatchPolicy = DispatchPolicy::with_mode(compute_mode);
        let hierarchy: HierarchyReport = brain.get_mut_neocortex().merge_and_abstract_with_policy(
            &sleep,
            &policy,
            default_accelerator_for_mode(compute_mode),
        );
        let prune: CortexPruneReport = brain.get_mut_cortex().homeostatic_prune(
            sleep.get_downscale_threshold(),
            sleep.get_downscale_delta(),
            STRONG_SYNAPSE_THRESHOLD,
            sleep.get_prune_threshold(),
        );
        let episodes_pruned: u32 = if sleep.get_prune_consolidated_episodes() {
            let pruned: Vec<(u32, Option<u32>)> = brain
                .get_mut_hippocampus()
                .prune_consolidated_with_ids(true);
            let count: u32 = pruned.len() as u32;
            for (ep_id, text_opt) in pruned {
                if let Some(text_id) = text_opt {
                    brain.unindex_text_episode(ep_id, text_id);
                }
            }
            count
        } else {
            0
        };
        let inference: InferenceReport = if sleep.get_rem_enabled() {
            let params: RuleInductionParams = RuleInductionParams::new(
                sleep.get_rule_min_support(),
                sleep.get_rule_min_precision_bps(),
                sleep.get_max_new_hypotheses(),
                sleep.get_min_hypothesis_bps(),
            );
            let (neo, sdrs): (&mut Neocortex, &[Sdr]) = brain.get_mut_neocortex_and_lexicon_sdrs();
            neo.induce_rules_and_hypotheses(params, |id: u32| sdrs.get(id as usize).cloned())
        } else {
            InferenceReport::default()
        };
        let bytes_after: u32 = EngramCodec::measure_brain(brain)?.get_total_bytes();
        let mut report: SleepReport = SleepReport::default();
        report
            .set_nrem_cycles_run(cycles)
            .set_episodes_replayed(episodes_replayed)
            .set_episodes_consolidated(episodes_consolidated)
            .set_episodes_pruned(episodes_pruned)
            .set_synapses_pruned(prune.get_synapses_pruned())
            .set_segments_pruned(prune.get_segments_pruned())
            .set_assemblies_merged(hierarchy.get_assemblies_merged())
            .set_abstractions_created(hierarchy.get_abstractions_created())
            .set_rules_induced(inference.get_rules_induced())
            .set_hypotheses_created(inference.get_hypotheses_created())
            .set_hypotheses_pruned(inference.get_hypotheses_pruned())
            .set_bytes_before(bytes_before)
            .set_bytes_after(bytes_after);
        Ok(report)
    }

    /// Follows CA1 `next_episode` links from `head_id` up to `MAX_REPLAY_CHAIN_LEN` without cycling.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Source brain containing the hippocampus.
    /// - `u32` - Head episode identifier of the temporal chain.
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, bool, bool)>` - Ordered `(id, already_consolidated, is_text)` tuples.
    fn collect_chain(brain: &EngramBrain, head_id: u32) -> Vec<(u32, bool, bool)> {
        let episodes: &BTreeMap<u32, Episode> = brain.get_hippocampus().get_episodes();
        let mut chain: Vec<(u32, bool, bool)> = Vec::new();
        let mut current: Option<u32> = Some(head_id);
        while let Some(ep_id) = current {
            if chain.len() >= MAX_REPLAY_CHAIN_LEN {
                break;
            }
            let ep: &Episode = &episodes[&ep_id];
            let is_text: bool = matches!(ep.get_payload(), EpisodePayload::Text(_));
            chain.push((ep_id, ep.get_consolidated(), is_text));
            current = ep.try_get_next_episode();
        }
        chain
    }
}
