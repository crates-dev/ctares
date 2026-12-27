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

/// Normalizes a symbol string by trimming, lowercasing, and collapsing internal whitespace, borrowing when already canonical.
///
/// # Arguments
///
/// - `&'a str` - Raw symbol slice.
///
/// # Returns
///
/// - `Cow<'a, str>` - Borrowed slice when already normalized ASCII, or newly allocated canonical lowercase text.
pub(crate) fn normalize_symbol_cow<'a>(raw: &'a str) -> Cow<'a, str> {
    let trimmed: &'a str = raw.trim();
    let bytes: &[u8] = trimmed.as_bytes();
    let mut prev_space: bool = false;
    let mut canonical: bool = true;
    for &b in bytes {
        if b == b' ' {
            if prev_space {
                canonical = false;
                break;
            }
            prev_space = true;
        } else if b.is_ascii_uppercase() || b.is_ascii_whitespace() || !b.is_ascii() {
            canonical = false;
            break;
        } else {
            prev_space = false;
        }
    }
    if canonical {
        Cow::Borrowed(trimmed)
    } else {
        Cow::Owned(normalize_symbol_text(trimmed))
    }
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

/// Returns `true` when `trigger_lower` consists exclusively of ASCII word characters (`[a-z0-9_]`).
///
/// # Arguments
///
/// - `&str` - Lowercased non-empty alias trigger string.
///
/// # Returns
///
/// - `bool` - `true` when the trigger can be indexed in the O(1) word-token table.
pub(crate) fn is_single_ascii_alias_trigger(trigger_lower: &str) -> bool {
    trigger_lower
        .bytes()
        .all(|byte: u8| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// Frames `payload` inside a canonical 16-byte IEEE CRC32-protected facade snapshot envelope.
///
/// # Arguments
///
/// - `[u8; 4]` - Four-byte ASCII magic header tag identifying the facade snapshot kind.
/// - `&[u8]` - Canonical encoded payload bytes.
///
/// # Returns
///
/// - `Vec<u8>` - Complete framed snapshot buffer (`header || payload`).
pub(crate) fn encode_facade_envelope(magic: [u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut header: [u8; FACADE_HEADER_LEN] = [0; FACADE_HEADER_LEN];
    header[..4].copy_from_slice(&magic);
    header[4..6].copy_from_slice(&FACADE_SNAPSHOT_VERSION.to_le_bytes());
    header[6..8].copy_from_slice(&FACADE_SNAPSHOT_FLAGS.to_le_bytes());
    let payload_len_u32: u32 = payload.len() as u32;
    header[8..12].copy_from_slice(&payload_len_u32.to_le_bytes());
    let checksum: u32 = Crc32::checksum_pair(&header[..FACADE_CRC_OFFSET], payload);
    header[FACADE_CRC_OFFSET..FACADE_HEADER_LEN].copy_from_slice(&checksum.to_le_bytes());
    let mut out: Vec<u8> = Vec::with_capacity(FACADE_HEADER_LEN.saturating_add(payload.len()));
    out.extend_from_slice(&header);
    out.extend_from_slice(payload);
    out
}

/// Validates a 16-byte facade snapshot header and IEEE CRC32 checksum, returning the borrowed payload slice.
///
/// # Arguments
///
/// - `&'a [u8]` - Raw snapshot buffer starting with the 16-byte header.
/// - `[u8; 4]` - Expected four-byte ASCII magic header tag.
///
/// # Returns
///
/// - `Result<&'a [u8], EngramError>` - Verified payload slice or a structured validation/CRC error.
pub(crate) fn decode_facade_envelope<'a>(
    bytes: &'a [u8],
    expected_magic: [u8; 4],
) -> Result<&'a [u8], EngramError> {
    if bytes.len() < FACADE_HEADER_LEN {
        return Err(EngramError::UnexpectedEof);
    }
    if bytes[..4] != expected_magic {
        return Err(EngramError::InvalidMagic);
    }
    let version: u16 = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != FACADE_SNAPSHOT_VERSION {
        return Err(EngramError::UnsupportedVersion(version));
    }
    let flags: u16 = u16::from_le_bytes([bytes[6], bytes[7]]);
    if flags != FACADE_SNAPSHOT_FLAGS {
        return Err(EngramError::UnsupportedFlags(flags));
    }
    let payload_len: usize =
        u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    if payload_len > MAX_PAYLOAD_LEN {
        return Err(EngramError::PayloadTooLarge(payload_len));
    }
    let expected_total: usize = FACADE_HEADER_LEN.saturating_add(payload_len);
    if bytes.len() < expected_total {
        return Err(EngramError::UnexpectedEof);
    }
    if bytes.len() > expected_total {
        return Err(EngramError::TrailingBytes(
            bytes.len().saturating_sub(expected_total),
        ));
    }
    let expected_crc: u32 = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let payload: &'a [u8] = &bytes[FACADE_HEADER_LEN..];
    let actual_crc: u32 = Crc32::checksum_pair(&bytes[..FACADE_CRC_OFFSET], payload);
    if actual_crc != expected_crc {
        return Err(EngramError::ChecksumMismatch {
            expected: expected_crc,
            actual: actual_crc,
        });
    }
    Ok(payload)
}
