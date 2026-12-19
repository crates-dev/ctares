use super::*;

/// Default construction for [`TextSparseRouter`].
impl Default for TextSparseRouter {
    /// Creates an empty router with compact SDR geometry.
    ///
    /// # Returns
    ///
    /// - `Self` - Newly initialized router with zero entries.
    fn default() -> Self {
        Self::new()
    }
}

/// Indexing and single/batch sparse overlap retrieval methods for [`TextSparseRouter`].
impl TextSparseRouter {
    /// Creates an empty [`TextSparseRouter`] using compact SDR geometry (`1024 / 32 / 32`).
    ///
    /// # Returns
    ///
    /// - `Self` - Newly initialized router with zero entries.
    #[must_use]
    pub fn new() -> Self {
        let sdr_config: SdrConfig = SdrConfig::compact();
        let encoder: SdrEncoder = SdrEncoder::new(sdr_config, EncoderConfig::default());
        let index: InvertedBitIndex = InvertedBitIndex::with_width(sdr_config.get_width());
        Self {
            encoder,
            index,
            id_to_slot: BTreeMap::new(),
            slot_to_id: BTreeMap::new(),
            slot_sdrs: BTreeMap::new(),
            next_slot: 0,
            dispatch_policy: DispatchPolicy::new(),
        }
    }

    /// Inserts or replaces the sparse SDR representation associated with `id`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Stable external document identifier.
    /// - `&str` - Document text encoded into a sparse distributed representation.
    pub fn upsert(&mut self, id: &str, text: &str) {
        let trimmed_id: &str = id.trim();
        if trimmed_id.is_empty() {
            return;
        }
        let sdr: Sdr = self.get_encoder().encode_text(text);
        if let Some(&existing_slot) = self.get_id_to_slot().get(trimmed_id) {
            let _: Option<()> = self
                .get_mut_slot_sdrs()
                .remove(&existing_slot)
                .map(|prev: Sdr| self.get_mut_index().remove(existing_slot, &prev));
            self.get_mut_index().insert(existing_slot, &sdr);
            let _: Option<Sdr> = self.get_mut_slot_sdrs().insert(existing_slot, sdr);
            return;
        }
        let slot: u32 = self.get_next_slot();
        let _: &mut Self = self.set_next_slot(slot.saturating_add(1));
        let owned_id: String = trimmed_id.to_string();
        let _: Option<u32> = self.get_mut_id_to_slot().insert(owned_id.clone(), slot);
        let _: Option<String> = self.get_mut_slot_to_id().insert(slot, owned_id);
        self.get_mut_index().insert(slot, &sdr);
        let _: Option<Sdr> = self.get_mut_slot_sdrs().insert(slot, sdr);
    }

    /// Removes `id` and its posting-list entries from the router.
    ///
    /// # Arguments
    ///
    /// - `&str` - External document identifier to remove.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `id` existed and was removed.
    pub fn remove(&mut self, id: &str) -> bool {
        let trimmed_id: &str = id.trim();
        let Some(slot) = self.get_mut_id_to_slot().remove(trimmed_id) else {
            return false;
        };
        let _: Option<String> = self.get_mut_slot_to_id().remove(&slot);
        let _: Option<()> = self
            .get_mut_slot_sdrs()
            .remove(&slot)
            .map(|prev: Sdr| self.get_mut_index().remove(slot, &prev));
        true
    }

    /// Removes every indexed document and resets internal slot mappings.
    pub fn clear(&mut self) {
        self.get_mut_index().clear();
        self.get_mut_id_to_slot().clear();
        self.get_mut_slot_to_id().clear();
        self.get_mut_slot_sdrs().clear();
        let _: &mut Self = self.set_next_slot(0);
    }

    /// Returns the number of indexed external identifiers currently tracked.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of stored documents.
    #[must_use]
    pub fn len(&self) -> usize {
        self.get_id_to_slot().len()
    }

    /// Returns `true` when no documents are currently indexed.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `len() == 0`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.get_id_to_slot().is_empty()
    }

    /// Evaluates a single text query against the inverted bit index.
    ///
    /// # Arguments
    ///
    /// - `&str` - Natural-language or CJK/English query text.
    /// - `u16` - Inclusive minimum active-bit overlap required (`0` is clamped to `1`).
    /// - `usize` - Maximum number of top-ranked hits to return.
    ///
    /// # Returns
    ///
    /// - `Vec<SparseSearchHit>` - Ranked matches ordered by descending overlap then ascending slot ID.
    #[must_use]
    pub fn query(&self, query_text: &str, min_overlap: u16, top_k: usize) -> Vec<SparseSearchHit> {
        if top_k == 0 || self.is_empty() || query_text.trim().is_empty() {
            return Vec::new();
        }
        let query_sdr: Sdr = self.get_encoder().encode_text(query_text);
        let query_bits: usize = query_sdr.get_bits().len();
        if query_bits == 0 {
            return Vec::new();
        }
        let effective_min: u32 = u32::from(min_overlap.max(FACADE_MIN_OVERLAP_FLOOR));
        let overlaps: Vec<BitOverlap> = self
            .get_index()
            .query_overlaps_min(&query_sdr, effective_min);
        self.map_overlaps_to_hits(&overlaps, query_bits, top_k)
    }

    /// Evaluates a batch of text queries on CPU using the configured [`DispatchPolicy`].
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of query strings.
    /// - `u16` - Inclusive minimum active-bit overlap required (`0` is clamped to `1`).
    /// - `usize` - Maximum number of top-ranked hits per query.
    ///
    /// # Returns
    ///
    /// - `(Vec<Vec<SparseSearchHit>>, ComputeBackend)` - Per-query hit lists and the executed backend.
    #[must_use]
    pub fn query_batch(
        &self,
        queries: &[&str],
        min_overlap: u16,
        top_k: usize,
    ) -> (Vec<Vec<SparseSearchHit>>, ComputeBackend) {
        self.query_batch_with_accelerator(queries, min_overlap, top_k, None)
    }

    /// Evaluates a batch of text queries using an optional [`SdrAccelerator`] with automatic CPU fallback.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of query strings.
    /// - `u16` - Inclusive minimum active-bit overlap required (`0` is clamped to `1`).
    /// - `usize` - Maximum number of top-ranked hits per query.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend; `None` runs on CPU.
    ///
    /// # Returns
    ///
    /// - `(Vec<Vec<SparseSearchHit>>, ComputeBackend)` - Per-query hit lists and the executed backend.
    #[must_use]
    pub fn query_batch_with_accelerator(
        &self,
        queries: &[&str],
        min_overlap: u16,
        top_k: usize,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> (Vec<Vec<SparseSearchHit>>, ComputeBackend) {
        if queries.is_empty() {
            return (Vec::new(), ComputeBackend::CpuSingle);
        }
        if top_k == 0 || self.is_empty() {
            return (vec![Vec::new(); queries.len()], ComputeBackend::CpuSingle);
        }
        let encoder: SdrEncoder = self.get_encoder();
        let encoded: Vec<Sdr> = queries
            .iter()
            .map(|query: &&str| encoder.encode_text(query))
            .collect();
        let query_refs: Vec<&Sdr> = encoded.iter().collect();
        let effective_min: usize = usize::from(min_overlap.max(FACADE_MIN_OVERLAP_FLOOR));
        let (rows, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            self.get_index().query_overlaps_batch_with_backend(
                &query_refs,
                effective_min,
                self.get_dispatch_policy(),
                accelerator,
            );
        let mapped_rows: Vec<Vec<SparseSearchHit>> = rows
            .iter()
            .zip(encoded.iter())
            .map(|pair: (&Vec<BitOverlap>, &Sdr)| {
                let query_bits: usize = pair.1.get_bits().len();
                if query_bits == 0 {
                    Vec::new()
                } else {
                    self.map_overlaps_to_hits(pair.0, query_bits, top_k)
                }
            })
            .collect();
        (mapped_rows, backend)
    }

    /// Maps sorted [`BitOverlap`] entries back to external string IDs and basis-point scores.
    ///
    /// # Arguments
    ///
    /// - `&[BitOverlap]` - Overlap candidates returned by [`InvertedBitIndex`].
    /// - `usize` - Active bit count of the query SDR.
    /// - `usize` - Maximum number of hits to emit.
    ///
    /// # Returns
    ///
    /// - `Vec<SparseSearchHit>` - Ranked search hits truncated to `top_k`.
    fn map_overlaps_to_hits(
        &self,
        overlaps: &[BitOverlap],
        query_bits: usize,
        top_k: usize,
    ) -> Vec<SparseSearchHit> {
        overlaps
            .iter()
            .take(top_k)
            .filter_map(|item: &BitOverlap| {
                self.get_slot_to_id()
                    .get(&item.get_id())
                    .map(|id: &String| {
                        let raw_overlap: u32 = item.get_overlap();
                        let overlap_u16: u16 = raw_overlap.min(u32::from(u16::MAX)) as u16;
                        let score_bps: u16 = compute_overlap_score_bps(raw_overlap, query_bits);
                        SparseSearchHit::new(id.clone(), overlap_u16, score_bps)
                    })
            })
            .collect()
    }
}

/// Default construction for [`GroundedMemory`].
impl Default for GroundedMemory {
    /// Creates an empty grounded memory instance.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty associative memory ready for observations and queries.
    fn default() -> Self {
        Self::new()
    }
}

/// Associative memory observation, strict grounding, consolidation, snapshot, and exchange methods for [`GroundedMemory`].
impl GroundedMemory {
    /// Creates an empty [`GroundedMemory`] backed by a balanced default [`EngramBrain`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty associative memory ready for observations and queries.
    #[must_use]
    pub fn new() -> Self {
        Self {
            brain: EngramBrain::new(),
            text_metadata: BTreeMap::new(),
        }
    }

    /// Returns the total number of distinct semantic facts and non-triple episodes stored.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of live knowledge records preserved across consolidation and snapshots.
    #[must_use]
    pub fn len(&self) -> usize {
        let fact_count: usize = self.get_brain().get_neocortex().stats().get_fact_count() as usize;
        let non_triple_episodes: usize = self
            .get_brain()
            .get_hippocampus()
            .get_episodes()
            .values()
            .filter(|episode: &&Episode| {
                !matches!(episode.get_payload(), EpisodePayload::Triple { .. })
            })
            .count();
        fact_count.saturating_add(non_triple_episodes)
    }

    /// Returns `true` when the memory contains no facts or episodes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `len() == 0`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Resets the underlying [`EngramBrain`] and clears all cached text metadata.
    pub fn clear(&mut self) {
        let _: &mut Self = self.set_brain(EngramBrain::new());
        self.get_mut_text_metadata().clear();
    }

    /// Observes a keyed text entry, auto-extracting structured triples and reporting any contradiction.
    ///
    /// # Arguments
    ///
    /// - `&str` - Caller-supplied logical key identifying this memory entry.
    /// - `&str` - Category tag associated with this memory entry.
    /// - `&str` - Natural-language or structured (`X is Y`, `X: Y`, `X = Y`, `X 是 Y`) content.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Conflict description when a prior grounded fact contradicts an extracted triple.
    pub fn observe_entry(&mut self, key: &str, category: &str, content: &str) -> Option<String> {
        let trimmed_content: &str = content.trim();
        if trimmed_content.is_empty() {
            return None;
        }
        let trimmed_key: &str = key.trim();
        let trimmed_category: &str = category.trim();
        let effective_tag: String = if !trimmed_category.is_empty() {
            trimmed_category.to_string()
        } else if !trimmed_key.is_empty() {
            trimmed_key.to_string()
        } else {
            FACADE_TAG_EPISODE.to_string()
        };
        let extracted_triple: Option<(String, String, String)> =
            extract_structured_triple(trimmed_content);
        let conflict: Option<String> =
            extracted_triple
                .as_ref()
                .and_then(|triple: &(String, String, String)| {
                    self.check_claim_conflict(&triple.0, &triple.1, &triple.2)
                });
        let episode_id: u64 = self
            .get_mut_brain()
            .observe_text(trimmed_content)
            .ok()
            .and_then(|report: ObservationReport| report.get_episode_id())
            .map(u64::from)
            .unwrap_or(0);
        if let Some((subject, relation, object)) = extracted_triple {
            let _: Result<ObservationReport, EngramError> = self
                .get_mut_brain()
                .observe_triple(&subject, &relation, &object);
            let triple_text: String = format!("{subject} {relation} {object}");
            let _: Option<(u64, String)> = self
                .get_mut_text_metadata()
                .insert(triple_text, (episode_id, effective_tag.clone()));
        }
        let _: Option<(u64, String)> = self
            .get_mut_text_metadata()
            .insert(trimmed_content.to_string(), (episode_id, effective_tag));
        conflict
    }

    /// Observes an explicit `(subject, relation, object)` semantic triple with strict conflict checking.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject symbol.
    /// - `&str` - Relation symbol.
    /// - `&str` - Object symbol.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Conflict description when a prior grounded fact contradicts the new triple.
    pub fn observe_fact(&mut self, subject: &str, relation: &str, object: &str) -> Option<String> {
        let s_norm: String = normalize_symbol_text(subject);
        let r_norm: String = normalize_symbol_text(relation);
        let o_norm: String = normalize_symbol_text(object);
        let any_empty: bool = s_norm.is_empty() | r_norm.is_empty() | o_norm.is_empty();
        if any_empty {
            return None;
        }
        let conflict: Option<String> = self.check_claim_conflict(&s_norm, &r_norm, &o_norm);
        let episode_id: u64 = self
            .get_mut_brain()
            .observe_triple(&s_norm, &r_norm, &o_norm)
            .ok()
            .and_then(|report: ObservationReport| report.get_episode_id())
            .map(u64::from)
            .unwrap_or(0);
        let formatted: String = format!("{s_norm} {r_norm} {o_norm}");
        let _: Option<(u64, String)> = self
            .get_mut_text_metadata()
            .insert(formatted, (episode_id, FACADE_TAG_FACT.to_string()));
        conflict
    }

    /// Checks whether `(subject, relation, object)` contradicts existing strict grounded knowledge.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject symbol.
    /// - `&str` - Relation symbol.
    /// - `&str` - Proposed object symbol.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Conflict note when an existing grounded or competing fact contradicts the claim.
    #[must_use]
    pub fn check_claim_conflict(
        &self,
        subject: &str,
        relation: &str,
        object: &str,
    ) -> Option<String> {
        let s_norm: String = normalize_symbol_text(subject);
        let r_norm: String = normalize_symbol_text(relation);
        let o_norm: String = normalize_symbol_text(object);
        let any_empty: bool = s_norm.is_empty() | r_norm.is_empty() | o_norm.is_empty();
        if any_empty {
            return None;
        }
        let strict: GroundedQuery = GroundedQuery::strict();
        let claim_verdict: GroundVerdict =
            strict.check_claim(self.get_brain(), &s_norm, &r_norm, &o_norm);
        if matches!(
            claim_verdict.get_abstain_reason(),
            Some(AbstainReason::AmbiguousConflict { .. })
        ) {
            let detail: String = format_conflict_alternatives(&claim_verdict);
            return Some(format!("conflict on {s_norm} {r_norm} {o_norm}: {detail}"));
        }
        let existing_verdict: GroundVerdict =
            strict.answer_relation(self.get_brain(), Some(&s_norm), Some(&r_norm), None);
        if let Some(existing_obj) = existing_verdict.get_answer() {
            if normalize_symbol_text(existing_obj) != o_norm {
                return Some(format!(
                    "conflict on {s_norm} {r_norm}: existing '{existing_obj}' vs proposed '{o_norm}'"
                ));
            }
            return None;
        }
        if matches!(
            existing_verdict.get_abstain_reason(),
            Some(AbstainReason::AmbiguousConflict { .. })
        ) {
            let rivals: Vec<String> = existing_verdict
                .get_alternatives()
                .iter()
                .map(|citation: &Citation| citation.get_text().clone())
                .filter(|candidate: &String| normalize_symbol_text(candidate) != o_norm)
                .collect();
            let joined: String = rivals.join(FACADE_CONFLICT_JOIN_SEP);
            return Some(format!(
                "conflict on {s_norm} {r_norm}: existing [{joined}] vs proposed '{o_norm}'"
            ));
        }
        None
    }

    /// Runs a strict closed-world grounded query against the stored knowledge base.
    ///
    /// # Arguments
    ///
    /// - `&str` - Wildcard triple (`S R ?`), claim (`S R O`), or natural-language query.
    ///
    /// # Returns
    ///
    /// - `GroundedMemoryResult` - Grounded answer or explicit abstention/conflict diagnostics.
    #[must_use]
    pub fn ask_grounded(&self, query: &str) -> GroundedMemoryResult {
        let verdict: GroundVerdict = GroundedQuery::strict().answer(self.get_brain(), query);
        map_ground_verdict(verdict)
    }

    /// Recalls top-ranked episodic and semantic matches for `query`.
    ///
    /// # Arguments
    ///
    /// - `&str` - CJK or English recall cue.
    /// - `usize` - Maximum number of hits to return.
    ///
    /// # Returns
    ///
    /// - `Vec<MemoryRecallHit>` - Ranked recall hits with episode IDs, confidence scores, and tags.
    #[must_use]
    pub fn recall_text(&self, query: &str, top_k: usize) -> Vec<MemoryRecallHit> {
        if top_k == 0 || query.trim().is_empty() {
            return Vec::new();
        }
        let answers: Vec<QueryAnswer> = self.get_brain().recall_text(query, top_k);
        answers
            .into_iter()
            .enumerate()
            .map(|(idx, answer): (usize, QueryAnswer)| {
                let text: String = answer.get_text().clone();
                let (episode_id, tag): (u64, &str) = self
                    .get_text_metadata()
                    .get(&text)
                    .map_or((idx as u64, FACADE_TAG_EPISODE), |entry: &(u64, String)| {
                        (entry.0, entry.1.as_str())
                    });
                MemoryRecallHit::new(
                    episode_id,
                    text,
                    answer.get_confidence_bps(),
                    tag.to_string(),
                )
            })
            .collect()
    }

    /// Runs an offline NREM/REM sleep consolidation cycle and returns consolidated episode count.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of episodes newly consolidated into long-term neocortical memory.
    pub fn consolidate(&mut self) -> usize {
        let consolidated: usize = self
            .get_mut_brain()
            .sleep(SleepConfig::default())
            .map(|report: SleepReport| report.get_episodes_consolidated() as usize)
            .unwrap_or(0);
        self.rebuild_metadata_from_brain();
        consolidated
    }

    /// Serializes the underlying [`EngramBrain`] into canonical checksum-verified `.eng` bytes.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - Canonical `.eng` binary payload (empty only if encoding fails).
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        self.get_brain().to_bytes().unwrap_or_default()
    }

    /// Restores a [`GroundedMemory`] from canonical `.eng` bytes, rejecting corrupt payloads.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw `.eng` binary bytes.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - Restored memory instance, or `None` when validation or CRC fails.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let brain: EngramBrain = EngramBrain::from_bytes(bytes).ok()?;
        let mut restored: Self = Self {
            brain,
            text_metadata: BTreeMap::new(),
        };
        restored.rebuild_metadata_from_brain();
        Some(restored)
    }

    /// Extracts all stored semantic facts and text/symbol episodes into redactable [`MemoryExchangeRecord`] items.
    ///
    /// # Returns
    ///
    /// - `Vec<MemoryExchangeRecord>` - Deterministic list of triples and text entries ready for redaction.
    #[must_use]
    pub fn export_records(&self) -> Vec<MemoryExchangeRecord> {
        let lexicon: &Lexicon = self.get_brain().get_lexicon();
        let neocortex_state: NeocortexState = self.get_brain().get_neocortex().to_state();
        let mut records: Vec<MemoryExchangeRecord> = Vec::new();
        let mut triples: Vec<(String, String, String)> = Vec::new();
        for fact in neocortex_state.get_facts() {
            if fact.get_status() == FactStatus::Hypothesis {
                continue;
            }
            let _: Option<()> = lexicon
                .resolve(fact.get_subject())
                .zip(lexicon.resolve(fact.get_relation()))
                .zip(lexicon.resolve(fact.get_object()))
                .map(|((subject, relation), object): ((&str, &str), &str)| {
                    triples.push((
                        subject.to_string(),
                        relation.to_string(),
                        object.to_string(),
                    ));
                });
        }
        triples.sort();
        for (subject, relation, object) in triples {
            let formatted: String = format!("{subject} {relation} {object}");
            let tag: String = self
                .get_text_metadata()
                .get(&formatted)
                .map_or(FACADE_TAG_FACT, |entry: &(u64, String)| entry.1.as_str())
                .to_string();
            records.push(MemoryExchangeRecord::new(
                subject,
                relation,
                object,
                String::new(),
                tag,
            ));
        }
        for episode in self.get_brain().get_hippocampus().get_episodes().values() {
            match episode.get_payload() {
                EpisodePayload::Text(lex_id) => {
                    let _: Option<()> = lexicon.resolve(lex_id).map(|text: &str| {
                        let tag: String = self
                            .get_text_metadata()
                            .get(text)
                            .map_or(FACADE_TAG_EPISODE, |entry: &(u64, String)| entry.1.as_str())
                            .to_string();
                        records.push(MemoryExchangeRecord::new(
                            String::new(),
                            String::new(),
                            String::new(),
                            text.to_string(),
                            tag,
                        ));
                    });
                }
                EpisodePayload::Symbol(lex_id) => {
                    let _: Option<()> = lexicon.resolve(lex_id).map(|symbol: &str| {
                        let tag: String = self
                            .get_text_metadata()
                            .get(symbol)
                            .map_or(FACADE_TAG_SYMBOL, |entry: &(u64, String)| entry.1.as_str())
                            .to_string();
                        records.push(MemoryExchangeRecord::new(
                            String::new(),
                            String::new(),
                            String::new(),
                            symbol.to_string(),
                            tag,
                        ));
                    });
                }
                _ => {}
            }
        }
        records
    }

    /// Serializes a slice of (optionally redacted) [`MemoryExchangeRecord`] items into JSONL or TSV.
    ///
    /// # Arguments
    ///
    /// - `&[MemoryExchangeRecord]` - Ordered records to serialize.
    /// - `DataFormat` - Target line-oriented wire format (`Jsonl` or `Tsv`).
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Serialized UTF-8 exchange payload, or `None` on serialization failure.
    #[must_use]
    pub fn serialize_export_records(
        records: &[MemoryExchangeRecord],
        format: DataFormat,
    ) -> Option<String> {
        let exchange_records: Vec<ExchangeRecord> = records
            .iter()
            .filter_map(|record: &MemoryExchangeRecord| {
                let has_triple: bool = !record.get_subject().is_empty()
                    & !record.get_relation().is_empty()
                    & !record.get_object().is_empty();
                if has_triple {
                    Some(ExchangeRecord::Triple {
                        subject: record.get_subject().clone(),
                        relation: record.get_relation().clone(),
                        object: record.get_object().clone(),
                    })
                } else if !record.get_text().is_empty() {
                    Some(ExchangeRecord::Text {
                        text: record.get_text().clone(),
                    })
                } else {
                    None
                }
            })
            .collect();
        let mut buffer: Vec<u8> = Vec::new();
        DataExporter::write_records(&mut buffer, &exchange_records, format)
            .ok()
            .and_then(|_: usize| String::from_utf8(buffer).ok())
    }

    /// Exports all stored facts and episodes directly as a JSONL or TSV string.
    ///
    /// # Arguments
    ///
    /// - `DataFormat` - Target line-oriented wire format (`Jsonl` or `Tsv`).
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Serialized UTF-8 exchange payload, or `None` on failure.
    #[must_use]
    pub fn export_exchange_string(&self, format: DataFormat) -> Option<String> {
        let mut options: ExportOptions = ExportOptions::default();
        let _: &mut ExportOptions = options.set_format(format);
        DataExporter::export_string(self.get_brain(), options).ok()
    }

    /// Imports records from a JSONL or TSV string into the memory index.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw UTF-8 JSONL or TSV payload.
    /// - `DataFormat` - Wire format of `raw`.
    ///
    /// # Returns
    ///
    /// - `usize` - Total number of records ingested (`0` if parsing fails or `raw` is blank).
    pub fn import_exchange_str(&mut self, raw: &str, format: DataFormat) -> usize {
        if raw.trim().is_empty() {
            return 0;
        }
        let mut options: ImportOptions = ImportOptions::default();
        let _: &mut ImportOptions = options.set_format(format).set_skip_invalid(true);
        let imported: usize = DataImporter::import_str(self.get_mut_brain(), raw, options)
            .map(|report: ImportReport| report.get_total_records())
            .unwrap_or(0);
        self.rebuild_metadata_from_brain();
        imported
    }

    /// Rebuilds missing `text_metadata` entries from live brain episodes and facts without discarding caller tags.
    fn rebuild_metadata_from_brain(&mut self) {
        let mut entries_to_ensure: Vec<(String, u64, String)> = Vec::new();
        {
            let lexicon: &Lexicon = self.get_brain().get_lexicon();
            for episode in self.get_brain().get_hippocampus().get_episodes().values() {
                let ep_id: u64 = u64::from(episode.get_id());
                match episode.get_payload() {
                    EpisodePayload::Text(lex_id) => {
                        let _: Option<()> = lexicon.resolve(lex_id).map(|text: &str| {
                            entries_to_ensure.push((
                                text.to_string(),
                                ep_id,
                                FACADE_TAG_EPISODE.to_string(),
                            ));
                        });
                    }
                    EpisodePayload::Symbol(lex_id) => {
                        let _: Option<()> = lexicon.resolve(lex_id).map(|symbol: &str| {
                            entries_to_ensure.push((
                                symbol.to_string(),
                                ep_id,
                                FACADE_TAG_SYMBOL.to_string(),
                            ));
                        });
                    }
                    EpisodePayload::Labelled { label, class_id } => {
                        let resolved_id: u32 = label.unwrap_or(class_id);
                        let _: Option<()> = lexicon.resolve(resolved_id).map(|text: &str| {
                            entries_to_ensure.push((
                                text.to_string(),
                                ep_id,
                                FACADE_TAG_LABELLED.to_string(),
                            ));
                        });
                    }
                    _ => {}
                }
            }
            let neocortex_state: NeocortexState = self.get_brain().get_neocortex().to_state();
            for fact in neocortex_state.get_facts() {
                let _: Option<()> = lexicon
                    .resolve(fact.get_subject())
                    .zip(lexicon.resolve(fact.get_relation()))
                    .zip(lexicon.resolve(fact.get_object()))
                    .map(|((subject, relation), object): ((&str, &str), &str)| {
                        entries_to_ensure.push((
                            format!("{subject} {relation} {object}"),
                            0,
                            FACADE_TAG_FACT.to_string(),
                        ));
                    });
            }
        }
        let metadata: &mut BTreeMap<String, (u64, String)> = self.get_mut_text_metadata();
        for (text, ep_id, tag) in entries_to_ensure {
            let _: &mut (u64, String) = metadata.entry(text).or_insert((ep_id, tag));
        }
    }
}

/// Default construction for [`AliasRouter`].
impl Default for AliasRouter {
    /// Creates an empty alias router with no alias rules.
    ///
    /// # Returns
    ///
    /// - `Self` - Newly initialized alias router.
    fn default() -> Self {
        Self::new()
    }
}

/// Generic synonym/bilingual registration, query expansion, and fuzzy sparse matching for [`AliasRouter`].
impl AliasRouter {
    /// Creates an empty [`AliasRouter`] with no alias rules.
    ///
    /// # Returns
    ///
    /// - `Self` - Newly initialized alias router.
    #[must_use]
    pub fn new() -> Self {
        Self {
            router: TextSparseRouter::new(),
            aliases: Vec::new(),
        }
    }

    /// Creates an [`AliasRouter`] pre-populated with `(trigger, expansion)` alias pairs.
    ///
    /// # Arguments
    ///
    /// - `&[(&str, &str)]` - Ordered slice of `(trigger, expansion)` synonym rules.
    ///
    /// # Returns
    ///
    /// - `Self` - Newly initialized alias router holding all non-empty alias rules.
    #[must_use]
    pub fn with_aliases(pairs: &[(&str, &str)]) -> Self {
        let mut router: Self = Self::new();
        for &(trigger, expansion) in pairs {
            router.add_alias(trigger, expansion);
        }
        router
    }

    /// Appends a `(trigger, expansion)` alias rule to this router.
    ///
    /// # Arguments
    ///
    /// - `&str` - Trigger term or phrase matched case-insensitively.
    /// - `&str` - Synonym expansion text appended when `trigger` matches.
    pub fn add_alias(&mut self, trigger: &str, expansion: &str) {
        let trimmed_trigger: &str = trigger.trim();
        let trimmed_expansion: &str = expansion.trim();
        if trimmed_trigger.is_empty() || trimmed_expansion.is_empty() {
            return;
        }
        self.get_mut_aliases().push((
            trimmed_trigger.to_lowercase(),
            trimmed_expansion.to_string(),
        ));
    }

    /// Registers or updates an indexed entry after expanding `label` and `keywords` with configured aliases.
    ///
    /// # Arguments
    ///
    /// - `&str` - Stable external item identifier.
    /// - `&str` - Visible item label.
    /// - `&str` - Additional searchable keywords or tags.
    pub fn register(&mut self, id: &str, label: &str, keywords: &str) {
        let combined: String = format!("{label} {keywords}");
        let expanded: String = self.expand_query(&combined);
        self.get_mut_router().upsert(id, &expanded);
    }

    /// Expands `query` by appending matching alias expansions without duplicating identical expansions.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw user query or item descriptor.
    ///
    /// # Returns
    ///
    /// - `String` - Trimmed original query augmented with matched alias expansions.
    #[must_use]
    pub fn expand_query(&self, query: &str) -> String {
        let trimmed: &str = query.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        let lower: String = trimmed.to_lowercase();
        let mut expanded: String = trimmed.to_string();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (trigger, expansion) in self.get_aliases() {
            if matches_alias_trigger(&lower, trigger) && seen.insert(expansion.as_str()) {
                expanded.push(' ');
                expanded.push_str(expansion);
            }
        }
        expanded
    }

    /// Matches a query against registered entries after applying alias expansion.
    ///
    /// # Arguments
    ///
    /// - `&str` - User query string.
    /// - `usize` - Maximum number of top-ranked matches to return.
    ///
    /// # Returns
    ///
    /// - `Vec<SparseSearchHit>` - Ranked hits ordered by relevance.
    #[must_use]
    pub fn match_query(&self, query: &str, top_k: usize) -> Vec<SparseSearchHit> {
        let expanded: String = self.expand_query(query);
        self.get_router()
            .query(&expanded, FACADE_MIN_OVERLAP_FLOOR, top_k)
    }

    /// Returns the number of registered entries in this router.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of indexed items.
    #[must_use]
    pub fn len(&self) -> usize {
        self.get_router().len()
    }

    /// Returns `true` when no entries are registered in this router.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `len() == 0`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.get_router().is_empty()
    }

    /// Clears all registered entries while preserving configured alias rules.
    pub fn clear(&mut self) {
        self.get_mut_router().clear();
    }
}
