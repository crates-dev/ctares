use super::*;

/// Sparse relation bundle, rule induction, and multi-hop inference helpers for [`Neocortex`].
impl Neocortex {
    /// Binds `s_sdr ⊗ π_1(o_sdr)` directly into the relation's sparse bundle when geometry matches.
    ///
    /// # Arguments
    ///
    /// - `FactTriple` - Canonical `(subject, relation, object)` key.
    /// - `&Sdr` - Subject SDR.
    /// - `&Sdr` - Object SDR.
    #[inline(always)]
    pub(crate) fn add_fact_to_bundle(&mut self, key: FactTriple, s_sdr: &Sdr, o_sdr: &Sdr) {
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
    pub(crate) fn insert_bundle_pair(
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
    pub(crate) fn prune_unsupported_hypotheses_for_premise(&mut self, premise: FactTriple) {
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
    pub(crate) fn has_base_rule_witness(&self, x: u32, r3: u32, z: u32) -> bool {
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

    /// Resolves the half-open slice span `(lo, hi)` of active facts for `subject`.
    ///
    /// # Arguments
    ///
    /// - `&Option<Vec<(u32, u32)>>` - Optional dense lookup table indexed by subject id.
    /// - `&[(u32, u32, u32)]` - Sorted `(subject, lo, hi)` spans fallback.
    /// - `u32` - Subject identifier to resolve.
    ///
    /// # Returns
    ///
    /// - `(usize, usize)` - Half-open range into the active facts slice, or `(0, 0)` when absent.
    fn lookup_subj_span(
        dense_subj: &Option<Vec<(u32, u32)>>,
        subj_spans_vec: &[(u32, u32, u32)],
        subject: u32,
    ) -> (usize, usize) {
        match dense_subj {
            Some(lut) => match lut.get(subject as usize) {
                Some(&(lo, hi)) => (lo as usize, hi as usize),
                None => (0, 0),
            },
            None => {
                match subj_spans_vec.binary_search_by_key(&subject, |e: &(u32, u32, u32)| e.0) {
                    Ok(pos) => (
                        subj_spans_vec[pos].1 as usize,
                        subj_spans_vec[pos].2 as usize,
                    ),
                    Err(_) => (0, 0),
                }
            }
        }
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
    pub(crate) fn compute_rules_and_derivations(
        &self,
        params: RuleInductionParams,
    ) -> (BTreeMap<RuleKey, LearnedRule>, BTreeMap<FactTriple, u16>) {
        let facts: &BTreeMap<FactTriple, SemanticFact> = self.get_facts();
        let mut active: Vec<(u32, u32, u32, u16)> = Vec::with_capacity(facts.len());
        let mut subj_spans_vec: Vec<(u32, u32, u32)> = Vec::new();
        for (&(s, r, o), fact) in facts {
            if s == o || fact.get_status() == FactStatus::Hypothesis {
                continue;
            }
            let idx: u32 = active.len() as u32;
            active.push((s, r, o, fact.get_confidence_bps()));
            if let Some(last) = subj_spans_vec.last_mut()
                && last.0 == s
            {
                last.2 = idx + 1;
            } else {
                subj_spans_vec.push((s, idx, idx + 1));
            }
        }
        if active.is_empty() {
            return (BTreeMap::new(), BTreeMap::new());
        }
        let max_subj: u32 = subj_spans_vec[subj_spans_vec.len() - 1].0;
        let dense_subj: Option<Vec<(u32, u32)>> = if (max_subj as usize) < 65_536 {
            let mut lut: Vec<(u32, u32)> = vec![(0, 0); (max_subj as usize) + 1];
            for &(s, lo, hi) in &subj_spans_vec {
                lut[s as usize] = (lo, hi);
            }
            Some(lut)
        } else {
            None
        };
        let mut two_hop_flat: Vec<(u32, u32, u32, u32)> = Vec::with_capacity(active.len() * 4);
        for &(x, r1, y, _) in &active {
            let span: (usize, usize) = Self::lookup_subj_span(&dense_subj, &subj_spans_vec, y);
            for &(_, r2, z, _) in &active[span.0..span.1] {
                if x != z {
                    two_hop_flat.push((r1, r2, x, z));
                }
            }
        }
        if two_hop_flat.is_empty() {
            return (BTreeMap::new(), BTreeMap::new());
        }
        two_hop_flat.sort_unstable();
        two_hop_flat.dedup();
        let min_support: u32 = params.get_min_support();
        let min_precision: u16 = params.get_min_precision_bps();
        let mut sub_obj_flat: Vec<(u32, u32, u32)> = Vec::with_capacity(active.len());
        for &(s, r, o, _) in &active {
            sub_obj_flat.push((s, o, r));
        }
        sub_obj_flat.sort_unstable();
        let mut new_rules: BTreeMap<RuleKey, LearnedRule> = BTreeMap::new();
        let mut r3_scratch: Vec<u32> = Vec::new();
        let mut group_start: usize = 0;
        let flat_len: usize = two_hop_flat.len();
        while group_start < flat_len {
            let (r1, r2, _, _): (u32, u32, u32, u32) = two_hop_flat[group_start];
            let mut group_end: usize = group_start + 1;
            while group_end < flat_len
                && two_hop_flat[group_end].0 == r1
                && two_hop_flat[group_end].1 == r2
            {
                group_end += 1;
            }
            let total: u32 = (group_end - group_start) as u32;
            if total >= min_support {
                r3_scratch.clear();
                let mut p_idx: usize = group_start;
                let mut so_pos: usize = 0;
                let so_len: usize = sub_obj_flat.len();
                while p_idx < group_end && so_pos < so_len {
                    let (_, _, x, z): (u32, u32, u32, u32) = two_hop_flat[p_idx];
                    let target: (u32, u32) = (x, z);
                    let cur: (u32, u32) = (sub_obj_flat[so_pos].0, sub_obj_flat[so_pos].1);
                    if cur < target {
                        let offset: usize = sub_obj_flat[so_pos..]
                            .partition_point(|e: &(u32, u32, u32)| (e.0, e.1) < target);
                        so_pos += offset;
                        continue;
                    }
                    if cur == target {
                        while so_pos < so_len
                            && sub_obj_flat[so_pos].0 == x
                            && sub_obj_flat[so_pos].1 == z
                        {
                            r3_scratch.push(sub_obj_flat[so_pos].2);
                            so_pos += 1;
                        }
                    }
                    p_idx += 1;
                }
                if !r3_scratch.is_empty() {
                    r3_scratch.sort_unstable();
                    let mut ri: usize = 0;
                    let rlen: usize = r3_scratch.len();
                    while ri < rlen {
                        let r3: u32 = r3_scratch[ri];
                        let r_start: usize = ri;
                        ri += 1;
                        while ri < rlen && r3_scratch[ri] == r3 {
                            ri += 1;
                        }
                        let support: u32 = (ri - r_start) as u32;
                        if support < min_support {
                            continue;
                        }
                        let precision_bps: u16 =
                            ((u64::from(support) * u64::from(BPS_SCALE)) / u64::from(total)) as u16;
                        if precision_bps < min_precision {
                            continue;
                        }
                        let key: RuleKey = (r1, r2, r3);
                        let _: Option<LearnedRule> = new_rules
                            .insert(key, LearnedRule::new(r1, r2, r3, support, precision_bps));
                    }
                }
            }
            group_start = group_end;
        }
        if new_rules.is_empty() {
            return (new_rules, BTreeMap::new());
        }
        let mut rules_flat: Vec<(u32, u32, u32, u64)> = Vec::with_capacity(new_rules.len());
        for rule in new_rules.values() {
            rules_flat.push((
                rule.get_first_rel(),
                rule.get_second_rel(),
                rule.get_inferred_rel(),
                u64::from(rule.get_confidence_bps()),
            ));
        }
        let min_hyp: u16 = params.get_min_hypothesis_bps();
        let mut derived_flat: Vec<(u32, u32, u32, u16)> = Vec::new();
        for &(x, r1, y, conf1) in &active {
            let r_lo: usize = rules_flat.partition_point(|e: &(u32, u32, u32, u64)| e.0 < r1);
            if r_lo >= rules_flat.len() || rules_flat[r_lo].0 != r1 {
                continue;
            }
            let span: (usize, usize) = Self::lookup_subj_span(&dense_subj, &subj_spans_vec, y);
            if span.0 == span.1 {
                continue;
            }
            let y_slice: &[(u32, u32, u32, u16)] = &active[span.0..span.1];
            let c1: u64 = u64::from(conf1);
            let mut r_idx: usize = r_lo;
            while r_idx < rules_flat.len() && rules_flat[r_idx].0 == r1 {
                let (_, r2, r3, rule_conf): (u32, u32, u32, u64) = rules_flat[r_idx];
                let s2: usize = y_slice.partition_point(|e: &(u32, u32, u32, u16)| e.1 < r2);
                let base_conf: u64 = c1 * rule_conf;
                let mut k: usize = s2;
                while k < y_slice.len() && y_slice[k].1 == r2 {
                    let (_, _, z, conf2): (u32, u32, u32, u16) = y_slice[k];
                    if x != z {
                        let conf: u16 = ((base_conf * u64::from(conf2)) / RULE_CONF_DIVISOR)
                            .min(MAX_HYPOTHESIS_CONF_BPS)
                            as u16;
                        if conf >= min_hyp {
                            derived_flat.push((x, r3, z, conf));
                        }
                    }
                    k += 1;
                }
                r_idx += 1;
            }
        }
        derived_flat.sort_unstable();
        let mut derived: BTreeMap<FactTriple, u16> = BTreeMap::new();
        let mut di: usize = 0;
        let dlen: usize = derived_flat.len();
        while di < dlen {
            let (x, r3, z, mut best_conf): (u32, u32, u32, u16) = derived_flat[di];
            di += 1;
            while di < dlen
                && derived_flat[di].0 == x
                && derived_flat[di].1 == r3
                && derived_flat[di].2 == z
            {
                best_conf = best_conf.max(derived_flat[di].3);
                di += 1;
            }
            let _: Option<u16> = derived.insert((x, r3, z), best_conf);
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
    pub(crate) fn collect_direct_facts(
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
    pub(crate) fn insert_direct_fact(results: &mut MatchTable, fact: SemanticFact) {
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
    pub(crate) fn match_rank(entry: &RelationMatch) -> MatchRank {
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
    pub(crate) fn insert_match(results: &mut MatchTable, candidate: RelationMatch) {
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
    pub(crate) fn step_confidence(base_bps: u16, edge_bps: u16, decay: bool) -> u16 {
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
    pub(crate) fn expand_inheritance(&self, filter: QueryFilter, results: &mut MatchTable) {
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
    pub(crate) fn inherit_forward(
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
    pub(crate) fn inherit_backward(
        &self,
        fact: SemanticFact,
        max_hops: u8,
        results: &mut MatchTable,
    ) {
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
    pub(crate) fn expand_transitive(&self, filter: QueryFilter, results: &mut MatchTable) {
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
    pub(crate) fn transitive_forward(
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
    pub(crate) fn transitive_backward(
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
    pub(crate) fn expand_learned_rules(&self, filter: QueryFilter, results: &mut MatchTable) {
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
