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

    /// Returns disjoint borrows of `concepts` and `evict_heap`.
    ///
    /// # Returns
    ///
    /// - `ConceptEvictParts<'_>` - Immutable concept table and mutable eviction heap.
    #[inline(always)]
    fn get_mut_concept_evict_parts(&mut self) -> ConceptEvictParts<'_> {
        (&self.concepts, &mut self.evict_heap)
    }

    /// Returns disjoint mutable borrows of the three secondary fact indices.
    ///
    /// # Returns
    ///
    /// - `FactIndexParts<'_>` - Mutable `(facts_by_obj, facts_by_rel, facts_by_sub_obj)`.
    #[inline(always)]
    fn get_mut_fact_index_parts(&mut self) -> FactIndexParts<'_> {
        (
            &mut self.facts_by_obj,
            &mut self.facts_by_rel,
            &mut self.facts_by_sub_obj,
        )
    }

    /// Returns disjoint borrows of canonical `facts` alongside mutable bundle state.
    ///
    /// # Returns
    ///
    /// - `FactStoreParts<'_>` - Immutable `facts` paired with mutable `bundled_facts` and `bundles`.
    #[inline(always)]
    fn get_mut_fact_store_parts(&mut self) -> FactStoreParts<'_> {
        (&self.facts, &mut self.bundled_facts, &mut self.bundles)
    }

    /// Inserts `key` into all three secondary persisted fact indices.
    ///
    /// # Arguments
    ///
    /// - `FactTriple` - Canonical `(subject, relation, object)` triple.
    #[inline(always)]
    fn insert_fact_indexes(&mut self, key: FactTriple) {
        let (by_obj, by_rel, by_sub_obj): FactIndexParts<'_> = self.get_mut_fact_index_parts();
        let _: bool = by_obj.insert((key.2, key.1, key.0));
        let _: bool = by_rel.insert((key.1, key.0, key.2));
        let _: bool = by_sub_obj.insert((key.0, key.2, key.1));
    }

    /// Removes `key` from all three secondary persisted fact indices.
    ///
    /// # Arguments
    ///
    /// - `FactTriple` - Canonical `(subject, relation, object)` triple.
    #[inline(always)]
    fn remove_fact_indexes(&mut self, key: FactTriple) {
        let (by_obj, by_rel, by_sub_obj): FactIndexParts<'_> = self.get_mut_fact_index_parts();
        let _: bool = by_obj.remove(&(key.2, key.1, key.0));
        let _: bool = by_rel.remove(&(key.1, key.0, key.2));
        let _: bool = by_sub_obj.remove(&(key.0, key.2, key.1));
    }

    /// Registers a labelled level-0 concept identifier in `label_l0_index`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Supervised label identifier.
    /// - `u32` - Level-0 concept identifier.
    #[inline(always)]
    fn insert_label_l0(&mut self, label: u32, id: u32) {
        let _: bool = self
            .get_mut_label_l0_index()
            .entry(label)
            .or_default()
            .insert(id);
    }

    /// Removes a labelled level-0 concept identifier from `label_l0_index`, dropping empty buckets.
    ///
    /// # Arguments
    ///
    /// - `u32` - Supervised label identifier.
    /// - `u32` - Level-0 concept identifier.
    fn remove_label_l0(&mut self, label: u32, id: u32) {
        let mut empty: bool = false;
        self.get_mut_label_l0_index()
            .entry(label)
            .and_modify(|ids: &mut BTreeSet<u32>| {
                let _: bool = ids.remove(&id);
                empty = ids.is_empty();
            });
        if empty {
            let _: Option<BTreeSet<u32>> = self.get_mut_label_l0_index().remove(&label);
        }
    }

    /// Computes the eviction ordering key for a concept assembly.
    ///
    /// # Arguments
    ///
    /// - `&ConceptAssembly` - Concept assembly to rank.
    ///
    /// # Returns
    ///
    /// - `ConceptEvictKey` - Lower keys are evicted first (leaves before parents, weakest first).
    #[inline(always)]
    fn concept_evict_key(concept: &ConceptAssembly) -> ConceptEvictKey {
        (
            !concept.get_child_ids().is_empty(),
            concept.get_strength_bps(),
            concept.get_activation_count(),
            concept.get_member_count(),
            concept.get_id(),
        )
    }

    /// Pushes an updated eviction entry for live concept `id` and compacts the heap when oversized.
    ///
    /// # Arguments
    ///
    /// - `u32` - Existing concept identifier in `self.concepts`.
    fn push_evict_concept(&mut self, id: u32) {
        let key: ConceptEvictKey = Self::concept_evict_key(&self.get_concepts()[&id]);
        self.get_mut_evict_heap().push(Reverse(key));
        self.maybe_compact_evict_heap();
    }

    /// Rebuilds `evict_heap` when stale entries exceed `4 * live.max(64)`.
    fn maybe_compact_evict_heap(&mut self) {
        let limit: usize = self
            .get_concepts()
            .len()
            .max(CONCEPT_HEAP_MIN)
            .saturating_mul(CONCEPT_HEAP_FACTOR);
        if self.get_evict_heap().len() > limit {
            let (concepts, heap): ConceptEvictParts<'_> = self.get_mut_concept_evict_parts();
            heap.clear();
            for concept in concepts.values() {
                heap.push(Reverse(Self::concept_evict_key(concept)));
            }
        }
    }

    /// Computes the exact sound upper bound on [`Self::score_concept`] given `proto_overlap` and `query_len`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active-bit overlap between `assembly.prototype` and `query`.
    /// - `u64` - Non-zero active-bit count of `query`.
    ///
    /// # Returns
    ///
    /// - `u16` - Upper bound score in basis points.
    #[inline(always)]
    fn score_upper_bound(proto_overlap: u32, query_len: u64) -> u16 {
        (SUPPORT_WEIGHT_BPS + (PROTO_WEIGHT_BPS * u64::from(proto_overlap)) / query_len)
            .min(u64::from(BPS_SCALE)) as u16
    }

    /// Returns the `k`-th highest score among entries in `map` (`map.len() >= k >= 1`) reusing `scores`.
    ///
    /// # Arguments
    ///
    /// - `&HashMap<u32, ConceptMatch>` - Per-label best matches.
    /// - `usize` - One-based rank `k`.
    /// - `&mut Vec<u16>` - Reusable scratch buffer avoiding per-improvement allocations.
    ///
    /// # Returns
    ///
    /// - `u16` - Score at rank `k`.
    fn kth_label_score(map: &HashMap<u32, ConceptMatch>, k: usize, scores: &mut Vec<u16>) -> u16 {
        scores.clear();
        scores.extend(map.values().map(|m: &ConceptMatch| m.get_score_bps()));
        let (_, nth, _): (&mut [u16], &mut u16, &mut [u16]) =
            scores.select_nth_unstable_by_key(k - 1, |score: &u16| Reverse(*score));
        *nth
    }

    /// Validates SDR and neocortical configuration invariants.
    ///
    /// # Arguments
    ///
    /// - `&SdrConfig` - SDR geometry to validate.
    /// - `&NeocortexConfig` - Neocortical settings to validate.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` or [`EngramError::InvalidConfig`].
    fn validate_configs(sdr: &SdrConfig, cfg: &NeocortexConfig) -> Result<(), EngramError> {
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
            return Err(EngramError::InvalidConfig(ERR_NEO_INVALID_SDR.to_string()));
        }
        if cfg.get_supervised_vigilance_bps() > BPS_SCALE
            || cfg.get_unsupervised_vigilance_bps() > BPS_SCALE
        {
            return Err(EngramError::InvalidConfig(
                ERR_NEO_BPS_OUT_OF_RANGE.to_string(),
            ));
        }
        if cfg.get_weight_halve_threshold() < MIN_HALVE_THRESHOLD {
            return Err(EngramError::InvalidConfig(ERR_HALVE_TOO_SMALL.to_string()));
        }
        if cfg.get_max_query_hops() == 0 {
            return Err(EngramError::InvalidConfig(ERR_MAX_HOPS_ZERO.to_string()));
        }
        if cfg.get_max_concepts() == 0 {
            return Err(EngramError::InvalidConfig(
                ERR_MAX_CONCEPTS_ZERO.to_string(),
            ));
        }
        if cfg.get_max_support_bits() == 0 {
            return Err(EngramError::InvalidConfig(ERR_MAX_SUPPORT_ZERO.to_string()));
        }
        Ok(())
    }

    /// Validates that `bit_support` entries are in bounds, strictly ascending by bit, and non-zero weighted.
    ///
    /// # Arguments
    ///
    /// - `&[BitWeight]` - Candidate support list.
    /// - `u16` - Exclusive SDR width upper bound.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` or validation error.
    fn validate_support(support: &[BitWeight], width: u16) -> Result<(), EngramError> {
        let mut previous: Option<u16> = None;
        for entry in support {
            let bit: u16 = entry.get_bit();
            if bit >= width {
                return Err(EngramError::BitOutOfRange { bit, width });
            }
            if let Some(prev) = previous
                && bit <= prev
            {
                return Err(EngramError::UnsortedOrDuplicateBits);
            }
            if entry.get_weight() == 0 {
                return Err(EngramError::CorruptData(
                    ERR_ZERO_SUPPORT_WEIGHT.to_string(),
                ));
            }
            previous = Some(bit);
        }
        Ok(())
    }

    /// Validates `parent_id` references and rebuilds sorted `child_ids` on all concept assemblies.
    ///
    /// # Arguments
    ///
    /// - `&mut BTreeMap<u32, ConceptAssembly>` - Concept map whose child lists are populated.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` or validation error.
    fn rebuild_hierarchy_children(
        concepts: &mut BTreeMap<u32, ConceptAssembly>,
    ) -> Result<(), EngramError> {
        let mut links: Vec<(u32, u8, u32)> = Vec::new();
        for (&id, concept) in concepts.iter() {
            if let Some(parent_id) = concept.try_get_parent_id() {
                links.push((id, concept.get_level(), parent_id));
            }
        }
        for (id, level, parent_id) in links {
            if parent_id == id {
                return Err(EngramError::CorruptData(ERR_SELF_PARENT.to_string()));
            }
            let parent: &mut ConceptAssembly = concepts
                .get_mut(&parent_id)
                .ok_or(EngramError::UnknownConcept(parent_id))?;
            if parent.get_level() <= level {
                return Err(EngramError::CorruptData(
                    ERR_INVALID_PARENT_LEVEL.to_string(),
                ));
            }
            parent.get_mut_child_ids().push(id);
        }
        for concept in concepts.values_mut() {
            concept.get_mut_child_ids().sort_unstable();
        }
        Ok(())
    }

    /// Builds the top-`target_active` prototype SDR alongside its top-`W` and total support weight sums.
    ///
    /// # Arguments
    ///
    /// - `u16` - Fixed SDR width `N`.
    /// - `u16` - Maximum active bit count `W`.
    /// - `&[BitWeight]` - Strictly sorted weighted bit support entries.
    ///
    /// # Returns
    ///
    /// - `SupportMeta` - Canonical `(prototype, proto_weight_sum, total_weight_sum)`.
    fn build_prototype_meta(width: u16, target_active: u16, support: &[BitWeight]) -> SupportMeta {
        let total_sum: u32 = support
            .iter()
            .map(|bw: &BitWeight| u32::from(bw.get_weight()))
            .sum();
        let target: usize = usize::from(target_active);
        if support.len() <= target {
            let bits: Vec<u16> = support.iter().map(|bw: &BitWeight| bw.get_bit()).collect();
            let proto: Sdr = Sdr::from_bits(width, bits).unwrap_or_else(|_| Sdr::empty(width));
            return (proto, total_sum, total_sum);
        }
        let mut ranked: Vec<BitWeight> = support.to_vec();
        let _: (&mut [BitWeight], &mut BitWeight, &mut [BitWeight]) = ranked
            .select_nth_unstable_by_key(target, |bw: &BitWeight| {
                (Reverse(bw.get_weight()), bw.get_bit())
            });
        ranked.truncate(target);
        let proto_sum: u32 = ranked
            .iter()
            .map(|bw: &BitWeight| u32::from(bw.get_weight()))
            .sum();
        let mut bits: Vec<u16> = ranked
            .into_iter()
            .map(|bw: BitWeight| bw.get_bit())
            .collect();
        bits.sort_unstable();
        let proto: Sdr = Sdr::from_bits(width, bits).unwrap_or_else(|_| Sdr::empty(width));
        (proto, proto_sum, total_sum)
    }

    /// Merges sorted `existing` support weights with sorted `pattern_bits` (`+1` each) without a `BTreeMap`.
    ///
    /// # Arguments
    ///
    /// - `&[BitWeight]` - Existing strictly ascending weighted support list.
    /// - `&[u16]` - Strictly ascending active bit indices to increment.
    /// - `u8` - Threshold triggering `w / 2` halving across all weights.
    /// - `u16` - Maximum number of retained support entries.
    ///
    /// # Returns
    ///
    /// - `Vec<BitWeight>` - Normalized strictly ascending support list.
    fn merge_support_pattern(
        existing: &[BitWeight],
        pattern_bits: &[u16],
        halve_threshold: u8,
        max_support_bits: u16,
    ) -> Vec<BitWeight> {
        let threshold: u16 = u16::from(halve_threshold);
        let mut merged: Vec<(u16, u16)> = Vec::with_capacity(existing.len() + pattern_bits.len());
        let mut should_halve: bool = false;
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < existing.len() && j < pattern_bits.len() {
            let eb: u16 = existing[i].get_bit();
            let pb: u16 = pattern_bits[j];
            let (bit, weight): (u16, u16) = if eb < pb {
                let w: u16 = u16::from(existing[i].get_weight());
                i += 1;
                (eb, w)
            } else if pb < eb {
                j += 1;
                (pb, 1)
            } else {
                let w: u16 = u16::from(existing[i].get_weight()).saturating_add(1);
                i += 1;
                j += 1;
                (eb, w)
            };
            should_halve |= weight >= threshold;
            merged.push((bit, weight));
        }
        for bw in &existing[i..] {
            let w: u16 = u16::from(bw.get_weight());
            should_halve |= w >= threshold;
            merged.push((bw.get_bit(), w));
        }
        for &bit in &pattern_bits[j..] {
            merged.push((bit, 1));
        }
        Self::finalize_support(merged, should_halve, max_support_bits)
    }

    /// Merges two strictly ascending weighted support slices without allocating a `BTreeMap`.
    ///
    /// # Arguments
    ///
    /// - `&[BitWeight]` - First strictly ascending support list.
    /// - `&[BitWeight]` - Second strictly ascending support list.
    /// - `u8` - Threshold triggering `w / 2` halving across all weights.
    /// - `u16` - Maximum number of retained support entries.
    ///
    /// # Returns
    ///
    /// - `Vec<BitWeight>` - Normalized strictly ascending support list.
    fn merge_support_pair(
        left: &[BitWeight],
        right: &[BitWeight],
        halve_threshold: u8,
        max_support_bits: u16,
    ) -> Vec<BitWeight> {
        let threshold: u16 = u16::from(halve_threshold);
        let mut merged: Vec<(u16, u16)> = Vec::with_capacity(left.len() + right.len());
        let mut should_halve: bool = false;
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < left.len() && j < right.len() {
            let lb: u16 = left[i].get_bit();
            let rb: u16 = right[j].get_bit();
            let (bit, weight): (u16, u16) = if lb < rb {
                let w: u16 = u16::from(left[i].get_weight());
                i += 1;
                (lb, w)
            } else if rb < lb {
                let w: u16 = u16::from(right[j].get_weight());
                j += 1;
                (rb, w)
            } else {
                let w: u16 = u16::from(left[i].get_weight())
                    .saturating_add(u16::from(right[j].get_weight()));
                i += 1;
                j += 1;
                (lb, w)
            };
            should_halve |= weight >= threshold;
            merged.push((bit, weight));
        }
        for bw in &left[i..] {
            let w: u16 = u16::from(bw.get_weight());
            should_halve |= w >= threshold;
            merged.push((bw.get_bit(), w));
        }
        for bw in &right[j..] {
            let w: u16 = u16::from(bw.get_weight());
            should_halve |= w >= threshold;
            merged.push((bw.get_bit(), w));
        }
        Self::finalize_support(merged, should_halve, max_support_bits)
    }

    /// Halves weights when triggered, drops zeros, trims to `max_support_bits`, and preserves bit order.
    ///
    /// # Arguments
    ///
    /// - `Vec<(u16, u16)>` - Strictly ascending `(bit, raw_weight)` entries.
    /// - `bool` - Whether any entry reached `halve_threshold`.
    /// - `u16` - Maximum number of retained support entries.
    ///
    /// # Returns
    ///
    /// - `Vec<BitWeight>` - Normalized strictly ascending support list.
    fn finalize_support(
        merged: Vec<(u16, u16)>,
        should_halve: bool,
        max_support_bits: u16,
    ) -> Vec<BitWeight> {
        let mut entries: Vec<BitWeight> = merged
            .into_iter()
            .filter_map(|(bit, raw): (u16, u16)| {
                let clamped: u16 = raw.min(u16::from(u8::MAX));
                let adjusted: u16 = if should_halve { clamped / 2 } else { clamped };
                if adjusted == 0 {
                    None
                } else {
                    Some(BitWeight::new(bit, adjusted as u8))
                }
            })
            .collect();
        let cap: usize = usize::from(max_support_bits);
        if entries.len() > cap {
            let _: (&mut [BitWeight], &mut BitWeight, &mut [BitWeight]) = entries
                .select_nth_unstable_by_key(cap, |bw: &BitWeight| {
                    (Reverse(bw.get_weight()), bw.get_bit())
                });
            entries.truncate(cap);
            entries.sort_unstable_by_key(|bw: &BitWeight| bw.get_bit());
        }
        entries
    }

    /// Computes consolidation strength in basis points from absorbed member count.
    ///
    /// # Arguments
    ///
    /// - `u32` - Absorbed member count.
    ///
    /// # Returns
    ///
    /// - `u16` - Strength in basis points (`5_000..=10_000`).
    #[inline(always)]
    fn compute_strength(member_count: u32) -> u16 {
        let bonus: u16 = (member_count.min(MAX_STRENGTH_MEMBERS) as u16) * STRENGTH_STEP_BPS;
        BPS_HALF.saturating_add(bonus).min(BPS_SCALE)
    }

    /// Computes the combined `70%` support-dot and `30%` prototype similarity score in basis points.
    ///
    /// # Arguments
    ///
    /// - `&ConceptAssembly` - Candidate assembly with cached prototype and total weight sums.
    /// - `&Sdr` - Non-empty query sparse representation.
    /// - `u32` - Precomputed shared active-bit overlap between `assembly.prototype` and `query`.
    ///
    /// # Returns
    ///
    /// - `u16` - Score in basis points (`0..=10_000`).
    fn score_concept(assembly: &ConceptAssembly, query: &Sdr, proto_overlap: u32) -> u16 {
        let query_bits: &[u16] = query.get_bits().as_slice();
        let query_len: usize = query_bits.len();
        let support: &[BitWeight] = assembly.get_bit_support().as_slice();
        let mut dot: u64 = 0;
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < query_len && j < support.len() {
            let qb: u16 = query_bits[i];
            let sb: u16 = support[j].get_bit();
            let eq: bool = qb == sb;
            dot += u64::from(support[j].get_weight()) * u64::from(eq);
            i += usize::from(qb <= sb);
            j += usize::from(sb <= qb);
        }
        let raw_top_sum: u64 = if support.len() <= query_len {
            u64::from(assembly.get_total_weight_sum())
        } else if query_len == assembly.get_prototype().len() {
            u64::from(assembly.get_proto_weight_sum())
        } else {
            let mut hist: [usize; WEIGHT_HIST_LEN] = [0; WEIGHT_HIST_LEN];
            for bw in support {
                hist[usize::from(bw.get_weight())] += 1;
            }
            let mut remaining: usize = query_len;
            let mut acc: u64 = 0;
            for weight in (1..WEIGHT_HIST_LEN).rev() {
                let take_cnt: usize = hist[weight].min(remaining);
                if take_cnt > 0 {
                    acc += (take_cnt as u64) * (weight as u64);
                    remaining -= take_cnt;
                    if remaining == 0 {
                        break;
                    }
                }
            }
            acc
        };
        let support_bps: u64 =
            ((dot * u64::from(BPS_SCALE)) / raw_top_sum).min(u64::from(BPS_SCALE));
        let proto_denom: u64 = assembly.get_prototype().len().max(query_len) as u64;
        let proto_bps: u64 = (u64::from(proto_overlap) * u64::from(BPS_SCALE)) / proto_denom;
        let combined: u64 = (support_bps * SUPPORT_WEIGHT_BPS + proto_bps * PROTO_WEIGHT_BPS)
            / u64::from(BPS_SCALE);
        combined as u16
    }

    /// Finds the best matching L0 assembly meeting `vigilance_bps`, optionally restricted to a specific label.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Non-empty input sparse pattern.
    /// - `Option<u32>` - Optional required `label_id`.
    /// - `u16` - Minimum prototype similarity in basis points.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Best matching L0 concept identifier, if any.
    fn find_best_l0(
        &self,
        pattern: &Sdr,
        label_filter: Option<u32>,
        vigilance_bps: u16,
    ) -> Option<u32> {
        let pattern_len: usize = pattern.len();
        let pattern_denom: u64 = pattern_len as u64;
        let min_overlap: u32 = ((u64::from(vigilance_bps) * pattern_denom)
            .div_ceil(u64::from(BPS_SCALE)))
        .max(1) as u32;
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps_min(pattern, min_overlap);
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let mut best: Option<(u16, u32)> = None;
        for hit in overlaps {
            let shared: u64 = u64::from(hit.get_overlap());
            let upper_sim: u16 = ((shared * u64::from(BPS_SCALE)) / pattern_denom) as u16;
            if let Some((best_sim, _)) = best
                && best_sim > upper_sim
            {
                break;
            }
            let assembly: &ConceptAssembly = &concepts[&hit.get_id()];
            if assembly.get_level() != 0 {
                continue;
            }
            if let Some(required) = label_filter
                && assembly.try_get_label_id() != Some(required)
            {
                continue;
            }
            let denom: u64 = assembly.get_prototype().len().max(pattern_len) as u64;
            let sim: u16 = ((shared * u64::from(BPS_SCALE)) / denom) as u16;
            if sim < vigilance_bps {
                continue;
            }
            let replace: bool = match best {
                None => true,
                Some((best_sim, best_id)) => {
                    (Reverse(sim), assembly.get_id()) < (Reverse(best_sim), best_id)
                }
            };
            if replace {
                best = Some((sim, assembly.get_id()));
            }
        }
        best.map(|(_, id): (u16, u32)| id)
    }

    /// Finds the highest-overlap same-label L0 assembly (`overlap >= 1`) using `label_l0_index`.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Non-empty input sparse pattern.
    /// - `u32` - Required class label identifier.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Best overlapping same-label L0 concept identifier, if any.
    fn find_best_label_l0_fallback(&self, pattern: &Sdr, label: u32) -> Option<u32> {
        let ids: &BTreeSet<u32> = self.get_label_l0_index().get(&label)?;
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let mut best: Option<(u16, u32)> = None;
        for &id in ids {
            let sim: u16 = concepts[&id].get_prototype().similarity_bps(pattern);
            if sim == 0 {
                continue;
            }
            let replace: bool = match best {
                None => true,
                Some((best_sim, best_id)) => (Reverse(sim), id) < (Reverse(best_sim), best_id),
            };
            if replace {
                best = Some((sim, id));
            }
        }
        best.map(|(_, id): (u16, u32)| id)
    }

    /// Absorbs `pattern` into an existing concept assembly, updating support, sums, prototype, and indices.
    ///
    /// # Arguments
    ///
    /// - `u32` - Existing concept identifier.
    /// - `&Sdr` - Pattern whose active bits are incremented by `1`.
    /// - `Option<u32>` - Optional label applied only if the assembly is currently unlabelled.
    fn absorb_into_concept(&mut self, id: u32, pattern: &Sdr, label_hint: Option<u32>) {
        let width: u16 = self.get_sdr_config().get_width();
        let target: u16 = self.get_sdr_config().get_target_active();
        let halve_threshold: u8 = self.get_config().get_weight_halve_threshold();
        let max_support: u16 = self.get_config().get_max_support_bits();
        let mut proto_swap: Option<(Sdr, Sdr)> = None;
        let mut gained_label: Option<u32> = None;
        self.get_mut_concepts()
            .entry(id)
            .and_modify(|concept: &mut ConceptAssembly| {
                let support: Vec<BitWeight> = Self::merge_support_pattern(
                    concept.get_bit_support(),
                    pattern.get_bits(),
                    halve_threshold,
                    max_support,
                );
                let (proto, proto_sum, total_sum): SupportMeta =
                    Self::build_prototype_meta(width, target, &support);
                if &proto != concept.get_prototype() {
                    let old_proto: Sdr = take(concept.get_mut_prototype());
                    proto_swap = Some((old_proto, proto.clone()));
                    let _: &mut ConceptAssembly = concept.set_prototype(proto);
                }
                let next_members: u32 = concept.get_member_count().saturating_add(1);
                let next_acts: u32 = concept.get_activation_count().saturating_add(1);
                let next_strength: u16 = Self::compute_strength(next_members);
                let _: &mut ConceptAssembly = concept
                    .set_bit_support(support)
                    .set_proto_weight_sum(proto_sum)
                    .set_total_weight_sum(total_sum)
                    .set_member_count(next_members)
                    .set_activation_count(next_acts)
                    .set_strength_bps(next_strength);
                if concept.try_get_label_id().is_none()
                    && let Some(lbl) = label_hint
                {
                    let _: &mut ConceptAssembly = concept.set_label_id(Some(lbl));
                    gained_label = Some(lbl);
                }
            });
        if let Some((old_proto, new_proto)) = proto_swap {
            self.get_mut_index().remove(id, &old_proto);
            self.get_mut_index().insert(id, &new_proto);
        }
        if let Some(lbl) = gained_label {
            self.insert_label_l0(lbl, id);
        }
        self.push_evict_concept(id);
    }

    /// Mints a new L0 concept assembly, enforcing `max_concepts` via same-label fallback or weakest-concept eviction.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Initial non-empty active pattern.
    /// - `Option<u32>` - Optional class label identifier.
    ///
    /// # Returns
    ///
    /// - `(u32, bool)` - Allocated or reused concept ID and whether a new assembly was created.
    fn mint_l0_concept(&mut self, pattern: &Sdr, label_id: Option<u32>) -> (u32, bool) {
        let max_concepts: usize = self.get_config().get_max_concepts() as usize;
        let at_capacity: bool = self.get_concepts().len() >= max_concepts;
        if at_capacity
            && let Some(label) = label_id
            && let Some(fallback_id) = self.find_best_label_l0_fallback(pattern, label)
        {
            self.absorb_into_concept(fallback_id, pattern, Some(label));
            return (fallback_id, false);
        }
        let Some(id) = self.allocate_concept_id() else {
            return (0, false);
        };
        if at_capacity {
            self.evict_weakest_concept();
        }
        let width: u16 = self.get_sdr_config().get_width();
        let target: u16 = self.get_sdr_config().get_target_active();
        let halve_threshold: u8 = self.get_config().get_weight_halve_threshold();
        let max_support: u16 = self.get_config().get_max_support_bits();
        let support: Vec<BitWeight> =
            Self::merge_support_pattern(&[], pattern.get_bits(), halve_threshold, max_support);
        let (proto, proto_sum, total_sum): SupportMeta =
            Self::build_prototype_meta(width, target, &support);
        let mut concept: ConceptAssembly = ConceptAssembly::default();
        let _: &mut ConceptAssembly = concept
            .set_id(id)
            .set_level(0)
            .set_label_id(label_id)
            .set_prototype(proto.clone())
            .set_proto_weight_sum(proto_sum)
            .set_total_weight_sum(total_sum)
            .set_bit_support(support)
            .set_member_count(1)
            .set_activation_count(1)
            .set_strength_bps(Self::compute_strength(1));
        self.get_mut_index().insert(id, &proto);
        let _: Option<ConceptAssembly> = self.get_mut_concepts().insert(id, concept);
        if let Some(label) = label_id {
            self.insert_label_l0(label, id);
        }
        self.push_evict_concept(id);
        (id, true)
    }

    /// Allocates the next monotonic concept identifier if incrementing does not overflow `u32`.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Newly allocated identifier, or `None` when `next_concept_id` is `u32::MAX`.
    #[inline(always)]
    fn allocate_concept_id(&mut self) -> Option<u32> {
        let id: u32 = self.get_next_concept_id();
        let next_id: u32 = id.checked_add(1)?;
        *self.get_mut_next_concept_id() = next_id;
        Some(id)
    }

    /// Evicts the weakest leaf-preferred concept assembly in amortized `O(log C)` via `evict_heap`.
    fn evict_weakest_concept(&mut self) {
        let (concepts, heap): ConceptEvictParts<'_> = self.get_mut_concept_evict_parts();
        let victim: u32 = loop {
            let Reverse(entry): EvictConceptEntry =
                heap.pop().unwrap_or(Reverse((false, 0, 0, 0, 0)));
            let id: u32 = entry.4;
            if let Some(concept) = concepts.get(&id)
                && Self::concept_evict_key(concept) == entry
            {
                break id;
            }
        };
        self.remove_concept_internal(victim);
    }

    /// Removes an existing concept assembly, updating indices, label buckets, parent links, and `evict_heap`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Concept identifier to remove.
    fn remove_concept_internal(&mut self, id: u32) {
        let removed: ConceptAssembly = self.get_mut_concepts().remove(&id).unwrap_or_default();
        self.get_mut_index().remove(id, removed.get_prototype());
        if removed.get_level() == 0
            && let Some(label) = removed.try_get_label_id()
        {
            self.remove_label_l0(label, id);
        }
        if let Some(parent_id) = removed.try_get_parent_id() {
            self.get_mut_concepts()
                .entry(parent_id)
                .and_modify(|parent: &mut ConceptAssembly| {
                    parent.get_mut_child_ids().retain(|cid: &u32| *cid != id);
                });
            self.push_evict_concept(parent_id);
        } else {
            self.maybe_compact_evict_heap();
        }
    }

    /// Repeatedly merges the highest-similarity same-label L0 pair per label using an indexed lazy max-heap.
    ///
    /// # Arguments
    ///
    /// - `u16` - Minimum prototype similarity in basis points to merge two same-label L0 assemblies.
    ///
    /// Greedily merges redundant same-label level-0 concepts in descending similarity order.
    ///
    /// # Arguments
    ///
    /// - `u16` - Minimum prototype similarity in basis points (`0` merges all concepts sharing a label).
    /// - `&DispatchPolicy` - Threshold policy governing pairwise neighbor discovery.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend for large pairwise batches.
    ///
    /// # Returns
    ///
    /// - `u32` - Total number of merges performed.
    fn merge_same_label_l0(
        &mut self,
        merge_similarity_bps: u16,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> u32 {
        let labels: Vec<u32> = self
            .get_label_l0_index()
            .iter()
            .filter(|&(_, ids): &(&u32, &BTreeSet<u32>)| ids.len() >= 2)
            .map(|(&label, _): (&u32, &BTreeSet<u32>)| label)
            .collect();
        let mut merged: u32 = 0;
        for label in labels {
            let ids: Vec<u32> = self.get_label_l0_index()[&label].iter().copied().collect();
            if merge_similarity_bps == 0 {
                let keep_id: u32 = ids[0];
                for &drop_id in &ids[1..] {
                    self.merge_concept_pair(keep_id, drop_id);
                    merged = merged.saturating_add(1);
                }
                continue;
            }
            let mut versions: HashMap<u32, u32> = ids.iter().map(|&id: &u32| (id, 0_u32)).collect();
            let mut heap: BinaryHeap<MergeHeapEntry> = BinaryHeap::new();
            let may_use_gpu: bool =
                policy.select_pairwise_backend(ids.len(), true, true) == ComputeBackend::Gpu;
            let gpu_available: bool =
                may_use_gpu && accelerator.is_some_and(SdrAccelerator::is_available);
            let resident: bool = gpu_available
                && accelerator
                    .is_some_and(|acc: &dyn SdrAccelerator| acc.is_resident(self.get_index()));
            let pairwise_backend: ComputeBackend =
                policy.select_pairwise_backend(ids.len(), gpu_available, resident);
            if pairwise_backend == ComputeBackend::CpuSingle {
                for &id in &ids {
                    self.push_merge_neighbors(
                        id,
                        label,
                        merge_similarity_bps,
                        true,
                        &versions,
                        &mut heap,
                    );
                }
            } else {
                self.seed_merge_neighbors_batch(
                    &ids,
                    (label, merge_similarity_bps),
                    pairwise_backend,
                    policy,
                    accelerator,
                    &mut heap,
                );
            }
            while let Some((_, Reverse(keep_id), Reverse(drop_id), ver_a, ver_b)) = heap.pop() {
                if !self.get_concepts().contains_key(&keep_id)
                    || !self.get_concepts().contains_key(&drop_id)
                    || versions[&keep_id] != ver_a
                    || versions[&drop_id] != ver_b
                {
                    continue;
                }
                self.merge_concept_pair(keep_id, drop_id);
                merged = merged.saturating_add(1);
                let next_ver: u32 = ver_a.saturating_add(1);
                let _: Option<u32> = versions.insert(keep_id, next_ver);
                self.push_merge_neighbors(
                    keep_id,
                    label,
                    merge_similarity_bps,
                    false,
                    &versions,
                    &mut heap,
                );
            }
        }
        merged
    }

    /// Seeds initial same-label L0 merge candidates via a batched pairwise overlap query dispatched on `backend`.
    ///
    /// # Arguments
    ///
    /// - `&[u32]` - Ascending L0 concept identifiers sharing `target.0`.
    /// - `(u32, u16)` - Pair of `(label, min_sim)` specifying the shared label and positive similarity threshold.
    /// - `ComputeBackend` - Pairwise backend selected by [`DispatchPolicy::select_pairwise_backend`].
    /// - `&DispatchPolicy` - Base dispatch policy.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend.
    /// - `&mut BinaryHeap<MergeHeapEntry>` - Destination max-heap of candidate merge pairs.
    fn seed_merge_neighbors_batch(
        &self,
        ids: &[u32],
        target: (u32, u16),
        backend: ComputeBackend,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
        heap: &mut BinaryHeap<MergeHeapEntry>,
    ) {
        let (label, min_sim): (u32, u16) = target;
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let mut valid_ids: Vec<u32> = Vec::with_capacity(ids.len());
        let mut protos: Vec<&Sdr> = Vec::with_capacity(ids.len());
        let mut batch_min_ov: usize = usize::MAX;
        for &id in ids {
            let proto: &Sdr = concepts[&id].get_prototype();
            if !proto.is_empty() {
                let ov: usize = ((u64::from(min_sim) * (proto.len() as u64))
                    .div_ceil(u64::from(BPS_SCALE))) as usize;
                batch_min_ov = batch_min_ov.min(ov);
                valid_ids.push(id);
                protos.push(proto);
            }
        }
        if protos.is_empty() {
            return;
        }
        let mut batch_policy: DispatchPolicy = *policy;
        let batch_acc: Option<&dyn SdrAccelerator> = if backend == ComputeBackend::Gpu {
            let _: &mut DispatchPolicy = batch_policy
                .set_batch_gpu_resident_work(1)
                .set_batch_gpu_cold_min_queries(1)
                .set_batch_gpu_min_overlap(1);
            accelerator
        } else {
            let _: &mut DispatchPolicy = batch_policy
                .set_batch_cpu_mt_work(1)
                .set_batch_cpu_mt_min_queries(1);
            None
        };
        let rows: Vec<Vec<BitOverlap>> =
            self.get_index()
                .query_overlaps_batch(&protos, batch_min_ov, &batch_policy, batch_acc);
        for (node_id, overlaps) in valid_ids.into_iter().zip(rows) {
            let proto_len: usize = concepts[&node_id].get_prototype().len();
            for hit in overlaps {
                let other_id: u32 = hit.get_id();
                if other_id <= node_id {
                    continue;
                }
                let other: &ConceptAssembly = &concepts[&other_id];
                if other.get_level() != 0 || other.try_get_label_id() != Some(label) {
                    continue;
                }
                let denom: u64 = proto_len.max(other.get_prototype().len()) as u64;
                let sim: u16 =
                    ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE)) / denom) as u16;
                if sim >= min_sim {
                    heap.push((sim, Reverse(node_id), Reverse(other_id), 0, 0));
                }
            }
        }
    }

    /// Queries `self.index` for same-label L0 neighbors of `node_id` meeting `min_sim` and pushes heap entries.
    ///
    /// # Arguments
    ///
    /// - `u32` - Source L0 concept identifier.
    /// - `u32` - Shared supervised label identifier.
    /// - `u16` - Strictly positive minimum prototype similarity in basis points.
    /// - `bool` - When `true`, inserts only pairs with `other_id > node_id`.
    /// - `&HashMap<u32, u32>` - Current per-concept merge version map.
    /// - `&mut BinaryHeap<MergeHeapEntry>` - Destination max-heap of candidate pairs.
    fn push_merge_neighbors(
        &self,
        node_id: u32,
        label: u32,
        min_sim: u16,
        only_greater: bool,
        versions: &HashMap<u32, u32>,
        heap: &mut BinaryHeap<MergeHeapEntry>,
    ) {
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let proto: &Sdr = concepts[&node_id].get_prototype();
        let proto_len: usize = proto.len();
        if proto_len == 0 {
            return;
        }
        let min_overlap: u32 =
            ((u64::from(min_sim) * (proto_len as u64)).div_ceil(u64::from(BPS_SCALE))) as u32;
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps_min(proto, min_overlap);
        for hit in overlaps {
            let other_id: u32 = hit.get_id();
            if other_id == node_id || (only_greater && other_id < node_id) {
                continue;
            }
            let other: &ConceptAssembly = &concepts[&other_id];
            if other.get_level() != 0 || other.try_get_label_id() != Some(label) {
                continue;
            }
            let denom: u64 = proto_len.max(other.get_prototype().len()) as u64;
            let sim: u16 = ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE)) / denom) as u16;
            if sim < min_sim {
                continue;
            }
            let (lo, hi): (u32, u32) = if node_id < other_id {
                (node_id, other_id)
            } else {
                (other_id, node_id)
            };
            heap.push((sim, Reverse(lo), Reverse(hi), versions[&lo], versions[&hi]));
        }
    }

    /// Merges `drop_id` into `keep_id` and removes `drop_id` from storage, indices, and parent links.
    ///
    /// # Arguments
    ///
    /// - `u32` - Surviving concept identifier.
    /// - `u32` - Concept identifier to fold into `keep_id` and delete.
    fn merge_concept_pair(&mut self, keep_id: u32, drop_id: u32) {
        let (dropped_support, dropped_members, dropped_acts): (Vec<BitWeight>, u32, u32) = {
            let dropped: &ConceptAssembly = &self.get_concepts()[&drop_id];
            (
                dropped.get_bit_support().clone(),
                dropped.get_member_count(),
                dropped.get_activation_count(),
            )
        };
        let width: u16 = self.get_sdr_config().get_width();
        let target: u16 = self.get_sdr_config().get_target_active();
        let halve_threshold: u8 = self.get_config().get_weight_halve_threshold();
        let max_support: u16 = self.get_config().get_max_support_bits();
        self.remove_concept_internal(drop_id);
        let mut proto_swap: Option<(Sdr, Sdr)> = None;
        self.get_mut_concepts()
            .entry(keep_id)
            .and_modify(|keep: &mut ConceptAssembly| {
                let support: Vec<BitWeight> = Self::merge_support_pair(
                    keep.get_bit_support(),
                    &dropped_support,
                    halve_threshold,
                    max_support,
                );
                let (proto, proto_sum, total_sum): SupportMeta =
                    Self::build_prototype_meta(width, target, &support);
                if &proto != keep.get_prototype() {
                    let old_proto: Sdr = take(keep.get_mut_prototype());
                    proto_swap = Some((old_proto, proto.clone()));
                    let _: &mut ConceptAssembly = keep.set_prototype(proto);
                }
                let next_members: u32 = keep.get_member_count().saturating_add(dropped_members);
                let next_acts: u32 = keep.get_activation_count().saturating_add(dropped_acts);
                let next_strength: u16 = Self::compute_strength(next_members);
                let _: &mut ConceptAssembly = keep
                    .set_bit_support(support)
                    .set_proto_weight_sum(proto_sum)
                    .set_total_weight_sum(total_sum)
                    .set_member_count(next_members)
                    .set_activation_count(next_acts)
                    .set_strength_bps(next_strength);
            });
        if let Some((old_proto, new_proto)) = proto_swap {
            self.get_mut_index().remove(keep_id, &old_proto);
            self.get_mut_index().insert(keep_id, &new_proto);
        }
        self.push_evict_concept(keep_id);
    }

    /// Attaches orphan concepts at `child_level` to existing parents or clusters pairs using `self.index`.
    ///
    /// # Arguments
    ///
    /// - `u8` - Child hierarchy level (`0` or `1`).
    /// - `u16` - Minimum prototype similarity in basis points to cluster under a parent.
    ///
    /// # Returns
    ///
    /// - `u32` - Number of newly created parent assemblies.
    fn abstract_level(&mut self, child_level: u8, vigilance_bps: u16) -> u32 {
        let parent_level: u8 = child_level + 1;
        let mut orphans: Vec<u32> = Vec::new();
        let mut has_parents: bool = false;
        for concept in self.get_concepts().values() {
            let level: u8 = concept.get_level();
            if level == child_level && concept.try_get_parent_id().is_none() {
                orphans.push(concept.get_id());
            } else if level == parent_level {
                has_parents = true;
            }
        }
        let unassigned: Vec<u32> = if has_parents {
            let mut remaining: Vec<u32> = Vec::new();
            for orphan_id in orphans {
                if let Some(parent_id) =
                    self.find_best_parent(orphan_id, parent_level, vigilance_bps)
                {
                    self.attach_child_to_parent(orphan_id, parent_id);
                } else {
                    remaining.push(orphan_id);
                }
            }
            remaining
        } else {
            orphans
        };
        let max_concepts: usize = self.get_config().get_max_concepts() as usize;
        let mut remaining_set: BTreeSet<u32> = unassigned.iter().copied().collect();
        let mut created: u32 = 0;
        for seed_id in unassigned {
            if self.get_concepts().len() >= max_concepts {
                break;
            }
            if !remaining_set.contains(&seed_id) {
                continue;
            }
            let cluster: Vec<u32> =
                self.collect_seed_cluster(seed_id, vigilance_bps, &remaining_set);
            if cluster.len() < 2 {
                continue;
            }
            let Some(parent_id) = self.allocate_concept_id() else {
                break;
            };
            self.create_parent_cluster(parent_id, parent_level, &cluster);
            for cid in cluster {
                let _: bool = remaining_set.remove(&cid);
            }
            created = created.saturating_add(1);
        }
        created
    }

    /// Finds the highest-similarity existing parent at `parent_level` for `orphan_id`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Orphan concept identifier.
    /// - `u8` - Target parent hierarchy level (`1` or `2`).
    /// - `u16` - Minimum prototype similarity in basis points.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Best matching parent identifier, breaking ties toward the lowest ID.
    fn find_best_parent(
        &self,
        orphan_id: u32,
        parent_level: u8,
        vigilance_bps: u16,
    ) -> Option<u32> {
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let orphan_proto: &Sdr = concepts[&orphan_id].get_prototype();
        if vigilance_bps == 0 {
            return concepts
                .values()
                .filter(|c: &&ConceptAssembly| c.get_level() == parent_level)
                .map(|p: &ConceptAssembly| {
                    (p.get_prototype().similarity_bps(orphan_proto), p.get_id())
                })
                .min_by_key(|&(sim, pid): &(u16, u32)| (Reverse(sim), pid))
                .map(|(_, pid): (u16, u32)| pid);
        }
        let orphan_len: usize = orphan_proto.len();
        let min_overlap: u32 = ((u64::from(vigilance_bps) * (orphan_len as u64))
            .div_ceil(u64::from(BPS_SCALE)))
        .max(1) as u32;
        let overlaps: Vec<BitOverlap> = self
            .get_index()
            .query_overlaps_min(orphan_proto, min_overlap);
        let mut best: Option<(u16, u32)> = None;
        for hit in overlaps {
            let pid: u32 = hit.get_id();
            let parent: &ConceptAssembly = &concepts[&pid];
            if parent.get_level() != parent_level {
                continue;
            }
            let denom: u64 = orphan_len.max(parent.get_prototype().len()) as u64;
            let sim: u16 = ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE)) / denom) as u16;
            if sim < vigilance_bps {
                continue;
            }
            let replace: bool = match best {
                None => true,
                Some((best_sim, best_id)) => (Reverse(sim), pid) < (Reverse(best_sim), best_id),
            };
            if replace {
                best = Some((sim, pid));
            }
        }
        best.map(|(_, pid): (u16, u32)| pid)
    }

    /// Collects the sorted unassigned seed cluster for `seed_id` meeting `vigilance_bps`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Ascending cluster seed concept identifier.
    /// - `u16` - Minimum prototype similarity in basis points.
    /// - `&BTreeSet<u32>` - Currently unassigned orphan identifiers.
    ///
    /// # Returns
    ///
    /// - `Vec<u32>` - Strictly ascending cluster members starting with `seed_id`.
    fn collect_seed_cluster(
        &self,
        seed_id: u32,
        vigilance_bps: u16,
        remaining_set: &BTreeSet<u32>,
    ) -> Vec<u32> {
        let mut cluster: Vec<u32> = vec![seed_id];
        if vigilance_bps == 0 {
            cluster.extend(remaining_set.range((seed_id + 1)..).copied());
            return cluster;
        }
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let seed_proto: &Sdr = concepts[&seed_id].get_prototype();
        let seed_len: usize = seed_proto.len();
        let min_overlap: u32 = ((u64::from(vigilance_bps) * (seed_len as u64))
            .div_ceil(u64::from(BPS_SCALE)))
        .max(1) as u32;
        let overlaps: Vec<BitOverlap> =
            self.get_index().query_overlaps_min(seed_proto, min_overlap);
        for hit in overlaps {
            let other_id: u32 = hit.get_id();
            if other_id <= seed_id || !remaining_set.contains(&other_id) {
                continue;
            }
            let denom: u64 = seed_len.max(concepts[&other_id].get_prototype().len()) as u64;
            let sim: u16 = ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE)) / denom) as u16;
            if sim >= vigilance_bps {
                cluster.push(other_id);
            }
        }
        cluster.sort_unstable();
        cluster
    }

    /// Attaches an orphan concept to an existing higher-level parent, clearing mixed labels, and absorbs its prototype.
    ///
    /// # Arguments
    ///
    /// - `u32` - Child concept identifier.
    /// - `u32` - Parent concept identifier.
    fn attach_child_to_parent(&mut self, child_id: u32, parent_id: u32) {
        let (child_proto, child_label): (Sdr, Option<u32>) = {
            let child: &ConceptAssembly = &self.get_concepts()[&child_id];
            (child.get_prototype().clone(), child.try_get_label_id())
        };
        self.get_mut_concepts()
            .entry(child_id)
            .and_modify(|child: &mut ConceptAssembly| {
                let _: &mut ConceptAssembly = child.set_parent_id(Some(parent_id));
            });
        self.get_mut_concepts()
            .entry(parent_id)
            .and_modify(|parent: &mut ConceptAssembly| {
                let children: &mut Vec<u32> = parent.get_mut_child_ids();
                let pos: usize = children.partition_point(|cid: &u32| *cid < child_id);
                children.insert(pos, child_id);
                if parent.try_get_label_id().is_some() && parent.try_get_label_id() != child_label {
                    let _: &mut ConceptAssembly = parent.set_label_id(None);
                }
            });
        self.absorb_into_concept(parent_id, &child_proto, None);
    }

    /// Creates a new parent assembly at `parent_level` spanning the sorted child concept identifiers.
    ///
    /// # Arguments
    ///
    /// - `u32` - Pre-allocated parent concept identifier.
    /// - `u8` - Hierarchy level of the new parent (`1` or `2`).
    /// - `&[u32]` - Strictly ascending child concept identifiers (`len >= 2`).
    fn create_parent_cluster(&mut self, parent_id: u32, parent_level: u8, cluster: &[u32]) {
        let width: u16 = self.get_sdr_config().get_width();
        let target: u16 = self.get_sdr_config().get_target_active();
        let halve_threshold: u8 = self.get_config().get_weight_halve_threshold();
        let max_support: u16 = self.get_config().get_max_support_bits();
        let threshold: u16 = u16::from(halve_threshold);
        let mut raw_bits: Vec<u16> = Vec::new();
        let mut shared_label: Option<u32> = None;
        let mut uniform_label: bool = true;
        for (idx, &cid) in cluster.iter().enumerate() {
            let child: &ConceptAssembly = &self.get_concepts()[&cid];
            let lbl: Option<u32> = child.try_get_label_id();
            if idx == 0 {
                shared_label = lbl;
            } else if shared_label != lbl {
                uniform_label = false;
            }
            raw_bits.extend_from_slice(child.get_prototype().get_bits());
        }
        raw_bits.sort_unstable();
        let mut merged: Vec<(u16, u16)> = Vec::new();
        let mut should_halve: bool = false;
        let mut idx: usize = 0;
        while idx < raw_bits.len() {
            let bit: u16 = raw_bits[idx];
            let mut count: u16 = 1;
            idx += 1;
            while idx < raw_bits.len() && raw_bits[idx] == bit {
                count = count.saturating_add(1);
                idx += 1;
            }
            should_halve |= count >= threshold;
            merged.push((bit, count));
        }
        let support: Vec<BitWeight> = Self::finalize_support(merged, should_halve, max_support);
        let (proto, proto_sum, total_sum): SupportMeta =
            Self::build_prototype_meta(width, target, &support);
        let child_ids: Vec<u32> = cluster.to_vec();
        let members: u32 = child_ids.len() as u32;
        let mut parent: ConceptAssembly = ConceptAssembly::default();
        let _: &mut ConceptAssembly = parent
            .set_id(parent_id)
            .set_level(parent_level)
            .set_label_id(if uniform_label { shared_label } else { None })
            .set_prototype(proto.clone())
            .set_proto_weight_sum(proto_sum)
            .set_total_weight_sum(total_sum)
            .set_bit_support(support)
            .set_member_count(members)
            .set_child_ids(child_ids)
            .set_activation_count(members)
            .set_strength_bps(Self::compute_strength(members));
        self.get_mut_index().insert(parent_id, &proto);
        let _: Option<ConceptAssembly> = self.get_mut_concepts().insert(parent_id, parent);
        for &cid in cluster {
            self.get_mut_concepts()
                .entry(cid)
                .and_modify(|child: &mut ConceptAssembly| {
                    let _: &mut ConceptAssembly = child.set_parent_id(Some(parent_id));
                });
        }
        self.push_evict_concept(parent_id);
    }

    /// Binds `s_sdr ⊗ π_1(o_sdr)` directly into the relation's sparse bundle when geometry matches.
    ///
    /// # Arguments
    ///
    /// - `FactTriple` - Canonical `(subject, relation, object)` key.
    /// - `&Sdr` - Subject SDR.
    /// - `&Sdr` - Object SDR.
    #[inline(always)]
    fn add_fact_to_bundle(&mut self, key: FactTriple, s_sdr: &Sdr, o_sdr: &Sdr) {
        let width: u16 = self.get_sdr_config().get_width();
        let block_size: u16 = self.get_sdr_config().get_block_size();
        let (_, bundled, bundles): FactStoreParts<'_> = self.get_mut_fact_store_parts();
        Self::insert_bundle_pair(width, block_size, bundled, bundles, key, s_sdr, o_sdr);
    }

    /// Inserts `s_sdr ⊗ π_1(o_sdr)` into `bundles[key.1]` and marks `key` inside `bundled` when non-empty.
    ///
    /// # Arguments
    ///
    /// - `u16` - Expected SDR width `N`.
    /// - `u16` - Non-zero block size `L`.
    /// - `&mut BTreeSet<FactTriple>` - Set of bundled fact keys.
    /// - `&mut BTreeMap<u32, SparseBundle>` - Per-relation sparse bundle map.
    /// - `FactTriple` - Canonical `(subject, relation, object)` key.
    /// - `&Sdr` - Subject SDR.
    /// - `&Sdr` - Object SDR.
    fn insert_bundle_pair(
        width: u16,
        block_size: u16,
        bundled: &mut BTreeSet<FactTriple>,
        bundles: &mut BTreeMap<u32, SparseBundle>,
        key: FactTriple,
        s_sdr: &Sdr,
        o_sdr: &Sdr,
    ) {
        if s_sdr.get_width() != width
            || o_sdr.get_width() != width
            || s_sdr.is_empty()
            || o_sdr.is_empty()
        {
            return;
        }
        let bundle: &mut SparseBundle = bundles
            .entry(key.1)
            .or_insert_with(|| SparseBundle::with_geometry(width, block_size));
        if bundle.add_bound_pair(s_sdr, o_sdr, block_size) {
            let _: bool = bundled.insert(key);
        } else if bundle.entry_count() == 0 {
            let _: Option<SparseBundle> = bundles.remove(&key.1);
        }
    }

    /// Removes any hypothesis fact whose rule premise was `premise` and that lacks another base witness.
    ///
    /// # Arguments
    ///
    /// - `FactTriple` - Removed non-hypothesis `(subject, relation, object)` triple.
    fn prune_unsupported_hypotheses_for_premise(&mut self, premise: FactTriple) {
        let (ps, pr, po): FactTriple = premise;
        let mut candidates: BTreeSet<FactTriple> = BTreeSet::new();
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        let by_obj: &BTreeSet<FactTriple> = self.get_facts_by_obj();
        for rule in self.get_rules().values() {
            let r3: u32 = rule.get_inferred_rel();
            if rule.get_first_rel() == pr {
                for (&key, fact) in facts.range((ps, r3, 0)..=(ps, r3, u32::MAX)) {
                    if fact.get_status() == FactStatus::Hypothesis {
                        let _: bool = candidates.insert(key);
                    }
                }
            }
            if rule.get_second_rel() == pr {
                for &(_, _, x) in by_obj.range((po, r3, 0)..=(po, r3, u32::MAX)) {
                    let key: FactTriple = (x, r3, po);
                    if facts[&key].get_status() == FactStatus::Hypothesis {
                        let _: bool = candidates.insert(key);
                    }
                }
            }
        }
        for cand in candidates {
            if !self.has_base_rule_witness(cand.0, cand.1, cand.2) {
                let _: Option<SemanticFact> = self.get_mut_facts().remove(&cand);
                self.remove_fact_indexes(cand);
            }
        }
    }

    /// Returns `true` if any stored rule still derives `(x, r3, z)` from two non-hypothesis base facts.
    ///
    /// # Arguments
    ///
    /// - `u32` - Hypothesis subject identifier.
    /// - `u32` - Hypothesis relation identifier.
    /// - `u32` - Hypothesis object identifier.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether a surviving non-hypothesis two-hop witness exists.
    fn has_base_rule_witness(&self, x: u32, r3: u32, z: u32) -> bool {
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        for rule in self.get_rules().values() {
            if rule.get_inferred_rel() != r3 {
                continue;
            }
            let r1: u32 = rule.get_first_rel();
            let r2: u32 = rule.get_second_rel();
            for (&(_, _, y), first) in facts.range((x, r1, 0)..=(x, r1, u32::MAX)) {
                if y == x || y == z || first.get_status() == FactStatus::Hypothesis {
                    continue;
                }
                if facts.get(&(y, r2, z)).is_some_and(|second: &SemanticFact| {
                    second.get_status() != FactStatus::Hypothesis
                }) {
                    return true;
                }
            }
        }
        false
    }

    /// Computes all qualifying two-hop Horn rules and all derivable `(triple, confidence)` pairs from base facts.
    ///
    /// # Arguments
    ///
    /// - `RuleInductionParams` - Support, precision, and minimum hypothesis confidence thresholds.
    ///
    /// # Returns
    ///
    /// - `(BTreeMap<RuleKey, LearnedRule>, BTreeMap<FactTriple, u16>)` - Surviving rules and derived hypothesis map.
    fn compute_rules_and_derivations(
        &self,
        params: RuleInductionParams,
    ) -> (BTreeMap<RuleKey, LearnedRule>, BTreeMap<FactTriple, u16>) {
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        let by_sub_obj: &BTreeSet<FactTriple> = self.get_facts_by_sub_obj();
        let by_rel: &BTreeSet<FactTriple> = self.get_facts_by_rel();
        let mut two_hop_pairs: RulePairMap = RulePairMap::new();
        for (&(x, r1, y), first) in facts {
            if x == y || first.get_status() == FactStatus::Hypothesis {
                continue;
            }
            for (&(_, r2, z), second) in facts.range((y, 0, 0)..=(y, u32::MAX, u32::MAX)) {
                if y == z || x == z || second.get_status() == FactStatus::Hypothesis {
                    continue;
                }
                let _: bool = two_hop_pairs.entry((r1, r2)).or_default().insert((x, z));
            }
        }
        let min_support: u32 = params.get_min_support();
        let min_precision: u16 = params.get_min_precision_bps();
        let mut new_rules: BTreeMap<RuleKey, LearnedRule> = BTreeMap::new();
        for ((r1, r2), pairs) in &two_hop_pairs {
            let total: u32 = pairs.len() as u32;
            if total < min_support {
                continue;
            }
            let mut r3_counts: BTreeMap<u32, u32> = BTreeMap::new();
            for &(x, z) in pairs {
                for &(_, _, r3) in by_sub_obj.range((x, z, 0)..=(x, z, u32::MAX)) {
                    if facts[&(x, r3, z)].get_status() != FactStatus::Hypothesis {
                        let entry: &mut u32 = r3_counts.entry(r3).or_insert(0);
                        *entry = entry.saturating_add(1);
                    }
                }
            }
            for (r3, support) in r3_counts {
                if support < min_support {
                    continue;
                }
                let precision_bps: u16 =
                    ((u64::from(support) * u64::from(BPS_SCALE)) / u64::from(total)) as u16;
                if precision_bps < min_precision {
                    continue;
                }
                let key: RuleKey = (*r1, *r2, r3);
                let _: Option<LearnedRule> =
                    new_rules.insert(key, LearnedRule::new(*r1, *r2, r3, support, precision_bps));
            }
        }
        let min_hyp: u16 = params.get_min_hypothesis_bps();
        let mut derived: BTreeMap<FactTriple, u16> = BTreeMap::new();
        for rule in new_rules.values() {
            let r1: u32 = rule.get_first_rel();
            let r2: u32 = rule.get_second_rel();
            let r3: u32 = rule.get_inferred_rel();
            let rule_conf: u64 = u64::from(rule.get_confidence_bps());
            for &(_, x, y) in by_rel.range((r1, 0, 0)..=(r1, u32::MAX, u32::MAX)) {
                if x == y {
                    continue;
                }
                let first: &SemanticFact = &facts[&(x, r1, y)];
                if first.get_status() == FactStatus::Hypothesis {
                    continue;
                }
                for (&(_, _, z), second) in facts.range((y, r2, 0)..=(y, r2, u32::MAX)) {
                    if y == z || x == z || second.get_status() == FactStatus::Hypothesis {
                        continue;
                    }
                    let conf: u16 = ((u64::from(first.get_confidence_bps())
                        * u64::from(second.get_confidence_bps())
                        * rule_conf)
                        / RULE_CONF_DIVISOR)
                        .min(MAX_HYPOTHESIS_CONF_BPS) as u16;
                    if conf < min_hyp {
                        continue;
                    }
                    let entry: &mut u16 = derived.entry((x, r3, z)).or_insert(0);
                    *entry = (*entry).max(conf);
                }
            }
        }
        (new_rules, derived)
    }

    /// Inserts all direct stored facts matching `(subject, relation, object)` using persisted range indices.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Optional subject filter.
    /// - `Option<u32>` - Optional relation filter.
    /// - `Option<u32>` - Optional object filter.
    /// - `&mut MatchTable` - Destination result map.
    fn collect_direct_facts(
        &self,
        subject: Option<u32>,
        relation: Option<u32>,
        object: Option<u32>,
        results: &mut MatchTable,
    ) {
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        match (subject, relation, object) {
            (Some(s), Some(r), Some(o)) => {
                if let Some(fact) = facts.get(&(s, r, o)) {
                    Self::insert_direct_fact(results, *fact);
                }
            }
            (Some(s), Some(r), None) => {
                for fact in facts
                    .range((s, r, 0)..=(s, r, u32::MAX))
                    .map(|(_, f): (&FactTriple, &SemanticFact)| *f)
                {
                    Self::insert_direct_fact(results, fact);
                }
            }
            (Some(s), None, Some(o)) => {
                for &(_, _, r) in self
                    .get_facts_by_sub_obj()
                    .range((s, o, 0)..=(s, o, u32::MAX))
                {
                    Self::insert_direct_fact(results, facts[&(s, r, o)]);
                }
            }
            (Some(s), None, None) => {
                for fact in facts
                    .range((s, 0, 0)..=(s, u32::MAX, u32::MAX))
                    .map(|(_, f): (&FactTriple, &SemanticFact)| *f)
                {
                    Self::insert_direct_fact(results, fact);
                }
            }
            (None, Some(r), Some(o)) => {
                for &(_, _, s) in self.get_facts_by_obj().range((o, r, 0)..=(o, r, u32::MAX)) {
                    Self::insert_direct_fact(results, facts[&(s, r, o)]);
                }
            }
            (None, Some(r), None) => {
                for &(_, s, o) in self
                    .get_facts_by_rel()
                    .range((r, 0, 0)..=(r, u32::MAX, u32::MAX))
                {
                    Self::insert_direct_fact(results, facts[&(s, r, o)]);
                }
            }
            (None, None, Some(o)) => {
                for &(_, r, s) in self
                    .get_facts_by_obj()
                    .range((o, 0, 0)..=(o, u32::MAX, u32::MAX))
                {
                    Self::insert_direct_fact(results, facts[&(s, r, o)]);
                }
            }
            (None, None, None) => {
                for &fact in facts.values() {
                    Self::insert_direct_fact(results, fact);
                }
            }
        }
    }

    /// Inserts a single direct 1-hop [`SemanticFact`] into `results`.
    ///
    /// # Arguments
    ///
    /// - `&mut MatchTable` - Destination result map.
    /// - `SemanticFact` - Direct stored fact.
    #[inline(always)]
    fn insert_direct_fact(results: &mut MatchTable, fact: SemanticFact) {
        let triple: FactTriple = (fact.get_subject(), fact.get_relation(), fact.get_object());
        Self::insert_match(
            results,
            RelationMatch::new(
                triple.0,
                triple.1,
                triple.2,
                fact.get_confidence_bps(),
                fact.get_status(),
                1,
                vec![triple],
            ),
        );
    }

    /// Returns the deduplication comparison key for a relational match (smaller is better).
    ///
    /// # Arguments
    ///
    /// - `&RelationMatch` - Candidate match.
    ///
    /// # Returns
    ///
    /// - `MatchRank` - Ordering tuple preferring stronger status, higher confidence, and fewer hops.
    #[inline(always)]
    fn match_rank(entry: &RelationMatch) -> MatchRank {
        (
            Reverse(entry.get_status().priority_rank()),
            Reverse(entry.get_confidence_bps()),
            entry.get_hops(),
        )
    }

    /// Inserts `candidate` into `results` when absent or strictly higher ranked than the stored entry.
    ///
    /// # Arguments
    ///
    /// - `&mut MatchTable` - Deduplicated result table keyed by triple.
    /// - `RelationMatch` - Candidate match to insert.
    fn insert_match(results: &mut MatchTable, candidate: RelationMatch) {
        let key: FactTriple = (
            candidate.get_subject(),
            candidate.get_relation(),
            candidate.get_object(),
        );
        let replace: bool = match results.get(&key) {
            None => true,
            Some(existing) => Self::match_rank(&candidate) < Self::match_rank(existing),
        };
        if replace {
            let _: Option<RelationMatch> = results.insert(key, candidate);
        }
    }

    /// Scales two basis-point confidences together with an optional per-hop decay factor.
    ///
    /// # Arguments
    ///
    /// - `u16` - Accumulated path confidence in basis points.
    /// - `u16` - Next edge confidence in basis points.
    /// - `bool` - Whether to apply the per-hop decay factor.
    ///
    /// # Returns
    ///
    /// - `u16` - Combined confidence in basis points.
    #[inline(always)]
    fn step_confidence(base_bps: u16, edge_bps: u16, decay: bool) -> u16 {
        let product: u64 = (u64::from(base_bps) * u64::from(edge_bps)) / u64::from(BPS_SCALE);
        let scaled: u64 = if decay {
            (product * HOP_DECAY_BPS) / u64::from(BPS_SCALE)
        } else {
            product
        };
        scaled as u16
    }

    /// Expands cycle-safe inheritance queries over `inheritance_relations` for any wildcard filter.
    ///
    /// # Arguments
    ///
    /// - `QueryFilter` - `(subject, relation, object, max_hops)` filter.
    /// - `&mut MatchTable` - Destination result map.
    fn expand_inheritance(&self, filter: QueryFilter, results: &mut MatchTable) {
        let inh_rels: &BTreeSet<u32> = self.get_inheritance_relations();
        if inh_rels.is_empty() {
            return;
        }
        let (subject, relation, object, max_hops): QueryFilter = filter;
        if let Some(start) = subject {
            self.inherit_forward(start, relation, object, max_hops, results);
            return;
        }
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        if let Some(target_obj) = object {
            let range_end: (u32, u32, u32) = (target_obj, relation.unwrap_or(u32::MAX), u32::MAX);
            let range_start: (u32, u32, u32) = (target_obj, relation.unwrap_or(0), 0);
            for &(_, r, s) in self.get_facts_by_obj().range(range_start..=range_end) {
                self.inherit_backward(facts[&(s, r, target_obj)], max_hops, results);
            }
            return;
        }
        let mut roots: BTreeSet<u32> = BTreeSet::new();
        for &rel in inh_rels {
            for &(_, s, _) in self
                .get_facts_by_rel()
                .range((rel, 0, 0)..=(rel, u32::MAX, u32::MAX))
            {
                let _: bool = roots.insert(s);
            }
        }
        for root in roots {
            self.inherit_forward(root, relation, None, max_hops, results);
        }
    }

    /// Runs status-ranked, cycle-safe forward BFS from `start` over inheritance edges.
    ///
    /// # Arguments
    ///
    /// - `u32` - Starting descendant subject identifier.
    /// - `Option<u32>` - Optional target relation filter.
    /// - `Option<u32>` - Optional target object filter.
    /// - `u8` - Total maximum hop depth (including the final attribute edge).
    /// - `&mut MatchTable` - Destination result map.
    fn inherit_forward(
        &self,
        start: u32,
        relation: Option<u32>,
        object: Option<u32>,
        max_hops: u8,
        results: &mut MatchTable,
    ) {
        let inh_rels: &BTreeSet<u32> = self.get_inheritance_relations();
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        let max_anc_depth: u8 = max_hops - 1;
        let mut visited: BTreeMap<u32, VisitRank> = BTreeMap::new();
        let mut queue: VecDeque<BfsState> = VecDeque::new();
        let _: Option<VisitRank> =
            visited.insert(start, (FactStatus::Consolidated.priority_rank(), BPS_SCALE));
        queue.push_back((start, 0, BPS_SCALE, FactStatus::Consolidated, Vec::new()));
        while let Some((node, depth, conf, status, path)) = queue.pop_front() {
            if depth >= 1 {
                let start_key: FactTriple = (node, relation.unwrap_or(0), 0);
                let end_key: FactTriple = (node, relation.unwrap_or(u32::MAX), u32::MAX);
                for (&(_, r, o), fact) in facts.range(start_key..=end_key) {
                    if object.is_some_and(|req: u32| req != o) {
                        continue;
                    }
                    if inh_rels.contains(&r) && o == start {
                        continue;
                    }
                    let total_conf: u16 =
                        Self::step_confidence(conf, fact.get_confidence_bps(), true);
                    let total_status: FactStatus = status.combine_path(fact.get_status());
                    let mut full_path: Vec<FactTriple> = path.clone();
                    full_path.push((node, r, o));
                    Self::insert_match(
                        results,
                        RelationMatch::new(
                            start,
                            r,
                            o,
                            total_conf,
                            total_status,
                            depth + 1,
                            full_path,
                        ),
                    );
                }
            }
            if depth >= max_anc_depth {
                continue;
            }
            for &inh_rel in inh_rels {
                for (&(_, _, parent), edge) in
                    facts.range((node, inh_rel, 0)..=(node, inh_rel, u32::MAX))
                {
                    let next_conf: u16 =
                        Self::step_confidence(conf, edge.get_confidence_bps(), depth >= 1);
                    let next_status: FactStatus = status.combine_path(edge.get_status());
                    let next_rank: VisitRank = (next_status.priority_rank(), next_conf);
                    if visited
                        .get(&parent)
                        .is_some_and(|prev: &VisitRank| *prev >= next_rank)
                    {
                        continue;
                    }
                    let _: Option<VisitRank> = visited.insert(parent, next_rank);
                    let mut next_path: Vec<FactTriple> = path.clone();
                    next_path.push((node, inh_rel, parent));
                    queue.push_back((parent, depth + 1, next_conf, next_status, next_path));
                }
            }
        }
    }

    /// Runs status-ranked, cycle-safe reverse BFS from `fact.subject` over inheritance edges.
    ///
    /// # Arguments
    ///
    /// - `SemanticFact` - Anchor fact `(ancestor, relation, object)`.
    /// - `u8` - Total maximum hop depth.
    /// - `&mut MatchTable` - Destination result map.
    fn inherit_backward(&self, fact: SemanticFact, max_hops: u8, results: &mut MatchTable) {
        let inh_rels: &BTreeSet<u32> = self.get_inheritance_relations();
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        let by_obj: &BTreeSet<FactTriple> = self.get_facts_by_obj();
        let max_desc_depth: u8 = max_hops - 1;
        let anchor: u32 = fact.get_subject();
        let mut visited: BTreeMap<u32, VisitRank> = BTreeMap::new();
        let mut queue: VecDeque<BfsState> = VecDeque::new();
        let _: Option<VisitRank> = visited.insert(
            anchor,
            (FactStatus::Consolidated.priority_rank(), BPS_SCALE),
        );
        queue.push_back((anchor, 0, BPS_SCALE, FactStatus::Consolidated, Vec::new()));
        while let Some((node, depth, conf, status, rev_path)) = queue.pop_front() {
            if depth >= 1 {
                let r: u32 = fact.get_relation();
                let o: u32 = fact.get_object();
                if !(inh_rels.contains(&r) && o == node) {
                    let total_conf: u16 =
                        Self::step_confidence(conf, fact.get_confidence_bps(), true);
                    let total_status: FactStatus = status.combine_path(fact.get_status());
                    let mut full_path: Vec<FactTriple> = rev_path.iter().copied().rev().collect();
                    full_path.push((anchor, r, o));
                    Self::insert_match(
                        results,
                        RelationMatch::new(
                            node,
                            r,
                            o,
                            total_conf,
                            total_status,
                            depth + 1,
                            full_path,
                        ),
                    );
                }
            }
            if depth >= max_desc_depth {
                continue;
            }
            for &inh_rel in inh_rels {
                for &(_, _, child) in by_obj.range((node, inh_rel, 0)..=(node, inh_rel, u32::MAX)) {
                    let edge: &SemanticFact = &facts[&(child, inh_rel, node)];
                    let next_conf: u16 =
                        Self::step_confidence(conf, edge.get_confidence_bps(), depth >= 1);
                    let next_status: FactStatus = status.combine_path(edge.get_status());
                    let next_rank: VisitRank = (next_status.priority_rank(), next_conf);
                    if visited
                        .get(&child)
                        .is_some_and(|prev: &VisitRank| *prev >= next_rank)
                    {
                        continue;
                    }
                    let _: Option<VisitRank> = visited.insert(child, next_rank);
                    let mut next_path: Vec<FactTriple> = rev_path.clone();
                    next_path.push((child, inh_rel, node));
                    queue.push_back((child, depth + 1, next_conf, next_status, next_path));
                }
            }
        }
    }

    /// Expands cycle-safe transitive closures over `transitive_relations` for any wildcard filter.
    ///
    /// # Arguments
    ///
    /// - `QueryFilter` - `(subject, relation, object, max_hops)` filter.
    /// - `&mut MatchTable` - Destination result map.
    fn expand_transitive(&self, filter: QueryFilter, results: &mut MatchTable) {
        let trans_rels: &BTreeSet<u32> = self.get_transitive_relations();
        if trans_rels.is_empty() {
            return;
        }
        let (subject, relation, object, max_hops): QueryFilter = filter;
        let active_rels: Vec<u32> = match relation {
            Some(r) if trans_rels.contains(&r) => vec![r],
            Some(_) => return,
            None => trans_rels.iter().copied().collect(),
        };
        for rel in active_rels {
            if let Some(start) = subject {
                self.transitive_forward(rel, start, object, max_hops, results);
            } else if let Some(target_obj) = object {
                self.transitive_backward(rel, target_obj, max_hops, results);
            } else {
                let mut roots: BTreeSet<u32> = BTreeSet::new();
                for &(_, s, _) in self
                    .get_facts_by_rel()
                    .range((rel, 0, 0)..=(rel, u32::MAX, u32::MAX))
                {
                    let _: bool = roots.insert(s);
                }
                for root in roots {
                    self.transitive_forward(rel, root, None, max_hops, results);
                }
            }
        }
    }

    /// Runs status-ranked, cycle-safe forward BFS along transitive relation `rel` starting from `start`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Transitive relation identifier.
    /// - `u32` - Starting subject identifier.
    /// - `Option<u32>` - Optional target object filter.
    /// - `u8` - Maximum hop depth.
    /// - `&mut MatchTable` - Destination result map.
    fn transitive_forward(
        &self,
        rel: u32,
        start: u32,
        object: Option<u32>,
        max_hops: u8,
        results: &mut MatchTable,
    ) {
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        let mut visited: BTreeMap<u32, VisitRank> = BTreeMap::new();
        let mut queue: VecDeque<BfsState> = VecDeque::new();
        let _: Option<VisitRank> =
            visited.insert(start, (FactStatus::Consolidated.priority_rank(), BPS_SCALE));
        queue.push_back((start, 0, BPS_SCALE, FactStatus::Consolidated, Vec::new()));
        while let Some((node, depth, conf, status, path)) = queue.pop_front() {
            if depth >= 2 && object.is_none_or(|req: u32| req == node) {
                Self::insert_match(
                    results,
                    RelationMatch::new(start, rel, node, conf, status, depth, path.clone()),
                );
            }
            if depth >= max_hops {
                continue;
            }
            for (&(_, _, next_node), edge) in facts.range((node, rel, 0)..=(node, rel, u32::MAX)) {
                let next_conf: u16 =
                    Self::step_confidence(conf, edge.get_confidence_bps(), depth >= 1);
                let next_status: FactStatus = status.combine_path(edge.get_status());
                let next_rank: VisitRank = (next_status.priority_rank(), next_conf);
                if visited
                    .get(&next_node)
                    .is_some_and(|prev: &VisitRank| *prev >= next_rank)
                {
                    continue;
                }
                let _: Option<VisitRank> = visited.insert(next_node, next_rank);
                let mut next_path: Vec<FactTriple> = path.clone();
                next_path.push((node, rel, next_node));
                queue.push_back((next_node, depth + 1, next_conf, next_status, next_path));
            }
        }
    }

    /// Runs status-ranked, cycle-safe reverse BFS along transitive relation `rel` ending at `target_obj`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Transitive relation identifier.
    /// - `u32` - Target object identifier.
    /// - `u8` - Maximum hop depth.
    /// - `&mut MatchTable` - Destination result map.
    fn transitive_backward(
        &self,
        rel: u32,
        target_obj: u32,
        max_hops: u8,
        results: &mut MatchTable,
    ) {
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        let by_obj: &BTreeSet<FactTriple> = self.get_facts_by_obj();
        let mut visited: BTreeMap<u32, VisitRank> = BTreeMap::new();
        let mut queue: VecDeque<BfsState> = VecDeque::new();
        let _: Option<VisitRank> = visited.insert(
            target_obj,
            (FactStatus::Consolidated.priority_rank(), BPS_SCALE),
        );
        queue.push_back((
            target_obj,
            0,
            BPS_SCALE,
            FactStatus::Consolidated,
            Vec::new(),
        ));
        while let Some((node, depth, conf, status, rev_path)) = queue.pop_front() {
            if depth >= 2 {
                let full_path: Vec<FactTriple> = rev_path.iter().copied().rev().collect();
                Self::insert_match(
                    results,
                    RelationMatch::new(node, rel, target_obj, conf, status, depth, full_path),
                );
            }
            if depth >= max_hops {
                continue;
            }
            for &(_, _, prev_node) in by_obj.range((node, rel, 0)..=(node, rel, u32::MAX)) {
                let edge: &SemanticFact = &facts[&(prev_node, rel, node)];
                let next_conf: u16 =
                    Self::step_confidence(conf, edge.get_confidence_bps(), depth >= 1);
                let next_status: FactStatus = status.combine_path(edge.get_status());
                let next_rank: VisitRank = (next_status.priority_rank(), next_conf);
                if visited
                    .get(&prev_node)
                    .is_some_and(|prev: &VisitRank| *prev >= next_rank)
                {
                    continue;
                }
                let _: Option<VisitRank> = visited.insert(prev_node, next_rank);
                let mut next_path: Vec<FactTriple> = rev_path.clone();
                next_path.push((prev_node, rel, node));
                queue.push_back((prev_node, depth + 1, next_conf, next_status, next_path));
            }
        }
    }

    /// Evaluates two-hop [`LearnedRule`] chains over non-hypothesis base facts matching the query filter.
    ///
    /// # Arguments
    ///
    /// - `QueryFilter` - `(subject, relation, object, max_hops)` filter.
    /// - `&mut MatchTable` - Destination result map.
    fn expand_learned_rules(&self, filter: QueryFilter, results: &mut MatchTable) {
        let (subject, relation, object, _): QueryFilter = filter;
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        let by_rel: &BTreeSet<FactTriple> = self.get_facts_by_rel();
        for rule in self.get_rules().values() {
            let r1: u32 = rule.get_first_rel();
            let r2: u32 = rule.get_second_rel();
            let r3: u32 = rule.get_inferred_rel();
            if relation.is_some_and(|req: u32| req != r3) {
                continue;
            }
            let rule_conf: u64 = u64::from(rule.get_confidence_bps());
            let start_key: FactTriple = (r1, subject.unwrap_or(0), 0);
            let end_key: FactTriple = (r1, subject.unwrap_or(u32::MAX), u32::MAX);
            for &(_, x, y) in by_rel.range(start_key..=end_key) {
                if x == y {
                    continue;
                }
                let first: &SemanticFact = &facts[&(x, r1, y)];
                if first.get_status() == FactStatus::Hypothesis {
                    continue;
                }
                for (&(_, _, z), second) in facts.range((y, r2, 0)..=(y, r2, u32::MAX)) {
                    if object.is_some_and(|req: u32| req != z) {
                        continue;
                    }
                    if y == z || x == z || second.get_status() == FactStatus::Hypothesis {
                        continue;
                    }
                    let conf: u16 = ((u64::from(first.get_confidence_bps())
                        * u64::from(second.get_confidence_bps())
                        * rule_conf)
                        / RULE_CONF_DIVISOR)
                        .min(MAX_HYPOTHESIS_CONF_BPS) as u16;
                    Self::insert_match(
                        results,
                        RelationMatch::new(
                            x,
                            r3,
                            z,
                            conf,
                            FactStatus::Hypothesis,
                            2,
                            vec![(x, r1, y), (y, r2, z)],
                        ),
                    );
                }
            }
        }
    }
}
