use super::*;

/// Internal concept management, support merging, and hierarchical abstraction helpers for [`Neocortex`].
impl Neocortex {
    /// Returns disjoint borrows of `concepts` and `evict_heap`.
    ///
    /// # Returns
    ///
    /// - `ConceptEvictParts<'_>` - Immutable concept table and mutable eviction heap.
    #[inline(always)]
    pub(crate) fn get_mut_concept_evict_parts(&mut self) -> ConceptEvictParts<'_> {
        (&self.concepts, &mut self.evict_heap)
    }

    /// Returns disjoint mutable borrows of the three secondary fact indices.
    ///
    /// # Returns
    ///
    /// - `FactIndexParts<'_>` - Mutable `(facts_by_obj, facts_by_rel, facts_by_sub_obj)`.
    #[inline(always)]
    pub(crate) fn get_mut_fact_index_parts(&mut self) -> FactIndexParts<'_> {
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
    pub(crate) fn get_mut_fact_store_parts(&mut self) -> FactStoreParts<'_> {
        (&self.facts, &mut self.bundled_facts, &mut self.bundles)
    }

    /// Inserts `key` into all three secondary persisted fact indices.
    ///
    /// # Arguments
    ///
    /// - `FactTriple` - Canonical `(subject, relation, object)` triple.
    #[inline(always)]
    pub(crate) fn insert_fact_indexes(&mut self, key: FactTriple) {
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
    pub(crate) fn remove_fact_indexes(&mut self, key: FactTriple) {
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
    pub(crate) fn insert_label_l0(&mut self, label: u32, id: u32) {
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
    pub(crate) fn remove_label_l0(&mut self, label: u32, id: u32) {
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
    pub(crate) fn concept_evict_key(concept: &ConceptAssembly) -> ConceptEvictKey {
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
    pub(crate) fn push_evict_concept(&mut self, id: u32) {
        let key: ConceptEvictKey = Self::concept_evict_key(&self.get_concepts()[&id]);
        self.get_mut_evict_heap().push(Reverse(key));
        self.maybe_compact_evict_heap();
    }

    /// Rebuilds `evict_heap` when stale entries exceed `4 * live.max(64)`.
    pub(crate) fn maybe_compact_evict_heap(&mut self) {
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
    pub(crate) fn score_upper_bound(proto_overlap: u32, query_len: u64) -> u16 {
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
    pub(crate) fn kth_label_score(
        map: &HashMap<u32, ConceptMatch>,
        k: usize,
        scores: &mut Vec<u16>,
    ) -> u16 {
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
    pub(crate) fn validate_configs(
        sdr: &SdrConfig,
        cfg: &NeocortexConfig,
    ) -> Result<(), EngramError> {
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
    pub(crate) fn validate_support(support: &[BitWeight], width: u16) -> Result<(), EngramError> {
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
    pub(crate) fn rebuild_hierarchy_children(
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
    pub(crate) fn build_prototype_meta(
        width: u16,
        target_active: u16,
        support: &[BitWeight],
    ) -> SupportMeta {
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
    pub(crate) fn merge_support_pattern(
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
    pub(crate) fn merge_support_pair(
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
    pub(crate) fn finalize_support(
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
    pub(crate) fn compute_strength(member_count: u32) -> u16 {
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
    pub(crate) fn score_concept(
        assembly: &ConceptAssembly,
        query: &Sdr,
        proto_overlap: u32,
    ) -> u16 {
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
    pub(crate) fn find_best_l0(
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
    pub(crate) fn find_best_label_l0_fallback(&self, pattern: &Sdr, label: u32) -> Option<u32> {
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
    pub(crate) fn absorb_into_concept(&mut self, id: u32, pattern: &Sdr, label_hint: Option<u32>) {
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
    pub(crate) fn mint_l0_concept(&mut self, pattern: &Sdr, label_id: Option<u32>) -> (u32, bool) {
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
    pub(crate) fn allocate_concept_id(&mut self) -> Option<u32> {
        let id: u32 = self.get_next_concept_id();
        let next_id: u32 = id.checked_add(1)?;
        *self.get_mut_next_concept_id() = next_id;
        Some(id)
    }

    /// Evicts the weakest leaf-preferred concept assembly in amortized `O(log C)` via `evict_heap`.
    pub(crate) fn evict_weakest_concept(&mut self) {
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
    pub(crate) fn remove_concept_internal(&mut self, id: u32) {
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
    pub(crate) fn merge_same_label_l0(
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
    pub(crate) fn seed_merge_neighbors_batch(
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
    pub(crate) fn push_merge_neighbors(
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
    pub(crate) fn merge_concept_pair(&mut self, keep_id: u32, drop_id: u32) {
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
    pub(crate) fn abstract_level(&mut self, child_level: u8, vigilance_bps: u16) -> u32 {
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
    pub(crate) fn find_best_parent(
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
    pub(crate) fn collect_seed_cluster(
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
    pub(crate) fn attach_child_to_parent(&mut self, child_id: u32, parent_id: u32) {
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
    pub(crate) fn create_parent_cluster(
        &mut self,
        parent_id: u32,
        parent_level: u8,
        cluster: &[u32],
    ) {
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
}
