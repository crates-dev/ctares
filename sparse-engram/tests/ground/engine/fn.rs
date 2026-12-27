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
    assert_eq!(fact.get_status(), FactStatus::Hypothesis);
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
    let invalid: GroundedQuery = GroundedQuery::new(bad_policy);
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
    assert_eq!(verdict.get_answer(), Some("paris"));
    assert!(verdict.get_confidence_bps() >= BPS_HALF);
    assert_eq!(verdict.get_citations().len(), 1);
    let cite: &Citation = &verdict.get_citations()[0];
    assert_eq!(cite.get_source(), AnswerSource::SemanticFact);
    assert!(cite.get_verified());
    assert!(!cite.get_is_hypothesis());
    let reverse: GroundVerdict =
        strict.answer_relation(&brain, None, Some("has_capital"), Some("paris"));
    assert!(reverse.is_grounded());
    assert_eq!(reverse.get_answer(), Some("france"));
    let free_form: GroundVerdict = strict.answer(&brain, "what is france has_capital");
    assert!(free_form.is_grounded());
    assert_eq!(free_form.get_answer(), Some("paris"));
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
    let inferred: GroundedQuery = GroundedQuery::new(GroundPolicy::inferred());
    let allowed: GroundVerdict = inferred.answer(&brain, "whale has_trait ?");
    assert!(allowed.is_grounded());
    assert_eq!(allowed.get_answer(), Some("warm_blooded"));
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
        GroundedQuery::new(GroundPolicy::inferred()).answer(&brain, "hx_0 rel_c ?");
    assert_eq!(
        denied_inferred.try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    let mut hyp_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = hyp_policy
        .set_allow_hypotheses(true)
        .set_min_confidence_bps(hyp_conf.min(BPS_HALF));
    let hyp_engine: GroundedQuery = GroundedQuery::new(hyp_policy);
    let allowed: GroundVerdict = hyp_engine.answer(&brain, "hx_0 rel_c ?");
    assert!(allowed.is_grounded());
    assert_eq!(allowed.get_answer(), Some("hz_0"));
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
    let capped: GroundedQuery = GroundedQuery::new(capped_policy);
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
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert!(!overlap_verdict.get_alternatives().is_empty());
    let mut no_overlap_policy: GroundPolicy = GroundPolicy::inferred();
    let _: &mut GroundPolicy = no_overlap_policy.set_require_lexicon_term_match(false);
    let no_overlap_check: GroundedQuery = GroundedQuery::new(no_overlap_policy);
    let relaxed: GroundVerdict = no_overlap_check.answer(&brain, "warm sunny beach");
    assert!(relaxed.is_grounded());
    assert_eq!(relaxed.get_answer(), Some("summer"));
    let mut note_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = note_brain.observe_text("warm sunny beach").unwrap();
    let miss_term: GroundVerdict = strict.answer(&note_brain, "warm sunny volcano");
    assert_eq!(
        miss_term.try_get_abstain_reason(),
        Some(AbstainReason::NoTokenOverlap)
    );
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
    let demanding: GroundedQuery = GroundedQuery::new(high_conf);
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
    let extreme: GroundedQuery = GroundedQuery::new(extreme_conf);
    let _: ObservationReport = brain.observe_text("the quick brown fox").unwrap();
    let low_fox: GroundVerdict = extreme.answer(&brain, "fox");
    assert!(matches!(
        low_fox.try_get_abstain_reason(),
        Some(AbstainReason::BelowConfidenceThreshold {
            best_bps: 8_500,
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
    assert_eq!(single.get_answer(), Some("The quick brown fox"));
    assert_eq!(single.get_confidence_bps(), 8_500);
    assert_eq!(
        single.get_citations()[0].get_source(),
        AnswerSource::Episode
    );
    assert!(single.get_citations()[0].get_verified());
    let mut no_lex_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = no_lex_policy.set_allow_lexical_fallback(false);
    let no_lex: GroundedQuery = GroundedQuery::new(no_lex_policy);
    let without_lex: GroundVerdict = no_lex.answer(&brain, "fox");
    assert!(without_lex.get_confidence_bps() < 8_500);
    let mut one_cite_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = one_cite_policy.set_max_citations(1);
    let one_cite: GroundedQuery = GroundedQuery::new(one_cite_policy);
    assert!(one_cite.answer(&brain, "fox").get_citations().len() <= 1);
    let _: ObservationReport = brain.observe_text("The slow red fox").unwrap();
    let tied: GroundVerdict = strict.answer(&brain, "fox");
    assert!(tied.is_abstained());
    assert_eq!(
        tied.try_get_abstain_reason(),
        Some(AbstainReason::AmbiguousConflict {
            top_bps: 8_500,
            runner_up_bps: 8_500,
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
    assert_eq!(concise.get_answer(), Some("fox"));
    let mut short_tok_brain: EngramBrain = EngramBrain::default();
    let _: ObservationReport = short_tok_brain.observe_text("go run fast").unwrap();
    let short_hit: GroundVerdict = strict.answer(&short_tok_brain, "go");
    assert!(short_hit.is_grounded());
    assert_eq!(short_hit.get_answer(), Some("go run fast"));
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
    let inferred: GroundedQuery = GroundedQuery::new(GroundPolicy::inferred());
    let direct: GroundVerdict = strict.check_claim(&brain, "  France ", "HAS_CAPITAL", " paris ");
    assert!(direct.is_grounded());
    assert_eq!(direct.get_answer(), Some("france has_capital paris"));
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
        inf_allowed.get_answer(),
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
    let hyp_engine: GroundedQuery = GroundedQuery::new(hyp_policy);
    let hyp_ok: GroundVerdict = hyp_engine.check_claim(&brain, "hx_0", "rel_c", "hz_0");
    assert!(hyp_ok.is_grounded());
    assert!(hyp_ok.get_citations()[0].get_is_hypothesis());
    let mut high_conf: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = high_conf.set_min_confidence_bps(9_500);
    let demanding: GroundedQuery = GroundedQuery::new(high_conf);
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
    assert_eq!(strict_out[1].get_answer(), Some("paris"));
    assert_eq!(
        strict_out[2].try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
    );
    assert_eq!(
        strict_out[3].try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let inferred: GroundedQuery = GroundedQuery::new(GroundPolicy::inferred());
    let inferred_out: Vec<GroundVerdict> = inferred.batch_answer(&brain, &queries);
    assert_eq!(inferred_out[2].get_answer(), Some("warm_blooded"));
    let concept_query: GroundVerdict = strict.answer(&brain, "warm sunny beach");
    assert_eq!(
        concept_query.try_get_abstain_reason(),
        Some(AbstainReason::OnlyUnverifiedOrHypothesis)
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
    let inferred: GroundedQuery = GroundedQuery::new(GroundPolicy::inferred());
    let mut hyp_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = hyp_policy.set_allow_hypotheses(true);
    let hyp_engine: GroundedQuery = GroundedQuery::new(hyp_policy);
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
    assert_eq!(ans_hyp.get_answer(), Some("uz_0"));
    assert!(ans_hyp.get_citations()[0].get_is_hypothesis());
    let claim_hyp: GroundVerdict = hyp_engine.check_claim(&brain, "ux_0", "rel_c", "uz_0");
    assert!(claim_hyp.is_grounded());
    assert_eq!(claim_hyp.get_answer(), Some("ux_0 rel_c uz_0"));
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
    assert_eq!(hit.get_answer(), Some(note));
    let mixed_strict: GroundVerdict = strict.answer(&brain, "\u{6570}\u{636E}\u{5E93} port");
    assert!(mixed_strict.is_abstained());
    let mut partial_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = partial_policy.set_min_content_overlap_bps(5_000);
    let partial: GroundedQuery = GroundedQuery::new(partial_policy);
    let mixed_hit: GroundVerdict = partial.answer(&brain, "\u{6570}\u{636E}\u{5E93} port");
    assert!(mixed_hit.is_grounded());
    assert_eq!(mixed_hit.get_answer(), Some(note));
    let miss: GroundVerdict = strict.answer(&brain, "\u{5929}\u{6C14}\u{9884}\u{62A5}");
    assert_eq!(
        miss.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let mut jp_brain: EngramBrain = EngramBrain::default();
    let jp_note: &str = "\u{30B5}\u{30FC}\u{30D0}\u{30FC}\u{8A2D}\u{5B9A} 5432";
    let _: ObservationReport = jp_brain.observe_text(jp_note).unwrap();
    let jp_strict: GroundVerdict =
        strict.answer(&jp_brain, "\u{30B5}\u{30FC}\u{30D0}\u{30FC} host");
    assert!(jp_strict.is_abstained());
    let jp_hit: GroundVerdict = partial.answer(&jp_brain, "\u{30B5}\u{30FC}\u{30D0}\u{30FC} host");
    assert!(jp_hit.is_grounded());
    assert_eq!(jp_hit.get_answer(), Some(jp_note));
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
    assert_eq!(before.get_answer(), Some("alpha secret note"));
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
    assert_eq!(kept.get_answer(), Some("beta public note"));
    let _: SleepReport = brain.sleep(SleepConfig::default()).unwrap();
    assert_eq!(
        strict.answer(&brain, "alpha").try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict.answer(&brain, "beta").get_answer(),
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
    assert_eq!(obj_only.get_answer(), Some("whale is_a mammal"));
    let mut lex_brain: EngramBrain = EngramBrain::compact();
    let _: ObservationReport = lex_brain.observe_text("alpha beta gamma delta").unwrap();
    let punct: GroundVerdict = strict.answer(&lex_brain, "!!!");
    assert_eq!(
        punct.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let low_strict: GroundVerdict = strict.answer(&lex_brain, "alpha qqq www eee");
    assert!(low_strict.is_abstained());
    let mut loose_overlap: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = loose_overlap.set_min_content_overlap_bps(2_000);
    let low_recall: GroundVerdict =
        GroundedQuery::new(loose_overlap).answer(&lex_brain, "alpha qqq www eee");
    assert!(matches!(
        low_recall.try_get_abstain_reason(),
        Some(AbstainReason::BelowConfidenceThreshold { .. })
    ));
}

#[test]
fn strict_zero_fabrication_guards_and_claim_conflicts() {
    let strict: GroundedQuery = GroundedQuery::strict();
    let mut partial_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = partial_policy.set_min_content_overlap_bps(5_000);
    let partial: GroundedQuery = GroundedQuery::new(partial_policy);
    let mut notes: EngramBrain = EngramBrain::default();
    for text in [
        "Alice manages Bob in backend",
        "Mallory is not admin on cluster",
        "Bob isn't on call weekend",
        "prod-api runs on port 443",
        "host self-host serves traffic",
        "host srv-42 handles primary traffic",
        "go run fast",
        "\u{5F20}\u{4E09}\u{7BA1}\u{7406}\u{674E}\u{56DB}\u{8D1F}\u{8D23}\u{540E}\u{7AEF}",
        "\u{738B}\u{4E94}\u{4E0D}\u{662F}\u{7BA1}\u{7406}\u{5458}",
    ] {
        notes.reset_sequence();
        let _: ObservationReport = notes.observe_text(text).unwrap();
    }
    assert_eq!(
        strict
            .answer(&notes, "Mallory is admin on cluster")
            .try_get_abstain_reason(),
        Some(AbstainReason::NegationMismatch)
    );
    assert_eq!(
        strict
            .answer(&notes, "Alice not manages Bob")
            .try_get_abstain_reason(),
        Some(AbstainReason::NegationMismatch)
    );
    assert_eq!(
        strict
            .answer(&notes, "\u{738B}\u{4E94}\u{662F}\u{7BA1}\u{7406}\u{5458}")
            .try_get_abstain_reason(),
        Some(AbstainReason::NegationMismatch)
    );
    assert!(
        strict
            .answer(&notes, "Bob is not on call weekend")
            .is_grounded()
    );
    assert!(strict.answer(&notes, "Alice manages Bob").is_grounded());
    assert!(
        strict
            .answer(&notes, "\u{5F20}\u{4E09}\u{7BA1}\u{7406}\u{674E}\u{56DB}")
            .is_grounded()
    );
    assert!(partial.answer(&notes, "Bob manages Alice").is_abstained());
    assert!(
        partial
            .answer(&notes, "\u{674E}\u{56DB}\u{7BA1}\u{7406}\u{5F20}\u{4E09}")
            .is_abstained()
    );
    assert_eq!(
        partial
            .answer(&notes, "host other-node serves traffic")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoTokenOverlap)
    );
    assert_eq!(
        partial
            .answer(&notes, "host srv-43 handles traffic")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoTokenOverlap)
    );
    assert_eq!(
        partial
            .answer(&notes, "prod-api runs on port 80")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoTokenOverlap)
    );
    assert!(strict.answer(&notes, "srv").is_abstained());
    assert_eq!(
        strict.answer(&notes, "the is of").try_get_abstain_reason(),
        Some(AbstainReason::NoTokenOverlap)
    );
    assert_eq!(
        strict.answer(&notes, "not").try_get_abstain_reason(),
        Some(AbstainReason::NoTokenOverlap)
    );
    assert_eq!(
        strict
            .answer(&notes, "\u{7684} \u{662F}")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoTokenOverlap)
    );
    assert_eq!(
        strict.answer(&notes, "!!!").try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict.answer(&notes, "? ? ?").try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert!(strict.answer(&notes, "go").is_grounded());
    for expl_word in ["episodic", "recall", "direct semantic fact"] {
        assert!(
            strict.answer(&notes, expl_word).is_abstained(),
            "{expl_word}"
        );
    }
    let mut no_term_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = no_term_policy.set_require_lexicon_term_match(false);
    let _: GroundVerdict = GroundedQuery::new(no_term_policy).answer(&notes, "the");
    let mut dup_cfg: BrainConfig = BrainConfig::default();
    let _: &mut HippocampusConfig = dup_cfg
        .get_mut_hippocampus()
        .set_reconsolidate_similarity_bps(BPS_SCALE);
    let mut dup_brain: EngramBrain = EngramBrain::with_config(dup_cfg).unwrap();
    let _: ObservationReport = dup_brain.observe_text("dup token note").unwrap();
    let _: ObservationReport = dup_brain.observe_text("other note").unwrap();
    let _: ObservationReport = dup_brain.observe_text("dup token note").unwrap();
    assert!(strict.answer(&dup_brain, "dup token note").is_grounded());
    let (mut kb, _): (EngramBrain, u16) = build_hypothesis_brain();
    for (s, r, o) in [
        ("france", "has_capital", "paris"),
        ("alice", "manages", "bob"),
        ("conflict_u", "role", "admin"),
        ("conflict_u", "role", "guest"),
        ("bird", "can", "fly"),
        ("penguin", "is_a", "bird"),
        ("penguin", "can", "swim"),
        ("n0", "located_in", "n1"),
        ("n1", "located_in", "n2"),
        ("n2", "located_in", "n3"),
        ("hx_0", "rel_c", "real_z"),
    ] {
        let _: ObservationReport = kb.observe_triple(s, r, o).unwrap();
    }
    assert_eq!(
        strict
            .answer_relation(&kb, Some(""), None, None)
            .try_get_abstain_reason(),
        Some(AbstainReason::EmptyQuery)
    );
    assert_eq!(
        strict.answer(&kb, "france ? paris").get_answer(),
        Some("has_capital")
    );
    assert_eq!(
        strict
            .answer_relation(&kb, Some("france"), Some("unknown_rel"), None)
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict
            .answer_relation(
                &kb,
                Some("france"),
                Some("has_capital"),
                Some("unknown_city")
            )
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict
            .answer(&kb, "france has_capital berlin")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict
            .answer(&kb, "paris has_capital france")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict.answer(&kb, "france has_capital paris").get_answer(),
        Some("france has_capital paris")
    );
    assert!(matches!(
        strict
            .answer(&kb, "conflict_u role admin")
            .try_get_abstain_reason(),
        Some(AbstainReason::AmbiguousConflict { .. })
    ));
    assert_eq!(
        strict.answer(&kb, "Who manages Bob?").get_answer(),
        Some("alice")
    );
    assert_eq!(
        strict.answer(&kb, "Alice manages who?").get_answer(),
        Some("bob")
    );
    assert_eq!(
        strict.answer(&kb, "france has_capital *").get_answer(),
        Some("paris")
    );
    assert_eq!(
        strict.answer(&kb, "?? has_capital paris").get_answer(),
        Some("france")
    );
    assert!(strict.answer(&kb, "france not_a_rel paris").is_abstained());
    assert_eq!(
        strict
            .check_claim(&kb, "no_subj", "has_capital", "paris")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict
            .check_claim(&kb, "france", "no_rel", "paris")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert_eq!(
        strict
            .check_claim(&kb, "france", "has_capital", "no_obj")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert!(matches!(
        strict
            .check_claim(&kb, "conflict_u", "role", "admin")
            .try_get_abstain_reason(),
        Some(AbstainReason::AmbiguousConflict {
            top_bps: 9_000,
            runner_up_bps: 9_000,
        })
    ));
    let mut multi_policy: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = multi_policy.set_reject_conflicting_claims(false);
    assert!(
        GroundedQuery::new(multi_policy)
            .check_claim(&kb, "conflict_u", "role", "admin")
            .is_grounded()
    );
    assert!(
        strict
            .check_claim(&kb, "hx_0", "rel_c", "real_z")
            .is_grounded()
    );
    let inferred: GroundedQuery = GroundedQuery::new(GroundPolicy::inferred());
    assert!(
        inferred
            .check_claim(&kb, "n0", "located_in", "n1")
            .is_grounded()
    );
    assert!(
        inferred
            .check_claim(&kb, "n0", "located_in", "n2")
            .is_grounded()
    );
    assert!(
        inferred
            .check_claim(&kb, "n0", "located_in", "n3")
            .is_grounded()
    );
    assert!(
        inferred
            .check_claim(&kb, "penguin", "can", "swim")
            .is_grounded()
    );
    assert!(matches!(
        inferred
            .check_claim(&kb, "penguin", "can", "fly")
            .try_get_abstain_reason(),
        Some(AbstainReason::AmbiguousConflict { .. })
    ));
    assert_eq!(
        inferred.answer(&kb, "n0 located_in").get_answer(),
        Some("n1")
    );
    let mut high_inf: GroundPolicy = GroundPolicy::inferred();
    let _: &mut GroundPolicy = high_inf.set_min_confidence_bps(9_500);
    assert!(matches!(
        GroundedQuery::new(high_inf)
            .check_claim(&kb, "n0", "located_in", "n2")
            .try_get_abstain_reason(),
        Some(AbstainReason::BelowConfidenceThreshold { .. })
    ));
    let mut hop1_cfg: BrainConfig = BrainConfig::compact();
    let _: &mut NeocortexConfig = hop1_cfg.get_mut_neocortex().set_max_query_hops(1);
    let mut hop1: EngramBrain = EngramBrain::with_config(hop1_cfg).unwrap();
    let _: ObservationReport = hop1.observe_triple("whale", "is_a", "mammal").unwrap();
    let _: ObservationReport = hop1.observe_triple("mammal", "has_trait", "warm").unwrap();
    assert_eq!(
        strict
            .answer(&hop1, "whale has_trait ?")
            .try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    let mut tiny_cfg: BrainConfig = BrainConfig::compact();
    let _: &mut BrainConfig = tiny_cfg.set_sdr(SdrConfig::new(64, 8, 8));
    let _: &mut HippocampusConfig = tiny_cfg.get_mut_hippocampus().set_min_recall_bps(1);
    let mut tiny: EngramBrain = EngramBrain::with_config(tiny_cfg).unwrap();
    let raw_sdr: Sdr = tiny.get_encoder().encode_text("probe_text");
    let _: ObservationReport = tiny.observe_sdr(raw_sdr).unwrap();
    let _: ObservationReport = tiny.observe_symbol("probe_sym").unwrap();
    let _: ObservationReport = tiny.observe_triple("ps", "pr", "po").unwrap();
    let _: ObservationReport = tiny.observe_scalar("temp", 100).unwrap();
    let _: ObservationReport = tiny.observe_labelled_text("probe_text", "lbl").unwrap();
    let _: GroundVerdict = strict.answer(&tiny, "probe_text");
    let _: GroundVerdict = strict.answer(&tiny, "probe_sym");
    let _: GroundVerdict = strict.answer(&tiny, "temp");
    let mut all_text_cfg: BrainConfig = BrainConfig::compact();
    let _: &mut HippocampusConfig = all_text_cfg
        .get_mut_hippocampus()
        .set_min_recall_bps(BPS_SCALE);
    let mut long_brain: EngramBrain = EngramBrain::with_config(all_text_cfg).unwrap();
    let _: ObservationReport = long_brain
        .observe_text("many routine words surrounding unique_buried_tok in one sentence")
        .unwrap();
    assert!(
        strict
            .answer(&long_brain, "unique_buried_tok")
            .is_grounded()
    );
    let mut scope_brain: EngramBrain = EngramBrain::default();
    for text in [
        "without major issues across the cluster past week rotation of token_key_00 completed",
        "deployment of token_key_01 succeeded quickly cleanly without incident",
        "not one two three alpha_edge_hit",
        "not one two three four alpha_far_hit",
        "beta_edge_hit one not",
        "beta_far_hit one two not",
        "gamma_tail_neg not",
        "not delta_cjk_flush\u{5F20}\u{4E09}",
        "\u{5F20}\u{4E09}\u{6CA1}\u{6709}\u{542F}\u{7528}\u{7F13}\u{5B58}",
        "\u{6CA1}\u{6709}\u{4E00}\u{4E8C}\u{4E09}\u{56DB}\u{542F}\u{52A8}\u{6210}\u{529F}",
    ] {
        scope_brain.reset_sequence();
        let _: ObservationReport = scope_brain.observe_text(text).unwrap();
    }
    assert!(
        strict
            .answer(&scope_brain, "rotation of token_key_00")
            .is_grounded()
    );
    assert!(
        strict
            .answer(&scope_brain, "deployment of token_key_01")
            .is_grounded()
    );
    assert_eq!(
        strict
            .answer(&scope_brain, "alpha_edge_hit")
            .try_get_abstain_reason(),
        Some(AbstainReason::NegationMismatch)
    );
    assert!(strict.answer(&scope_brain, "alpha_far_hit").is_grounded());
    assert_eq!(
        strict
            .answer(&scope_brain, "beta_edge_hit")
            .try_get_abstain_reason(),
        Some(AbstainReason::NegationMismatch)
    );
    assert!(strict.answer(&scope_brain, "beta_far_hit").is_grounded());
    assert_eq!(
        strict
            .answer(&scope_brain, "gamma_tail_neg")
            .try_get_abstain_reason(),
        Some(AbstainReason::NegationMismatch)
    );
    assert_eq!(
        strict
            .answer(&scope_brain, "delta_cjk_flush")
            .try_get_abstain_reason(),
        Some(AbstainReason::NegationMismatch)
    );
    assert_eq!(
        strict
            .answer(&scope_brain, "\u{542F}\u{7528}\u{7F13}\u{5B58}")
            .try_get_abstain_reason(),
        Some(AbstainReason::NegationMismatch)
    );
    assert!(
        strict
            .answer(&scope_brain, "\u{542F}\u{52A8}\u{6210}\u{529F}")
            .is_grounded()
    );
}

#[test]
fn ground_coverage_edges_negated_triple_and_hypothesis_sibling() {
    let mut brain: EngramBrain = EngramBrain::new();
    let _: ObservationReport = brain.observe_triple("n0", "located_in", "n1").unwrap();
    let _: ObservationReport = brain.observe_triple("n1", "located_in", "n2").unwrap();
    let _: ObservationReport = brain.observe_triple("n0", "is_a", "place").unwrap();
    let _: ObservationReport = brain.observe_triple("place", "located_in", "n3").unwrap();
    let _: ObservationReport = brain
        .observe_triple("france", "has_capital", "paris")
        .unwrap();
    let _: ObservationReport = brain.observe_symbol("berlin").unwrap();
    let _: ObservationReport = brain.observe_text("paris is not berlin").unwrap();
    assert!(brain.ask_grounded("not france has_capital").is_abstained());
    assert!(brain.ask_grounded("france has_capital not").is_abstained());
    let inferred: GroundedQuery = GroundedQuery::new(GroundPolicy::inferred());
    assert!(
        inferred
            .check_claim(&brain, "paris", "has_capital", "france")
            .is_abstained()
    );
    assert!(
        inferred
            .check_claim(&brain, "n0", "located_in", "n1")
            .is_grounded()
    );
    let mut wide_pol: GroundPolicy = GroundPolicy::inferred();
    wide_pol.set_min_margin_bps(5_000);
    let wide_inf: GroundedQuery = GroundedQuery::new(wide_pol);
    assert!(
        wide_inf
            .check_claim(&brain, "n0", "located_in", "n1")
            .is_abstained()
    );
    let _: ObservationReport = brain.observe_triple("dog", "is_a", "mammal").unwrap();
    let _: ObservationReport = brain
        .observe_triple("mammal", "has_trait", "warm_blooded")
        .unwrap();
    assert_eq!(
        inferred.answer(&brain, "dog has_trait").get_answer(),
        Some("warm_blooded")
    );
    assert!(
        inferred
            .check_claim(&brain, "n1", "located_in", "n2")
            .is_grounded()
    );
    let _: GroundVerdict = inferred.answer(&brain, "n0 n2");
    let _: GroundVerdict = inferred.answer(&brain, "n0 n3");
    let raw: Vec<u8> = brain.to_bytes().unwrap();
    let mut snap: BrainSnapshot = EngramCodec::decode(&raw).unwrap();
    let fr: u32 = snap
        .get_mut_lexicon()
        .intern("france", EncodingMode::Symbol);
    let cap: u32 = snap
        .get_mut_lexicon()
        .intern("has_capital", EncodingMode::Symbol);
    let ber: u32 = snap
        .get_mut_lexicon()
        .intern("berlin", EncodingMode::Symbol);
    snap.get_mut_neocortex()
        .get_mut_facts()
        .push(SemanticFact::new(
            fr,
            cap,
            ber,
            9_500,
            1,
            FactStatus::Hypothesis,
        ));
    let brain2: EngramBrain =
        EngramBrain::from_bytes(&EngramCodec::encode(&snap).unwrap()).unwrap();
    assert!(!brain2.get_lexicon().is_empty());
    assert!(
        brain2
            .check_claim("france", "has_capital", "paris")
            .is_grounded()
    );
    let mut hyp_policy: GroundPolicy = GroundPolicy::inferred();
    hyp_policy.set_allow_hypotheses(true);
    let hyp_q: GroundedQuery = GroundedQuery::new(hyp_policy);
    let _: GroundVerdict = hyp_q.answer(&brain2, "france has_capital berlin");
    let _: GroundVerdict = brain2.ask_grounded("france has_capital berlin");
    let hyp_verdict: GroundVerdict = hyp_q.answer(&brain2, "france has_capital");
    assert!(
        hyp_verdict
            .get_citations()
            .iter()
            .chain(hyp_verdict.get_alternatives().iter())
            .any(|c: &Citation| c.get_is_hypothesis() && !c.get_verified())
    );
}

#[test]
fn check_claim_conflict_margin_boundary_and_punctuation_negation() {
    fn build_with_lyon_bps(lyon_bps: u16) -> EngramBrain {
        let mut brain: EngramBrain = EngramBrain::new();
        let _: ObservationReport = brain
            .observe_triple("france", "has_capital", "paris")
            .unwrap();
        let _: ObservationReport = brain
            .observe_triple("france", "has_capital", "lyon")
            .unwrap();
        let lyon_id: u32 = brain
            .get_lexicon()
            .lookup_with_mode("lyon", EncodingMode::Symbol)
            .unwrap();
        let mut snap: BrainSnapshot = EngramCodec::decode(&brain.to_bytes().unwrap()).unwrap();
        for fact in snap.get_mut_neocortex().get_mut_facts() {
            if fact.get_object() == lyon_id {
                let _: &mut SemanticFact = fact.set_confidence_bps(lyon_bps);
            }
        }
        let encoded: Vec<u8> = EngramCodec::encode(&snap).unwrap();
        EngramBrain::from_bytes(&encoded).unwrap()
    }
    let strict: GroundedQuery = GroundedQuery::strict();
    let exact: EngramBrain = build_with_lyon_bps(8_200);
    assert_eq!(
        strict
            .answer_relation(&exact, Some("france"), Some("has_capital"), None)
            .get_answer(),
        Some("paris")
    );
    assert_eq!(
        strict
            .check_claim(&exact, "france", "has_capital", "paris")
            .get_answer(),
        Some("france has_capital paris")
    );
    let close: EngramBrain = build_with_lyon_bps(8_201);
    assert_eq!(
        strict
            .answer_relation(&close, Some("france"), Some("has_capital"), None)
            .try_get_abstain_reason(),
        Some(AbstainReason::AmbiguousConflict {
            top_bps: 9_000,
            runner_up_bps: 8_201,
        })
    );
    assert_eq!(
        strict
            .check_claim(&close, "france", "has_capital", "paris")
            .try_get_abstain_reason(),
        Some(AbstainReason::AmbiguousConflict {
            top_bps: 9_000,
            runner_up_bps: 8_201,
        })
    );
    let tied: EngramBrain = build_with_lyon_bps(9_000);
    let mut zero_margin: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = zero_margin.set_min_margin_bps(0);
    let loose: GroundedQuery = GroundedQuery::new(zero_margin);
    assert!(
        loose
            .answer_relation(&tied, Some("france"), Some("has_capital"), None)
            .is_grounded()
    );
    assert!(
        loose
            .check_claim(&tied, "france", "has_capital", "paris")
            .is_grounded()
    );
    let mut notes: EngramBrain = EngramBrain::new();
    let _: ObservationReport = notes
        .observe_text("not . . . . active_punct_probe")
        .unwrap();
    assert_eq!(
        strict
            .answer(&notes, "active_punct_probe")
            .try_get_abstain_reason(),
        Some(AbstainReason::NegationMismatch)
    );
}

#[test]
fn ground_round86_long_uppercase_ascii_term_coverage() {
    let long_upper: String = "A".repeat(72);
    let note_text: String = format!("{long_upper} --- alpha's router");
    let query_text: String = format!("{long_upper} alpha");
    let mut brain: EngramBrain = EngramBrain::new();
    let _: ObservationReport = brain.observe_text(&note_text).unwrap();
    let strict: GroundedQuery = GroundedQuery::strict();
    let verdict: GroundVerdict = strict.answer(&brain, &query_text);
    assert!(verdict.is_grounded());
}
