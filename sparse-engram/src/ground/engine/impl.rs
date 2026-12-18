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

    /// Creates a [`GroundedQuery`] configured with the supplied [`GroundPolicy`].
    ///
    /// # Arguments
    ///
    /// - `GroundPolicy` - Policy governing verification, thresholds, and truncation limits.
    ///
    /// # Returns
    ///
    /// - `Self` - Grounded query evaluator using `policy`.
    #[inline(always)]
    #[must_use]
    pub fn with_policy(policy: GroundPolicy) -> Self {
        Self::new(policy)
    }

    /// Evaluates a single wildcard or free-form query against `brain` without generating unconstrained prose.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance supplying stored facts and live episodes.
    /// - `&str` - Query string (three-token single-`?` wildcard triple or free-form text).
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
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        let wildcards: usize = parts
            .iter()
            .filter(|tok: &&&str| **tok == WILDCARD_TOKEN)
            .count();
        if parts.len() == TRIPLE_TOKEN_COUNT && wildcards == SINGLE_WILDCARD_COUNT {
            let subject: Option<&str> = Self::wildcard_slot(parts[0]);
            let relation: Option<&str> = Self::wildcard_slot(parts[1]);
            let object: Option<&str> = Self::wildcard_slot(parts[2]);
            return self.answer_relation(brain, subject, relation, object);
        }
        let mut raw_citations: Vec<Citation> = brain
            .ask(trimmed, QUERY_CANDIDATE_LIMIT)
            .into_iter()
            .chain(brain.recall_text(trimmed, QUERY_CANDIDATE_LIMIT))
            .map(Self::from_query_answer)
            .collect();
        if policy.get_allow_lexical_fallback() {
            let lexical: Vec<Citation> = Self::lexical_candidates(brain, trimmed, policy);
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
            let required: BTreeSet<String> = Self::required_overlap_tokens(trimmed);
            let (matched, unmatched): (Vec<Citation>, Vec<Citation>) =
                Self::filter_by_token_overlap(filtered, &required);
            if matched.is_empty() {
                let alts: Vec<Citation> =
                    Self::rank_alternatives(unmatched, policy.get_max_alternatives());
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
        if subject.is_none() && relation.is_none() && object.is_none() {
            return GroundVerdict::abstained(AbstainReason::EmptyQuery, Vec::new(), Vec::new());
        }
        let raw_citations: Vec<Citation> = brain
            .query_relation(subject, relation, object, QUERY_CANDIDATE_LIMIT)
            .into_iter()
            .map(Self::from_query_answer)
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
        let has_empty: bool = s_norm.is_empty() || r_norm.is_empty() || o_norm.is_empty();
        if has_empty {
            return GroundVerdict::abstained(AbstainReason::EmptyQuery, Vec::new(), Vec::new());
        }
        let lexicon: &Lexicon = brain.get_lexicon();
        let s_id: Option<u32> = lexicon.lookup_with_mode(&s_norm, EncodingMode::Symbol);
        let r_id: Option<u32> = lexicon.lookup_with_mode(&r_norm, EncodingMode::Symbol);
        let o_id: Option<u32> = lexicon.lookup_with_mode(&o_norm, EncodingMode::Symbol);
        if let (Some(sid), Some(rid), Some(oid)) = (s_id, r_id, o_id)
            && let Some(fact) = brain.get_neocortex().get_fact(sid, rid, oid)
        {
            let is_hypothesis: bool = *fact.get_status() == FactStatus::Hypothesis;
            let confidence_bps: u16 = fact.get_confidence_bps();
            let source: AnswerSource = if is_hypothesis {
                AnswerSource::InferredFact
            } else {
                AnswerSource::SemanticFact
            };
            let verified: bool = !is_hypothesis;
            let claim_text: String = format!("{s_norm} {r_norm} {o_norm}");
            let prefix: &str = if is_hypothesis {
                EXPL_HYPOTHESIS_FACT
            } else {
                EXPL_DIRECT_FACT
            };
            let explanation: String = format!("{prefix}: {s_norm} -[{r_norm}]-> {o_norm}");
            let citation: Citation = Citation::new(
                claim_text.clone(),
                source,
                confidence_bps,
                is_hypothesis,
                verified,
                explanation,
            );
            if is_hypothesis && !policy.get_allow_hypotheses() {
                let mut alts: Vec<Citation> = vec![citation];
                alts.truncate(policy.get_max_alternatives());
                return GroundVerdict::abstained(
                    AbstainReason::OnlyUnverifiedOrHypothesis,
                    Vec::new(),
                    alts,
                );
            }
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
            return GroundVerdict::grounded(claim_text, confidence_bps, vec![citation]);
        }
        if policy.get_allow_inferred() || policy.get_allow_hypotheses() {
            return self.answer_relation(brain, Some(subject), Some(relation), Some(object));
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

    /// Converts an underlying [`QueryAnswer`] into a [`Citation`] with computed verification status.
    ///
    /// # Arguments
    ///
    /// - `QueryAnswer` - Candidate answer returned by `EngramBrain`.
    ///
    /// # Returns
    ///
    /// - `Citation` - Citation tagged with `verified = !is_hypothesis && (SemanticFact | Episode)`.
    fn from_query_answer(answer: QueryAnswer) -> Citation {
        let source: AnswerSource = answer.get_source();
        let is_hypothesis: bool = answer.get_is_hypothesis();
        let verified: bool =
            !is_hypothesis && matches!(source, AnswerSource::SemanticFact | AnswerSource::Episode);
        Citation::new(
            answer.get_text().clone(),
            source,
            answer.get_confidence_bps(),
            is_hypothesis,
            verified,
            answer.get_explanation().clone(),
        )
    }

    /// Scans live hippocampal text episodes for exact normalized token overlap.
    ///
    /// # Arguments
    ///
    /// - `&EngramBrain` - Brain instance whose live hippocampal text episodes are scanned.
    /// - `&str` - Trimmed free-form query string.
    /// - `&GroundPolicy` - Active policy supplying the minimum overlap threshold.
    ///
    /// # Returns
    ///
    /// - `Vec<Citation>` - Deterministic list of verified lexical-fallback citations.
    fn lexical_candidates(
        brain: &EngramBrain,
        query: &str,
        policy: &GroundPolicy,
    ) -> Vec<Citation> {
        let q_set: BTreeSet<String> = SdrEncoder::tokenize(query).into_iter().collect();
        let q_len: usize = q_set.len();
        if q_len == 0 {
            return Vec::new();
        }
        let mut notes: BTreeSet<String> = BTreeSet::new();
        let lexicon: &Lexicon = brain.get_lexicon();
        let hippocampus: &Hippocampus = brain.get_hippocampus();
        for ep in hippocampus.get_episodes().values() {
            if let EpisodePayload::Text(text_id) = *ep.get_payload() {
                let text: &str = lexicon.get_entries()[text_id as usize].get_text().as_str();
                let _: bool = notes.insert(text.to_string());
            }
        }
        let min_conf: usize = usize::from(policy.get_min_confidence_bps());
        let mut citations: Vec<Citation> = Vec::new();
        for note in notes {
            let note_tokens: BTreeSet<String> = SdrEncoder::tokenize(&note).into_iter().collect();
            let matched: usize = q_set.intersection(&note_tokens).count();
            let recall_bps: usize = matched
                .saturating_mul(LEXICAL_SCALE)
                .checked_div(q_len)
                .unwrap_or(0);
            if matched > 0 && recall_bps >= min_conf {
                let coverage: usize = matched
                    .saturating_mul(LEXICAL_COVERAGE_WEIGHT)
                    .checked_div(q_len)
                    .unwrap_or(0);
                let note_denom: usize = note_tokens.len().max(MIN_DENOMINATOR);
                let precision: usize = matched
                    .saturating_mul(LEXICAL_PRECISION_WEIGHT)
                    .checked_div(note_denom)
                    .unwrap_or(0);
                let confidence_bps: u16 =
                    coverage.saturating_add(precision).min(LEXICAL_MAX_BPS) as u16;
                citations.push(Citation::new(
                    note,
                    AnswerSource::Episode,
                    confidence_bps,
                    false,
                    true,
                    EXPL_LEXICAL_MATCH.to_string(),
                ));
            }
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

    /// Extracts distinct normalized query tokens of at least three characters or containing CJK/Kana, falling back to all tokens.
    ///
    /// # Arguments
    ///
    /// - `&str` - Trimmed free-form query string.
    ///
    /// # Returns
    ///
    /// - `BTreeSet<String>` - Required token set for overlap filtering.
    fn required_overlap_tokens(query: &str) -> BTreeSet<String> {
        let all_tokens: BTreeSet<String> = SdrEncoder::tokenize(query).into_iter().collect();
        let significant: BTreeSet<String> = all_tokens
            .iter()
            .filter(|tok: &&String| {
                tok.chars().count() >= MIN_OVERLAP_TOKEN_CHARS
                    || tok.chars().any(SdrEncoder::is_cjk_char)
            })
            .cloned()
            .collect();
        if significant.is_empty() {
            all_tokens
        } else {
            significant
        }
    }

    /// Splits citations into those sharing at least one required token in text or explanation and those without.
    ///
    /// # Arguments
    ///
    /// - `Vec<Citation>` - Policy-eligible citations.
    /// - `&BTreeSet<String>` - Required normalized query tokens.
    ///
    /// # Returns
    ///
    /// - `(Vec<Citation>, Vec<Citation>)` - Pair of `(matched, unmatched)` citations.
    fn filter_by_token_overlap(
        citations: Vec<Citation>,
        required: &BTreeSet<String>,
    ) -> (Vec<Citation>, Vec<Citation>) {
        let mut matched: Vec<Citation> = Vec::new();
        let mut unmatched: Vec<Citation> = Vec::new();
        for citation in citations {
            let text_tokens: Vec<String> = SdrEncoder::tokenize(citation.get_text());
            let expl_tokens: Vec<String> = SdrEncoder::tokenize(citation.get_explanation());
            let has_overlap: bool = text_tokens
                .iter()
                .chain(expl_tokens.iter())
                .any(|tok: &String| required.contains(tok));
            if has_overlap {
                matched.push(citation);
            } else {
                unmatched.push(citation);
            }
        }
        (matched, unmatched)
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
