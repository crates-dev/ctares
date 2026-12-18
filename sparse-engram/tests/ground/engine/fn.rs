use super::*;

fn build_hypothesis_brain() -> (EngramBrain, u16) {
    let mut brain: EngramBrain = EngramBrain::default();
    for idx in 0..3_usize {
        let sx: String = format!("sx_{idx}");
        let sy: String = format!("sy_{idx}");
        let sz: String = format!("sz_{idx}");
        let _: ObservationReport = brain.observe_triple(&sx, "rel_a", &sy).unwrap();
        let _: ObservationReport = brain.observe_triple(&sy, "rel_b", &sz).unwrap();
        let _: ObservationReport = brain.observe_triple(&sx, "rel_c", &sz).unwrap();
    }
    let _: ObservationReport = brain.observe_triple("hx_0", "rel_a", "hy_0").unwrap();
    let _: ObservationReport = brain.observe_triple("hy_0", "rel_b", "hz_0").unwrap();
    let report: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    assert!(report.get_hypotheses_created() >= 1);
    let sid: u32 = brain
        .get_lexicon()
        .lookup_with_mode("hx_0", EncodingMode::Symbol)
        .unwrap();
    let rid: u32 = brain
        .get_lexicon()
        .lookup_with_mode("rel_c", EncodingMode::Symbol)
        .unwrap();
    let oid: u32 = brain
        .get_lexicon()
        .lookup_with_mode("hz_0", EncodingMode::Symbol)
        .unwrap();
    let fact: &SemanticFact = brain.get_neocortex().get_fact(sid, rid, oid).unwrap();
    assert_eq!(*fact.get_status(), FactStatus::Hypothesis);
    let conf: u16 = fact.get_confidence_bps();
    (brain, conf)
}

#[test]
fn empty_query_and_invalid_policy_abstain() {
    let brain: EngramBrain = EngramBrain::default();
    let strict: GroundedQuery = GroundedQuery::strict();
    for raw in ["", "   ", "\t\n"] {
        let verdict: GroundVerdict = strict.answer(&brain, raw);
        assert!(verdict.is_abstained());
        assert_eq!(
            verdict.try_get_abstain_reason(),
            Some(AbstainReason::EmptyQuery)
        );
    }
    let empty_rel: GroundVerdict = strict.answer_relation(&brain, None, None, None);
    assert_eq!(
        empty_rel.try_get_abstain_reason(),
        Some(AbstainReason::EmptyQuery)
    );
    for (s, r, o) in [("", "r", "o"), ("s", "  ", "o"), ("s", "r", "")] {
        let claim: GroundVerdict = strict.check_claim(&brain, s, r, o);
        assert_eq!(
            claim.try_get_abstain_reason(),
            Some(AbstainReason::EmptyQuery)
        );
    }
    let mut bad_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = bad_policy.set_min_confidence_bps(BPS_SCALE + 1);
    let invalid: GroundedQuery = GroundedQuery::with_policy(bad_policy);
    assert_eq!(
        invalid.answer(&brain, "").try_get_abstain_reason(),
        Some(AbstainReason::InvalidPolicy)
    );
    assert_eq!(
        invalid
            .answer_relation(&brain, Some("a"), None, None)
            .try_get_abstain_reason(),
        Some(AbstainReason::InvalidPolicy)
    );
    assert_eq!(
        invalid
            .check_claim(&brain, "a", "b", "c")
            .try_get_abstain_reason(),
        Some(AbstainReason::InvalidPolicy)
    );
}

#[test]
fn direct_fact_is_grounded_and_unknown_question_abstains() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain
        .observe_triple("France", "has_capital", "Paris")
        .unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let verdict: GroundVerdict = strict.answer(&brain, "france has_capital ?");
    assert!(verdict.is_grounded());
    assert_eq!(verdict.try_get_answer().as_deref(), Some("paris"));
    assert!(verdict.get_confidence_bps() >= BPS_HALF);
    assert_eq!(verdict.get_citations().len(), 1);
    let cite: &Citation = &verdict.get_citations()[0];
    assert_eq!(cite.get_source(), AnswerSource::SemanticFact);
    assert!(cite.get_verified());
    assert!(!cite.get_is_hypothesis());
    let reverse: GroundVerdict =
        strict.answer_relation(&brain, None, Some("has_capital"), Some("paris"));
    assert!(reverse.is_grounded());
    assert_eq!(reverse.try_get_answer().as_deref(), Some("france"));
    let free_form: GroundVerdict = strict.answer(&brain, "what is france has_capital");
    assert!(free_form.is_grounded());
    assert_eq!(free_form.try_get_answer().as_deref(), Some("paris"));
    let unknown: GroundVerdict = strict.answer(&brain, "what is the capital of atlantis");
    assert!(unknown.is_abstained());
    assert_eq!(
        unknown.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let unknown_rel: GroundVerdict =
        strict.answer_relation(&brain, Some("atlantis"), Some("has_capital"), None);
    assert_eq!(
        unknown_rel.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
}

#[test]
fn multihop_inheritance_abstains_in_strict_and_grounds_with_inferred() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain.observe_triple("whale", "is_a", "mammal").unwrap();
    let _: ObservationReport = brain
        .observe_triple("mammal", "has_trait", "warm_blooded")
        .unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let denied: GroundVerdict = strict.answer(&brain, "whale has_trait ?");
    assert!(denied.is_abstained());
    assert_eq!(
        denied.try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert!(!denied.get_alternatives().is_empty());
    let alt: &Citation = &denied.get_alternatives()[0];
    assert_eq!(alt.get_text(), "warm_blooded");
    assert_eq!(alt.get_source(), AnswerSource::InferredFact);
    assert!(!alt.get_verified());
    let inferred: GroundedQuery = GroundedQuery::with_policy(GroundPolicy::with_inferred());
    let allowed: GroundVerdict = inferred.answer(&brain, "whale has_trait ?");
    assert!(allowed.is_grounded());
    assert_eq!(allowed.try_get_answer().as_deref(), Some("warm_blooded"));
    assert_eq!(
        allowed.get_citations()[0].get_source(),
        AnswerSource::InferredFact
    );
    assert!(!allowed.get_citations()[0].get_verified());
    assert!(!allowed.get_citations()[0].get_is_hypothesis());
}

#[test]
fn rem_hypothesis_requires_allow_hypotheses() {
    let (brain, hyp_conf): (EngramBrain, u16) = build_hypothesis_brain();
    let strict: GroundedQuery = GroundedQuery::strict();
    let denied_strict: GroundVerdict = strict.answer(&brain, "hx_0 rel_c ?");
    assert_eq!(
        denied_strict.try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert!(
        denied_strict
            .get_alternatives()
            .iter()
            .any(|cite: &Citation| cite.get_is_hypothesis() && cite.get_text() == "hz_0")
    );
    let denied_inferred: GroundVerdict =
        GroundedQuery::with_policy(GroundPolicy::with_inferred()).answer(&brain, "hx_0 rel_c ?");
    assert_eq!(
        denied_inferred.try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    let mut hyp_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = hyp_policy
        .set_allow_hypotheses(true)
        .set_min_confidence_bps(hyp_conf.min(BPS_HALF));
    let hyp_engine: GroundedQuery = GroundedQuery::with_policy(hyp_policy);
    let allowed: GroundVerdict = hyp_engine.answer(&brain, "hx_0 rel_c ?");
    assert!(allowed.is_grounded());
    assert_eq!(allowed.try_get_answer().as_deref(), Some("hz_0"));
    assert!(allowed.get_citations()[0].get_is_hypothesis());
    assert!(!allowed.get_citations()[0].get_verified());
}

#[test]
fn conflicting_facts_abstain_with_ambiguous_conflict_and_alternatives() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain
        .observe_triple("france", "has_capital", "paris")
        .unwrap();
    let _: ObservationReport = brain
        .observe_triple("france", "has_capital", "lyon")
        .unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let verdict: GroundVerdict = strict.answer(&brain, "france has_capital ?");
    assert!(verdict.is_abstained());
    assert!(matches!(
        verdict.try_get_abstain_reason(),
        Some(AbstainReason::AmbiguousConflict {
            top_bps: 9_000,
            runner_up_bps: 9_000,
        })
    ));
    let alt_texts: Vec<&str> = verdict
        .get_alternatives()
        .iter()
        .map(|cite: &Citation| cite.get_text().as_str())
        .collect();
    assert_eq!(alt_texts, vec!["lyon", "paris"]);
    let mut capped_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = capped_policy.set_max_alternatives(1);
    let capped: GroundedQuery = GroundedQuery::with_policy(capped_policy);
    let capped_verdict: GroundVerdict = capped.answer(&brain, "france has_capital ?");
    assert_eq!(capped_verdict.get_alternatives().len(), 1);
}

#[test]
fn no_token_overlap_and_below_confidence_threshold_abstain() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain
        .observe_labelled_text("warm sunny beach", "summer")
        .unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let overlap_verdict: GroundVerdict = strict.answer(&brain, "warm sunny beach");
    assert!(overlap_verdict.is_abstained());
    assert_eq!(
        overlap_verdict.try_get_abstain_reason(),
        Some(AbstainReason::NoTokenOverlap)
    );
    assert!(!overlap_verdict.get_alternatives().is_empty());
    let mut no_overlap_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = no_overlap_policy.set_require_lexicon_term_match(false);
    let no_overlap_check: GroundedQuery = GroundedQuery::with_policy(no_overlap_policy);
    let relaxed: GroundVerdict = no_overlap_check.answer(&brain, "warm sunny beach");
    assert!(relaxed.is_grounded());
    assert_eq!(relaxed.try_get_answer().as_deref(), Some("summer"));
    let _: ObservationReport = brain
        .observe_triple("france", "has_capital", "paris")
        .unwrap();
    let _: ObservationReport = brain
        .observe_triple("france", "has_capital", "paris")
        .unwrap();
    let repeated: GroundVerdict = strict.answer(&brain, "france has_capital ?");
    assert!(repeated.is_grounded());
    let mut high_conf: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = high_conf.set_min_confidence_bps(9_500);
    let demanding: GroundedQuery = GroundedQuery::with_policy(high_conf);
    let low_verdict: GroundVerdict = demanding.answer(&brain, "france has_capital ?");
    assert!(low_verdict.is_abstained());
    assert!(matches!(
        low_verdict.try_get_abstain_reason(),
        Some(AbstainReason::BelowConfidenceThreshold {
            required_bps: 9_500,
            ..
        })
    ));
    let mut extreme_conf: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = extreme_conf.set_min_confidence_bps(9_900);
    let extreme: GroundedQuery = GroundedQuery::with_policy(extreme_conf);
    let _: ObservationReport = brain.observe_text("the quick brown fox").unwrap();
    let low_fox: GroundVerdict = extreme.answer(&brain, "fox");
    assert!(matches!(
        low_fox.try_get_abstain_reason(),
        Some(AbstainReason::BelowConfidenceThreshold {
            best_bps: 8_375,
            required_bps: 9_900,
        })
    ));
}

#[test]
fn lexical_fallback_handles_short_word_ties_concise_preference_and_cap() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain.observe_text("The quick brown fox").unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let single: GroundVerdict = strict.answer(&brain, "fox");
    assert!(single.is_grounded());
    assert_eq!(
        single.try_get_answer().as_deref(),
        Some("The quick brown fox")
    );
    assert_eq!(single.get_confidence_bps(), 8_375);
    assert_eq!(
        single.get_citations()[0].get_source(),
        AnswerSource::Episode
    );
    assert!(single.get_citations()[0].get_verified());
    let mut no_lex_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = no_lex_policy.set_allow_lexical_fallback(false);
    let no_lex: GroundedQuery = GroundedQuery::with_policy(no_lex_policy);
    let without_lex: GroundVerdict = no_lex.answer(&brain, "fox");
    assert!(without_lex.get_confidence_bps() < 8_375);
    let mut one_cite_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = one_cite_policy.set_max_citations(1);
    let one_cite: GroundedQuery = GroundedQuery::with_policy(one_cite_policy);
    assert!(one_cite.answer(&brain, "fox").get_citations().len() <= 1);
    let _: ObservationReport = brain.observe_text("The slow red fox").unwrap();
    let tied: GroundVerdict = strict.answer(&brain, "fox");
    assert!(tied.is_abstained());
    assert_eq!(
        tied.try_get_abstain_reason(),
        Some(AbstainReason::AmbiguousConflict {
            top_bps: 8_375,
            runner_up_bps: 8_375,
        })
    );
    assert_eq!(tied.get_alternatives().len(), 2);
    let mut concise_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = concise_brain.observe_text("fox").unwrap();
    let _: ObservationReport = concise_brain
        .observe_text("the quick brown fox jumps over the lazy dog")
        .unwrap();
    let concise: GroundVerdict = strict.answer(&concise_brain, "fox");
    assert!(concise.is_grounded());
    assert_eq!(concise.try_get_answer().as_deref(), Some("fox"));
    let mut short_tok_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = short_tok_brain.observe_text("go run fast").unwrap();
    let short_hit: GroundVerdict = strict.answer(&short_tok_brain, "go");
    assert!(short_hit.is_grounded());
    assert_eq!(short_hit.try_get_answer().as_deref(), Some("go run fast"));
    let mut dedup_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = dedup_brain.observe_text("Fox").unwrap();
    let _: ObservationReport = dedup_brain.observe_text("fox").unwrap();
    let merged: GroundVerdict = strict.answer(&dedup_brain, "fox");
    assert!(merged.is_grounded());
}

#[test]
fn check_claim_handles_direct_missing_inferred_hypothesis_and_threshold() {
    let (mut brain, hyp_conf): (EngramBrain, u16) = build_hypothesis_brain();
    let _: ObservationReport = brain
        .observe_triple("France", "has_capital", "Paris")
        .unwrap();
    let _: ObservationReport = brain.observe_triple("whale", "is_a", "mammal").unwrap();
    let _: ObservationReport = brain
        .observe_triple("mammal", "has_trait", "warm_blooded")
        .unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let inferred: GroundedQuery = GroundedQuery::with_policy(GroundPolicy::with_inferred());
    let direct: GroundVerdict = strict.check_claim(&brain, "  France ", "HAS_CAPITAL", " paris ");
    assert!(direct.is_grounded());
    assert_eq!(
        direct.try_get_answer().as_deref(),
        Some("france has_capital paris")
    );
    assert_eq!(
        direct.get_citations()[0].get_source(),
        AnswerSource::SemanticFact
    );
    assert!(direct.get_citations()[0].get_verified());
    let missing_strict: GroundVerdict =
        strict.check_claim(&brain, "france", "has_capital", "berlin");
    let missing_inf: GroundVerdict =
        inferred.check_claim(&brain, "france", "has_capital", "berlin");
    assert_eq!(
        missing_strict.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        missing_inf.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let inf_strict: GroundVerdict =
        strict.check_claim(&brain, "whale", "has_trait", "warm_blooded");
    assert_eq!(
        inf_strict.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let inf_allowed: GroundVerdict =
        inferred.check_claim(&brain, "whale", "has_trait", "warm_blooded");
    assert!(inf_allowed.is_grounded());
    assert_eq!(
        inf_allowed.try_get_answer().as_deref(),
        Some("whale has_trait warm_blooded")
    );
    let hyp_strict: GroundVerdict = strict.check_claim(&brain, "hx_0", "rel_c", "hz_0");
    assert_eq!(
        hyp_strict.try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    let hyp_inf: GroundVerdict = inferred.check_claim(&brain, "hx_0", "rel_c", "hz_0");
    assert_eq!(
        hyp_inf.try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    let mut hyp_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = hyp_policy
        .set_allow_hypotheses(true)
        .set_min_confidence_bps(hyp_conf.min(BPS_HALF));
    let hyp_engine: GroundedQuery = GroundedQuery::with_policy(hyp_policy);
    let hyp_ok: GroundVerdict = hyp_engine.check_claim(&brain, "hx_0", "rel_c", "hz_0");
    assert!(hyp_ok.is_grounded());
    assert!(hyp_ok.get_citations()[0].get_is_hypothesis());
    let mut high_conf: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = high_conf.set_min_confidence_bps(9_500);
    let demanding: GroundedQuery = GroundedQuery::with_policy(high_conf);
    let low_claim: GroundVerdict = demanding.check_claim(&brain, "france", "has_capital", "paris");
    assert_eq!(
        low_claim.try_get_abstain_reason(),
        Some(AbstainReason::BelowConfidenceThreshold {
            best_bps: 9_000,
            required_bps: 9_500,
        })
    );
}

#[test]
fn batch_answer_preserves_order_and_strict_drops_concept_candidates() {
    let mut brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = brain
        .observe_triple("france", "has_capital", "paris")
        .unwrap();
    let _: ObservationReport = brain.observe_triple("whale", "is_a", "mammal").unwrap();
    let _: ObservationReport = brain
        .observe_triple("mammal", "has_trait", "warm_blooded")
        .unwrap();
    let _: ObservationReport = brain
        .observe_labelled_text("warm sunny beach", "summer")
        .unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let queries: [&str; 4] = [
        "",
        "france has_capital ?",
        "whale has_trait ?",
        "unknown_entity_xyz",
    ];
    let strict_out: Vec<GroundVerdict> = strict.batch_answer(&brain, &queries);
    assert_eq!(strict_out.len(), 4);
    assert_eq!(
        strict_out[0].try_get_abstain_reason(),
        Some(AbstainReason::EmptyQuery)
    );
    assert_eq!(strict_out[1].try_get_answer().as_deref(), Some("paris"));
    assert_eq!(
        strict_out[2].try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert_eq!(
        strict_out[3].try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let inferred: GroundedQuery = GroundedQuery::with_policy(GroundPolicy::with_inferred());
    let inferred_out: Vec<GroundVerdict> = inferred.batch_answer(&brain, &queries);
    assert_eq!(
        inferred_out[2].try_get_answer().as_deref(),
        Some("warm_blooded")
    );
    let concept_query: GroundVerdict = strict.answer(&brain, "warm sunny beach");
    assert_eq!(
        concept_query.try_get_abstain_reason(),
        Some(AbstainReason::NoTokenOverlap)
    );
}

#[test]
fn unmaterialized_rule_hypothesis_matches_across_answer_and_check_claim() {
    let (mut brain, _): (EngramBrain, u16) = build_hypothesis_brain();
    let _: ObservationReport = brain.observe_triple("ux_0", "rel_a", "uy_0").unwrap();
    let _: ObservationReport = brain.observe_triple("uy_0", "rel_b", "uz_0").unwrap();
    let materialized: Option<&SemanticFact> = brain
        .get_lexicon()
        .lookup_with_mode("ux_0", EncodingMode::Symbol)
        .and_then(|sid: u32| {
            let rid: u32 = brain
                .get_lexicon()
                .lookup_with_mode("rel_c", EncodingMode::Symbol)?;
            let oid: u32 = brain
                .get_lexicon()
                .lookup_with_mode("uz_0", EncodingMode::Symbol)?;
            brain.get_neocortex().get_fact(sid, rid, oid)
        });
    assert!(materialized.is_none());
    let strict: GroundedQuery = GroundedQuery::strict();
    let inferred: GroundedQuery = GroundedQuery::with_policy(GroundPolicy::with_inferred());
    let mut hyp_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = hyp_policy.set_allow_hypotheses(true);
    let hyp_engine: GroundedQuery = GroundedQuery::with_policy(hyp_policy);
    assert_eq!(
        strict
            .answer(&brain, "ux_0 rel_c ?")
            .try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert_eq!(
        strict
            .check_claim(&brain, "ux_0", "rel_c", "uz_0")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        inferred
            .answer(&brain, "ux_0 rel_c ?")
            .try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert_eq!(
        inferred
            .check_claim(&brain, "ux_0", "rel_c", "uz_0")
            .try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    let ans_hyp: GroundVerdict = hyp_engine.answer(&brain, "ux_0 rel_c ?");
    assert!(ans_hyp.is_grounded());
    assert_eq!(ans_hyp.try_get_answer().as_deref(), Some("uz_0"));
    assert!(ans_hyp.get_citations()[0].get_is_hypothesis());
    let claim_hyp: GroundVerdict = hyp_engine.check_claim(&brain, "ux_0", "rel_c", "uz_0");
    assert!(claim_hyp.is_grounded());
    assert_eq!(
        claim_hyp.try_get_answer().as_deref(),
        Some("ux_0 rel_c uz_0")
    );
    assert!(claim_hyp.get_citations()[0].get_is_hypothesis());
    assert_eq!(claim_hyp.get_confidence_bps(), ans_hyp.get_confidence_bps());
    let _: ObservationReport = brain.observe_triple("whale", "is_a", "mammal").unwrap();
    let _: ObservationReport = brain
        .observe_triple("mammal", "has_trait", "warm_blooded")
        .unwrap();
    assert_eq!(
        hyp_engine
            .answer(&brain, "whale has_trait ?")
            .try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert_eq!(
        hyp_engine
            .check_claim(&brain, "whale", "has_trait", "warm_blooded")
            .try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
}

#[test]
fn cjk_notes_ground_and_count_as_significant_overlap_tokens() {
    let mut brain: EngramBrain = EngramBrain::default();
    let note: &str =
        "\u{670D}\u{52A1}\u{5668}\u{6570}\u{636E}\u{5E93}\u{7AEF}\u{53E3}\u{662F} 5432";
    let _: ObservationReport = brain.observe_text(note).unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let hit: GroundVerdict = strict.answer(&brain, "\u{6570}\u{636E}\u{5E93}");
    assert!(hit.is_grounded());
    assert_eq!(hit.try_get_answer().as_deref(), Some(note));
    let mixed_hit: GroundVerdict = strict.answer(&brain, "\u{6570}\u{636E}\u{5E93} port");
    assert!(mixed_hit.is_grounded());
    assert_eq!(mixed_hit.try_get_answer().as_deref(), Some(note));
    let miss: GroundVerdict = strict.answer(&brain, "\u{5929}\u{6C14}\u{9884}\u{62A5}");
    assert_eq!(
        miss.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let mut jp_brain: EngramBrain = EngramBrain::default();
    let jp_note: &str = "\u{30B5}\u{30FC}\u{30D0}\u{30FC}\u{8A2D}\u{5B9A} 5432";
    let _: ObservationReport = jp_brain.observe_text(jp_note).unwrap();
    let jp_hit: GroundVerdict = strict.answer(&jp_brain, "\u{30B5}\u{30FC}\u{30D0}\u{30FC} host");
    assert!(jp_hit.is_grounded());
    assert_eq!(jp_hit.try_get_answer().as_deref(), Some(jp_note));
}

#[test]
fn forgotten_text_episode_is_not_resurrected_from_lexicon() {
    let mut brain: EngramBrain = EngramBrain::default();
    let secret_obs: ObservationReport = brain.observe_text("alpha secret note").unwrap();
    let secret_id: u32 = secret_obs.try_get_episode_id().unwrap();
    let _: ObservationReport = brain.observe_text("beta public note").unwrap();
    let _: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let before: GroundVerdict = strict.answer(&brain, "alpha");
    assert!(before.is_grounded());
    assert_eq!(
        before.try_get_answer().as_deref(),
        Some("alpha secret note")
    );
    assert!(brain.forget_episode(secret_id));
    assert!(!brain.forget_episode(secret_id));
    assert!(
        brain
            .get_lexicon()
            .lookup_with_mode("alpha secret note", EncodingMode::Text)
            .is_some()
    );
    let after: GroundVerdict = strict.answer(&brain, "alpha");
    assert_eq!(
        after.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let kept: GroundVerdict = strict.answer(&brain, "beta");
    assert!(kept.is_grounded());
    assert_eq!(kept.try_get_answer().as_deref(), Some("beta public note"));
    let _: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    assert_eq!(
        strict.answer(&brain, "alpha").try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict.answer(&brain, "beta").try_get_answer().as_deref(),
        Some("beta public note")
    );
}

#[test]
fn ground_engine_handles_freeform_unverified_object_mask_and_lexical_edges() {
    let mut brain: EngramBrain = EngramBrain::compact();
    let _: ObservationReport = brain.observe_triple("whale", "is_a", "mammal").unwrap();
    let _: ObservationReport = brain.observe_triple("mammal", "has_trait", "warm").unwrap();
    let _: ObservationReport = brain.observe_triple("mammal", "has_trait", "milk").unwrap();
    let _: ObservationReport = brain.observe_triple("mammal", "has_trait", "hair").unwrap();
    let _: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let unverified: GroundVerdict = strict.answer(&brain, "whale has_trait");
    assert_eq!(
        unverified.try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert!(unverified.get_alternatives().len() >= 2);
    let obj_only: GroundVerdict = strict.answer_relation(&brain, None, None, Some("mammal"));
    assert!(obj_only.is_grounded());
    assert_eq!(
        obj_only.try_get_answer().as_deref(),
        Some("whale is_a mammal")
    );
    let mut lex_brain: EngramBrain = EngramBrain::compact();
    let _: ObservationReport = lex_brain.observe_text("alpha beta gamma delta").unwrap();
    let punct: GroundVerdict = strict.answer(&lex_brain, "!!!");
    assert_eq!(
        punct.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let low_recall: GroundVerdict = strict.answer(&lex_brain, "alpha qqq www eee");
    assert!(matches!(
        low_recall.try_get_abstain_reason(),
        Some(AbstainReason::BelowConfidenceThreshold { .. })
    ));
}
