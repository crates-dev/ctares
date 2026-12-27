use super::*;

/// Closed-world grounded query and claim-verification entry points for [`GroundedQuery`].
impl GroundedQuery {
    /// Creates a [`GroundedQuery`] configured with [`GroundPolicy::strict`].
    ///
    /// # Returns
    ///
    /// - `Self` - Strict grounded query evaluator.
    #[inline(always)]
    #[must_use]
    pub fn strict() -> Self {
        Self::new(GroundPolicy::strict())
    }

    /// Evaluates a single wildcard, claim, or free-form query against `brain` without unconstrained prose.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance supplying stored facts and live episodes.
    /// - `&str` - Query string (three-token single-`?` wildcard triple, `S R O` claim, or free-form text).
    ///
    /// # Returns
    ///
    /// - `GroundVerdict` - Grounded verdict with citations, or an explicit abstention verdict.
    #[must_use]
    pub fn answer(&self, brain: &EngramBrain, query: &str) -> GroundVerdict {
        let policy: &GroundPolicy = self.get_policy();
        if policy.validate().is_err() {
            return GroundVerdict::abstained(AbstainReason::InvalidPolicy, Vec::new(), Vec::new());
        }
        let trimmed: &str = query.trim();
        if trimmed.is_empty() {
            return GroundVerdict::abstained(AbstainReason::EmptyQuery, Vec::new(), Vec::new());
        }
        let mut parts: [&str; 4] = [""; 4];
        let mut part_count: usize = 0;
        let mut wildcards: usize = 0;
        let mut has_star: bool = false;
        for tok in trimmed.split_whitespace() {
            if part_count == 4 {
                break;
            }
            parts[part_count] = tok;
            part_count += 1;
            if tok == WILDCARD_TOKEN {
                wildcards += 1;
            } else if tok == WILDCARD_STAR {
                has_star = true;
            }
        }
        if part_count == TRIPLE_TOKEN_COUNT && wildcards == SINGLE_WILDCARD_COUNT {
            let subject: Option<&str> = Self::wildcard_slot(parts[0]);
            let relation: Option<&str> = Self::wildcard_slot(parts[1]);
            let object: Option<&str> = Self::wildcard_slot(parts[2]);
            return self.answer_relation(brain, subject, relation, object);
        }
        let profile: QueryProfile = Self::build_query_profile(trimmed);
        if part_count == TRIPLE_TOKEN_COUNT && wildcards == 0 && !has_star && !profile.negated {
            let s_clean: &str = parts[0].trim_end_matches(CHAR_QUESTION);
            let o_clean: &str = parts[2].trim_end_matches(CHAR_QUESTION);
            if !Self::is_question_or_empty(s_clean)
                && !Self::is_question_or_empty(o_clean)
                && Self::is_active_relation(brain, parts[1])
            {
                return self.check_claim(brain, s_clean, parts[1], o_clean);
            }
        }
        if policy.get_require_lexicon_term_match() && profile.unique_set.is_empty() {
            let reason: AbstainReason = if SdrEncoder::tokenize(trimmed).is_empty() {
                AbstainReason::NoMatchingEvidence
            } else {
                AbstainReason::NoTokenOverlap
            };
            return GroundVerdict::abstained(reason, Vec::new(), Vec::new());
        }
        let (ask_answers, recall_matches): (Vec<QueryAnswer>, Vec<EpisodeMatch>) =
            brain.ask_with_recall(trimmed, QUERY_CANDIDATE_LIMIT);
        let mut raw_citations: Vec<Citation> = ask_answers
            .into_iter()
            .filter(|ans: &QueryAnswer| ans.get_source() != AnswerSource::Episode)
            .map(Self::from_query_answer)
            .collect();
        for matched in recall_matches {
            if let Some(citation) = Self::from_episode_match(brain, matched) {
                raw_citations.push(citation);
            }
        }
        if policy.get_allow_lexical_fallback() {
            let require_all: bool = policy.get_min_content_overlap_bps() == BPS_SCALE;
            let lexical: Vec<Citation> = Self::lexical_candidates(brain, &profile, require_all);
            raw_citations.extend(lexical);
        }
        let deduped: Vec<Citation> = Self::dedup_citations(raw_citations);
        if deduped.is_empty() {
            return GroundVerdict::abstained(
                AbstainReason::NoMatchingEvidence,
                Vec::new(),
                Vec::new(),
            );
        }
        let (filtered, rejected): (Vec<Citation>, Vec<Citation>) =
            Self::filter_by_policy(policy, deduped);
        if filtered.is_empty() {
            let alts: Vec<Citation> =
                Self::rank_alternatives(rejected, policy.get_max_alternatives());
            return GroundVerdict::abstained(
                AbstainReason::OnlyUnverifiedOrHypothesis,
                Vec::new(),
                alts,
            );
        }
        let eligible: Vec<Citation> = if policy.get_require_lexicon_term_match() {
            let (matched, neg_rejected, term_rejected): GroundingSplit =
                Self::filter_by_grounding(filtered, &profile, policy);
            if matched.is_empty() {
                if !neg_rejected.is_empty() {
                    let alts: Vec<Citation> =
                        Self::rank_alternatives(neg_rejected, policy.get_max_alternatives());
                    return GroundVerdict::abstained(
                        AbstainReason::NegationMismatch,
                        Vec::new(),
                        alts,
                    );
                }
                let alts: Vec<Citation> =
                    Self::rank_alternatives(term_rejected, policy.get_max_alternatives());
                return GroundVerdict::abstained(AbstainReason::NoTokenOverlap, Vec::new(), alts);
            }
            matched
        } else {
            filtered
        };
        Self::group_and_decide(policy, eligible)
    }

    /// Evaluates a structured relational triple mask against `brain` under the active policy.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance supplying neocortical semantic facts.
    /// - `Option<&str>` - Optional subject filter (`None` matches any subject).
    /// - `Option<&str>` - Optional relation filter (`None` matches any relation).
    /// - `Option<&str>` - Optional object filter (`None` matches any object).
    ///
    /// # Returns
    ///
    /// - `GroundVerdict` - Grounded verdict with citations, or an explicit abstention verdict.
    #[must_use]
    pub fn answer_relation(
        &self,
        brain: &EngramBrain,
        subject: Option<&str>,
        relation: Option<&str>,
        object: Option<&str>,
    ) -> GroundVerdict {
        let policy: &GroundPolicy = self.get_policy();
        if policy.validate().is_err() {
            return GroundVerdict::abstained(AbstainReason::InvalidPolicy, Vec::new(), Vec::new());
        }
        let all_none: bool = subject.is_none() && relation.is_none() && object.is_none();
        let any_blank: bool = [subject, relation, object]
            .iter()
            .any(|slot: &Option<&str>| slot.is_some_and(|raw: &str| raw.trim().is_empty()));
        if all_none || any_blank {
            return GroundVerdict::abstained(AbstainReason::EmptyQuery, Vec::new(), Vec::new());
        }
        let lexicon: &Lexicon = brain.get_lexicon();
        let Some(mask) = Self::resolve_symbol_mask(lexicon, subject, relation, object) else {
            return GroundVerdict::abstained(
                AbstainReason::NoMatchingEvidence,
                Vec::new(),
                Vec::new(),
            );
        };
        let (s_id, r_id, o_id): SymbolMask = mask;
        let max_query_hops: u8 = brain.get_config().get_neocortex().get_max_query_hops();
        let direct_only: bool = !policy.get_allow_inferred() && !policy.get_allow_hypotheses();
        let initial_hops: u8 = if direct_only {
            DIRECT_QUERY_HOPS
        } else {
            max_query_hops
        };
        let neocortex: &Neocortex = brain.get_neocortex();
        let mut matches: Vec<RelationMatch> = neocortex.query_facts(s_id, r_id, o_id, initial_hops);
        if direct_only && matches.is_empty() && max_query_hops > DIRECT_QUERY_HOPS {
            matches = neocortex.query_facts(s_id, r_id, o_id, max_query_hops);
        }
        let raw_citations: Vec<Citation> = matches
            .into_iter()
            .take(QUERY_CANDIDATE_LIMIT)
            .map(|matched: RelationMatch| Self::relation_match_to_citation(lexicon, mask, &matched))
            .collect();
        let deduped: Vec<Citation> = Self::dedup_citations(raw_citations);
        if deduped.is_empty() {
            return GroundVerdict::abstained(
                AbstainReason::NoMatchingEvidence,
                Vec::new(),
                Vec::new(),
            );
        }
        let (filtered, rejected): (Vec<Citation>, Vec<Citation>) =
            Self::filter_by_policy(policy, deduped);
        if filtered.is_empty() {
            let alts: Vec<Citation> =
                Self::rank_alternatives(rejected, policy.get_max_alternatives());
            return GroundVerdict::abstained(
                AbstainReason::OnlyUnverifiedOrHypothesis,
                Vec::new(),
                alts,
            );
        }
        Self::group_and_decide(policy, filtered)
    }

    /// Checks whether a concrete `(subject, relation, object)` claim is supported in `brain`.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance supplying stored and optionally inferred or hypothesized facts.
    /// - `&str` - Subject symbol of the claim.
    /// - `&str` - Relation symbol of the claim.
    /// - `&str` - Object symbol of the claim.
    ///
    /// # Returns
    ///
    /// - `GroundVerdict` - Grounded verdict when supported under policy, otherwise an abstention.
    #[must_use]
    pub fn check_claim(
        &self,
        brain: &EngramBrain,
        subject: &str,
        relation: &str,
        object: &str,
    ) -> GroundVerdict {
        let policy: &GroundPolicy = self.get_policy();
        if policy.validate().is_err() {
            return GroundVerdict::abstained(AbstainReason::InvalidPolicy, Vec::new(), Vec::new());
        }
        let s_norm: String = Self::normalize_text(subject);
        let r_norm: String = Self::normalize_text(relation);
        let o_norm: String = Self::normalize_text(object);
        if s_norm.is_empty() || r_norm.is_empty() || o_norm.is_empty() {
            return GroundVerdict::abstained(AbstainReason::EmptyQuery, Vec::new(), Vec::new());
        }
        let lexicon: &Lexicon = brain.get_lexicon();
        let Some(sid) = lexicon.lookup_with_mode(&s_norm, EncodingMode::Symbol) else {
            return GroundVerdict::abstained(
                AbstainReason::NoMatchingEvidence,
                Vec::new(),
                Vec::new(),
            );
        };
        let Some(rid) = lexicon.lookup_with_mode(&r_norm, EncodingMode::Symbol) else {
            return GroundVerdict::abstained(
                AbstainReason::NoMatchingEvidence,
                Vec::new(),
                Vec::new(),
            );
        };
        let Some(oid) = lexicon.lookup_with_mode(&o_norm, EncodingMode::Symbol) else {
            return GroundVerdict::abstained(
                AbstainReason::NoMatchingEvidence,
                Vec::new(),
                Vec::new(),
            );
        };
        let triple: (u32, u32, u32) = (sid, rid, oid);
        if let Some(fact) = brain.get_neocortex().get_fact(sid, rid, oid) {
            let is_hypothesis: bool = fact.get_status() == FactStatus::Hypothesis;
            let source: AnswerSource = if is_hypothesis {
                AnswerSource::InferredFact
            } else {
                AnswerSource::SemanticFact
            };
            let claim_text: String = format!("{s_norm} {r_norm} {o_norm}");
            let prefix: &str = if is_hypothesis {
                EXPL_HYPOTHESIS_FACT
            } else {
                EXPL_DIRECT_FACT
            };
            let explanation: String = format!("{prefix}: {s_norm} -[{r_norm}]-> {o_norm}");
            let citation: Citation = Citation::new(
                claim_text,
                source,
                fact.get_confidence_bps(),
                is_hypothesis,
                !is_hypothesis,
                explanation,
            );
            return Self::evaluate_claim_citation(brain, policy, triple, &[triple], citation);
        }
        if policy.get_allow_inferred() || policy.get_allow_hypotheses() {
            let max_hops: u8 = brain.get_config().get_neocortex().get_max_query_hops();
            let matches: Vec<RelationMatch> =
                brain
                    .get_neocortex()
                    .query_facts(Some(sid), Some(rid), Some(oid), max_hops);
            if let Some(matched) = matches.first() {
                let mask: SymbolMask = (Some(sid), Some(rid), Some(oid));
                let citation: Citation = Self::relation_match_to_citation(lexicon, mask, matched);
                return Self::evaluate_claim_citation(
                    brain,
                    policy,
                    triple,
                    matched.get_path(),
                    citation,
                );
            }
        }
        GroundVerdict::abstained(AbstainReason::NoMatchingEvidence, Vec::new(), Vec::new())
    }

    /// Evaluates a slice of queries independently in input order using [`Self::answer`].
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance queried for every entry.
    /// - `&[&str]` - Ordered slice of query strings.
    ///
    /// # Returns
    ///
    /// - `Vec<GroundVerdict>` - Verdicts aligned one-for-one with `queries`.
    #[must_use]
    pub fn batch_answer(&self, brain: &EngramBrain, queries: &[&str]) -> Vec<GroundVerdict> {
        queries
            .iter()
            .map(|query: &&str| self.answer(brain, query))
            .collect()
    }

    /// Applies policy provenance, confidence, and optional sibling conflict checks to a claim citation.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance queried for competing siblings.
    /// - `&GroundPolicy` - Active grounding policy.
    /// - `(u32, u32, u32)` - Resolved `(subject, relation, object)` lexicon identifiers.
    /// - `&[(u32, u32, u32)]` - Derivation path supporting the winning claim.
    /// - `Citation` - Winning claim citation to validate.
    ///
    /// # Returns
    ///
    /// - `GroundVerdict` - Grounded claim verdict or explicit abstention.
    fn evaluate_claim_citation(
        brain: &EngramBrain,
        policy: &GroundPolicy,
        triple: (u32, u32, u32),
        winner_path: &[(u32, u32, u32)],
        citation: Citation,
    ) -> GroundVerdict {
        if !Self::is_allowed(policy, &citation) {
            let mut alts: Vec<Citation> = vec![citation];
            alts.truncate(policy.get_max_alternatives());
            return GroundVerdict::abstained(
                AbstainReason::OnlyUnverifiedOrHypothesis,
                Vec::new(),
                alts,
            );
        }
        let confidence_bps: u16 = citation.get_confidence_bps();
        if confidence_bps < policy.get_min_confidence_bps() {
            let mut alts: Vec<Citation> = vec![citation];
            alts.truncate(policy.get_max_alternatives());
            return GroundVerdict::abstained(
                AbstainReason::BelowConfidenceThreshold {
                    best_bps: confidence_bps,
                    required_bps: policy.get_min_confidence_bps(),
                },
                Vec::new(),
                alts,
            );
        }
        if policy.get_reject_conflicting_claims()
            && let Some(conflict) = Self::check_claim_conflict(
                brain,
                policy,
                triple,
                confidence_bps,
                winner_path,
                &citation,
            )
        {
            return conflict;
        }
        let claim_text: String = citation.get_text().clone();
        GroundVerdict::grounded(claim_text, confidence_bps, vec![citation])
    }

    /// Checks whether any allowed, non-chain-related sibling `(s, r, o')` conflicts with `triple`.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance supplying neocortical facts.
    /// - `&GroundPolicy` - Active grounding policy supplying `min_margin_bps` and allowed sources.
    /// - `(u32, u32, u32)` - Resolved `(subject, relation, object)` lexicon identifiers of the claim.
    /// - `u16` - Winning claim confidence in basis points.
    /// - `&[(u32, u32, u32)]` - Derivation edges supporting the winning claim.
    /// - `&Citation` - Winning claim citation included among conflict alternatives.
    ///
    /// # Returns
    ///
    /// - `Option<GroundVerdict>` - `Some(AbstainReason::AmbiguousConflict)` when a rival conflicts.
    fn check_claim_conflict(
        brain: &EngramBrain,
        policy: &GroundPolicy,
        triple: (u32, u32, u32),
        winner_conf: u16,
        winner_path: &[(u32, u32, u32)],
        winner_cite: &Citation,
    ) -> Option<GroundVerdict> {
        let (sid, rid, oid): (u32, u32, u32) = triple;
        let max_hops: u8 = if policy.get_allow_inferred() || policy.get_allow_hypotheses() {
            brain.get_config().get_neocortex().get_max_query_hops()
        } else {
            DIRECT_QUERY_HOPS
        };
        let siblings: Vec<RelationMatch> =
            brain
                .get_neocortex()
                .query_facts(Some(sid), Some(rid), None, max_hops);
        let lexicon: &Lexicon = brain.get_lexicon();
        let margin: u32 = u32::from(policy.get_min_margin_bps());
        let win_u32: u32 = u32::from(winner_conf);
        let mut best_rival: Option<u16> = None;
        let mut rival_cites: Vec<Citation> = Vec::new();
        for sibling in siblings {
            let sib_o: u32 = sibling.get_object();
            if sib_o == oid {
                continue;
            }
            let sib_conf: u16 = sibling.get_confidence_bps();
            if u32::from(sib_conf) + margin <= win_u32 {
                continue;
            }
            let mask: SymbolMask = (Some(sid), Some(rid), Some(sib_o));
            let sib_cite: Citation = Self::relation_match_to_citation(lexicon, mask, &sibling);
            if !Self::is_allowed(policy, &sib_cite) {
                continue;
            }
            if Self::is_chain_related(rid, oid, winner_path, sib_o, sibling.get_path()) {
                continue;
            }
            best_rival = Some(best_rival.map_or(sib_conf, |cur: u16| cur.max(sib_conf)));
            rival_cites.push(sib_cite);
        }
        let rival_conf: u16 = best_rival?;
        rival_cites.push(winner_cite.clone());
        let alts: Vec<Citation> =
            Self::rank_alternatives(rival_cites, policy.get_max_alternatives());
        Some(GroundVerdict::abstained(
            AbstainReason::AmbiguousConflict {
                top_bps: winner_conf.max(rival_conf),
                runner_up_bps: winner_conf.min(rival_conf),
            },
            Vec::new(),
            alts,
        ))
    }

    /// Returns `true` when `winner_o` and `rival_o` lie along the same `rid` derivation chain.
    ///
    /// # Arguments
    ///
    /// - `u32` - Relation lexicon identifier.
    /// - `u32` - Winning object lexicon identifier.
    /// - `&[(u32, u32, u32)]` - Derivation path of the winning claim.
    /// - `u32` - Sibling object lexicon identifier.
    /// - `&[(u32, u32, u32)]` - Derivation path of the sibling claim.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether one object appears as an intermediate `rid` hop of the other.
    fn is_chain_related(
        rid: u32,
        winner_o: u32,
        winner_path: &[(u32, u32, u32)],
        rival_o: u32,
        rival_path: &[(u32, u32, u32)],
    ) -> bool {
        let rival_on_winner: bool = winner_path
            .iter()
            .any(|&(_, pr, po): &(u32, u32, u32)| pr == rid && po == rival_o);
        let winner_on_rival: bool = rival_path
            .iter()
            .any(|&(_, pr, po): &(u32, u32, u32)| pr == rid && po == winner_o);
        rival_on_winner || winner_on_rival
    }

    /// Normalizes a symbol or candidate label by trimming whitespace and lowercasing.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw input string.
    ///
    /// # Returns
    ///
    /// - `String` - Trimmed lowercase string.
    fn normalize_text(raw: &str) -> String {
        raw.trim().to_lowercase()
    }

    /// Converts a triple query token into `None` when equal to the wildcard marker.
    ///
    /// # Arguments
    ///
    /// - `&str` - Single whitespace-separated query token.
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - `None` for `?`, otherwise `Some(token)`.
    fn wildcard_slot(token: &str) -> Option<&str> {
        if token == WILDCARD_TOKEN {
            None
        } else {
            Some(token)
        }
    }

    /// Returns `true` when `token` is empty or a stopword/question word after lowercasing.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate triple endpoint token stripped of trailing `?`.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `token` should not be treated as a concrete claim entity.
    fn is_question_or_empty(token: &str) -> bool {
        token.is_empty() || SdrEncoder::is_stopword(&token.to_lowercase())
    }

    /// Returns `true` when `relation` names a stored symbol appearing as the relation of at least one fact.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance supplying lexicon and neocortical relation index.
    /// - `&str` - Candidate relation token.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether at least one fact in `neocortex` uses `relation`.
    fn is_active_relation(brain: &EngramBrain, relation: &str) -> bool {
        let norm: String = Self::normalize_text(relation);
        let Some(r_id) = brain
            .get_lexicon()
            .lookup_with_mode(&norm, EncodingMode::Symbol)
        else {
            return false;
        };
        brain
            .get_neocortex()
            .get_facts_by_rel()
            .range((r_id, 0, 0)..=(r_id, u32::MAX, u32::MAX))
            .next()
            .is_some()
    }

    /// Resolves an optional `(subject, relation, object)` string mask into lexicon symbol identifiers.
    ///
    /// # Arguments
    ///
    /// - `&Lexicon` - Lexicon storing canonical symbol entries.
    /// - `Option<&str>` - Optional subject filter.
    /// - `Option<&str>` - Optional relation filter.
    /// - `Option<&str>` - Optional object filter.
    ///
    /// # Returns
    ///
    /// - `Option<SymbolMask>` - Resolved identifier mask, or `None` if any specified symbol is absent.
    fn resolve_symbol_mask(
        lexicon: &Lexicon,
        subject: Option<&str>,
        relation: Option<&str>,
        object: Option<&str>,
    ) -> Option<SymbolMask> {
        let s_id: Option<u32> = Self::resolve_optional_symbol(lexicon, subject)?;
        let r_id: Option<u32> = Self::resolve_optional_symbol(lexicon, relation)?;
        let o_id: Option<u32> = Self::resolve_optional_symbol(lexicon, object)?;
        Some((s_id, r_id, o_id))
    }

    /// Resolves a single optional symbol string into `Some(Some(id))`, `Some(None)`, or `None` if unknown.
    ///
    /// # Arguments
    ///
    /// - `&Lexicon` - Lexicon storing canonical symbol entries.
    /// - `Option<&str>` - Optional raw symbol string.
    ///
    /// # Returns
    ///
    /// - `Option<Option<u32>>` - Outer `None` indicates an unknown symbol; inner `None` indicates wildcard.
    fn resolve_optional_symbol(lexicon: &Lexicon, raw: Option<&str>) -> Option<Option<u32>> {
        match raw {
            Some(text) => {
                let norm: String = Self::normalize_text(text);
                lexicon
                    .lookup_with_mode(&norm, EncodingMode::Symbol)
                    .map(Some)
            }
            None => Some(None),
        }
    }

    /// Converts a [`RelationMatch`] into a [`Citation`] matching `EngramBrain::query_relation` formatting.
    ///
    /// # Arguments
    ///
    /// - `&Lexicon` - Lexicon storing canonical symbol entries.
    /// - `SymbolMask` - Optional query mask selecting which slot(s) form the answer text.
    /// - `&RelationMatch` - Neocortical relational match to format.
    ///
    /// # Returns
    ///
    /// - `Citation` - Formatted semantic or inferred citation with derivation path explanation.
    fn relation_match_to_citation(
        lexicon: &Lexicon,
        mask: SymbolMask,
        matched: &RelationMatch,
    ) -> Citation {
        let (s_mask, r_mask, o_mask): SymbolMask = mask;
        let s_txt: &str = lexicon
            .resolve(matched.get_subject())
            .unwrap_or(WILDCARD_TOKEN);
        let r_txt: &str = lexicon
            .resolve(matched.get_relation())
            .unwrap_or(WILDCARD_TOKEN);
        let o_txt: &str = lexicon
            .resolve(matched.get_object())
            .unwrap_or(WILDCARD_TOKEN);
        let text: String = match (s_mask.is_some(), r_mask.is_some(), o_mask.is_some()) {
            (true, true, false) => o_txt.to_string(),
            (false, true, true) => s_txt.to_string(),
            (true, false, true) => r_txt.to_string(),
            _ => format!("{s_txt} {r_txt} {o_txt}"),
        };
        let is_hypothesis: bool = matched.get_status() == FactStatus::Hypothesis;
        let source: AnswerSource = if matched.get_hops() == DIRECT_QUERY_HOPS && !is_hypothesis {
            AnswerSource::SemanticFact
        } else {
            AnswerSource::InferredFact
        };
        let verified: bool = source == AnswerSource::SemanticFact;
        let explanation: String = Self::format_derivation_path(lexicon, matched.get_path());
        Citation::new(
            text,
            source,
            matched.get_confidence_bps(),
            is_hypothesis,
            verified,
            explanation,
        )
    }

    /// Formats a slice of `(subject, relation, object)` derivation edges using canonical arrow syntax.
    ///
    /// # Arguments
    ///
    /// - `&Lexicon` - Lexicon storing canonical symbol entries.
    /// - `&[(u32, u32, u32)]` - Ordered derivation edges.
    ///
    /// # Returns
    ///
    /// - `String` - Semicolon-separated `s -[r]-> o` derivation explanation.
    fn format_derivation_path(lexicon: &Lexicon, path: &[(u32, u32, u32)]) -> String {
        let mut out: String = String::new();
        for (idx, &(s_id, r_id, o_id)) in path.iter().enumerate() {
            if idx > 0 {
                out.push_str(EXPL_PATH_SEP);
            }
            out.push_str(lexicon.resolve(s_id).unwrap_or(WILDCARD_TOKEN));
            out.push_str(EXPL_ARROW_LEFT);
            out.push_str(lexicon.resolve(r_id).unwrap_or(WILDCARD_TOKEN));
            out.push_str(EXPL_ARROW_RIGHT);
            out.push_str(lexicon.resolve(o_id).unwrap_or(WILDCARD_TOKEN));
        }
        out
    }

    /// Converts an underlying [`QueryAnswer`] into a [`Citation`] with computed verification status.
    ///
    /// # Arguments
    ///
    /// - `QueryAnswer` - Candidate answer returned by `EngramBrain`.
    ///
    /// # Returns
    ///
    /// - `Citation` - Citation tagged with `verified = !is_hypothesis && source == SemanticFact`.
    fn from_query_answer(answer: QueryAnswer) -> Citation {
        let source: AnswerSource = answer.get_source();
        let is_hypothesis: bool = answer.get_is_hypothesis();
        let verified: bool = !is_hypothesis && source == AnswerSource::SemanticFact;
        Citation::new(
            answer.get_text().clone(),
            source,
            answer.get_confidence_bps(),
            is_hypothesis,
            verified,
            answer.get_explanation().clone(),
        )
    }

    /// Converts a hippocampal [`EpisodeMatch`] with non-zero SDR cue overlap into a [`Citation`].
    ///
    /// Labelled episodes are tagged as [`AnswerSource::Concept`] so strict grounding never leaks them.
    /// Pure token-index matches (`cue_bps == 0`) are skipped and handled by [`Self::lexical_candidates`].
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance supplying live episodes and lexicon entries.
    /// - `EpisodeMatch` - Recall hit emitted by `EngramBrain::ask_with_recall`.
    ///
    /// # Returns
    ///
    /// - `Option<Citation>` - Episodic or concept citation when `cue_bps > 0`.
    fn from_episode_match(brain: &EngramBrain, matched: EpisodeMatch) -> Option<Citation> {
        let cue_bps: u16 = matched.get_cue_bps();
        if cue_bps == 0 {
            return None;
        }
        let episode: &Episode = &brain.get_hippocampus().get_episodes()[&matched.get_episode_id()];
        let lexicon: &Lexicon = brain.get_lexicon();
        let (text, source): (String, AnswerSource) = match episode.get_payload() {
            EpisodePayload::Raw => (LABEL_RAW_SDR.to_string(), AnswerSource::Episode),
            EpisodePayload::Symbol(id) | EpisodePayload::Text(id) => (
                lexicon.resolve(id).unwrap_or(WILDCARD_TOKEN).to_string(),
                AnswerSource::Episode,
            ),
            EpisodePayload::Triple {
                subject,
                relation,
                object,
            } => (
                format!(
                    "{} {} {}",
                    lexicon.resolve(subject).unwrap_or(WILDCARD_TOKEN),
                    lexicon.resolve(relation).unwrap_or(WILDCARD_TOKEN),
                    lexicon.resolve(object).unwrap_or(WILDCARD_TOKEN),
                ),
                AnswerSource::Episode,
            ),
            EpisodePayload::Scalar {
                channel,
                value_milli,
            } => (
                format!(
                    "{}={value_milli}",
                    lexicon.resolve(channel).unwrap_or(WILDCARD_TOKEN)
                ),
                AnswerSource::Episode,
            ),
            EpisodePayload::Labelled { label, class_id } => (
                lexicon
                    .resolve(label.unwrap_or(class_id))
                    .unwrap_or(WILDCARD_TOKEN)
                    .to_string(),
                AnswerSource::Concept,
            ),
        };
        let verified: bool = source == AnswerSource::Episode;
        Some(Citation::new(
            text,
            source,
            cue_bps,
            false,
            verified,
            EXPL_EPISODE_RECALL.to_string(),
        ))
    }

    /// Extracts ordered grounding terms, unique set, compound IDs, numeric tokens, and polarity.
    ///
    /// # Arguments
    ///
    /// - `&str` - Trimmed free-form query string.
    ///
    /// # Returns
    ///
    /// - `QueryProfile` - Precomputed grounding profile for `query`.
    fn build_query_profile(query: &str) -> QueryProfile {
        let terms: Vec<String> = SdrEncoder::extract_grounding_terms(query);
        let unique_set: BTreeSet<String> = terms.iter().cloned().collect();
        let compound_ids: Vec<String> = SdrEncoder::extract_compound_ids(query);
        let numeric_terms: Vec<String> = unique_set
            .iter()
            .filter(|tok: &&String| SdrEncoder::is_numeric_or_id(tok))
            .cloned()
            .collect();
        let negated: bool = SdrEncoder::text_has_negation(query);
        QueryProfile {
            terms,
            unique_set,
            compound_ids,
            numeric_terms,
            negated,
        }
    }

    /// Queries the brain's inverted text token index and scores deduplicated notes by exact term overlap.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance supplying the inverted text token index and lexicon.
    /// - `&QueryProfile` - Precomputed grounding profile containing unique query terms.
    /// - `bool` - When `true`, intersects all query-term posting lists; otherwise unions by IDF.
    ///
    /// # Returns
    ///
    /// - `Vec<Citation>` - Deterministic list of verified lexical-fallback citations.
    fn lexical_candidates(
        brain: &EngramBrain,
        profile: &QueryProfile,
        require_all: bool,
    ) -> Vec<Citation> {
        let q_len: usize = profile.unique_set.len();
        if q_len == 0 {
            return Vec::new();
        }
        let query_tokens: Vec<String> = profile.unique_set.iter().cloned().collect();
        let hits: Vec<(u32, u32, u16)> =
            brain.find_text_episodes_by_tokens(&query_tokens, require_all, LEXICAL_CANDIDATE_LIMIT);
        let lexicon: &Lexicon = brain.get_lexicon();
        let mut seen: BTreeSet<u32> = BTreeSet::new();
        let mut citations: Vec<Citation> = Vec::with_capacity(hits.len());
        let mut note_buf: String = String::new();
        let mut note_ranges: Vec<(usize, usize)> = Vec::new();
        for (_, text_id, _) in hits {
            if !seen.insert(text_id) {
                continue;
            }
            let note: &str = lexicon.get_entries()[text_id as usize].get_text().as_str();
            note_buf.clear();
            note_ranges.clear();
            let mut matched: usize = 0;
            SdrEncoder::for_each_grounding_term(note, |term: &str, _| {
                let exists: bool = note_ranges
                    .iter()
                    .any(|&(s, e): &(usize, usize)| &note_buf[s..e] == term);
                if !exists {
                    let start: usize = note_buf.len();
                    note_buf.push_str(term);
                    note_ranges.push((start, note_buf.len()));
                    if profile.unique_set.contains(term) {
                        matched += 1;
                    }
                }
            });
            if matched == 0 {
                continue;
            }
            let coverage: usize = matched.saturating_mul(LEXICAL_COVERAGE_WEIGHT) / q_len;
            let note_denom: usize = note_ranges.len().max(MIN_DENOMINATOR);
            let precision: usize = matched.saturating_mul(LEXICAL_PRECISION_WEIGHT) / note_denom;
            let confidence_bps: u16 =
                coverage.saturating_add(precision).min(LEXICAL_MAX_BPS) as u16;
            citations.push(Citation::new(
                note.to_string(),
                AnswerSource::Episode,
                confidence_bps,
                false,
                true,
                EXPL_LEXICAL_MATCH.to_string(),
            ));
        }
        citations
    }

    /// Deduplicates citations sharing normalized text, source, hypothesis flag, and explanation.
    ///
    /// # Arguments
    ///
    /// - `Vec<Citation>` - Raw candidate citations.
    ///
    /// # Returns
    ///
    /// - `Vec<Citation>` - Deduplicated citations retaining the highest confidence per key.
    fn dedup_citations(citations: Vec<Citation>) -> Vec<Citation> {
        let mut best: BTreeMap<CitationKey, Citation> = BTreeMap::new();
        for citation in citations {
            let key: CitationKey = (
                Self::normalize_text(citation.get_text()),
                citation.get_source(),
                citation.get_is_hypothesis(),
                citation.get_explanation().clone(),
            );
            let replace: bool = match best.get(&key) {
                None => true,
                Some(existing) => citation.get_confidence_bps() > existing.get_confidence_bps(),
            };
            if replace {
                let _: Option<Citation> = best.insert(key, citation);
            }
        }
        best.into_values().collect()
    }

    /// Splits citations into policy-eligible and policy-rejected lists.
    ///
    /// # Arguments
    ///
    /// - `&GroundPolicy` - Policy controlling allowed provenance and hypothesis flags.
    /// - `Vec<Citation>` - Deduplicated candidate citations.
    ///
    /// # Returns
    ///
    /// - `(Vec<Citation>, Vec<Citation>)` - Pair of `(accepted, rejected)` citations.
    fn filter_by_policy(
        policy: &GroundPolicy,
        citations: Vec<Citation>,
    ) -> (Vec<Citation>, Vec<Citation>) {
        let mut accepted: Vec<Citation> = Vec::new();
        let mut rejected: Vec<Citation> = Vec::new();
        for citation in citations {
            if Self::is_allowed(policy, &citation) {
                accepted.push(citation);
            } else {
                rejected.push(citation);
            }
        }
        (accepted, rejected)
    }

    /// Checks whether a single citation satisfies the provenance rules of `policy`.
    ///
    /// Predictions are always excluded. Hypothesis facts are gated by `allow_hypotheses`, and
    /// non-hypothesis inferred facts and concepts are gated by `allow_inferred`.
    ///
    /// # Arguments
    ///
    /// - `&GroundPolicy` - Active policy.
    /// - `&Citation` - Candidate citation to check.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the citation is permitted by `policy`.
    fn is_allowed(policy: &GroundPolicy, citation: &Citation) -> bool {
        let allowed_sources: &[AnswerSource] = if citation.get_is_hypothesis() {
            if policy.get_allow_hypotheses() {
                &GROUND_ALLOWED_NON_PREDICTION
            } else {
                &[]
            }
        } else if policy.get_allow_inferred() {
            &GROUND_ALLOWED_NON_PREDICTION
        } else {
            &GROUND_ALLOWED_VERIFIED
        };
        allowed_sources.contains(&citation.get_source())
    }

    /// Enforces compound-ID, numeric exactness, content coverage, relative order, and negation polarity.
    ///
    /// # Arguments
    ///
    /// - `Vec<Citation>` - Policy-eligible citations.
    /// - `&QueryProfile` - Precomputed query grounding profile with non-empty `unique_set`.
    /// - `&GroundPolicy` - Active policy supplying `min_content_overlap_bps`.
    ///
    /// # Returns
    ///
    /// - `GroundingSplit` - `(matched, negation_rejected, term_rejected)` citation lists.
    fn filter_by_grounding(
        citations: Vec<Citation>,
        profile: &QueryProfile,
        policy: &GroundPolicy,
    ) -> GroundingSplit {
        let q_len: usize = profile.unique_set.len();
        let min_overlap: usize = usize::from(policy.get_min_content_overlap_bps());
        let query_primary: Vec<&str> = Self::primary_order_tokens(&profile.terms);
        let mut matched: Vec<Citation> = Vec::new();
        let mut neg_rejected: Vec<Citation> = Vec::new();
        let mut term_rejected: Vec<Citation> = Vec::new();
        let mut cand_buf: String = String::new();
        let mut cand_unique_ranges: Vec<(usize, usize)> = Vec::new();
        let mut cand_primary_ranges: Vec<(usize, usize)> = Vec::new();
        for citation in citations {
            let evidence: Cow<'_, str> = Self::candidate_evidence_text(&citation);
            if !profile.compound_ids.is_empty() {
                let cand_compounds: Vec<String> = SdrEncoder::extract_compound_ids(&evidence);
                let has_all_compounds: bool = profile
                    .compound_ids
                    .iter()
                    .all(|id: &String| cand_compounds.contains(id));
                if !has_all_compounds {
                    term_rejected.push(citation);
                    continue;
                }
            }
            let is_episode: bool = citation.get_source() == AnswerSource::Episode;
            cand_buf.clear();
            cand_unique_ranges.clear();
            cand_primary_ranges.clear();
            let mut overlap: usize = 0;
            SdrEncoder::for_each_grounding_term(&evidence, |term: &str, is_cjk: bool| {
                let start: usize = cand_buf.len();
                cand_buf.push_str(term);
                let end: usize = cand_buf.len();
                let range: (usize, usize) = (start, end);
                if is_episode && !(is_cjk && term.chars().count() > 1) {
                    cand_primary_ranges.push(range);
                }
                let exists: bool = cand_unique_ranges
                    .iter()
                    .any(|&(s, e): &(usize, usize)| &cand_buf[s..e] == term);
                if !exists {
                    cand_unique_ranges.push(range);
                    if profile.unique_set.contains(term) {
                        overlap += 1;
                    }
                }
            });
            let has_all_numeric: bool = profile.numeric_terms.iter().all(|tok: &String| {
                cand_unique_ranges
                    .iter()
                    .any(|&(s, e): &(usize, usize)| &cand_buf[s..e] == tok.as_str())
            });
            if !has_all_numeric {
                term_rejected.push(citation);
                continue;
            }
            let cov_bps: usize = overlap.saturating_mul(LEXICAL_SCALE) / q_len;
            if cov_bps < min_overlap {
                term_rejected.push(citation);
                continue;
            }
            if is_episode
                && !Self::preserves_primary_order_ranges(
                    &query_primary,
                    &cand_buf,
                    &cand_primary_ranges,
                    &cand_unique_ranges,
                )
            {
                term_rejected.push(citation);
                continue;
            }
            if Self::evidence_has_scoped_negation(&evidence, &profile.unique_set) != profile.negated
            {
                neg_rejected.push(citation);
            } else {
                matched.push(citation);
            }
        }
        (matched, neg_rejected, term_rejected)
    }

    /// Returns `true` when `evidence` contains a negation marker within 4 units before or 2 after a matched term.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate evidence text to inspect.
    /// - `&BTreeSet<String>` - Deduplicated query grounding terms.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether a negation marker falls inside the local scope of any matched query term.
    fn evidence_has_scoped_negation(evidence: &str, query_terms: &BTreeSet<String>) -> bool {
        if !SdrEncoder::text_has_negation(evidence) {
            return false;
        }
        let mut word: String = String::new();
        let mut utf8_buf: [u8; 4] = [0; 4];
        let mut state: (usize, Option<usize>, Option<usize>) = (0, None, None);
        for ch in evidence.chars() {
            if SdrEncoder::is_cjk_char(ch) {
                if Self::flush_negation_word(&mut word, query_terms, &mut state) {
                    return true;
                }
                let single: &str = ch.encode_utf8(&mut utf8_buf);
                let is_neg: bool = SdrEncoder::text_has_negation(single);
                let is_matched: bool = query_terms.contains(single);
                if Self::record_negation_unit(is_neg, is_matched, &mut state) {
                    return true;
                }
            } else if ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | '\'') {
                word.push(ch);
            } else if Self::flush_negation_word(&mut word, query_terms, &mut state) {
                return true;
            }
        }
        Self::flush_negation_word(&mut word, query_terms, &mut state)
    }

    /// Evaluates and clears a buffered non-CJK word run against the local negation window.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Buffered word run, cleared on return.
    /// - `&BTreeSet<String>` - Deduplicated query grounding terms.
    /// - `&mut (usize, Option<usize>, Option<usize>)` - Running `(unit_index, last_neg, last_match)`.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether flushing this word closes a local negation-to-match window.
    fn flush_negation_word(
        word: &mut String,
        query_terms: &BTreeSet<String>,
        state: &mut (usize, Option<usize>, Option<usize>),
    ) -> bool {
        if !word.chars().any(char::is_alphanumeric) {
            word.clear();
            return false;
        }
        let is_neg: bool = SdrEncoder::text_has_negation(word);
        let is_matched: bool = SdrEncoder::extract_grounding_terms(word)
            .iter()
            .any(|tok: &String| query_terms.contains(tok));
        word.clear();
        Self::record_negation_unit(is_neg, is_matched, state)
    }

    /// Advances the unit index and returns `true` when negation lies within `[-4, +2]` of a match.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether the current unit carries negation polarity.
    /// - `bool` - Whether the current unit matches a query grounding term.
    /// - `&mut (usize, Option<usize>, Option<usize>)` - Running `(unit_index, last_neg, last_match)`.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the updated negation and match positions fall within the local window.
    fn record_negation_unit(
        is_neg: bool,
        is_matched: bool,
        state: &mut (usize, Option<usize>, Option<usize>),
    ) -> bool {
        let idx: usize = state.0;
        state.0 += 1;
        if is_neg {
            state.1 = Some(idx);
            if state.2.is_some_and(|matched: usize| idx - matched <= 2) {
                return true;
            }
        }
        if is_matched {
            state.2 = Some(idx);
            if state.1.is_some_and(|neg: usize| idx - neg <= 4) {
                return true;
            }
        }
        false
    }

    /// Returns candidate text plus structured triple slot terms (ignoring boilerplate prose explanations).
    ///
    /// # Arguments
    ///
    /// - `&Citation` - Candidate citation to inspect.
    ///
    /// # Returns
    ///
    /// - `Cow<'_, str>` - Borrowed episode/concept text or owned text augmented with `s -[r]-> o` slots.
    fn candidate_evidence_text(citation: &Citation) -> Cow<'_, str> {
        match citation.get_source() {
            AnswerSource::SemanticFact | AnswerSource::InferredFact => {
                let mut combined: String = citation.get_text().clone();
                let normalized: String = citation
                    .get_explanation()
                    .replace(EXPL_PATH_SEP, " ")
                    .replace(EXPL_ARROW_LEFT, " ")
                    .replace(EXPL_ARROW_RIGHT, " ");
                combined.push(' ');
                combined.push_str(&normalized);
                Cow::Owned(combined)
            }
            _ => Cow::Borrowed(citation.get_text().as_str()),
        }
    }

    /// Filters ordered grounding terms down to primary tokens by excluding multi-character CJK bigrams.
    ///
    /// # Arguments
    ///
    /// - `&[String]` - Ordered grounding terms emitted by `SdrEncoder::extract_grounding_terms`.
    ///
    /// # Returns
    ///
    /// - `Vec<&str>` - Primary content tokens preserving source order.
    fn primary_order_tokens(terms: &[String]) -> Vec<&str> {
        terms
            .iter()
            .filter(|tok: &&String| {
                !(tok.chars().count() > 1 && tok.chars().all(SdrEncoder::is_cjk_char))
            })
            .map(String::as_str)
            .collect()
    }

    /// Verifies that matched primary query tokens appear in non-swapped subsequence order in the candidate.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Primary query content tokens in source order.
    /// - `&str` - Flat backing buffer holding candidate term slices.
    /// - `&[(usize, usize)]` - Byte ranges of primary candidate content tokens in source order.
    /// - `&[(usize, usize)]` - Byte ranges of deduplicated candidate grounding terms.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when all present primary query tokens preserve relative order.
    fn preserves_primary_order_ranges(
        query_primary: &[&str],
        cand_buf: &str,
        cand_primary: &[(usize, usize)],
        cand_unique: &[(usize, usize)],
    ) -> bool {
        let mut cursor: usize = 0;
        for &tok in query_primary {
            let present: bool = cand_unique
                .iter()
                .any(|&(s, e): &(usize, usize)| &cand_buf[s..e] == tok);
            if !present {
                continue;
            }
            let Some(offset) = cand_primary[cursor..]
                .iter()
                .position(|&(s, e): &(usize, usize)| &cand_buf[s..e] == tok)
            else {
                return false;
            };
            cursor += offset + 1;
        }
        true
    }

    /// Groups eligible citations by normalized answer text and applies confidence and margin thresholds.
    ///
    /// # Arguments
    ///
    /// - `&GroundPolicy` - Active policy thresholds and truncation caps.
    /// - `Vec<Citation>` - Eligible, non-empty citations.
    ///
    /// # Returns
    ///
    /// - `GroundVerdict` - Final grounded or abstained verdict.
    fn group_and_decide(policy: &GroundPolicy, citations: Vec<Citation>) -> GroundVerdict {
        let mut grouped: BTreeMap<String, Vec<Citation>> = BTreeMap::new();
        for citation in citations {
            let norm: String = Self::normalize_text(citation.get_text());
            grouped.entry(norm).or_default().push(citation);
        }
        let mut ranked: Vec<CandidateGroup> = Vec::with_capacity(grouped.len());
        for (norm, mut group) in grouped {
            Self::sort_group_citations(&mut group);
            let best_bps: u16 = group
                .first()
                .map_or(0, |cite: &Citation| cite.get_confidence_bps());
            let display_text: String = group
                .first()
                .map_or_else(String::new, |cite: &Citation| cite.get_text().clone());
            ranked.push((best_bps, norm, display_text, group));
        }
        ranked.sort_by(|left: &CandidateGroup, right: &CandidateGroup| {
            (Reverse(left.0), &left.1).cmp(&(Reverse(right.0), &right.1))
        });
        let top_bps: u16 = ranked[0].0;
        let max_alts: usize = policy.get_max_alternatives();
        if top_bps < policy.get_min_confidence_bps() {
            let alts: Vec<Citation> = ranked
                .into_iter()
                .take(max_alts)
                .filter_map(|group: CandidateGroup| group.3.into_iter().next())
                .collect();
            return GroundVerdict::abstained(
                AbstainReason::BelowConfidenceThreshold {
                    best_bps: top_bps,
                    required_bps: policy.get_min_confidence_bps(),
                },
                Vec::new(),
                alts,
            );
        }
        if let Some(runner_up) = ranked.get(1) {
            let runner_up_bps: u16 = runner_up.0;
            let margin: u16 = policy.get_min_margin_bps();
            if top_bps.saturating_sub(runner_up_bps) < margin {
                let alts: Vec<Citation> = ranked
                    .into_iter()
                    .filter(|group: &CandidateGroup| top_bps.saturating_sub(group.0) < margin)
                    .take(max_alts)
                    .filter_map(|group: CandidateGroup| group.3.into_iter().next())
                    .collect();
                return GroundVerdict::abstained(
                    AbstainReason::AmbiguousConflict {
                        top_bps,
                        runner_up_bps,
                    },
                    Vec::new(),
                    alts,
                );
            }
        }
        let (best_bps, _, display_text, mut supporting): CandidateGroup = ranked.swap_remove(0);
        supporting.truncate(policy.get_max_citations());
        GroundVerdict::grounded(display_text, best_bps, supporting)
    }

    /// Sorts supporting citations for the same normalized answer deterministically by descending strength.
    ///
    /// # Arguments
    ///
    /// - `&mut [Citation]` - Mutable slice of supporting citations to order in place.
    fn sort_group_citations(citations: &mut [Citation]) {
        citations.sort_by(|left: &Citation, right: &Citation| {
            (
                Reverse(left.get_confidence_bps()),
                Reverse(Self::source_priority(left.get_source())),
                left.get_is_hypothesis(),
                left.get_explanation(),
                left.get_text(),
            )
                .cmp(&(
                    Reverse(right.get_confidence_bps()),
                    Reverse(Self::source_priority(right.get_source())),
                    right.get_is_hypothesis(),
                    right.get_explanation(),
                    right.get_text(),
                ))
        });
    }

    /// Deterministically ranks rejected or non-overlapping citations and truncates to `limit`.
    ///
    /// # Arguments
    ///
    /// - `Vec<Citation>` - Diagnostic citations to rank.
    /// - `usize` - Maximum number of citations to keep.
    ///
    /// # Returns
    ///
    /// - `Vec<Citation>` - Top-ranked diagnostic citations up to `limit`.
    fn rank_alternatives(citations: Vec<Citation>, limit: usize) -> Vec<Citation> {
        let mut keyed: Vec<(String, Citation)> = citations
            .into_iter()
            .map(|cite: Citation| (Self::normalize_text(cite.get_text()), cite))
            .collect();
        keyed.sort_by(
            |(l_norm, left): &(String, Citation), (r_norm, right): &(String, Citation)| {
                (
                    Reverse(left.get_confidence_bps()),
                    l_norm,
                    Reverse(Self::source_priority(left.get_source())),
                    left.get_is_hypothesis(),
                    left.get_explanation(),
                )
                    .cmp(&(
                        Reverse(right.get_confidence_bps()),
                        r_norm,
                        Reverse(Self::source_priority(right.get_source())),
                        right.get_is_hypothesis(),
                        right.get_explanation(),
                    ))
            },
        );
        keyed
            .into_iter()
            .take(limit)
            .map(|(_, cite): (String, Citation)| cite)
            .collect()
    }

    /// Returns a deterministic tie-break rank favoring direct semantic facts over broader sources.
    ///
    /// # Arguments
    ///
    /// - `AnswerSource` - Provenance category of a citation.
    ///
    /// # Returns
    ///
    /// - `u8` - Higher rank wins equal-confidence ties.
    #[inline(always)]
    fn source_priority(source: AnswerSource) -> u8 {
        GROUND_SOURCE_PRIORITIES
            .iter()
            .find(|&&(kind, _): &&(AnswerSource, u8)| kind == source)
            .map_or(PRIO_PREDICTION, |&(_, prio): &(AnswerSource, u8)| prio)
    }
}
