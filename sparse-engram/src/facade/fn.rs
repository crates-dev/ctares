use super::*;

/// Converts a raw active-bit overlap count into a clamped basis-point score (`0..=10_000`).
///
/// # Arguments
///
/// - `u32` - Number of shared active SDR bits.
/// - `usize` - Number of active bits in the encoded query SDR.
///
/// # Returns
///
/// - `u16` - Normalized overlap score in basis points.
pub(crate) fn compute_overlap_score_bps(overlap: u32, query_active_bits: usize) -> u16 {
    let denom: u64 = query_active_bits.max(1) as u64;
    let scaled: u64 = u64::from(overlap)
        .saturating_mul(FACADE_BPS_FULL_U64)
        .saturating_div(denom)
        .min(FACADE_BPS_FULL_U64);
    scaled as u16
}

/// Normalizes a symbol string by trimming, lowercasing, and collapsing internal whitespace.
///
/// # Arguments
///
/// - `&str` - Raw symbol slice.
///
/// # Returns
///
/// - `String` - Canonical lowercase symbol text.
pub(crate) fn normalize_symbol_text(raw: &str) -> String {
    let mut normalized: String = String::new();
    for part in raw.split_whitespace() {
        if !normalized.is_empty() {
            normalized.push(' ');
        }
        normalized.push_str(&part.to_lowercase());
    }
    normalized
}

/// Splits `text` on the first ASCII case-insensitive occurrence of `needle`.
///
/// # Arguments
///
/// - `&'a str` - Input text to split.
/// - `&str` - Non-empty ASCII lowercase delimiter pattern.
///
/// # Returns
///
/// - `Option<(&'a str, &'a str)>` - Left and right slices around the matched delimiter.
pub(crate) fn split_case_insensitive_once<'a>(
    text: &'a str,
    needle: &str,
) -> Option<(&'a str, &'a str)> {
    let needle_len: usize = needle.len();
    for (byte_idx, _) in text.char_indices() {
        let end_idx: usize = byte_idx.saturating_add(needle_len);
        if end_idx <= text.len()
            && text.is_char_boundary(end_idx)
            && text[byte_idx..end_idx].eq_ignore_ascii_case(needle)
        {
            return Some((&text[..byte_idx], &text[end_idx..]));
        }
    }
    None
}

/// Validates and normalizes one endpoint of an auto-extracted semantic triple.
///
/// # Arguments
///
/// - `&str` - Raw candidate slice.
/// - `usize` - Maximum allowed Unicode scalar count.
/// - `Option<usize>` - Optional maximum whitespace-separated word count.
///
/// # Returns
///
/// - `Option<String>` - Normalized non-empty endpoint when within bounds.
pub(crate) fn normalize_triple_endpoint(
    raw: &str,
    max_chars: usize,
    max_words: Option<usize>,
) -> Option<String> {
    let trimmed: &str = raw.trim().trim_matches(FACADE_TRIM_PUNCT).trim();
    if trimmed.is_empty() || trimmed.chars().count() > max_chars {
        return None;
    }
    if let Some(limit) = max_words
        && trimmed.split_whitespace().count() > limit
    {
        return None;
    }
    Some(normalize_symbol_text(trimmed))
}

/// Attempts to extract a concise `(subject, relation, object)` triple from structured text.
///
/// # Arguments
///
/// - `&str` - Candidate memory entry content.
///
/// # Returns
///
/// - `Option<(String, String, String)>` - Normalized `(subject, "is", object)` triple when matched.
pub(crate) fn extract_structured_triple(content: &str) -> Option<(String, String, String)> {
    let trimmed: &str = content.trim();
    if trimmed.contains('\n') {
        return None;
    }
    let candidate_pair: Option<(&str, &str)> = trimmed
        .split_once(FACADE_TRIPLE_SEP_EQ)
        .or_else(|| trimmed.split_once(FACADE_TRIPLE_SEP_COLON_FULL))
        .or_else(|| {
            trimmed
                .split_once(FACADE_TRIPLE_SEP_COLON_ASCII)
                .filter(|pair: &(&str, &str)| !pair.1.starts_with(FACADE_URL_SLASH_PREFIX))
        })
        .or_else(|| trimmed.split_once(FACADE_TRIPLE_SEP_ZH_IS))
        .or_else(|| trimmed.split_once(FACADE_TRIPLE_SEP_ZH_WEI))
        .or_else(|| split_case_insensitive_once(trimmed, FACADE_TRIPLE_SEP_IS_EN));
    let (raw_subject, raw_object): (&str, &str) = candidate_pair?;
    let subject: String = normalize_triple_endpoint(
        raw_subject,
        FACADE_MAX_SUBJECT_CHARS,
        Some(FACADE_MAX_SUBJECT_WORDS),
    )?;
    if FACADE_IGNORED_SUBJECTS.contains(&subject.as_str()) {
        return None;
    }
    let object: String = normalize_triple_endpoint(raw_object, FACADE_MAX_OBJECT_CHARS, None)?;
    Some((subject, FACADE_DEFAULT_TRIPLE_RELATION.to_string(), object))
}

/// Formats competing alternative citations attached to a conflicting [`GroundVerdict`].
///
/// # Arguments
///
/// - `&GroundVerdict` - Conflicting grounding verdict from `GroundedQuery`.
///
/// # Returns
///
/// - `String` - Semicolon-delimited summary of competing alternative citations.
pub(crate) fn format_conflict_alternatives(verdict: &GroundVerdict) -> String {
    verdict
        .get_alternatives()
        .iter()
        .map(|citation: &Citation| citation.get_text().as_str())
        .collect::<Vec<&str>>()
        .join(FACADE_CONFLICT_JOIN_SEP)
}

/// Maps a low-level [`GroundVerdict`] into the high-level [`GroundedMemoryResult`] schema.
///
/// # Arguments
///
/// - `GroundVerdict` - Strict closed-world grounding verdict from `GroundedQuery`.
///
/// # Returns
///
/// - `GroundedMemoryResult` - Normalized verdict with confidence, citations, and diagnostics.
pub(crate) fn map_ground_verdict(verdict: GroundVerdict) -> GroundedMemoryResult {
    let confidence_bps: u16 = verdict.get_confidence_bps();
    let citations: Vec<String> = verdict
        .get_citations()
        .iter()
        .map(|citation: &Citation| citation.get_text().clone())
        .collect();
    if let Some(answer) = verdict.get_answer() {
        return GroundedMemoryResult::new(
            GroundedVerdictKind::Grounded,
            answer.to_string(),
            confidence_bps,
            citations,
            String::new(),
            String::new(),
        );
    }
    let reason_opt: Option<AbstainReason> = verdict.get_abstain_reason();
    let abstain_reason: String = reason_opt
        .map(|reason: AbstainReason| reason.to_string())
        .unwrap_or_default();
    let kind: GroundedVerdictKind = match reason_opt {
        Some(AbstainReason::AmbiguousConflict { .. } | AbstainReason::NegationMismatch) => {
            GroundedVerdictKind::Contradicted
        }
        Some(
            AbstainReason::BelowConfidenceThreshold { .. }
            | AbstainReason::OnlyUnverifiedOrHypothesis,
        ) => GroundedVerdictKind::Uncertain,
        _ => GroundedVerdictKind::Unknown,
    };
    let conflict_detail: String = if kind == GroundedVerdictKind::Contradicted {
        format_conflict_alternatives(&verdict)
    } else {
        String::new()
    };
    GroundedMemoryResult::new(
        kind,
        String::new(),
        confidence_bps,
        citations,
        abstain_reason,
        conflict_detail,
    )
}

/// Checks whether `haystack_lower` matches an alias `trigger_lower` using token boundaries for single ASCII words.
///
/// # Arguments
///
/// - `&str` - Lowercased query or descriptor string.
/// - `&str` - Lowercased non-empty alias trigger string.
///
/// # Returns
///
/// - `bool` - `true` when `trigger_lower` matches `haystack_lower`.
pub(crate) fn matches_alias_trigger(haystack_lower: &str, trigger_lower: &str) -> bool {
    let is_single_ascii_token: bool = trigger_lower
        .bytes()
        .all(|byte: u8| byte.is_ascii_alphanumeric() || byte == b'_');
    if is_single_ascii_token {
        haystack_lower
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .any(|token: &str| token == trigger_lower)
    } else {
        haystack_lower.contains(trigger_lower)
    }
}
