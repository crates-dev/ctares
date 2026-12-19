use super::*;

#[test]
fn policy_strict_and_with_inferred_defaults_and_validation() {
    let strict: GroundPolicy = GroundPolicy::strict();
    let created: GroundPolicy = GroundPolicy::new();
    let default_policy: GroundPolicy = GroundPolicy::default();
    assert_eq!(strict, created);
    assert_eq!(strict, default_policy);
    assert_eq!(strict.get_min_confidence_bps(), BPS_HALF);
    assert_eq!(strict.get_min_margin_bps(), 800);
    assert!(!strict.get_allow_inferred());
    assert!(!strict.get_allow_hypotheses());
    assert!(strict.get_require_lexicon_term_match());
    assert!(strict.get_allow_lexical_fallback());
    assert_eq!(strict.get_max_citations(), 5);
    assert_eq!(strict.get_max_alternatives(), 3);
    assert_eq!(strict.get_min_content_overlap_bps(), BPS_SCALE);
    assert!(strict.get_reject_conflicting_claims());
    assert!(strict.validate().is_ok());
    let inferred: GroundPolicy = GroundPolicy::inferred();
    assert!(inferred.get_allow_inferred());
    assert!(!inferred.get_allow_hypotheses());
    assert_eq!(inferred.get_min_confidence_bps(), BPS_HALF);
    assert_eq!(inferred.get_min_margin_bps(), 800);
    assert_eq!(inferred.get_min_content_overlap_bps(), BPS_SCALE);
    assert!(inferred.get_reject_conflicting_claims());
    assert!(inferred.validate().is_ok());
    let mut bad_conf: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = bad_conf.set_min_confidence_bps(BPS_SCALE + 1);
    let conf_err: Result<(), EngramError> = bad_conf.validate();
    assert!(matches!(conf_err, Err(EngramError::InvalidConfig(_))));
    let mut bad_margin: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = bad_margin.set_min_margin_bps(BPS_SCALE + 1);
    let margin_err: Result<(), EngramError> = bad_margin.validate();
    assert!(matches!(margin_err, Err(EngramError::InvalidConfig(_))));
    let mut bad_citations: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = bad_citations.set_max_citations(0);
    let cite_err: Result<(), EngramError> = bad_citations.validate();
    assert!(matches!(cite_err, Err(EngramError::InvalidConfig(_))));
    let mut bad_overlap: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = bad_overlap.set_min_content_overlap_bps(BPS_SCALE + 1);
    let overlap_err: Result<(), EngramError> = bad_overlap.validate();
    assert!(matches!(overlap_err, Err(EngramError::InvalidConfig(_))));
    let mut boundary: GroundPolicy = GroundPolicy::strict();
    let _: &mut GroundPolicy = boundary
        .set_min_confidence_bps(BPS_SCALE)
        .set_min_margin_bps(BPS_SCALE)
        .set_min_content_overlap_bps(0)
        .set_reject_conflicting_claims(false)
        .set_max_citations(1)
        .set_max_alternatives(0);
    assert!(boundary.validate().is_ok());
    let policies: BTreeSet<GroundPolicy> = BTreeSet::from([inferred, strict, boundary]);
    assert_eq!(policies.len(), 3);
}

#[test]
fn verdict_and_abstain_reason_codes_display_and_constructors() {
    const NEG_CODE: &str = AbstainReason::NegationMismatch.code();
    assert_eq!(NEG_CODE, "negation_mismatch");
    let reasons: [(AbstainReason, &str); 8] = [
        (AbstainReason::EmptyQuery, "empty_query"),
        (AbstainReason::NoMatchingEvidence, "no_matching_evidence"),
        (
            AbstainReason::BelowConfidenceThreshold {
                best_bps: 4_200,
                required_bps: 5_000,
            },
            "below_confidence_threshold",
        ),
        (
            AbstainReason::AmbiguousConflict {
                top_bps: 9_000,
                runner_up_bps: 8_700,
            },
            "ambiguous_conflict",
        ),
        (
            AbstainReason::OnlyUnverifiedOrHypothesis,
            "only_unverified_or_hypothesis",
        ),
        (AbstainReason::NoTokenOverlap, "no_token_overlap"),
        (AbstainReason::NegationMismatch, "negation_mismatch"),
        (AbstainReason::InvalidPolicy, "invalid_policy"),
    ];
    let reason_set: BTreeSet<AbstainReason> = reasons
        .iter()
        .map(|&(r, _): &(AbstainReason, &str)| r)
        .collect();
    assert_eq!(reason_set.len(), 8);
    for (reason, expected_code) in reasons {
        assert_eq!(reason.code(), expected_code);
        let rendered: String = reason.to_string();
        assert!(!rendered.is_empty());
    }
    let low_str: String = AbstainReason::BelowConfidenceThreshold {
        best_bps: 4_200,
        required_bps: 5_000,
    }
    .to_string();
    assert!(low_str.contains("4200"));
    assert!(low_str.contains("5000"));
    let conflict_str: String = AbstainReason::AmbiguousConflict {
        top_bps: 9_000,
        runner_up_bps: 8_700,
    }
    .to_string();
    assert!(conflict_str.contains("9000"));
    assert!(conflict_str.contains("8700"));
    let cite: Citation = Citation::new(
        "paris".to_string(),
        AnswerSource::SemanticFact,
        9_000,
        false,
        true,
        "france -[has_capital]-> paris".to_string(),
    );
    assert_eq!(cite.get_text(), "paris");
    assert_eq!(cite.get_source(), AnswerSource::SemanticFact);
    assert_eq!(cite.get_confidence_bps(), 9_000);
    assert!(!cite.get_is_hypothesis());
    assert!(cite.get_verified());
    let grounded: GroundVerdict =
        GroundVerdict::grounded("paris".to_string(), 9_000, vec![cite.clone()]);
    const fn verdict_flags(verdict: &GroundVerdict) -> (bool, bool) {
        (verdict.is_grounded(), verdict.is_abstained())
    }
    assert_eq!(verdict_flags(&grounded), (true, false));
    assert_eq!(grounded.get_answer(), Some("paris"));
    assert_eq!(grounded.get_confidence_bps(), 9_000);
    assert!(grounded.try_get_abstain_reason().is_none());
    assert_eq!(grounded.get_citations().len(), 1);
    assert!(grounded.get_alternatives().is_empty());
    let abstained: GroundVerdict =
        GroundVerdict::abstained(AbstainReason::NoMatchingEvidence, Vec::new(), vec![cite]);
    assert!(!abstained.is_grounded());
    assert!(abstained.is_abstained());
    assert!(abstained.get_answer().is_none());
    assert_eq!(abstained.get_confidence_bps(), 0);
    assert_eq!(
        abstained.try_get_abstain_reason(),
        Some(AbstainReason::NoMatchingEvidence)
    );
    assert!(abstained.get_citations().is_empty());
    assert_eq!(abstained.get_alternatives().len(), 1);
    let q_default: GroundedQuery = GroundedQuery::default();
    let q_strict: GroundedQuery = GroundedQuery::strict();
    let q_new: GroundedQuery = GroundedQuery::new(GroundPolicy::inferred());
    let q_with: GroundedQuery = GroundedQuery::new(GroundPolicy::inferred());
    assert_eq!(q_default, q_strict);
    assert_eq!(q_new, q_with);
    assert!(q_with.get_policy().get_allow_inferred());
}
