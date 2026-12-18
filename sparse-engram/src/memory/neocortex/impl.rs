use super::*;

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
    /// - `EngramResult<Self>` - Empty neocortex or [`EngramError::InvalidConfig`].
    pub fn with_config(sdr_config: SdrConfig, config: NeocortexConfig) -> EngramResult<Self> {
        Self::validate_configs(&sdr_config, &config)?;
        Ok(Self::new_unchecked(sdr_config, config))
    }

    /// Creates an empty neocortex from already-validated configurations without re-checking invariants.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Validated fixed SDR geometry.
    /// - `NeocortexConfig` - Validated vigilance, support-capacity, concept-capacity, halving, and hop settings.
    #[inline]
    pub(crate) fn new_unchecked(sdr_config: SdrConfig, config: NeocortexConfig) -> Self {
        Self {
            index: InvertedBitIndex::with_width(sdr_config.get_width()),
            sdr_config,
            config,
            next_concept_id: 0,
            concepts: BTreeMap::new(),
            facts: BTreeMap::new(),
            bundled_facts: BTreeSet::new(),
            bundles: BTreeMap::new(),
            rules: BTreeMap::new(),
            inheritance_relations: BTreeSet::new(),
            transitive_relations: BTreeSet::new(),
        }
    }

    /// Restores a neocortex from a canonical snapshot, validating invariants and rebuilding prototypes, children, and the concept index.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Fixed SDR geometry enforced on concept support bits.
    /// - `NeocortexConfig` - Neocortical configuration invariants.
    /// - `NeocortexState` - Serialized snapshot; in-memory sparse bundles remain empty until [`Neocortex::rebuild_bundles`] is called.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Restored neocortex or a validation error.
    pub fn from_state(
        sdr_config: SdrConfig,
        config: NeocortexConfig,
        state: NeocortexState,
    ) -> EngramResult<Self> {
        Self::validate_configs(&sdr_config, &config)?;
        if state.get_concepts().len() > config.get_max_concepts() as usize {
            return Err(EngramError::CorruptData(ERR_TOO_MANY_CONCEPTS.to_string()));
        }
        let max_support: usize = usize::from(config.get_max_support_bits());
        let width: u16 = sdr_config.get_width();
        let target: u16 = sdr_config.get_target_active();
        let next_concept_id: u32 = state.get_next_concept_id();
        let mut concepts: BTreeMap<u32, ConceptAssembly> = BTreeMap::new();
        for raw in state.get_concepts() {
            let id: u32 = raw.get_id();
            if id >= next_concept_id {
                return Err(EngramError::CorruptData(
                    ERR_NEXT_CONCEPT_ID_TOO_SMALL.to_string(),
                ));
            }
            if raw.get_level() > MAX_CONCEPT_LEVEL {
                return Err(EngramError::CorruptData(ERR_INVALID_LEVEL.to_string()));
            }
            if raw.get_strength_bps() > BPS_SCALE {
                return Err(EngramError::CorruptData(
                    ERR_NEO_BPS_OUT_OF_RANGE.to_string(),
                ));
            }
            if concepts.contains_key(&id) {
                return Err(EngramError::CorruptData(ERR_DUPLICATE_CONCEPT.to_string()));
            }
            if raw.get_bit_support().len() > max_support {
                return Err(EngramError::CorruptData(
                    ERR_TOO_MANY_SUPPORT_BITS.to_string(),
                ));
            }
            Self::validate_support(raw.get_bit_support(), width)?;
            let prototype: Sdr = Self::build_prototype(width, target, raw.get_bit_support());
            let mut rebuilt: ConceptAssembly = raw.clone();
            rebuilt.set_prototype(prototype).set_child_ids(Vec::new());
            concepts.insert(id, rebuilt);
        }
        Self::rebuild_hierarchy_children(&mut concepts)?;
        let mut index: InvertedBitIndex = InvertedBitIndex::with_width(width);
        for (&id, concept) in &concepts {
            index.insert(id, concept.get_prototype());
        }
        let mut facts: BTreeMap<FactTriple, SemanticFact> = BTreeMap::new();
        for &fact in state.get_facts() {
            if fact.get_confidence_bps() > BPS_SCALE {
                return Err(EngramError::CorruptData(
                    ERR_NEO_BPS_OUT_OF_RANGE.to_string(),
                ));
            }
            let key: FactTriple = (fact.get_subject(), fact.get_relation(), fact.get_object());
            if facts.insert(key, fact).is_some() {
                return Err(EngramError::CorruptData(ERR_DUPLICATE_FACT.to_string()));
            }
        }
        let mut rules: BTreeMap<RuleKey, LearnedRule> = BTreeMap::new();
        for &rule in state.get_rules() {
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
            facts,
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

    /// Clears and rebuilds all in-memory per-relation sparse block-code bundles from stored facts.
    ///
    /// # Arguments
    ///
    /// - `F` - Deterministic resolver mapping a symbol identifier to its optional SDR.
    pub fn rebuild_bundles<F>(&mut self, resolve_sdr: F)
    where
        F: Fn(u32) -> Option<Sdr>,
    {
        self.get_mut_bundles().clear();
        self.get_mut_bundled_facts().clear();
        let width: u16 = self.get_sdr_config().get_width();
        let block_size: u16 = self.get_sdr_config().get_block_size();
        let keys: Vec<FactTriple> = self.get_facts().keys().copied().collect();
        for key in keys {
            let (subject, relation, object): FactTriple = key;
            if let (Some(s_sdr), Some(o_sdr)) = (resolve_sdr(subject), resolve_sdr(object))
                && s_sdr.get_width() == width
                && o_sdr.get_width() == width
                && !s_sdr.is_empty()
                && !o_sdr.is_empty()
            {
                let bound: Sdr = s_sdr.bind(&o_sdr.permute_blocks(1, block_size), block_size);
                if !bound.is_empty() {
                    self.get_mut_bundles()
                        .entry(relation)
                        .or_insert_with(|| SparseBundle::with_width(width))
                        .add(&bound);
                    self.get_mut_bundled_facts().insert(key);
                }
            }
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

    /// Classifies `query` against labelled L0 assemblies, deduplicating multimodal sub-prototypes by label.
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
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps(query);
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let mut best_by_label: BTreeMap<u32, ConceptMatch> = BTreeMap::new();
        for hit in overlaps {
            let assembly: &ConceptAssembly = &concepts[&hit.get_id()];
            if assembly.get_level() == 0
                && let Some(label_id) = assembly.try_get_label_id()
            {
                let score_bps: u16 = Self::score_concept(assembly, query, hit.get_overlap());
                let cand: ConceptMatch =
                    ConceptMatch::new(assembly.get_id(), Some(label_id), 0, score_bps);
                let replace: bool = match best_by_label.get(&label_id) {
                    None => true,
                    Some(prev) => {
                        (Reverse(score_bps), assembly.get_id())
                            < (Reverse(prev.get_score_bps()), prev.get_concept_id())
                    }
                };
                if replace {
                    best_by_label.insert(label_id, cand);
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
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps(query);
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let mut matches: Vec<ConceptMatch> = Vec::new();
        for hit in overlaps {
            let assembly: &ConceptAssembly = &concepts[&hit.get_id()];
            let score_bps: u16 = Self::score_concept(assembly, query, hit.get_overlap());
            if score_bps >= min_score_bps {
                matches.push(ConceptMatch::new(
                    assembly.get_id(),
                    assembly.try_get_label_id(),
                    assembly.get_level(),
                    score_bps,
                ));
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

    /// Inserts a new semantic fact or upgrades an existing triple without double-adding to its sparse bundle.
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
        let status: FactStatus = *input.get_status();
        let inserted: bool = if let Some(existing) = self.get_mut_facts().get_mut(&key) {
            if status.priority_rank() > existing.get_status().priority_rank() {
                existing.set_status(status);
            }
            let next_support: u32 = existing.get_support().saturating_add(1);
            let next_conf: u16 = existing.get_confidence_bps().max(confidence_bps);
            existing
                .set_support(next_support)
                .set_confidence_bps(next_conf);
            false
        } else {
            let fact: SemanticFact =
                SemanticFact::new(subject, relation, object, confidence_bps, 1, status);
            self.get_mut_facts().insert(key, fact);
            true
        };
        if !self.get_bundled_facts().contains(&key)
            && let (Some(s_sdr), Some(o_sdr)) = (
                input.try_get_subject_sdr().as_ref(),
                input.try_get_object_sdr().as_ref(),
            )
        {
            self.add_fact_to_bundle(key, s_sdr, o_sdr);
        }
        inserted
    }

    /// Removes a semantic fact and subtracts its bound contribution from the relation sparse bundle when provided.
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
        if self.get_mut_facts().remove(&key).is_none() {
            return false;
        }
        if self.get_mut_bundled_facts().remove(&key)
            && let (Some(s_sdr), Some(o_sdr)) = (subject_sdr, object_sdr)
        {
            let width: u16 = self.get_sdr_config().get_width();
            let block_size: u16 = self.get_sdr_config().get_block_size();
            if s_sdr.get_width() == width && o_sdr.get_width() == width {
                let bound: Sdr = s_sdr.bind(&o_sdr.permute_blocks(1, block_size), block_size);
                if !bound.is_empty() {
                    let mut remove_bundle: bool = false;
                    self.get_mut_bundles().entry(relation).and_modify(
                        |bundle: &mut SparseBundle| {
                            bundle.remove(&bound);
                            remove_bundle = bundle.entry_count() == 0;
                        },
                    );
                    if remove_bundle {
                        let _: Option<SparseBundle> = self.get_mut_bundles().remove(&relation);
                    }
                }
            }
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
        let filter: QueryFilter = (subject, relation, object, max_hops);
        let mut results: MatchTable = MatchTable::new();
        for fact in self.get_facts().values() {
            if Self::matches_filter(fact, subject, relation, object) {
                let triple: FactTriple =
                    (fact.get_subject(), fact.get_relation(), fact.get_object());
                Self::insert_match(
                    &mut results,
                    RelationMatch::new(
                        triple.0,
                        triple.1,
                        triple.2,
                        fact.get_confidence_bps(),
                        *fact.get_status(),
                        1,
                        vec![triple],
                    ),
                );
            }
        }
        if max_hops >= 2 {
            let qindex: QueryIndex = self.build_query_index();
            self.expand_inheritance(&qindex, filter, &mut results);
            self.expand_transitive(&qindex, filter, &mut results);
            self.expand_learned_rules(&qindex, filter, &mut results);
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
    /// - `u16` - Bundle support score in basis points (`0..=10_000`).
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
                let status: FactStatus = ab.get_status().combine_path(*cd.get_status());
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
                let status: FactStatus = ba.get_status().combine_path(*dc.get_status());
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
        let merged: u32 = self.merge_same_label_l0(sleep.get_merge_similarity_bps());
        let l1_created: u32 = self.abstract_level(0, sleep.get_l1_vigilance_bps());
        let l2_created: u32 = self.abstract_level(1, sleep.get_l2_vigilance_bps());
        HierarchyReport::new(merged, l1_created.saturating_add(l2_created))
    }

    /// Induces two-hop Horn rules from observed/consolidated triangles, emits novel hypotheses, and prunes weak ones.
    ///
    /// # Arguments
    ///
    /// - `RuleInductionParams` - Support, precision, emission cap, and minimum hypothesis confidence thresholds.
    /// - `F` - Deterministic resolver mapping symbol identifiers to optional SDRs for updating sparse bundles.
    ///
    /// # Returns
    ///
    /// - `InferenceReport` - Counts of newly induced rules, created hypotheses, and pruned hypotheses.
    pub fn induce_rules_and_hypotheses<F>(
        &mut self,
        params: RuleInductionParams,
        resolve_sdr: F,
    ) -> InferenceReport
    where
        F: Fn(u32) -> Option<Sdr>,
    {
        let base_facts: Vec<SemanticFact> = self
            .get_facts()
            .values()
            .copied()
            .filter(|f: &SemanticFact| f.get_status() != &FactStatus::Hypothesis)
            .collect();
        let mut by_sub: NodeFactIndex = NodeFactIndex::new();
        let mut by_sub_rel: PairRelIndex = PairRelIndex::new();
        let mut by_rel: NodeFactIndex = NodeFactIndex::new();
        for &fact in &base_facts {
            by_sub.entry(fact.get_subject()).or_default().push(fact);
            by_sub_rel
                .entry((fact.get_subject(), fact.get_relation()))
                .or_default()
                .push((
                    fact.get_object(),
                    fact.get_confidence_bps(),
                    *fact.get_status(),
                ));
            by_rel.entry(fact.get_relation()).or_default().push(fact);
        }
        let mut two_hop_pairs: RulePairMap = RulePairMap::new();
        for &first in &base_facts {
            let x: u32 = first.get_subject();
            let r1: u32 = first.get_relation();
            let y: u32 = first.get_object();
            if x == y {
                continue;
            }
            if let Some(next_facts) = by_sub.get(&y) {
                for &second in next_facts {
                    let r2: u32 = second.get_relation();
                    let z: u32 = second.get_object();
                    if y == z || x == z {
                        continue;
                    }
                    two_hop_pairs.entry((r1, r2)).or_default().insert((x, z));
                }
            }
        }
        let min_support: u32 = params.get_min_support();
        let min_precision: u16 = params.get_min_precision_bps();
        let mut rules_induced: u32 = 0;
        for ((r1, r2), pairs) in &two_hop_pairs {
            let total: u32 = pairs.len() as u32;
            if total < min_support {
                continue;
            }
            let mut r3_counts: BTreeMap<u32, u32> = BTreeMap::new();
            for &(x, z) in pairs {
                for &direct in &by_sub[&x] {
                    if direct.get_object() == z {
                        let entry: &mut u32 = r3_counts.entry(direct.get_relation()).or_insert(0);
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
                let rule: LearnedRule = LearnedRule::new(*r1, *r2, r3, support, precision_bps);
                if self.get_mut_rules().insert(key, rule).is_none() {
                    rules_induced = rules_induced.saturating_add(1);
                }
            }
        }
        let min_hyp: u16 = params.get_min_hypothesis_bps();
        let all_rules: Vec<LearnedRule> = self.get_rules().values().copied().collect();
        let mut candidates: BTreeMap<FactTriple, u16> = BTreeMap::new();
        for rule in all_rules {
            let Some(first_list) = by_rel.get(&rule.get_first_rel()) else {
                continue;
            };
            let rule_conf: u64 = u64::from(rule.get_confidence_bps());
            for &first in first_list {
                let x: u32 = first.get_subject();
                let y: u32 = first.get_object();
                if x == y {
                    continue;
                }
                let Some(seconds) = by_sub_rel.get(&(y, rule.get_second_rel())) else {
                    continue;
                };
                for &(z, c2, _) in seconds {
                    if y == z || x == z {
                        continue;
                    }
                    let triple: FactTriple = (x, rule.get_inferred_rel(), z);
                    if self.get_facts().contains_key(&triple) {
                        continue;
                    }
                    let conf: u16 =
                        ((u64::from(first.get_confidence_bps()) * u64::from(c2) * rule_conf)
                            / RULE_CONF_DIVISOR)
                            .min(MAX_HYPOTHESIS_CONF_BPS) as u16;
                    if conf < min_hyp {
                        continue;
                    }
                    let entry: &mut u16 = candidates.entry(triple).or_insert(0);
                    *entry = (*entry).max(conf);
                }
            }
        }
        let mut ranked: Vec<(FactTriple, u16)> = candidates.into_iter().collect();
        ranked.sort_unstable_by_key(|&((x, r3, z), conf): &(FactTriple, u16)| {
            (Reverse(conf), x, r3, z)
        });
        ranked.truncate(params.get_max_new() as usize);
        let mut hypotheses_created: u32 = 0;
        for ((x, r3, z), conf) in ranked {
            let s_sdr: Option<Sdr> = resolve_sdr(x);
            let o_sdr: Option<Sdr> = resolve_sdr(z);
            let _: bool = self.record_fact(FactInput::new(
                x,
                r3,
                z,
                s_sdr,
                o_sdr,
                conf,
                FactStatus::Hypothesis,
            ));
            hypotheses_created = hypotheses_created.saturating_add(1);
        }
        let to_prune: Vec<FactTriple> = self
            .get_facts()
            .values()
            .filter(|f: &&SemanticFact| {
                f.get_status() == &FactStatus::Hypothesis && f.get_confidence_bps() < min_hyp
            })
            .map(|f: &SemanticFact| (f.get_subject(), f.get_relation(), f.get_object()))
            .collect();
        let width: u16 = self.get_sdr_config().get_width();
        let block_size: u16 = self.get_sdr_config().get_block_size();
        let mut hypotheses_pruned: u32 = 0;
        for key in to_prune {
            let _: Option<SemanticFact> = self.get_mut_facts().remove(&key);
            if self.get_mut_bundled_facts().remove(&key)
                && let (Some(s_sdr), Some(o_sdr)) = (resolve_sdr(key.0), resolve_sdr(key.2))
                && s_sdr.get_width() == width
                && o_sdr.get_width() == width
            {
                let bound: Sdr = s_sdr.bind(&o_sdr.permute_blocks(1, block_size), block_size);
                let mut remove_bundle: bool = false;
                self.get_mut_bundles()
                    .entry(key.1)
                    .and_modify(|bundle: &mut SparseBundle| {
                        bundle.remove(&bound);
                        remove_bundle = bundle.get_entry_count() == 0;
                    });
                if remove_bundle {
                    self.get_mut_bundles().remove(&key.1);
                }
            }
            hypotheses_pruned = hypotheses_pruned.saturating_add(1);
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
        let mut bytes: usize = size_of::<Self>() + self.get_index().estimated_ram_bytes();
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
        let mut hypothesis_count: u32 = 0;
        for fact in self.get_facts().values() {
            if fact.get_status() == &FactStatus::Hypothesis {
                hypothesis_count = hypothesis_count.saturating_add(1);
            }
        }
        bytes += self.get_facts().len()
            * (size_of::<FactTriple>() + size_of::<SemanticFact>() + NEO_BTREE_OVERHEAD);
        bytes += self.get_bundled_facts().len() * (size_of::<FactTriple>() + NEO_BTREE_OVERHEAD);
        for bundle in self.get_bundles().values() {
            bytes += size_of::<u32>() + bundle.estimated_ram_bytes() + NEO_BTREE_OVERHEAD;
        }
        bytes += self.get_rules().len()
            * (size_of::<RuleKey>() + size_of::<LearnedRule>() + NEO_BTREE_OVERHEAD);
        bytes += (self.get_inheritance_relations().len() + self.get_transitive_relations().len())
            * (size_of::<u32>() + NEO_BTREE_OVERHEAD);
        let mut stats: NeocortexStats = NeocortexStats::default();
        stats
            .set_concept_count(self.get_concepts().len() as u32)
            .set_l0_count(l0)
            .set_l1_count(l1)
            .set_l2_count(l2)
            .set_fact_count(self.get_facts().len() as u32)
            .set_hypothesis_count(hypothesis_count)
            .set_rule_count(self.get_rules().len() as u32)
            .set_bundle_count(self.get_bundles().len() as u32)
            .set_estimated_ram_bytes(bytes);
        stats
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
    /// - `EngramResult<()>` - `Ok(())` or [`EngramError::InvalidConfig`].
    fn validate_configs(sdr: &SdrConfig, cfg: &NeocortexConfig) -> EngramResult<()> {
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
    /// - `EngramResult<()>` - `Ok(())` or validation error.
    fn validate_support(support: &[BitWeight], width: u16) -> EngramResult<()> {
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
    /// - `EngramResult<()>` - `Ok(())` or validation error.
    fn rebuild_hierarchy_children(
        concepts: &mut BTreeMap<u32, ConceptAssembly>,
    ) -> EngramResult<()> {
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

    /// Builds the top-`target_active` prototype SDR from a weighted support list, breaking ties by lowest bit.
    ///
    /// # Arguments
    ///
    /// - `u16` - Fixed SDR width `N`.
    /// - `u16` - Maximum active bit count `W`.
    /// - `&[BitWeight]` - Weighted bit support entries.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Canonical sorted prototype SDR.
    fn build_prototype(width: u16, target_active: u16, support: &[BitWeight]) -> Sdr {
        let mut ranked: Vec<BitWeight> = support.to_vec();
        ranked.sort_unstable_by_key(|bw: &BitWeight| (Reverse(bw.get_weight()), bw.get_bit()));
        ranked.truncate(usize::from(target_active));
        let mut bits: Vec<u16> = ranked
            .into_iter()
            .map(|bw: BitWeight| bw.get_bit())
            .collect();
        bits.sort_unstable();
        bits.dedup();
        Sdr::from_bits(width, bits).unwrap_or_else(|_| Sdr::empty(width))
    }

    /// Halves all support weights when any reaches `halve_threshold`, drops zeros, trims to capacity, and sorts by bit.
    ///
    /// # Arguments
    ///
    /// - `BTreeMap<u16, u16>` - Accumulated bit-to-weight map.
    /// - `u8` - Threshold triggering `w / 2` halving across all weights.
    /// - `u16` - Maximum number of retained support entries.
    ///
    /// # Returns
    ///
    /// - `Vec<BitWeight>` - Normalized sorted support list.
    fn normalize_support(
        weights: BTreeMap<u16, u16>,
        halve_threshold: u8,
        max_support_bits: u16,
    ) -> Vec<BitWeight> {
        let threshold: u16 = u16::from(halve_threshold);
        let should_halve: bool = weights.values().any(|w: &u16| *w >= threshold);
        let mut entries: Vec<BitWeight> = weights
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
            entries.sort_unstable_by_key(|bw: &BitWeight| (Reverse(bw.get_weight()), bw.get_bit()));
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
    /// - `&ConceptAssembly` - Candidate assembly.
    /// - `&Sdr` - Query sparse representation.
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
            if qb == sb {
                dot += u64::from(support[j].get_weight());
                i += 1;
                j += 1;
            } else if qb < sb {
                i += 1;
            } else {
                j += 1;
            }
        }
        let raw_top_sum: u64 = if support.len() <= query_len {
            support
                .iter()
                .map(|bw: &BitWeight| u64::from(bw.get_weight()))
                .sum()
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
        let top_sum: u64 = raw_top_sum.max(1);
        let support_bps: u64 = ((dot * u64::from(BPS_SCALE)) / top_sum).min(u64::from(BPS_SCALE));
        let proto_denom: u64 = (assembly.get_prototype().len().max(query_len) as u64).max(1);
        let proto_bps: u64 = (u64::from(proto_overlap) * u64::from(BPS_SCALE)) / proto_denom;
        let combined: u64 = (support_bps * SUPPORT_WEIGHT_BPS + proto_bps * PROTO_WEIGHT_BPS)
            / u64::from(BPS_SCALE);
        combined.min(u64::from(BPS_SCALE)) as u16
    }

    /// Finds the best matching L0 assembly meeting `vigilance_bps`, optionally restricted to a specific label.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Input sparse pattern.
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
        let min_overlap: u32 = ((u64::from(vigilance_bps) * (pattern_len as u64))
            .div_ceil(u64::from(BPS_SCALE)))
        .max(1) as u32;
        let overlaps: Vec<BitOverlap> = self.get_index().query_overlaps_min(pattern, min_overlap);
        let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
        let mut best: Option<(u16, u32)> = None;
        for hit in overlaps {
            let assembly: &ConceptAssembly = &concepts[&hit.get_id()];
            if assembly.get_level() != 0 {
                continue;
            }
            if let Some(required) = label_filter
                && assembly.try_get_label_id() != Some(required)
            {
                continue;
            }
            let denom: u64 = (assembly.get_prototype().len().max(pattern_len) as u64).max(1);
            let sim: u16 = ((u64::from(hit.get_overlap()) * u64::from(BPS_SCALE)) / denom) as u16;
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

    /// Absorbs `pattern` into an existing concept assembly, updating support, prototype, and index.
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
        let mut new_proto: Sdr = self.get_concepts()[&id].get_prototype().clone();
        self.get_mut_index().remove(id, &new_proto);
        self.get_mut_concepts()
            .entry(id)
            .and_modify(|concept: &mut ConceptAssembly| {
                let mut weights: BTreeMap<u16, u16> = BTreeMap::new();
                for bw in concept.get_bit_support() {
                    weights.insert(bw.get_bit(), u16::from(bw.get_weight()));
                }
                for &bit in pattern.get_bits() {
                    let entry: &mut u16 = weights.entry(bit).or_insert(0);
                    *entry = entry.saturating_add(1);
                }
                let support: Vec<BitWeight> =
                    Self::normalize_support(weights, halve_threshold, max_support);
                let proto: Sdr = Self::build_prototype(width, target, &support);
                let next_members: u32 = concept.get_member_count().saturating_add(1);
                let next_acts: u32 = concept.get_activation_count().saturating_add(1);
                let next_strength: u16 = Self::compute_strength(next_members);
                concept
                    .set_bit_support(support)
                    .set_prototype(proto.clone())
                    .set_member_count(next_members)
                    .set_activation_count(next_acts)
                    .set_strength_bps(next_strength);
                if concept.try_get_label_id().is_none() && label_hint.is_some() {
                    concept.set_label_id(label_hint);
                }
                new_proto = proto;
            });
        self.get_mut_index().insert(id, &new_proto);
    }

    /// Mints a new L0 concept assembly, enforcing `max_concepts` via same-label fallback or weakest-concept eviction.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Initial active pattern.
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
            && let Some(fallback_id) = self.find_best_l0(pattern, Some(label), 0)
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
        let mut weights: BTreeMap<u16, u16> = BTreeMap::new();
        for &bit in pattern.get_bits() {
            weights.insert(bit, 1);
        }
        let support: Vec<BitWeight> =
            Self::normalize_support(weights, halve_threshold, max_support);
        let proto: Sdr = Self::build_prototype(width, target, &support);
        let mut concept: ConceptAssembly = ConceptAssembly::default();
        concept
            .set_id(id)
            .set_level(0)
            .set_label_id(label_id)
            .set_prototype(proto.clone())
            .set_bit_support(support)
            .set_member_count(1)
            .set_activation_count(1)
            .set_strength_bps(Self::compute_strength(1));
        self.get_mut_index().insert(id, &proto);
        self.get_mut_concepts().insert(id, concept);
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

    /// Evicts the weakest leaf-preferred concept assembly and cleans up parent/child and index references.
    fn evict_weakest_concept(&mut self) {
        let victim: u32 = self
            .get_concepts()
            .values()
            .min_by_key(|c: &&ConceptAssembly| {
                (
                    !c.get_child_ids().is_empty(),
                    c.get_strength_bps(),
                    c.get_activation_count(),
                    c.get_member_count(),
                    c.get_id(),
                )
            })
            .map_or(0, |c: &ConceptAssembly| c.get_id());
        self.remove_concept_internal(victim);
    }

    /// Removes an existing leaf concept assembly, updating the inverted index and its parent's `child_ids`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Leaf concept identifier to remove.
    fn remove_concept_internal(&mut self, id: u32) {
        let _: bool =
            self.get_mut_concepts()
                .remove(&id)
                .is_some_and(|removed: ConceptAssembly| {
                    self.get_mut_index().remove(id, removed.get_prototype());
                    if let Some(parent_id) = removed.try_get_parent_id() {
                        self.get_mut_concepts().entry(parent_id).and_modify(
                            |parent: &mut ConceptAssembly| {
                                parent.get_mut_child_ids().retain(|cid: &u32| *cid != id);
                            },
                        );
                    }
                    true
                });
    }

    /// Repeatedly merges the highest-similarity same-label L0 pair meeting `merge_similarity_bps`.
    ///
    /// # Arguments
    ///
    /// - `u16` - Minimum prototype similarity in basis points to merge two same-label L0 assemblies.
    ///
    /// # Returns
    ///
    /// - `u32` - Total number of merges performed.
    fn merge_same_label_l0(&mut self, merge_similarity_bps: u16) -> u32 {
        let mut merged: u32 = 0;
        loop {
            let mut by_label: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
            for concept in self.get_concepts().values() {
                if concept.get_level() == 0
                    && let Some(label) = concept.try_get_label_id()
                {
                    by_label.entry(label).or_default().push(concept.get_id());
                }
            }
            let concepts: &BTreeMap<u32, ConceptAssembly> = self.get_concepts();
            let mut best_pair: Option<(u16, u32, u32)> = None;
            for ids in by_label.values() {
                for i in 0..ids.len() {
                    for j in (i + 1)..ids.len() {
                        let a: u32 = ids[i];
                        let b: u32 = ids[j];
                        let sim: u16 = concepts[&a]
                            .get_prototype()
                            .similarity_bps(concepts[&b].get_prototype());
                        if sim < merge_similarity_bps {
                            continue;
                        }
                        let replace: bool = match best_pair {
                            None => true,
                            Some((bs, ba, bb)) => (Reverse(sim), a, b) < (Reverse(bs), ba, bb),
                        };
                        if replace {
                            best_pair = Some((sim, a, b));
                        }
                    }
                }
            }
            let Some((_, keep_id, drop_id)) = best_pair else {
                break;
            };
            self.merge_concept_pair(keep_id, drop_id);
            merged = merged.saturating_add(1);
        }
        merged
    }

    /// Merges `drop_id` into `keep_id` and removes `drop_id` from storage and parent links.
    ///
    /// # Arguments
    ///
    /// - `u32` - Surviving concept identifier.
    /// - `u32` - Concept identifier to fold into `keep_id` and delete.
    fn merge_concept_pair(&mut self, keep_id: u32, drop_id: u32) {
        let dropped: ConceptAssembly = self.get_concepts()[&drop_id].clone();
        let mut new_proto: Sdr = self.get_concepts()[&keep_id].get_prototype().clone();
        let width: u16 = self.get_sdr_config().get_width();
        let target: u16 = self.get_sdr_config().get_target_active();
        let halve_threshold: u8 = self.get_config().get_weight_halve_threshold();
        let max_support: u16 = self.get_config().get_max_support_bits();
        self.remove_concept_internal(drop_id);
        self.get_mut_index().remove(keep_id, &new_proto);
        self.get_mut_concepts()
            .entry(keep_id)
            .and_modify(|keep: &mut ConceptAssembly| {
                let mut weights: BTreeMap<u16, u16> = BTreeMap::new();
                for bw in keep.get_bit_support() {
                    weights.insert(bw.get_bit(), u16::from(bw.get_weight()));
                }
                for bw in dropped.get_bit_support() {
                    let entry: &mut u16 = weights.entry(bw.get_bit()).or_insert(0);
                    *entry = entry.saturating_add(u16::from(bw.get_weight()));
                }
                let support: Vec<BitWeight> =
                    Self::normalize_support(weights, halve_threshold, max_support);
                let proto: Sdr = Self::build_prototype(width, target, &support);
                let next_members: u32 = keep
                    .get_member_count()
                    .saturating_add(dropped.get_member_count());
                let next_acts: u32 = keep
                    .get_activation_count()
                    .saturating_add(dropped.get_activation_count());
                let next_strength: u16 = Self::compute_strength(next_members);
                keep.set_bit_support(support)
                    .set_prototype(proto.clone())
                    .set_member_count(next_members)
                    .set_activation_count(next_acts)
                    .set_strength_bps(next_strength);
                new_proto = proto;
            });
        self.get_mut_index().insert(keep_id, &new_proto);
    }

    /// Attaches orphan concepts at `child_level` to existing parents at `child_level + 1` or clusters pairs into new parents.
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
        let orphans: Vec<u32> = self
            .get_concepts()
            .values()
            .filter(|c: &&ConceptAssembly| {
                c.get_level() == child_level && c.try_get_parent_id().is_none()
            })
            .map(|c: &ConceptAssembly| c.get_id())
            .collect();
        let mut unassigned: Vec<u32> = Vec::new();
        for orphan_id in orphans {
            let orphan_proto: Sdr = self.get_concepts()[&orphan_id].get_prototype().clone();
            let best_parent: Option<u32> = self
                .get_concepts()
                .values()
                .filter(|c: &&ConceptAssembly| c.get_level() == parent_level)
                .filter_map(|p: &ConceptAssembly| {
                    let sim: u16 = p.get_prototype().similarity_bps(&orphan_proto);
                    if sim >= vigilance_bps {
                        Some((sim, p.get_id()))
                    } else {
                        None
                    }
                })
                .min_by_key(|&(sim, pid): &(u16, u32)| (Reverse(sim), pid))
                .map(|(_, pid): (u16, u32)| pid);
            if let Some(parent_id) = best_parent {
                self.attach_child_to_parent(orphan_id, parent_id);
            } else {
                unassigned.push(orphan_id);
            }
        }
        let max_concepts: usize = self.get_config().get_max_concepts() as usize;
        let mut consumed: BTreeSet<u32> = BTreeSet::new();
        let mut created: u32 = 0;
        for i in 0..unassigned.len() {
            if self.get_concepts().len() >= max_concepts {
                break;
            }
            let seed_id: u32 = unassigned[i];
            if consumed.contains(&seed_id) {
                continue;
            }
            let seed_proto: Sdr = self.get_concepts()[&seed_id].get_prototype().clone();
            let mut cluster: Vec<u32> = vec![seed_id];
            for &other_id in &unassigned[(i + 1)..] {
                if consumed.contains(&other_id) {
                    continue;
                }
                let other: &ConceptAssembly = &self.get_concepts()[&other_id];
                if seed_proto.similarity_bps(other.get_prototype()) >= vigilance_bps {
                    cluster.push(other_id);
                }
            }
            if cluster.len() < 2 {
                continue;
            }
            let Some(parent_id) = self.allocate_concept_id() else {
                break;
            };
            self.create_parent_cluster(parent_id, parent_level, &cluster);
            for cid in cluster {
                consumed.insert(cid);
            }
            created = created.saturating_add(1);
        }
        created
    }

    /// Attaches an orphan concept to an existing higher-level parent and absorbs its prototype.
    ///
    /// # Arguments
    ///
    /// - `u32` - Child concept identifier.
    /// - `u32` - Parent concept identifier.
    fn attach_child_to_parent(&mut self, child_id: u32, parent_id: u32) {
        let child_proto: Sdr = self.get_concepts()[&child_id].get_prototype().clone();
        self.get_mut_concepts()
            .entry(child_id)
            .and_modify(|child: &mut ConceptAssembly| {
                child.set_parent_id(Some(parent_id));
            });
        self.get_mut_concepts()
            .entry(parent_id)
            .and_modify(|parent: &mut ConceptAssembly| {
                let children: &mut Vec<u32> = parent.get_mut_child_ids();
                let pos: usize = children.partition_point(|cid: &u32| *cid < child_id);
                children.insert(pos, child_id);
            });
        self.absorb_into_concept(parent_id, &child_proto, None);
    }

    /// Creates a new parent assembly at `parent_level` spanning the given child concept identifiers.
    ///
    /// # Arguments
    ///
    /// - `u32` - Pre-allocated parent concept identifier.
    /// - `u8` - Hierarchy level of the new parent (`1` or `2`).
    /// - `&[u32]` - Sorted child concept identifiers (`len >= 2`).
    fn create_parent_cluster(&mut self, parent_id: u32, parent_level: u8, cluster: &[u32]) {
        let width: u16 = self.get_sdr_config().get_width();
        let target: u16 = self.get_sdr_config().get_target_active();
        let halve_threshold: u8 = self.get_config().get_weight_halve_threshold();
        let max_support: u16 = self.get_config().get_max_support_bits();
        let mut weights: BTreeMap<u16, u16> = BTreeMap::new();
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
            for &bit in child.get_prototype().get_bits() {
                let entry: &mut u16 = weights.entry(bit).or_insert(0);
                *entry = entry.saturating_add(1);
            }
        }
        let support: Vec<BitWeight> =
            Self::normalize_support(weights, halve_threshold, max_support);
        let proto: Sdr = Self::build_prototype(width, target, &support);
        let mut child_ids: Vec<u32> = cluster.to_vec();
        child_ids.sort_unstable();
        let members: u32 = child_ids.len() as u32;
        let mut parent: ConceptAssembly = ConceptAssembly::default();
        parent
            .set_id(parent_id)
            .set_level(parent_level)
            .set_label_id(if uniform_label { shared_label } else { None })
            .set_prototype(proto.clone())
            .set_bit_support(support)
            .set_member_count(members)
            .set_child_ids(child_ids)
            .set_activation_count(members)
            .set_strength_bps(Self::compute_strength(members));
        self.get_mut_index().insert(parent_id, &proto);
        self.get_mut_concepts().insert(parent_id, parent);
        for &cid in cluster {
            self.get_mut_concepts()
                .entry(cid)
                .and_modify(|child: &mut ConceptAssembly| {
                    child.set_parent_id(Some(parent_id));
                });
        }
    }

    /// Binds `s_sdr ⊗ π_1(o_sdr)` and adds it to the relation's sparse bundle when geometry matches.
    ///
    /// # Arguments
    ///
    /// - `FactTriple` - Canonical `(subject, relation, object)` key.
    /// - `&Sdr` - Subject SDR.
    /// - `&Sdr` - Object SDR.
    fn add_fact_to_bundle(&mut self, key: FactTriple, s_sdr: &Sdr, o_sdr: &Sdr) {
        let width: u16 = self.get_sdr_config().get_width();
        let block_size: u16 = self.get_sdr_config().get_block_size();
        if s_sdr.get_width() != width
            || o_sdr.get_width() != width
            || s_sdr.is_empty()
            || o_sdr.is_empty()
        {
            return;
        }
        let bound: Sdr = s_sdr.bind(&o_sdr.permute_blocks(1, block_size), block_size);
        if !bound.is_empty() {
            self.get_mut_bundles()
                .entry(key.1)
                .or_insert_with(|| SparseBundle::with_width(width))
                .add(&bound);
            self.get_mut_bundled_facts().insert(key);
        }
    }

    /// Checks whether a semantic fact satisfies optional `(subject, relation, object)` filters.
    ///
    /// # Arguments
    ///
    /// - `&SemanticFact` - Fact to test.
    /// - `Option<u32>` - Optional subject filter.
    /// - `Option<u32>` - Optional relation filter.
    /// - `Option<u32>` - Optional object filter.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if every `Some` filter matches the fact.
    #[inline(always)]
    fn matches_filter(
        fact: &SemanticFact,
        subject: Option<u32>,
        relation: Option<u32>,
        object: Option<u32>,
    ) -> bool {
        subject.is_none_or(|s: u32| fact.get_subject() == s)
            && relation.is_none_or(|r: u32| fact.get_relation() == r)
            && object.is_none_or(|o: u32| fact.get_object() == o)
    }

    /// Builds deterministic adjacency indices over all stored semantic facts.
    ///
    /// # Returns
    ///
    /// - `QueryIndex` - Indexed view of stored facts.
    fn build_query_index(&self) -> QueryIndex {
        let mut by_sub: NodeFactIndex = NodeFactIndex::new();
        let mut by_obj: NodeFactIndex = NodeFactIndex::new();
        let mut by_sub_rel: PairRelIndex = PairRelIndex::new();
        let mut by_obj_rel: PairRelIndex = PairRelIndex::new();
        let mut by_rel: NodeFactIndex = NodeFactIndex::new();
        for &fact in self.get_facts().values() {
            let s: u32 = fact.get_subject();
            let r: u32 = fact.get_relation();
            let o: u32 = fact.get_object();
            let conf: u16 = fact.get_confidence_bps();
            let status: FactStatus = *fact.get_status();
            by_sub.entry(s).or_default().push(fact);
            by_obj.entry(o).or_default().push(fact);
            by_sub_rel
                .entry((s, r))
                .or_default()
                .push((o, conf, status));
            by_obj_rel
                .entry((o, r))
                .or_default()
                .push((s, conf, status));
            by_rel.entry(r).or_default().push(fact);
        }
        QueryIndex {
            by_sub,
            by_obj,
            by_sub_rel,
            by_obj_rel,
            by_rel,
        }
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
            results.insert(key, candidate);
        }
    }

    /// Scales two basis-point confidences together with one hop decay factor.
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
        scaled.min(u64::from(BPS_SCALE)) as u16
    }

    /// Expands cycle-safe inheritance queries over `inheritance_relations` for any wildcard filter.
    ///
    /// # Arguments
    ///
    /// - `&QueryIndex` - Prebuilt adjacency index.
    /// - `QueryFilter` - `(subject, relation, object, max_hops)` filter.
    /// - `&mut MatchTable` - Destination result map.
    fn expand_inheritance(
        &self,
        qindex: &QueryIndex,
        filter: QueryFilter,
        results: &mut MatchTable,
    ) {
        let inh_rels: &BTreeSet<u32> = self.get_inheritance_relations();
        if inh_rels.is_empty() {
            return;
        }
        let (subject, relation, object, max_hops): QueryFilter = filter;
        if let Some(start) = subject {
            self.inherit_forward(qindex, start, relation, object, max_hops, results);
            return;
        }
        if let Some(target_obj) = object {
            let Some(incoming) = qindex.get_by_obj().get(&target_obj) else {
                return;
            };
            for &fact in incoming {
                if relation.is_some_and(|r: u32| fact.get_relation() != r) {
                    continue;
                }
                self.inherit_backward(qindex, fact, max_hops, results);
            }
            return;
        }
        let mut roots: BTreeSet<u32> = BTreeSet::new();
        for &rel in inh_rels {
            if let Some(list) = qindex.get_by_rel().get(&rel) {
                for &fact in list {
                    roots.insert(fact.get_subject());
                }
            }
        }
        for root in roots {
            self.inherit_forward(qindex, root, relation, None, max_hops, results);
        }
    }

    /// Runs cycle-safe forward BFS from `start` over inheritance edges and collects ancestor attributes.
    ///
    /// # Arguments
    ///
    /// - `&QueryIndex` - Prebuilt adjacency index.
    /// - `u32` - Starting descendant subject identifier.
    /// - `Option<u32>` - Optional target relation filter.
    /// - `Option<u32>` - Optional target object filter.
    /// - `u8` - Total maximum hop depth (including the final attribute edge).
    /// - `&mut MatchTable` - Destination result map.
    fn inherit_forward(
        &self,
        qindex: &QueryIndex,
        start: u32,
        relation: Option<u32>,
        object: Option<u32>,
        max_hops: u8,
        results: &mut MatchTable,
    ) {
        let inh_rels: &BTreeSet<u32> = self.get_inheritance_relations();
        let max_anc_depth: u8 = max_hops.saturating_sub(1);
        let mut visited: BTreeMap<u32, u16> = BTreeMap::new();
        let mut queue: VecDeque<BfsState> = VecDeque::new();
        visited.insert(start, BPS_SCALE);
        queue.push_back((start, 0, BPS_SCALE, FactStatus::Consolidated, Vec::new()));
        while let Some((node, depth, conf, status, path)) = queue.pop_front() {
            if depth >= 1
                && let Some(outgoing) = qindex.get_by_sub().get(&node)
            {
                for &fact in outgoing {
                    let r: u32 = fact.get_relation();
                    let o: u32 = fact.get_object();
                    if relation.is_some_and(|req: u32| req != r) {
                        continue;
                    }
                    if object.is_some_and(|req: u32| req != o) {
                        continue;
                    }
                    if inh_rels.contains(&r) && o == start {
                        continue;
                    }
                    let total_conf: u16 =
                        Self::step_confidence(conf, fact.get_confidence_bps(), true);
                    let total_status: FactStatus = status.combine_path(*fact.get_status());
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
                let Some(parents) = qindex.get_by_sub_rel().get(&(node, inh_rel)) else {
                    continue;
                };
                for &(parent, e_conf, e_status) in parents {
                    let next_conf: u16 = Self::step_confidence(conf, e_conf, depth >= 1);
                    if visited
                        .get(&parent)
                        .is_some_and(|prev: &u16| *prev >= next_conf)
                    {
                        continue;
                    }
                    visited.insert(parent, next_conf);
                    let mut next_path: Vec<FactTriple> = path.clone();
                    next_path.push((node, inh_rel, parent));
                    queue.push_back((
                        parent,
                        depth + 1,
                        next_conf,
                        status.combine_path(e_status),
                        next_path,
                    ));
                }
            }
        }
    }

    /// Runs cycle-safe reverse BFS from `fact.subject` over inheritance edges to find inheriting descendants.
    ///
    /// # Arguments
    ///
    /// - `&QueryIndex` - Prebuilt adjacency index.
    /// - `SemanticFact` - Anchor fact `(ancestor, relation, object)`.
    /// - `u8` - Total maximum hop depth.
    /// - `&mut MatchTable` - Destination result map.
    fn inherit_backward(
        &self,
        qindex: &QueryIndex,
        fact: SemanticFact,
        max_hops: u8,
        results: &mut MatchTable,
    ) {
        let inh_rels: &BTreeSet<u32> = self.get_inheritance_relations();
        let max_desc_depth: u8 = max_hops.saturating_sub(1);
        let anchor: u32 = fact.get_subject();
        let mut visited: BTreeMap<u32, u16> = BTreeMap::new();
        let mut queue: VecDeque<BfsState> = VecDeque::new();
        visited.insert(anchor, BPS_SCALE);
        queue.push_back((anchor, 0, BPS_SCALE, FactStatus::Consolidated, Vec::new()));
        while let Some((node, depth, conf, status, rev_path)) = queue.pop_front() {
            if depth >= 1 {
                let r: u32 = fact.get_relation();
                let o: u32 = fact.get_object();
                if !(inh_rels.contains(&r) && o == node) {
                    let total_conf: u16 =
                        Self::step_confidence(conf, fact.get_confidence_bps(), true);
                    let total_status: FactStatus = status.combine_path(*fact.get_status());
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
                let Some(children) = qindex.get_by_obj_rel().get(&(node, inh_rel)) else {
                    continue;
                };
                for &(child, e_conf, e_status) in children {
                    let next_conf: u16 = Self::step_confidence(conf, e_conf, depth >= 1);
                    if visited
                        .get(&child)
                        .is_some_and(|prev: &u16| *prev >= next_conf)
                    {
                        continue;
                    }
                    visited.insert(child, next_conf);
                    let mut next_path: Vec<FactTriple> = rev_path.clone();
                    next_path.push((child, inh_rel, node));
                    queue.push_back((
                        child,
                        depth + 1,
                        next_conf,
                        status.combine_path(e_status),
                        next_path,
                    ));
                }
            }
        }
    }

    /// Expands cycle-safe transitive closures over `transitive_relations` for any wildcard filter.
    ///
    /// # Arguments
    ///
    /// - `&QueryIndex` - Prebuilt adjacency index.
    /// - `QueryFilter` - `(subject, relation, object, max_hops)` filter.
    /// - `&mut MatchTable` - Destination result map.
    fn expand_transitive(
        &self,
        qindex: &QueryIndex,
        filter: QueryFilter,
        results: &mut MatchTable,
    ) {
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
                Self::transitive_forward(qindex, rel, start, object, max_hops, results);
            } else if let Some(target_obj) = object {
                Self::transitive_backward(qindex, rel, target_obj, max_hops, results);
            } else if let Some(list) = qindex.get_by_rel().get(&rel) {
                let roots: BTreeSet<u32> = list
                    .iter()
                    .map(|f: &SemanticFact| f.get_subject())
                    .collect();
                for root in roots {
                    Self::transitive_forward(qindex, rel, root, None, max_hops, results);
                }
            }
        }
    }

    /// Runs cycle-safe forward BFS along a single transitive relation `rel` starting from `start`.
    ///
    /// # Arguments
    ///
    /// - `&QueryIndex` - Prebuilt adjacency index.
    /// - `u32` - Transitive relation identifier.
    /// - `u32` - Starting subject identifier.
    /// - `Option<u32>` - Optional target object filter.
    /// - `u8` - Maximum hop depth.
    /// - `&mut MatchTable` - Destination result map.
    fn transitive_forward(
        qindex: &QueryIndex,
        rel: u32,
        start: u32,
        object: Option<u32>,
        max_hops: u8,
        results: &mut MatchTable,
    ) {
        let mut visited: BTreeMap<u32, u16> = BTreeMap::new();
        let mut queue: VecDeque<BfsState> = VecDeque::new();
        visited.insert(start, BPS_SCALE);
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
            let Some(nexts) = qindex.get_by_sub_rel().get(&(node, rel)) else {
                continue;
            };
            for &(next_node, e_conf, e_status) in nexts {
                let next_conf: u16 = Self::step_confidence(conf, e_conf, depth >= 1);
                if visited
                    .get(&next_node)
                    .is_some_and(|prev: &u16| *prev >= next_conf)
                {
                    continue;
                }
                visited.insert(next_node, next_conf);
                let mut next_path: Vec<FactTriple> = path.clone();
                next_path.push((node, rel, next_node));
                queue.push_back((
                    next_node,
                    depth + 1,
                    next_conf,
                    status.combine_path(e_status),
                    next_path,
                ));
            }
        }
    }

    /// Runs cycle-safe reverse BFS along a single transitive relation `rel` ending at `target_obj`.
    ///
    /// # Arguments
    ///
    /// - `&QueryIndex` - Prebuilt adjacency index.
    /// - `u32` - Transitive relation identifier.
    /// - `u32` - Target object identifier.
    /// - `u8` - Maximum hop depth.
    /// - `&mut MatchTable` - Destination result map.
    fn transitive_backward(
        qindex: &QueryIndex,
        rel: u32,
        target_obj: u32,
        max_hops: u8,
        results: &mut MatchTable,
    ) {
        let mut visited: BTreeMap<u32, u16> = BTreeMap::new();
        let mut queue: VecDeque<BfsState> = VecDeque::new();
        visited.insert(target_obj, BPS_SCALE);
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
            let Some(prevs) = qindex.get_by_obj_rel().get(&(node, rel)) else {
                continue;
            };
            for &(prev_node, e_conf, e_status) in prevs {
                let next_conf: u16 = Self::step_confidence(conf, e_conf, depth >= 1);
                if visited
                    .get(&prev_node)
                    .is_some_and(|prev: &u16| *prev >= next_conf)
                {
                    continue;
                }
                visited.insert(prev_node, next_conf);
                let mut next_path: Vec<FactTriple> = rev_path.clone();
                next_path.push((prev_node, rel, node));
                queue.push_back((
                    prev_node,
                    depth + 1,
                    next_conf,
                    status.combine_path(e_status),
                    next_path,
                ));
            }
        }
    }

    /// Evaluates two-hop [`LearnedRule`] chains matching the wildcard query filter.
    ///
    /// # Arguments
    ///
    /// - `&QueryIndex` - Prebuilt adjacency index.
    /// - `QueryFilter` - `(subject, relation, object, max_hops)` filter.
    /// - `&mut MatchTable` - Destination result map.
    fn expand_learned_rules(
        &self,
        qindex: &QueryIndex,
        filter: QueryFilter,
        results: &mut MatchTable,
    ) {
        let (subject, relation, object, _): QueryFilter = filter;
        for rule in self.get_rules().values() {
            let r1: u32 = rule.get_first_rel();
            let r2: u32 = rule.get_second_rel();
            let r3: u32 = rule.get_inferred_rel();
            if relation.is_some_and(|req: u32| req != r3) {
                continue;
            }
            let rule_conf: u64 = u64::from(rule.get_confidence_bps());
            let Some(first_list) = qindex.get_by_rel().get(&r1) else {
                continue;
            };
            for &first in first_list {
                let x: u32 = first.get_subject();
                let y: u32 = first.get_object();
                if x == y || subject.is_some_and(|req: u32| req != x) {
                    continue;
                }
                let Some(seconds) = qindex.get_by_sub_rel().get(&(y, r2)) else {
                    continue;
                };
                for &(z, c2, _) in seconds {
                    if y == z || x == z || object.is_some_and(|req: u32| req != z) {
                        continue;
                    }
                    let conf: u16 =
                        ((u64::from(first.get_confidence_bps()) * u64::from(c2) * rule_conf)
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
