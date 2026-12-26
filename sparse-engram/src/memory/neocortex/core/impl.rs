use super::*;

/// Defaults [`Neocortex`] to validated default SDR and neocortical configurations.
impl Default for Neocortex {
    /// Creates an empty neocortex initialized with default validated configurations.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty neocortex ready to absorb concepts and store semantic facts.
    #[inline(always)]
    fn default() -> Self {
        Self::new_unchecked(SdrConfig::default(), NeocortexConfig::default())
    }
}

/// Compares two [`Neocortex`] instances by canonical state, ignoring stale lazy-heap entries.
impl PartialEq for Neocortex {
    /// Returns `true` when canonical configuration, concepts, facts, bundles, rules, and roles match.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other neocortex instance to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether both stores contain identical canonical state.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        (
            self.get_sdr_config(),
            self.get_config(),
            self.get_next_concept_id(),
            self.get_concepts(),
            self.get_facts(),
            self.get_bundles(),
            self.get_rules(),
            self.get_inheritance_relations(),
            self.get_transitive_relations(),
        ) == (
            other.get_sdr_config(),
            other.get_config(),
            other.get_next_concept_id(),
            other.get_concepts(),
            other.get_facts(),
            other.get_bundles(),
            other.get_rules(),
            other.get_inheritance_relations(),
            other.get_transitive_relations(),
        )
    }
}

/// Marks [`Neocortex`] canonical equality as reflexive, symmetric, and transitive.
impl Eq for Neocortex {}

/// Construction, concept learning, hierarchy consolidation, relational queries, and REM rule induction for [`Neocortex`].
impl Neocortex {
    /// Creates an empty neocortex after validating the SDR and neocortical configurations.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Fixed SDR geometry (`width > 0`, divisible by `block_size`, `width / block_size == target_active`).
    /// - `NeocortexConfig` - Vigilance, support-capacity (`>= 1`), concept-capacity (`>= 1`), halving (`>= 2`), and hop (`>= 1`) settings.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Empty neocortex or [`EngramError::InvalidConfig`].
    pub fn with_config(
        sdr_config: SdrConfig,
        config: NeocortexConfig,
    ) -> Result<Self, EngramError> {
        Self::validate_configs(&sdr_config, &config)?;
        Ok(Self::new_unchecked(sdr_config, config))
    }

    /// Creates an empty neocortex from already-validated configurations without re-checking invariants.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Validated fixed SDR geometry.
    /// - `NeocortexConfig` - Validated vigilance, support-capacity, concept-capacity, halving, and hop settings.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty neocortex instance.
    #[inline]
    pub(crate) fn new_unchecked(sdr_config: SdrConfig, config: NeocortexConfig) -> Self {
        Self {
            index: InvertedBitIndex::with_width(sdr_config.get_width()),
            sdr_config,
            config,
            next_concept_id: 0,
            concepts: BTreeMap::new(),
            evict_heap: BinaryHeap::new(),
            label_l0_index: BTreeMap::new(),
            facts: BTreeMap::new(),
            facts_by_obj: BTreeSet::new(),
            facts_by_rel: BTreeSet::new(),
            facts_by_sub_obj: BTreeSet::new(),
            bundled_facts: BTreeSet::new(),
            bundles: BTreeMap::new(),
            rules: BTreeMap::new(),
            inheritance_relations: BTreeSet::new(),
            transitive_relations: BTreeSet::new(),
        }
    }

    /// Restores a neocortex from a canonical snapshot, validating invariants and rebuilding derived indices.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Fixed SDR geometry enforced on concept support bits.
    /// - `NeocortexConfig` - Neocortical configuration invariants.
    /// - `NeocortexState` - Serialized snapshot; in-memory sparse bundles remain empty until [`Neocortex::rebuild_bundles`] is called.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Restored neocortex or a validation error.
    pub fn from_state(
        sdr_config: SdrConfig,
        config: NeocortexConfig,
        mut state: NeocortexState,
    ) -> Result<Self, EngramError> {
        Self::validate_configs(&sdr_config, &config)?;
        let raw_concepts: Vec<ConceptAssembly> = take(state.get_mut_concepts());
        if raw_concepts.len() > config.get_max_concepts() as usize {
            return Err(EngramError::CorruptData(ERR_TOO_MANY_CONCEPTS.to_string()));
        }
        let max_support: usize = usize::from(config.get_max_support_bits());
        let width: u16 = sdr_config.get_width();
        let target: u16 = sdr_config.get_target_active();
        let next_concept_id: u32 = state.get_next_concept_id();
        let mut concepts: BTreeMap<u32, ConceptAssembly> = BTreeMap::new();
        for mut rebuilt in raw_concepts {
            let id: u32 = rebuilt.get_id();
            if id >= next_concept_id {
                return Err(EngramError::CorruptData(
                    ERR_NEXT_CONCEPT_ID_TOO_SMALL.to_string(),
                ));
            }
            if rebuilt.get_level() > MAX_CONCEPT_LEVEL {
                return Err(EngramError::CorruptData(ERR_INVALID_LEVEL.to_string()));
            }
            if rebuilt.get_strength_bps() > BPS_SCALE {
                return Err(EngramError::CorruptData(
                    ERR_NEO_BPS_OUT_OF_RANGE.to_string(),
                ));
            }
            if concepts.contains_key(&id) {
                return Err(EngramError::CorruptData(ERR_DUPLICATE_CONCEPT.to_string()));
            }
            if rebuilt.get_bit_support().len() > max_support {
                return Err(EngramError::CorruptData(
                    ERR_TOO_MANY_SUPPORT_BITS.to_string(),
                ));
            }
            Self::validate_support(rebuilt.get_bit_support(), width)?;
            let (prototype, proto_sum, total_sum): SupportMeta =
                Self::build_prototype_meta(width, target, rebuilt.get_bit_support());
            let _: &mut ConceptAssembly = rebuilt
                .set_prototype(prototype)
                .set_proto_weight_sum(proto_sum)
                .set_total_weight_sum(total_sum)
                .set_child_ids(Vec::new());
            let _: Option<ConceptAssembly> = concepts.insert(id, rebuilt);
        }
        Self::rebuild_hierarchy_children(&mut concepts)?;
        let mut index: InvertedBitIndex = InvertedBitIndex::with_width(width);
        let mut evict_heap: BinaryHeap<EvictConceptEntry> =
            BinaryHeap::with_capacity(concepts.len());
        let mut label_l0_index: LabelConceptMap = BTreeMap::new();
        for (&id, concept) in &concepts {
            index.insert(id, concept.get_prototype());
            evict_heap.push(Reverse(Self::concept_evict_key(concept)));
            if concept.get_level() == 0
                && let Some(label) = concept.try_get_label_id()
            {
                let _: bool = label_l0_index.entry(label).or_default().insert(id);
            }
        }
        let mut facts: BTreeMap<FactTriple, SemanticFact> = BTreeMap::new();
        let mut facts_by_obj: BTreeSet<FactTriple> = BTreeSet::new();
        let mut facts_by_rel: BTreeSet<FactTriple> = BTreeSet::new();
        let mut facts_by_sub_obj: BTreeSet<FactTriple> = BTreeSet::new();
        for fact in take(state.get_mut_facts()) {
            if fact.get_confidence_bps() > BPS_SCALE {
                return Err(EngramError::CorruptData(
                    ERR_NEO_BPS_OUT_OF_RANGE.to_string(),
                ));
            }
            let key: FactTriple = (fact.get_subject(), fact.get_relation(), fact.get_object());
            if facts.insert(key, fact).is_some() {
                return Err(EngramError::CorruptData(ERR_DUPLICATE_FACT.to_string()));
            }
            let _: bool = facts_by_obj.insert((key.2, key.1, key.0));
            let _: bool = facts_by_rel.insert((key.1, key.0, key.2));
            let _: bool = facts_by_sub_obj.insert((key.0, key.2, key.1));
        }
        let mut rules: BTreeMap<RuleKey, LearnedRule> = BTreeMap::new();
        for rule in take(state.get_mut_rules()) {
            if rule.get_confidence_bps() > BPS_SCALE {
                return Err(EngramError::CorruptData(
                    ERR_NEO_BPS_OUT_OF_RANGE.to_string(),
                ));
            }
            let key: RuleKey = (
                rule.get_first_rel(),
                rule.get_second_rel(),
                rule.get_inferred_rel(),
            );
            if rules.insert(key, rule).is_some() {
                return Err(EngramError::CorruptData(ERR_DUPLICATE_RULE.to_string()));
            }
        }
        Ok(Self {
            sdr_config,
            config,
            next_concept_id,
            concepts,
            index,
            evict_heap,
            label_l0_index,
            facts,
            facts_by_obj,
            facts_by_rel,
            facts_by_sub_obj,
            bundled_facts: BTreeSet::new(),
            bundles: BTreeMap::new(),
            rules,
            inheritance_relations: BTreeSet::new(),
            transitive_relations: BTreeSet::new(),
        })
    }

    /// Exports a canonical snapshot with concepts sorted by ID, facts by triple, and rules by key.
    ///
    /// # Returns
    ///
    /// - `NeocortexState` - Deterministic serializable neocortical state.
    #[must_use]
    pub fn to_state(&self) -> NeocortexState {
        let concepts: Vec<ConceptAssembly> = self.get_concepts().values().cloned().collect();
        let facts: Vec<SemanticFact> = self.get_facts().values().copied().collect();
        let rules: Vec<LearnedRule> = self.get_rules().values().copied().collect();
        NeocortexState::new(self.get_next_concept_id(), concepts, facts, rules)
    }

    /// Replaces the sets of relation identifiers used for inheritance and transitive inference.
    ///
    /// # Arguments
    ///
    /// - `Vec<u32>` - Relation identifiers representing taxonomy inheritance edges (for example `is_a`).
    /// - `Vec<u32>` - Relation identifiers representing transitive edges (for example `located_in`).
    pub fn set_relation_roles(&mut self, inheritance: Vec<u32>, transitive: Vec<u32>) {
        *self.get_mut_inheritance_relations() = inheritance.into_iter().collect();
        *self.get_mut_transitive_relations() = transitive.into_iter().collect();
    }

    /// Clears and rebuilds all in-memory per-relation sparse block-code bundles from non-hypothesis facts.
    ///
    /// # Arguments
    ///
    /// - `F` - Deterministic resolver mapping a symbol identifier to its optional SDR.
    pub fn rebuild_bundles<F>(&mut self, resolve_sdr: F)
    where
        F: Fn(u32) -> Option<Sdr>,
    {
        let width: u16 = self.get_sdr_config().get_width();
        let block_size: u16 = self.get_sdr_config().get_block_size();
        let (facts, bundled, bundles): FactStoreParts<'_> = self.get_mut_fact_store_parts();
        bundles.clear();
        bundled.clear();
        for (&key, fact) in facts {
            if fact.get_status() == FactStatus::Hypothesis {
                continue;
            }
            if let (Some(s_sdr), Some(o_sdr)) = (resolve_sdr(key.0), resolve_sdr(key.2)) {
                Self::insert_bundle_pair(width, block_size, bundled, bundles, key, &s_sdr, &o_sdr);
            }
        }
    }

    /// Clears and rebuilds all in-memory sparse bundles directly from a borrowed SDR slice without cloning.
    ///
    /// # Arguments
    ///
    /// - `&[Sdr]` - Cached lexicon SDR slice indexed by symbol identifier.
    pub(crate) fn rebuild_bundles_from_slice(&mut self, lexicon_sdrs: &[Sdr]) {
        let width: u16 = self.get_sdr_config().get_width();
        let block_size: u16 = self.get_sdr_config().get_block_size();
        let (facts, bundled, bundles): FactStoreParts<'_> = self.get_mut_fact_store_parts();
        bundles.clear();
        bundled.clear();
        for (&key, fact) in facts {
            if fact.get_status() == FactStatus::Hypothesis {
                continue;
            }
            Self::insert_bundle_pair(
                width,
                block_size,
                bundled,
                bundles,
                key,
                &lexicon_sdrs[key.0 as usize],
                &lexicon_sdrs[key.2 as usize],
            );
        }
    }

    /// Absorbs a labelled SDR into the best matching same-label L0 assembly above vigilance, or mints a new one.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Training sparse pattern.
    /// - `u32` - Supervised class label identifier.
    ///
    /// # Returns
    ///
    /// - `(u32, bool)` - Updated or created concept ID and whether a new assembly was minted.
    pub fn absorb_labelled(&mut self, pattern: &Sdr, label_id: u32) -> (u32, bool) {
        let width: u16 = self.get_sdr_config().get_width();
        if pattern.get_width() != width || pattern.is_empty() {
            return (0, false);
        }
        let vigilance: u16 = self.get_config().get_supervised_vigilance_bps();
        if let Some(target_id) = self.find_best_l0(pattern, Some(label_id), vigilance) {
            self.absorb_into_concept(target_id, pattern, Some(label_id));
            return (target_id, false);
        }
        self.mint_l0_concept(pattern, Some(label_id))
    }

    /// Absorbs an unlabelled SDR into the best matching L0 assembly above unsupervised vigilance, or mints a new one.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Sparse input pattern.
    /// - `Option<u32>` - Optional label hint attached when minting or filling an unlabelled assembly.
    ///
    /// # Returns
    ///
    /// - `(u32, bool)` - Updated or created concept ID and whether a new assembly was minted.
    pub fn absorb_unsupervised(&mut self, pattern: &Sdr, label_hint: Option<u32>) -> (u32, bool) {
        let width: u16 = self.get_sdr_config().get_width();
        if pattern.get_width() != width || pattern.is_empty() {
            return (0, false);
        }
        let vigilance: u16 = self.get_config().get_unsupervised_vigilance_bps();
        if let Some(target_id) = self.find_best_l0(pattern, None, vigilance) {
            self.absorb_into_concept(target_id, pattern, label_hint);
            return (target_id, false);
        }
        self.mint_l0_concept(pattern, label_hint)
    }

    /// Classifies `query` against labelled L0 assemblies above `CLASSIFY_MIN_CONCEPT_BPS`, deduplicating by label.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `usize` - Maximum number of distinct class matches to return.
    ///
    /// # Returns
    ///
    /// - `Vec<ConceptMatch>` - Best match per class sorted by descending score, ascending label, then concept ID.
    #[must_use]
    pub fn classify(&self, query: &Sdr, top_k: usize) -> Vec<ConceptMatch> {
        let width: u16 = self.get_sdr_config().get_width();
        if top_k == 0 || query.is_empty() || query.get_width() != width {
            return Vec::new();
        }
        let query_len: u64 = query.len() as u64;
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps(query);
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let mut best_by_label: HashMap<u32, ConceptMatch> = HashMap::new();
        let mut score_buf: Vec<u16> = Vec::new();
        let mut kth_best: u16 = 0;
        for hit in overlaps {
            let overlap: u32 = hit.get_overlap();
            if best_by_label.len() >= top_k
                && kth_best > Self::score_upper_bound(overlap, query_len)
            {
                break;
            }
            let assembly: &ConceptAssembly = &concepts[&hit.get_id()];
            if assembly.get_level() == 0
                && let Some(label_id) = assembly.try_get_label_id()
            {
                let score_bps: u16 = Self::score_concept(assembly, query, overlap);
                if score_bps < CLASSIFY_MIN_CONCEPT_BPS {
                    continue;
                }
                let cand: ConceptMatch =
                    ConceptMatch::new(assembly.get_id(), Some(label_id), 0, score_bps);
                let mut improved: bool = false;
                let _: &mut ConceptMatch = best_by_label
                    .entry(label_id)
                    .and_modify(|prev: &mut ConceptMatch| {
                        if (Reverse(score_bps), assembly.get_id())
                            < (Reverse(prev.get_score_bps()), prev.get_concept_id())
                        {
                            *prev = cand;
                            improved = true;
                        }
                    })
                    .or_insert_with(|| {
                        improved = true;
                        cand
                    });
                if improved && best_by_label.len() >= top_k && score_bps > kth_best {
                    kth_best = Self::kth_label_score(&best_by_label, top_k, &mut score_buf);
                }
            }
        }
        let mut matches: Vec<ConceptMatch> = best_by_label.into_values().collect();
        matches.sort_unstable_by_key(|m: &ConceptMatch| {
            (
                Reverse(m.get_score_bps()),
                m.try_get_label_id().unwrap_or(u32::MAX),
                m.get_concept_id(),
            )
        });
        matches.truncate(top_k);
        matches
    }

    /// Matches `query` against concept assemblies at all hierarchy levels (`0..=2`).
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `usize` - Maximum number of matches to return.
    /// - `u16` - Minimum combined score in basis points.
    ///
    /// # Returns
    ///
    /// - `Vec<ConceptMatch>` - Matches sorted by descending score, ascending level, then ascending ID.
    #[must_use]
    pub fn match_concepts(
        &self,
        query: &Sdr,
        top_k: usize,
        min_score_bps: u16,
    ) -> Vec<ConceptMatch> {
        let width: u16 = self.get_sdr_config().get_width();
        if top_k == 0 || query.is_empty() || query.get_width() != width {
            return Vec::new();
        }
        let query_len: u64 = query.len() as u64;
        let min_overlap: u32 = if u64::from(min_score_bps) > SUPPORT_WEIGHT_BPS {
            ((u64::from(min_score_bps) - SUPPORT_WEIGHT_BPS) * query_len).div_ceil(PROTO_WEIGHT_BPS)
                as u32
        } else {
            1
        };
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps_min(query, min_overlap);
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let mut matches: Vec<ConceptMatch> = Vec::new();
        let mut top_scores: BinaryHeap<Reverse<u16>> = BinaryHeap::with_capacity(top_k);
        let mut kth_best: u16 = 0;
        for hit in overlaps {
            let overlap: u32 = hit.get_overlap();
            if matches.len() >= top_k && kth_best > Self::score_upper_bound(overlap, query_len) {
                break;
            }
            let assembly: &ConceptAssembly = &concepts[&hit.get_id()];
            let score_bps: u16 = Self::score_concept(assembly, query, overlap);
            if score_bps >= min_score_bps {
                matches.push(ConceptMatch::new(
                    assembly.get_id(),
                    assembly.try_get_label_id(),
                    assembly.get_level(),
                    score_bps,
                ));
                if top_scores.len() < top_k {
                    top_scores.push(Reverse(score_bps));
                    if top_scores.len() == top_k {
                        kth_best = top_scores
                            .peek()
                            .copied()
                            .map_or(0, |Reverse(score): Reverse<u16>| score);
                    }
                } else if score_bps > kth_best {
                    let _: Option<Reverse<u16>> = top_scores.pop();
                    top_scores.push(Reverse(score_bps));
                    kth_best = top_scores
                        .peek()
                        .copied()
                        .map_or(0, |Reverse(score): Reverse<u16>| score);
                }
            }
        }
        matches.sort_unstable_by_key(|m: &ConceptMatch| {
            (
                Reverse(m.get_score_bps()),
                m.get_level(),
                m.get_concept_id(),
            )
        });
        matches.truncate(top_k);
        matches
    }

    /// Inserts a new semantic fact or upgrades an existing triple; excludes hypotheses from sparse bundles.
    ///
    /// # Arguments
    ///
    /// - `FactInput` - Triple identifiers, optional subject/object SDRs, confidence, and status.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the triple was newly inserted; `false` when an existing triple was updated.
    pub fn record_fact(&mut self, input: FactInput) -> bool {
        let subject: u32 = input.get_subject();
        let relation: u32 = input.get_relation();
        let object: u32 = input.get_object();
        let key: FactTriple = (subject, relation, object);
        let confidence_bps: u16 = input.get_confidence_bps().min(BPS_SCALE);
        let status: FactStatus = input.get_status();
        let (inserted, effective_status): (bool, FactStatus) =
            if let Some(existing) = self.get_mut_facts().get_mut(&key) {
                if status.priority_rank() > existing.get_status().priority_rank() {
                    let _: &mut SemanticFact = existing.set_status(status);
                }
                let next_support: u32 = existing.get_support().saturating_add(1);
                let next_conf: u16 = existing.get_confidence_bps().max(confidence_bps);
                let _: &mut SemanticFact = existing
                    .set_support(next_support)
                    .set_confidence_bps(next_conf);
                (false, existing.get_status())
            } else {
                let fact: SemanticFact =
                    SemanticFact::new(subject, relation, object, confidence_bps, 1, status);
                let _: Option<SemanticFact> = self.get_mut_facts().insert(key, fact);
                (true, status)
            };
        if inserted {
            self.insert_fact_indexes(key);
        }
        if effective_status != FactStatus::Hypothesis
            && let (Some(s_sdr), Some(o_sdr)) = (input.get_subject_sdr(), input.get_object_sdr())
            && !self.get_bundled_facts().contains(&key)
        {
            self.add_fact_to_bundle(key, s_sdr, o_sdr);
        }
        inserted
    }

    /// Removes a semantic fact, updates sparse bundles and indices, and prunes newly unsupported hypotheses.
    ///
    /// # Arguments
    ///
    /// - `u32` - Subject symbol identifier.
    /// - `u32` - Relation symbol identifier.
    /// - `u32` - Object symbol identifier.
    /// - `Option<&Sdr>` - Optional subject SDR used to subtract the bundled pair.
    /// - `Option<&Sdr>` - Optional object SDR used to subtract the bundled pair.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the fact existed and was removed.
    pub fn remove_fact(
        &mut self,
        subject: u32,
        relation: u32,
        object: u32,
        subject_sdr: Option<&Sdr>,
        object_sdr: Option<&Sdr>,
    ) -> bool {
        let key: FactTriple = (subject, relation, object);
        let Some(removed) = self.get_mut_facts().remove(&key) else {
            return false;
        };
        self.remove_fact_indexes(key);
        if self.get_mut_bundled_facts().remove(&key)
            && let (Some(s_sdr), Some(o_sdr)) = (subject_sdr, object_sdr)
        {
            let width: u16 = self.get_sdr_config().get_width();
            let block_size: u16 = self.get_sdr_config().get_block_size();
            if s_sdr.get_width() == width
                && o_sdr.get_width() == width
                && !s_sdr.is_empty()
                && !o_sdr.is_empty()
            {
                let mut remove_bundle: bool = false;
                self.get_mut_bundles()
                    .entry(relation)
                    .and_modify(|bundle: &mut SparseBundle| {
                        let _: bool = bundle.remove_bound_pair(s_sdr, o_sdr, block_size);
                        remove_bundle = bundle.entry_count() == 0;
                    });
                if remove_bundle {
                    let _: Option<SparseBundle> = self.get_mut_bundles().remove(&relation);
                }
            }
        }
        if removed.get_status() != FactStatus::Hypothesis && !self.get_rules().is_empty() {
            self.prune_unsupported_hypotheses_for_premise(key);
        }
        true
    }

    /// Queries direct, inherited, transitive, and rule-inferred semantic facts for any wildcard pattern.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Optional subject filter.
    /// - `Option<u32>` - Optional relation filter.
    /// - `Option<u32>` - Optional object filter.
    /// - `u8` - Maximum hop depth (`0` returns empty; `1` returns direct facts only; `>= 2` enables inference).
    ///
    /// # Returns
    ///
    /// - `Vec<RelationMatch>` - Deduplicated matches sorted by descending confidence, hops, status rank, then triple.
    #[must_use]
    pub fn query_facts(
        &self,
        subject: Option<u32>,
        relation: Option<u32>,
        object: Option<u32>,
        max_hops: u8,
    ) -> Vec<RelationMatch> {
        if max_hops == 0 {
            return Vec::new();
        }
        let mut results: MatchTable = MatchTable::new();
        self.collect_direct_facts(subject, relation, object, &mut results);
        let has_inference: bool = !self.get_inheritance_relations().is_empty()
            || !self.get_transitive_relations().is_empty()
            || !self.get_rules().is_empty();
        if max_hops >= 2 && has_inference {
            let filter: QueryFilter = (subject, relation, object, max_hops);
            self.expand_inheritance(filter, &mut results);
            self.expand_transitive(filter, &mut results);
            self.expand_learned_rules(filter, &mut results);
        }
        let mut ordered: Vec<RelationMatch> = results.into_values().collect();
        ordered.sort_unstable_by_key(|m: &RelationMatch| {
            (
                Reverse(m.get_confidence_bps()),
                m.get_hops(),
                Reverse(m.get_status().priority_rank()),
                m.get_subject(),
                m.get_relation(),
                m.get_object(),
            )
        });
        ordered
    }

    /// Scores `(subject, relation, object)` against the relation's in-memory sparse bundle (`S ⊗ π_1(O)`).
    ///
    /// # Arguments
    ///
    /// - `u32` - Relation identifier whose bundle is queried.
    /// - `&Sdr` - Subject SDR.
    /// - `&Sdr` - Object SDR (permuted by `+1` block before binding).
    ///
    /// # Returns
    ///
    /// - `u16` - Chance-normalized bundle support score in basis points (`0..=10_000`).
    #[must_use]
    pub fn score_bundle_object(&self, relation: u32, subject_sdr: &Sdr, object_sdr: &Sdr) -> u16 {
        let width: u16 = self.get_sdr_config().get_width();
        let block_size: u16 = self.get_sdr_config().get_block_size();
        if subject_sdr.get_width() != width || object_sdr.get_width() != width {
            return 0;
        }
        let Some(bundle) = self.get_bundles().get(&relation) else {
            return 0;
        };
        let bound: Sdr = subject_sdr.bind(&object_sdr.permute_blocks(1, block_size), block_size);
        bundle.score_bound_bps(&bound, block_size)
    }

    /// Solves relational analogies `a : b :: c : ?` across both forward and reverse connecting relations.
    ///
    /// # Arguments
    ///
    /// - `u32` - First source symbol identifier `a`.
    /// - `u32` - First target symbol identifier `b`.
    /// - `u32` - Second source symbol identifier `c`.
    /// - `usize` - Maximum number of candidate answers to return.
    ///
    /// # Returns
    ///
    /// - `Vec<RelationMatch>` - Ranked candidates whose `object` is the predicted answer `d`.
    #[must_use]
    pub fn analogy_relations(&self, a: u32, b: u32, c: u32, top_k: usize) -> Vec<RelationMatch> {
        if top_k == 0 {
            return Vec::new();
        }
        let hops: u8 = self.get_config().get_max_query_hops().min(2);
        let mut results: MatchTable = MatchTable::new();
        let forward_ab: Vec<RelationMatch> = self.query_facts(Some(a), None, Some(b), hops);
        for ab in &forward_ab {
            let rel: u32 = ab.get_relation();
            let cd_matches: Vec<RelationMatch> = self.query_facts(Some(c), Some(rel), None, hops);
            for cd in cd_matches {
                if cd.get_object() == c {
                    continue;
                }
                let conf: u16 = ((u32::from(ab.get_confidence_bps())
                    * u32::from(cd.get_confidence_bps()))
                    / u32::from(BPS_SCALE)) as u16;
                let status: FactStatus = ab.get_status().combine_path(cd.get_status());
                Self::insert_match(
                    &mut results,
                    RelationMatch::new(
                        c,
                        rel,
                        cd.get_object(),
                        conf,
                        status,
                        cd.get_hops(),
                        cd.get_path().clone(),
                    ),
                );
            }
        }
        let reverse_ba: Vec<RelationMatch> = self.query_facts(Some(b), None, Some(a), hops);
        for ba in &reverse_ba {
            let rel: u32 = ba.get_relation();
            let dc_matches: Vec<RelationMatch> = self.query_facts(None, Some(rel), Some(c), hops);
            for dc in dc_matches {
                if dc.get_subject() == c {
                    continue;
                }
                let conf: u16 = ((u32::from(ba.get_confidence_bps())
                    * u32::from(dc.get_confidence_bps()))
                    / u32::from(BPS_SCALE)) as u16;
                let status: FactStatus = ba.get_status().combine_path(dc.get_status());
                Self::insert_match(
                    &mut results,
                    RelationMatch::new(
                        c,
                        rel,
                        dc.get_subject(),
                        conf,
                        status,
                        dc.get_hops(),
                        dc.get_path().clone(),
                    ),
                );
            }
        }
        let mut ordered: Vec<RelationMatch> = results.into_values().collect();
        ordered.sort_unstable_by_key(|m: &RelationMatch| {
            (
                Reverse(m.get_confidence_bps()),
                m.get_hops(),
                Reverse(m.get_status().priority_rank()),
                m.get_object(),
                m.get_relation(),
            )
        });
        ordered.truncate(top_k);
        ordered
    }

    /// Merges redundant same-label L0 assemblies and clusters overlapping concepts into L1 and L2 abstractions.
    ///
    /// # Arguments
    ///
    /// - `&SleepConfig` - Sleep parameters supplying `merge_similarity_bps`, `l1_vigilance_bps`, and `l2_vigilance_bps`.
    ///
    /// # Returns
    ///
    /// - `HierarchyReport` - Counts of merged L0 assemblies and newly created abstractions.
    pub fn merge_and_abstract(&mut self, sleep: &SleepConfig) -> HierarchyReport {
        let policy: DispatchPolicy = DispatchPolicy::new();
        self.merge_and_abstract_with_policy(
            sleep,
            &policy,
            default_accelerator_for_mode(policy.get_compute_mode()),
        )
    }

    /// Merges redundant same-label L0 concepts using `policy` pairwise dispatch and builds L1/L2 abstractions.
    ///
    /// # Arguments
    ///
    /// - `&SleepConfig` - Sleep parameters supplying `merge_similarity_bps`, `l1_vigilance_bps`, and `l2_vigilance_bps`.
    /// - `&DispatchPolicy` - Threshold policy governing pairwise CPU 1T, CPU MT, and GPU neighbor discovery.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend for large pairwise batches.
    ///
    /// # Returns
    ///
    /// - `HierarchyReport` - Counts of merged L0 assemblies and newly created abstractions.
    pub fn merge_and_abstract_with_policy(
        &mut self,
        sleep: &SleepConfig,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> HierarchyReport {
        let merged: u32 =
            self.merge_same_label_l0(sleep.get_merge_similarity_bps(), policy, accelerator);
        let l1_created: u32 = self.abstract_level(0, sleep.get_l1_vigilance_bps());
        let l2_created: u32 = self.abstract_level(1, sleep.get_l2_vigilance_bps());
        HierarchyReport::new(merged, l1_created.saturating_add(l2_created))
    }

    /// Recomputes two-hop Horn rules from surviving non-hypothesis facts, emits novel hypotheses, and prunes stale ones.
    ///
    /// # Arguments
    ///
    /// - `RuleInductionParams` - Support, precision, emission cap, and minimum hypothesis confidence thresholds.
    /// - `F` - Deterministic SDR resolver retained for API compatibility (hypotheses are excluded from bundles).
    ///
    /// # Returns
    ///
    /// - `InferenceReport` - Counts of newly induced rules, created hypotheses, and pruned hypotheses.
    pub fn induce_rules_and_hypotheses<F>(
        &mut self,
        params: RuleInductionParams,
        _resolve_sdr: F,
    ) -> InferenceReport
    where
        F: Fn(u32) -> Option<Sdr>,
    {
        let (new_rules, derived): (BTreeMap<RuleKey, LearnedRule>, BTreeMap<FactTriple, u16>) =
            self.compute_rules_and_derivations(params);
        let rules_induced: u32 = new_rules
            .keys()
            .filter(|key: &&RuleKey| !self.get_rules().contains_key(*key))
            .count() as u32;
        *self.get_mut_rules() = new_rules;
        let mut novel: Vec<(FactTriple, u16)> = Vec::new();
        for (&triple, &conf) in &derived {
            if let Some(existing) = self.get_mut_facts().get_mut(&triple) {
                if existing.get_status() == FactStatus::Hypothesis {
                    let _: &mut SemanticFact = existing.set_confidence_bps(conf);
                }
            } else {
                novel.push((triple, conf));
            }
        }
        novel.sort_unstable_by_key(|&((x, r3, z), conf): &(FactTriple, u16)| {
            (Reverse(conf), x, r3, z)
        });
        novel.truncate(params.get_max_new() as usize);
        let mut hypotheses_created: u32 = 0;
        for ((x, r3, z), conf) in novel {
            let _: bool = self.record_fact(FactInput::new(
                x,
                r3,
                z,
                None,
                None,
                conf,
                FactStatus::Hypothesis,
            ));
            hypotheses_created = hypotheses_created.saturating_add(1);
        }
        let to_prune: Vec<FactTriple> = self
            .get_facts()
            .iter()
            .filter(|&(key, fact): &(&FactTriple, &SemanticFact)| {
                fact.get_status() == FactStatus::Hypothesis && !derived.contains_key(key)
            })
            .map(|(&key, _): (&FactTriple, &SemanticFact)| key)
            .collect();
        let hypotheses_pruned: u32 = to_prune.len() as u32;
        for key in to_prune {
            let _: Option<SemanticFact> = self.get_mut_facts().remove(&key);
            self.remove_fact_indexes(key);
        }
        InferenceReport::new(rules_induced, hypotheses_created, hypotheses_pruned)
    }

    /// Returns up to `limit` strongest concept assemblies in deterministic descending rank order.
    ///
    /// # Arguments
    ///
    /// - `usize` - Maximum number of concept references to return.
    ///
    /// # Returns
    ///
    /// - `Vec<&ConceptAssembly>` - Ranked concept assembly references.
    #[must_use]
    pub fn top_concepts(&self, limit: usize) -> Vec<&ConceptAssembly> {
        if limit == 0 {
            return Vec::new();
        }
        let mut ranked: Vec<&ConceptAssembly> = self.get_concepts().values().collect();
        ranked.sort_unstable_by_key(|c: &&ConceptAssembly| {
            (
                Reverse(c.get_strength_bps()),
                Reverse(c.get_activation_count()),
                Reverse(c.get_member_count()),
                c.get_level(),
                c.get_id(),
            )
        });
        ranked.truncate(limit);
        ranked
    }

    /// Returns a reference to the concept assembly with the given identifier, if present.
    ///
    /// # Arguments
    ///
    /// - `u32` - Concept identifier.
    ///
    /// # Returns
    ///
    /// - `Option<&ConceptAssembly>` - Borrowed assembly or `None`.
    #[inline(always)]
    #[must_use]
    pub fn get_concept(&self, id: u32) -> Option<&ConceptAssembly> {
        self.get_concepts().get(&id)
    }

    /// Returns a reference to the canonical semantic fact matching `(subject, relation, object)`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Subject identifier.
    /// - `u32` - Relation identifier.
    /// - `u32` - Object identifier.
    ///
    /// # Returns
    ///
    /// - `Option<&SemanticFact>` - Borrowed fact or `None`.
    #[inline(always)]
    #[must_use]
    pub fn get_fact(&self, subject: u32, relation: u32, object: u32) -> Option<&SemanticFact> {
        self.get_facts().get(&(subject, relation, object))
    }

    /// Returns a reference to the active in-memory sparse bundle for `relation`, if present.
    ///
    /// # Arguments
    ///
    /// - `u32` - Relation identifier.
    ///
    /// # Returns
    ///
    /// - `Option<&SparseBundle>` - Borrowed bundle or `None`.
    #[inline(always)]
    #[must_use]
    pub fn get_bundle(&self, relation: u32) -> Option<&SparseBundle> {
        self.get_bundles().get(&relation)
    }

    /// Returns sorted relation identifiers that currently hold a non-empty sparse bundle.
    ///
    /// # Returns
    ///
    /// - `Vec<u32>` - Ascending relation identifiers.
    #[inline(always)]
    #[must_use]
    pub fn bundle_relations(&self) -> Vec<u32> {
        self.get_bundles().keys().copied().collect()
    }

    /// Computes concept, fact, rule, bundle counts, and approximate resident memory usage.
    ///
    /// # Returns
    ///
    /// - `NeocortexStats` - Current semantic store summary.
    #[must_use]
    pub fn stats(&self) -> NeocortexStats {
        let mut l0: u32 = 0;
        let mut l1: u32 = 0;
        let mut l2: u32 = 0;
        let mut bytes: usize = size_of::<Self>()
            + self.get_index().estimated_ram_bytes()
            + self.get_evict_heap().capacity() * size_of::<EvictConceptEntry>();
        for concept in self.get_concepts().values() {
            match concept.get_level() {
                0 => l0 = l0.saturating_add(1),
                1 => l1 = l1.saturating_add(1),
                _ => l2 = l2.saturating_add(1),
            }
            bytes += size_of::<u32>()
                + size_of::<ConceptAssembly>()
                + NEO_BTREE_OVERHEAD
                + concept.get_prototype().get_bits().capacity() * size_of::<u16>()
                + concept.get_bit_support().capacity() * size_of::<BitWeight>()
                + concept.get_child_ids().capacity() * size_of::<u32>();
        }
        for ids in self.get_label_l0_index().values() {
            bytes += size_of::<u32>()
                + size_of::<BTreeSet<u32>>()
                + NEO_BTREE_OVERHEAD
                + ids.len() * (size_of::<u32>() + NEO_BTREE_OVERHEAD);
        }
        let mut hypothesis_count: u32 = 0;
        for fact in self.get_facts().values() {
            if fact.get_status() == FactStatus::Hypothesis {
                hypothesis_count = hypothesis_count.saturating_add(1);
            }
        }
        let fact_len: usize = self.get_facts().len();
        bytes +=
            fact_len * (size_of::<FactTriple>() + size_of::<SemanticFact>() + NEO_BTREE_OVERHEAD);
        bytes += fact_len * 3 * (size_of::<FactTriple>() + NEO_BTREE_OVERHEAD);
        bytes += self.get_bundled_facts().len() * (size_of::<FactTriple>() + NEO_BTREE_OVERHEAD);
        for bundle in self.get_bundles().values() {
            bytes += size_of::<u32>() + bundle.estimated_ram_bytes() + NEO_BTREE_OVERHEAD;
        }
        bytes += self.get_rules().len()
            * (size_of::<RuleKey>() + size_of::<LearnedRule>() + NEO_BTREE_OVERHEAD);
        bytes += (self.get_inheritance_relations().len() + self.get_transitive_relations().len())
            * (size_of::<u32>() + NEO_BTREE_OVERHEAD);
        let mut stats: NeocortexStats = NeocortexStats::default();
        let _: &mut NeocortexStats = stats
            .set_concept_count(self.get_concepts().len() as u32)
            .set_l0_count(l0)
            .set_l1_count(l1)
            .set_l2_count(l2)
            .set_fact_count(fact_len as u32)
            .set_hypothesis_count(hypothesis_count)
            .set_rule_count(self.get_rules().len() as u32)
            .set_bundle_count(self.get_bundles().len() as u32)
            .set_estimated_ram_bytes(bytes);
        stats
    }
}
