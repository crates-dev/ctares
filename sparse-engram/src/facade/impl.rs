use super::*;

/// Default compact startup configuration for [`TextSparseRouterConfig`].
impl Default for TextSparseRouterConfig {
    /// Returns the default [`TextSparseRouterConfig`] using compact SDR geometry (`1024 / 32 / 32`) and [`ComputeMode::Auto`].
    ///
    /// # Returns
    ///
    /// - `Self` - Default router startup configuration.
    #[inline(always)]
    fn default() -> Self {
        Self {
            sdr: SdrConfig::compact(),
            encoder: EncoderConfig::default(),
            dispatch_policy: DispatchPolicy::new(),
        }
    }
}

/// Constructors for [`TextSparseRouterConfig`].
impl TextSparseRouterConfig {
    /// Creates a [`TextSparseRouterConfig`] initialized with compact geometry and [`ComputeMode::Auto`].
    ///
    /// # Returns
    ///
    /// - `Self` - Default router startup configuration.
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`TextSparseRouterConfig`] configured with the requested [`ComputeMode`].
    ///
    /// # Arguments
    ///
    /// - `ComputeMode` - Execution mode controlling CPU 1T, CPU MT, and GPU batch dispatch.
    ///
    /// # Returns
    ///
    /// - `Self` - Router startup configuration using `mode`.
    #[inline(always)]
    #[must_use]
    pub fn with_mode(mode: ComputeMode) -> Self {
        let mut config: Self = Self::default();
        let _: &mut Self = config.set_dispatch_policy(DispatchPolicy::with_mode(mode));
        config
    }
}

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

/// Indexing, slot recycling, tag filtering, batch dispatch, and persistence methods for [`TextSparseRouter`].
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
            id_to_slot: HashMap::new(),
            slots: Vec::new(),
            free_slots: Vec::new(),
            slot_tags: HashMap::new(),
            tag_to_slots: HashMap::new(),
            dispatch_policy: DispatchPolicy::new(),
        }
    }

    /// Creates an empty [`TextSparseRouter`] with a validated [`TextSparseRouterConfig`].
    ///
    /// # Arguments
    ///
    /// - `TextSparseRouterConfig` - Startup geometry, encoder, and dispatch policy configuration.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Configured router or [`EngramError::InvalidConfig`] on invalid geometry.
    pub fn with_config(config: TextSparseRouterConfig) -> Result<Self, EngramError> {
        let sdr_config: SdrConfig = config.get_sdr();
        let encoder_config: EncoderConfig = config.get_encoder();
        let mut probe: BrainConfig = BrainConfig::default();
        let _: &mut BrainConfig = probe.set_sdr(sdr_config).set_encoder(encoder_config);
        let _: &mut CortexConfig = probe.get_mut_cortex().set_cells_per_column(1);
        probe.validate()?;
        let encoder: SdrEncoder = SdrEncoder::new(sdr_config, encoder_config);
        let index: InvertedBitIndex = InvertedBitIndex::with_width(sdr_config.get_width());
        Ok(Self {
            encoder,
            index,
            id_to_slot: HashMap::new(),
            slots: Vec::new(),
            free_slots: Vec::new(),
            slot_tags: HashMap::new(),
            tag_to_slots: HashMap::new(),
            dispatch_policy: config.get_dispatch_policy(),
        })
    }

    /// Returns the active [`SdrConfig`] geometry used by this router.
    ///
    /// # Returns
    ///
    /// - `SdrConfig` - Active SDR geometry parameters.
    #[must_use]
    pub fn get_sdr_config(&self) -> SdrConfig {
        *self.get_encoder().get_sdr_config()
    }

    /// Returns the active [`EncoderConfig`] parameters used by this router.
    ///
    /// # Returns
    ///
    /// - `EncoderConfig` - Active deterministic encoder settings.
    #[must_use]
    pub fn get_encoder_config(&self) -> EncoderConfig {
        *self.get_encoder().get_config()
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
        self.upsert_sdr(trimmed_id, sdr);
    }

    /// Inserts or replaces the sparse SDR representation and metadata tags associated with `id`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Stable external document identifier.
    /// - `&str` - Document text encoded into a sparse distributed representation.
    /// - `&[&str]` - Metadata tags attached to `id` for filtered retrieval.
    pub fn upsert_with_tags(&mut self, id: &str, text: &str, tags: &[&str]) {
        self.upsert(id, text);
        let _: bool = self.set_tags(id, tags);
    }

    /// Inserts or replaces a batch of `(id, text)` entries while reusing encoder scratch buffers.
    ///
    /// # Arguments
    ///
    /// - `&[(&str, &str)]` - Ordered slice of `(external_id, text)` pairs to index.
    pub fn upsert_batch(&mut self, entries: &[(&str, &str)]) {
        let encoder: SdrEncoder = self.get_encoder();
        let mut acc: TextFeatureAcc = encoder.new_text_acc();
        for &(id, text) in entries {
            let trimmed_id: &str = id.trim();
            if trimmed_id.is_empty() {
                continue;
            }
            let sdr: Sdr = encoder.encode_text_with_acc(text, &mut acc);
            self.upsert_sdr(trimmed_id, sdr);
        }
    }

    /// Replaces the metadata tags attached to an existing document identifier.
    ///
    /// # Arguments
    ///
    /// - `&str` - Existing external document identifier.
    /// - `&[&str]` - New set of non-empty metadata tags (empty slice clears all tags).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `id` exists and its tags were updated.
    pub fn set_tags(&mut self, id: &str, tags: &[&str]) -> bool {
        let trimmed_id: &str = id.trim();
        let Some(&slot) = self.get_id_to_slot().get(trimmed_id) else {
            return false;
        };
        let normalized: BTreeSet<String> = tags
            .iter()
            .map(|tag: &&str| tag.trim())
            .filter(|tag: &&str| !tag.is_empty())
            .map(str::to_string)
            .collect();
        self.detach_slot_tags(slot);
        if !normalized.is_empty() {
            self.attach_slot_tags(slot, normalized);
        }
        true
    }

    /// Returns the sorted metadata tags currently attached to `id`.
    ///
    /// # Arguments
    ///
    /// - `&str` - External document identifier.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - Sorted tag list, or empty when `id` is missing or untagged.
    #[must_use]
    pub fn get_tags(&self, id: &str) -> Vec<String> {
        let trimmed_id: &str = id.trim();
        self.get_id_to_slot()
            .get(trimmed_id)
            .and_then(|slot: &u32| self.get_slot_tags().get(slot))
            .map(|tags: &BTreeSet<String>| tags.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Returns `true` when `id` is currently indexed in this router.
    ///
    /// # Arguments
    ///
    /// - `&str` - External document identifier.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `id` exists.
    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.get_id_to_slot().contains_key(id.trim())
    }

    /// Removes `id` and its posting-list entries from the router, recycling its slot onto the free-list.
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
        self.detach_slot_tags(slot);
        let prev_opt: Option<(String, Sdr)> = self.get_mut_slots()[slot as usize].take();
        let _: Option<()> = prev_opt.map(|(_, prev_sdr): (String, Sdr)| {
            self.get_mut_index().remove(slot, &prev_sdr);
        });
        self.get_mut_free_slots().push(slot);
        true
    }

    /// Removes a batch of document identifiers in a single posting-list pass and recycles their slots.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - External document identifiers to remove.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of distinct existing identifiers actually removed.
    pub fn remove_batch(&mut self, ids: &[&str]) -> usize {
        let mut removed_slots: BTreeSet<u32> = BTreeSet::new();
        for &id in ids {
            let trimmed_id: &str = id.trim();
            if let Some(slot) = self.get_mut_id_to_slot().remove(trimmed_id) {
                self.detach_slot_tags(slot);
                let _: Option<(String, Sdr)> = self.get_mut_slots()[slot as usize].take();
                self.get_mut_free_slots().push(slot);
                let _: bool = removed_slots.insert(slot);
            }
        }
        if !removed_slots.is_empty() {
            self.get_mut_index().remove_batch(&removed_slots);
        }
        removed_slots.len()
    }

    /// Reclaims all vacated free-list holes by densely renumbering live slots `0..len()`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of free-list holes reclaimed during compaction.
    pub fn compact(&mut self) -> usize {
        let reclaimed: usize = self.get_free_slots().len();
        if reclaimed == 0 {
            return 0;
        }
        let width: u16 = self.get_sdr_config().get_width();
        let live_count: usize = self.len();
        let old_slots: Vec<Option<(String, Sdr)>> = take(self.get_mut_slots());
        let old_tags: HashMap<u32, BTreeSet<String>> = take(self.get_mut_slot_tags());
        let mut new_index: InvertedBitIndex = InvertedBitIndex::with_width(width);
        let mut new_id_to_slot: HashMap<String, u32> = HashMap::with_capacity(live_count);
        let mut new_slots: Vec<Option<(String, Sdr)>> = Vec::with_capacity(live_count);
        let mut new_tags: HashMap<u32, BTreeSet<String>> = HashMap::with_capacity(old_tags.len());
        let mut new_tag_to_slots: HashMap<String, BTreeSet<u32>> =
            HashMap::with_capacity(self.get_tag_to_slots().len());
        for (old_idx, entry_opt) in old_slots.into_iter().enumerate() {
            let old_slot: u32 = old_idx as u32;
            if let Some((id, sdr)) = entry_opt {
                let new_slot: u32 = new_slots.len() as u32;
                new_index.insert(new_slot, &sdr);
                let _: Option<u32> = new_id_to_slot.insert(id.clone(), new_slot);
                new_slots.push(Some((id, sdr)));
                if let Some(tags) = old_tags.get(&old_slot) {
                    for tag in tags {
                        let _: bool = new_tag_to_slots
                            .entry(tag.clone())
                            .or_default()
                            .insert(new_slot);
                    }
                    let _: Option<BTreeSet<String>> = new_tags.insert(new_slot, tags.clone());
                }
            }
        }
        *self.get_mut_index() = new_index;
        *self.get_mut_id_to_slot() = new_id_to_slot;
        *self.get_mut_slots() = new_slots;
        *self.get_mut_slot_tags() = new_tags;
        *self.get_mut_tag_to_slots() = new_tag_to_slots;
        self.get_mut_free_slots().clear();
        reclaimed
    }

    /// Returns the total slot table length (live documents plus recycled free-list holes).
    ///
    /// # Returns
    ///
    /// - `usize` - Backing slot vector length.
    #[must_use]
    pub fn slot_capacity(&self) -> usize {
        self.get_slots().len()
    }

    /// Returns the number of vacated slots currently awaiting recycling or compaction.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of free-list slots.
    #[must_use]
    pub fn free_slot_count(&self) -> usize {
        self.get_free_slots().len()
    }

    /// Removes every indexed document and resets internal slot mappings.
    pub fn clear(&mut self) {
        self.get_mut_index().clear();
        self.get_mut_id_to_slot().clear();
        self.get_mut_slots().clear();
        self.get_mut_free_slots().clear();
        self.get_mut_slot_tags().clear();
        self.get_mut_tag_to_slots().clear();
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

    /// Evaluates a single text query against the inverted bit index with top-k pushdown.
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
        let overlaps: Vec<BitOverlap> =
            self.get_index()
                .query_top_k_min(&query_sdr, effective_min, top_k);
        self.map_overlaps_to_hits(&overlaps, query_bits, top_k)
    }

    /// Prewarms the per-thread 64-bit SWAR bit-plane cache for this router's inverted index.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the index is non-empty and fits within the automatic SWAR cache byte budget.
    #[must_use]
    pub fn prewarm_swar_cache(&self) -> bool {
        DispatchPolicy::prewarm_swar_matrix(self.get_index())
    }

    /// Returns all distinct metadata tags currently attached to live documents in sorted order.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - Lexicographically sorted unique tag names.
    #[must_use]
    pub fn list_tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self.get_tag_to_slots().keys().cloned().collect();
        tags.sort_unstable();
        tags
    }

    /// Evaluates a single text query restricted to documents carrying every tag in `required_tags`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Natural-language or CJK/English query text.
    /// - `&[&str]` - Required metadata tags (empty or blank slice performs an unfiltered query).
    /// - `u16` - Inclusive minimum active-bit overlap required (`0` is clamped to `1`).
    /// - `usize` - Maximum number of top-ranked matching hits to return.
    ///
    /// # Returns
    ///
    /// - `Vec<SparseSearchHit>` - Ranked matches satisfying all required tags.
    #[must_use]
    pub fn query_with_tags(
        &self,
        query_text: &str,
        required_tags: &[&str],
        min_overlap: u16,
        top_k: usize,
    ) -> Vec<SparseSearchHit> {
        let normalized: Vec<&str> = required_tags
            .iter()
            .map(|tag: &&str| tag.trim())
            .filter(|tag: &&str| !tag.is_empty())
            .collect();
        if normalized.is_empty() {
            return self.query(query_text, min_overlap, top_k);
        }
        if !self.has_all_indexed_tags(&normalized) {
            return Vec::new();
        }
        self.query_filtered_slots(query_text, min_overlap, top_k, |slot: u32, _: &str| {
            self.slot_has_all_tags(slot, &normalized)
        })
    }

    /// Evaluates a batch of text queries restricted to documents carrying every tag in `required_tags`.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of natural-language or CJK/English query texts.
    /// - `&[&str]` - Required metadata tags (empty or blank slice performs an unfiltered batch query).
    /// - `u16` - Inclusive minimum active-bit overlap required (`0` is clamped to `1`).
    /// - `usize` - Maximum number of top-ranked matching hits per query.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<SparseSearchHit>>` - Per-query ranked matches satisfying all required tags.
    #[must_use]
    pub fn query_batch_with_tags(
        &self,
        queries: &[&str],
        required_tags: &[&str],
        min_overlap: u16,
        top_k: usize,
    ) -> Vec<Vec<SparseSearchHit>> {
        if queries.is_empty() {
            return Vec::new();
        }
        if top_k == 0 || self.is_empty() {
            return vec![Vec::new(); queries.len()];
        }
        let normalized: Vec<&str> = required_tags
            .iter()
            .map(|tag: &&str| tag.trim())
            .filter(|tag: &&str| !tag.is_empty())
            .collect();
        if normalized.is_empty() {
            return self.query_batch(queries, min_overlap, top_k).0;
        }
        if !self.has_all_indexed_tags(&normalized) {
            return vec![Vec::new(); queries.len()];
        }
        let encoder: SdrEncoder = self.get_encoder();
        let mut acc: TextFeatureAcc = encoder.new_text_acc();
        let effective_min: u32 = u32::from(min_overlap.max(FACADE_MIN_OVERLAP_FLOOR));
        let slots: &[Option<(String, Sdr)>] = self.get_slots();
        let mut results: Vec<Vec<SparseSearchHit>> = Vec::with_capacity(queries.len());
        for &query_text in queries {
            let query_sdr: Sdr = encoder.encode_text_with_acc(query_text, &mut acc);
            let query_bits: usize = query_sdr.get_bits().len();
            if query_bits == 0 {
                results.push(Vec::new());
                continue;
            }
            let overlaps: Vec<BitOverlap> = self
                .get_index()
                .query_overlaps_min(&query_sdr, effective_min);
            let mut hits: Vec<SparseSearchHit> = Vec::with_capacity(top_k.min(overlaps.len()));
            for item in overlaps {
                let slot: u32 = item.get_id();
                let _: Option<()> = slots
                    .get(slot as usize)
                    .and_then(|entry: &Option<(String, Sdr)>| entry.as_ref())
                    .map(|(id, _): &(String, Sdr)| {
                        if self.slot_has_all_tags(slot, &normalized) {
                            let raw_overlap: u32 = item.get_overlap();
                            let overlap_u16: u16 = raw_overlap.min(u32::from(u16::MAX)) as u16;
                            let score_bps: u16 = compute_overlap_score_bps(raw_overlap, query_bits);
                            hits.push(SparseSearchHit::new(id.clone(), overlap_u16, score_bps));
                        }
                    });
                if hits.len() == top_k {
                    break;
                }
            }
            results.push(hits);
        }
        results
    }

    /// Evaluates a single text query restricted to document identifiers accepted by `predicate`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Natural-language or CJK/English query text.
    /// - `u16` - Inclusive minimum active-bit overlap required (`0` is clamped to `1`).
    /// - `usize` - Maximum number of top-ranked matching hits to return.
    /// - `F` - Filter predicate invoked with each candidate external document identifier.
    ///
    /// # Returns
    ///
    /// - `Vec<SparseSearchHit>` - Ranked matches accepted by `predicate`.
    #[must_use]
    pub fn query_filtered<F>(
        &self,
        query_text: &str,
        min_overlap: u16,
        top_k: usize,
        predicate: F,
    ) -> Vec<SparseSearchHit>
    where
        F: Fn(&str) -> bool,
    {
        self.query_filtered_slots(query_text, min_overlap, top_k, |_: u32, id: &str| {
            predicate(id)
        })
    }

    /// Evaluates a batch of text queries using the configured [`DispatchPolicy`] and [`ComputeMode`].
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
        let accelerator: Option<&dyn SdrAccelerator> =
            default_accelerator_for_mode(self.get_dispatch_policy().get_compute_mode());
        self.query_batch_with_accelerator(queries, min_overlap, top_k, accelerator)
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
        let encoded: Vec<Sdr> = encoder.encode_text_batch_with_tls(queries);
        let query_refs: Vec<&Sdr> = encoded.iter().collect();
        let effective_min: usize = usize::from(min_overlap.max(FACADE_MIN_OVERLAP_FLOOR));
        let (rows, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
            self.get_index().query_top_k_batch_with_backend(
                &query_refs,
                effective_min,
                top_k,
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

    /// Serializes this router, its encoder configuration, SDR bits, and metadata tags into canonical CRC32-verified bytes.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - Canonical deterministic binary snapshot starting with `SERT`.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut entries: Vec<(&str, u32, &Sdr)> = Vec::with_capacity(self.len());
        for (slot_idx, slot_opt) in self.get_slots().iter().enumerate() {
            if let Some((id, sdr)) = slot_opt {
                entries.push((id.as_str(), slot_idx as u32, sdr));
            }
        }
        entries.sort_unstable_by(|left: &(&str, u32, &Sdr), right: &(&str, u32, &Sdr)| {
            left.0.cmp(right.0)
        });
        let sdr_cfg: SdrConfig = self.get_sdr_config();
        let enc_cfg: EncoderConfig = self.get_encoder_config();
        let mut writer: CodecWriter = CodecWriter::with_capacity(
            FACADE_HEADER_LEN.saturating_add(entries.len().saturating_mul(64)),
        );
        writer.write_bytes(&[0_u8; FACADE_HEADER_LEN]);
        writer.write_u16_varint(sdr_cfg.get_width());
        writer.write_u16_varint(sdr_cfg.get_target_active());
        writer.write_u16_varint(sdr_cfg.get_block_size());
        writer.write_u64_le(enc_cfg.get_seed());
        writer.write_bool(enc_cfg.get_use_bigrams());
        writer.write_bool(enc_cfg.get_use_char_ngrams());
        writer.write_u8(enc_cfg.get_char_ngram_len());
        writer.write_bool(enc_cfg.get_multiscale_scalar());
        writer.write_i64_zigzag(enc_cfg.get_default_scalar_resolution_milli());
        writer.write_usize_varint(entries.len());
        let slot_tags: &HashMap<u32, BTreeSet<String>> = self.get_slot_tags();
        for (id, slot, sdr) in entries {
            writer.write_str(id);
            writer.write_delta_u16(sdr.get_bits());
            if let Some(tags) = slot_tags.get(&slot) {
                writer.write_usize_varint(tags.len());
                for tag in tags {
                    writer.write_str(tag);
                }
            } else {
                writer.write_usize_varint(0);
            }
        }
        finalize_facade_envelope(ROUTER_SNAPSHOT_MAGIC, writer)
    }

    /// Restores a [`TextSparseRouter`] from canonical `SERT` snapshot bytes with detailed [`EngramError`] diagnostics.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw snapshot byte slice produced by [`TextSparseRouter::to_bytes`].
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Restored router or a validation/CRC/corruption error.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EngramError> {
        let payload: &[u8] = decode_facade_envelope(bytes, ROUTER_SNAPSHOT_MAGIC)?;
        let mut reader: CodecReader<'_> = CodecReader::from_slice(payload);
        let width: u16 = reader.read_u16_varint()?;
        let target_active: u16 = reader.read_u16_varint()?;
        let block_size: u16 = reader.read_u16_varint()?;
        let sdr_cfg: SdrConfig = SdrConfig::new(width, target_active, block_size);
        let mut enc_cfg: EncoderConfig = EncoderConfig::default();
        let _: &mut EncoderConfig = enc_cfg
            .set_seed(reader.read_u64_le()?)
            .set_use_bigrams(reader.read_bool()?)
            .set_use_char_ngrams(reader.read_bool()?)
            .set_char_ngram_len(reader.read_u8()?)
            .set_multiscale_scalar(reader.read_bool()?)
            .set_default_scalar_resolution_milli(reader.read_i64_zigzag()?);
        let mut router_cfg: TextSparseRouterConfig = TextSparseRouterConfig::default();
        let _: &mut TextSparseRouterConfig = router_cfg.set_sdr(sdr_cfg).set_encoder(enc_cfg);
        let mut router: Self = Self::with_config(router_cfg)?;
        let entry_count: usize = reader.read_usize_varint(FACADE_MAX_ENTRY_COUNT)?;
        let prealloc: usize = entry_count.min(4_096);
        router.get_mut_slots().reserve(prealloc);
        router.get_mut_id_to_slot().reserve(prealloc);
        for _ in 0..entry_count {
            let raw_id: String = reader.read_str(FACADE_MAX_STRING_LEN)?;
            let trimmed_len: usize = raw_id.trim().len();
            if trimmed_len == 0 {
                return Err(EngramError::CorruptData(
                    FACADE_ERR_EMPTY_ROUTER_ID.to_string(),
                ));
            }
            let owned_id: String = if trimmed_len == raw_id.len() {
                raw_id
            } else {
                raw_id.trim().to_string()
            };
            let slot: u32 = router.get_slots().len() as u32;
            match router.get_mut_id_to_slot().entry(owned_id.clone()) {
                Entry::Occupied(_) => {
                    return Err(EngramError::CorruptData(
                        FACADE_ERR_DUP_ROUTER_ID.to_string(),
                    ));
                }
                Entry::Vacant(vacant) => {
                    let bits: Vec<u16> =
                        reader.read_delta_u16(usize::from(width), u32::from(width))?;
                    let sdr: Sdr = Sdr::from_sorted_unchecked(width, bits);
                    let tag_count: usize = reader.read_usize_varint(FACADE_MAX_ENTRY_COUNT)?;
                    let mut tags: BTreeSet<String> = BTreeSet::new();
                    for _ in 0..tag_count {
                        let tag: String = reader.read_str(FACADE_MAX_STRING_LEN)?;
                        let trimmed_tag_len: usize = tag.trim().len();
                        if trimmed_tag_len > 0 {
                            let owned_tag: String = if trimmed_tag_len == tag.len() {
                                tag
                            } else {
                                tag.trim().to_string()
                            };
                            let _: bool = tags.insert(owned_tag);
                        }
                    }
                    let _: &mut u32 = vacant.insert(slot);
                    router.get_mut_index().insert(slot, &sdr);
                    router.get_mut_slots().push(Some((owned_id, sdr)));
                    if !tags.is_empty() {
                        router.attach_slot_tags(slot, tags);
                    }
                }
            }
        }
        reader.finish()?;
        Ok(router)
    }

    /// Inserts or updates a pre-encoded [`Sdr`] for a non-empty trimmed identifier.
    ///
    /// # Arguments
    ///
    /// - `&str` - Trimmed non-empty external document identifier.
    /// - `Sdr` - Pre-encoded sparse distributed representation.
    fn upsert_sdr(&mut self, trimmed_id: &str, sdr: Sdr) {
        if let Some(&existing_slot) = self.get_id_to_slot().get(trimmed_id) {
            let prev_opt: Option<(String, Sdr)> =
                self.get_mut_slots()[existing_slot as usize].take();
            let _: Option<()> = prev_opt.map(|(_, prev_sdr): (String, Sdr)| {
                self.get_mut_index().remove(existing_slot, &prev_sdr);
            });
            self.get_mut_index().insert(existing_slot, &sdr);
            self.get_mut_slots()[existing_slot as usize] = Some((trimmed_id.to_string(), sdr));
            return;
        }
        let owned_id: String = trimmed_id.to_string();
        let slot: u32 = if let Some(recycled) = self.get_mut_free_slots().pop() {
            self.get_mut_index().insert(recycled, &sdr);
            self.get_mut_slots()[recycled as usize] = Some((owned_id.clone(), sdr));
            recycled
        } else {
            let next_slot: u32 = self.get_slots().len() as u32;
            self.get_mut_index().insert(next_slot, &sdr);
            self.get_mut_slots().push(Some((owned_id.clone(), sdr)));
            next_slot
        };
        let _: Option<u32> = self.get_mut_id_to_slot().insert(owned_id, slot);
    }

    /// Detaches all indexed metadata tags for `slot` from both `slot_tags` and `tag_to_slots`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Slot index whose tags should be removed.
    fn detach_slot_tags(&mut self, slot: u32) {
        if let Some(old_tags) = self.get_mut_slot_tags().remove(&slot) {
            let inverted: &mut HashMap<String, BTreeSet<u32>> = self.get_mut_tag_to_slots();
            for tag in old_tags {
                let empty_after: bool =
                    inverted
                        .get_mut(&tag)
                        .is_some_and(|set: &mut BTreeSet<u32>| {
                            let _: bool = set.remove(&slot);
                            set.is_empty()
                        });
                if empty_after {
                    let _: Option<BTreeSet<u32>> = inverted.remove(&tag);
                }
            }
        }
    }

    /// Attaches a non-empty normalized tag set to `slot` in both `slot_tags` and `tag_to_slots`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Live slot index receiving `tags`.
    /// - `BTreeSet<String>` - Non-empty normalized tag set.
    fn attach_slot_tags(&mut self, slot: u32, tags: BTreeSet<String>) {
        let inverted: &mut HashMap<String, BTreeSet<u32>> = self.get_mut_tag_to_slots();
        for tag in &tags {
            let _: bool = inverted.entry(tag.clone()).or_default().insert(slot);
        }
        let _: Option<BTreeSet<String>> = self.get_mut_slot_tags().insert(slot, tags);
    }

    /// Returns `true` when every tag in `required_tags` exists on at least one live document.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Non-empty normalized required tags.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every required tag is present in the inverted tag index.
    fn has_all_indexed_tags(&self, required_tags: &[&str]) -> bool {
        let inverted: &HashMap<String, BTreeSet<u32>> = self.get_tag_to_slots();
        required_tags
            .iter()
            .all(|required: &&str| inverted.contains_key(*required))
    }

    /// Returns `true` when `slot` carries every tag listed in `required_tags`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Live slot index.
    /// - `&[&str]` - Non-empty normalized required tags.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when all required tags are present on `slot`.
    fn slot_has_all_tags(&self, slot: u32, required_tags: &[&str]) -> bool {
        self.get_slot_tags()
            .get(&slot)
            .is_some_and(|tags: &BTreeSet<String>| {
                required_tags
                    .iter()
                    .all(|required: &&str| tags.contains(*required))
            })
    }

    /// Evaluates a filtered query against all overlap candidates until `top_k` accepted hits are collected.
    ///
    /// # Arguments
    ///
    /// - `&str` - Natural-language or CJK/English query text.
    /// - `u16` - Inclusive minimum active-bit overlap required (`0` is clamped to `1`).
    /// - `usize` - Maximum number of matching hits to emit.
    /// - `F` - Slot and external identifier acceptance predicate.
    ///
    /// # Returns
    ///
    /// - `Vec<SparseSearchHit>` - Ranked filtered hits truncated to `top_k`.
    fn query_filtered_slots<F>(
        &self,
        query_text: &str,
        min_overlap: u16,
        top_k: usize,
        predicate: F,
    ) -> Vec<SparseSearchHit>
    where
        F: Fn(u32, &str) -> bool,
    {
        let skip: bool = (top_k == 0) | self.is_empty() | query_text.trim().is_empty();
        if skip {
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
        let slots: &[Option<(String, Sdr)>] = self.get_slots();
        let mut hits: Vec<SparseSearchHit> = Vec::with_capacity(top_k.min(overlaps.len()));
        for item in overlaps {
            let slot: u32 = item.get_id();
            let _: Option<()> = slots
                .get(slot as usize)
                .and_then(|entry: &Option<(String, Sdr)>| entry.as_ref())
                .map(|(id, _): &(String, Sdr)| {
                    if predicate(slot, id.as_str()) {
                        let raw_overlap: u32 = item.get_overlap();
                        let overlap_u16: u16 = raw_overlap.min(u32::from(u16::MAX)) as u16;
                        let score_bps: u16 = compute_overlap_score_bps(raw_overlap, query_bits);
                        hits.push(SparseSearchHit::new(id.clone(), overlap_u16, score_bps));
                    }
                });
            if hits.len() == top_k {
                break;
            }
        }
        hits
    }

    /// Maps sorted [`BitOverlap`] entries back to external string IDs and basis-point scores via O(1) slot lookup.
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
        let slots: &[Option<(String, Sdr)>] = self.get_slots();
        overlaps
            .iter()
            .take(top_k)
            .filter_map(|item: &BitOverlap| {
                slots
                    .get(item.get_id() as usize)
                    .and_then(|entry: &Option<(String, Sdr)>| entry.as_ref())
                    .map(|(id, _): &(String, Sdr)| {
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

/// Associative memory observation, forgetting, updating, strict grounding, batch recall, consolidation, snapshot, and exchange methods for [`GroundedMemory`].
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
            key_entries: BTreeMap::new(),
        }
    }

    /// Creates an empty [`GroundedMemory`] configured with a validated [`BrainConfig`].
    ///
    /// # Arguments
    ///
    /// - `BrainConfig` - Top-level engine configuration preset or custom settings.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Configured memory instance or [`EngramError::InvalidConfig`].
    pub fn with_config(config: BrainConfig) -> Result<Self, EngramError> {
        let brain: EngramBrain = EngramBrain::with_config(config)?;
        Ok(Self {
            brain,
            text_metadata: BTreeMap::new(),
            key_entries: BTreeMap::new(),
        })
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

    /// Resets the underlying [`EngramBrain`] and clears all cached text metadata and key mappings.
    pub fn clear(&mut self) {
        let _: &mut Self = self.set_brain(EngramBrain::new());
        self.get_mut_text_metadata().clear();
        self.get_mut_key_entries().clear();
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
        if !trimmed_key.is_empty() {
            let _: Option<String> = self
                .get_mut_key_entries()
                .insert(trimmed_key.to_string(), trimmed_content.to_string());
        }
        conflict
    }

    /// Replaces any prior entry stored under `key` and observes the updated `content` under `category`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Logical key identifying the entry to replace.
    /// - `&str` - Category tag associated with the updated memory entry.
    /// - `&str` - Replacement natural-language or structured content.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Conflict description if another distinct grounded fact still contradicts the updated entry.
    pub fn update_entry(&mut self, key: &str, category: &str, content: &str) -> Option<String> {
        let trimmed_content: &str = content.trim();
        if trimmed_content.is_empty() {
            return None;
        }
        let trimmed_key: &str = key.trim();
        if !trimmed_key.is_empty() {
            let _: bool = self.forget_entry(trimmed_key);
        }
        self.observe_entry(trimmed_key, category, trimmed_content)
    }

    /// Forgets a stored memory entry by logical key or exact content text, removing its episodes, extracted triple, and metadata.
    ///
    /// # Arguments
    ///
    /// - `&str` - Logical key previously supplied to [`GroundedMemory::observe_entry`], or exact stored entry text.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one episode, semantic fact, or metadata record was removed.
    pub fn forget_entry(&mut self, key_or_content: &str) -> bool {
        let trimmed: &str = key_or_content.trim();
        if trimmed.is_empty() {
            return false;
        }
        let target_content: String = self
            .get_mut_key_entries()
            .remove(trimmed)
            .unwrap_or_else(|| trimmed.to_string());
        let matching_episodes: Vec<u32> = {
            let lexicon: &Lexicon = self.get_brain().get_lexicon();
            self.get_brain()
                .get_hippocampus()
                .get_episodes()
                .values()
                .filter_map(|episode: &Episode| match episode.get_payload() {
                    EpisodePayload::Text(lex_id)
                        if lexicon.resolve(lex_id) == Some(target_content.as_str()) =>
                    {
                        Some(episode.get_id())
                    }
                    _ => None,
                })
                .collect()
        };
        let mut removed_any: bool = false;
        for ep_id in matching_episodes {
            removed_any |= self.get_mut_brain().forget_episode(ep_id);
        }
        if let Some((subject, relation, object)) = extract_structured_triple(&target_content) {
            removed_any |= self
                .get_mut_brain()
                .forget_fact(&subject, &relation, &object);
            let triple_text: String = format!("{subject} {relation} {object}");
            removed_any |= self.get_mut_text_metadata().remove(&triple_text).is_some();
        }
        removed_any |= self
            .get_mut_text_metadata()
            .remove(&target_content)
            .is_some();
        self.get_mut_key_entries()
            .retain(|_: &String, val: &mut String| val != &target_content);
        removed_any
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

    /// Removes an explicit `(subject, relation, object)` semantic triple from neocortical and hippocampal memory.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject symbol.
    /// - `&str` - Relation symbol.
    /// - `&str` - Object symbol.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the fact existed and was removed.
    pub fn forget_fact(&mut self, subject: &str, relation: &str, object: &str) -> bool {
        let s_norm: String = normalize_symbol_text(subject);
        let r_norm: String = normalize_symbol_text(relation);
        let o_norm: String = normalize_symbol_text(object);
        let any_empty: bool = s_norm.is_empty() | r_norm.is_empty() | o_norm.is_empty();
        if any_empty {
            return false;
        }
        let removed: bool = self.get_mut_brain().forget_fact(&s_norm, &r_norm, &o_norm);
        if removed {
            let formatted: String = format!("{s_norm} {r_norm} {o_norm}");
            let _: Option<(u64, String)> = self.get_mut_text_metadata().remove(&formatted);
        }
        removed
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
        let s_norm: Cow<'_, str> = normalize_symbol_cow(subject);
        let r_norm: Cow<'_, str> = normalize_symbol_cow(relation);
        let o_norm: Cow<'_, str> = normalize_symbol_cow(object);
        let any_empty: bool = s_norm.is_empty() | r_norm.is_empty() | o_norm.is_empty();
        if any_empty {
            return None;
        }
        let lexicon: &Lexicon = self.get_brain().get_lexicon();
        if lexicon
            .lookup_with_mode(&s_norm, EncodingMode::Symbol)
            .is_none()
            || lexicon
                .lookup_with_mode(&r_norm, EncodingMode::Symbol)
                .is_none()
        {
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
            if normalize_symbol_cow(existing_obj) != o_norm {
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
                .filter(|candidate: &String| normalize_symbol_cow(candidate) != o_norm)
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

    /// Runs a batch of strict closed-world grounded queries against the stored knowledge base.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of wildcard triple, claim, or natural-language queries.
    ///
    /// # Returns
    ///
    /// - `Vec<GroundedMemoryResult>` - Per-query grounded results in input order.
    #[must_use]
    pub fn ask_grounded_batch(&self, queries: &[&str]) -> Vec<GroundedMemoryResult> {
        let strict: GroundedQuery = GroundedQuery::strict();
        queries
            .iter()
            .map(|query: &&str| map_ground_verdict(strict.answer(self.get_brain(), query)))
            .collect()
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
        self.map_query_answers_to_hits(answers)
    }

    /// Recalls top-ranked matches for `query` restricted to entries tagged with `category`.
    ///
    /// # Arguments
    ///
    /// - `&str` - CJK or English recall cue.
    /// - `&str` - Required category tag (empty or blank falls back to unfiltered recall).
    /// - `usize` - Maximum number of matching hits to return.
    ///
    /// # Returns
    ///
    /// - `Vec<MemoryRecallHit>` - Ranked recall hits matching `category`.
    #[must_use]
    pub fn recall_text_with_category(
        &self,
        query: &str,
        category: &str,
        top_k: usize,
    ) -> Vec<MemoryRecallHit> {
        let trimmed_category: &str = category.trim();
        if trimmed_category.is_empty() {
            return self.recall_text(query, top_k);
        }
        let skip: bool = (top_k == 0) | query.trim().is_empty();
        if skip {
            return Vec::new();
        }
        let scan_limit: usize = self.len().max(top_k);
        let answers: Vec<QueryAnswer> = self.get_brain().recall_text(query, scan_limit);
        let mut hits: Vec<MemoryRecallHit> = self.map_query_answers_to_hits(answers);
        hits.retain(|hit: &MemoryRecallHit| hit.get_tag() == trimmed_category);
        hits.truncate(top_k);
        hits
    }

    /// Recalls top-ranked episodic and semantic matches for a batch of text queries.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of CJK or English recall cues.
    /// - `usize` - Maximum number of hits per query.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<MemoryRecallHit>>` - Per-query ranked recall hit lists in input order.
    #[must_use]
    pub fn recall_text_batch(&self, queries: &[&str], top_k: usize) -> Vec<Vec<MemoryRecallHit>> {
        if queries.is_empty() {
            return Vec::new();
        }
        if top_k == 0 {
            return vec![Vec::new(); queries.len()];
        }
        let batch_answers: Vec<Vec<QueryAnswer>> =
            self.get_brain().recall_text_batch(queries, top_k);
        batch_answers
            .into_iter()
            .zip(queries.iter())
            .map(|(answers, query): (Vec<QueryAnswer>, &&str)| {
                if query.trim().is_empty() {
                    Vec::new()
                } else {
                    self.map_query_answers_to_hits(answers)
                }
            })
            .collect()
    }

    /// Recalls top-ranked matches for a batch of queries restricted to entries tagged with `category`.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of CJK or English recall cues.
    /// - `&str` - Required category tag (empty or blank falls back to unfiltered batch recall).
    /// - `usize` - Maximum number of matching hits per query.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<MemoryRecallHit>>` - Per-query ranked recall hits matching `category`.
    #[must_use]
    pub fn recall_text_with_category_batch(
        &self,
        queries: &[&str],
        category: &str,
        top_k: usize,
    ) -> Vec<Vec<MemoryRecallHit>> {
        if queries.is_empty() {
            return Vec::new();
        }
        if top_k == 0 {
            return vec![Vec::new(); queries.len()];
        }
        let trimmed_category: &str = category.trim();
        if trimmed_category.is_empty() {
            return self.recall_text_batch(queries, top_k);
        }
        let scan_limit: usize = self.len().max(top_k);
        let mut rows: Vec<Vec<MemoryRecallHit>> = self.recall_text_batch(queries, scan_limit);
        for hits in &mut rows {
            hits.retain(|hit: &MemoryRecallHit| hit.get_tag() == trimmed_category);
            hits.truncate(top_k);
        }
        rows
    }

    /// Forgets all stored memory entries tagged with `category` and returns the number of entries removed.
    ///
    /// # Arguments
    ///
    /// - `&str` - Category tag identifying entries to remove.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of matching entries forgotten.
    pub fn forget_category(&mut self, category: &str) -> usize {
        let trimmed_category: &str = category.trim();
        if trimmed_category.is_empty() {
            return 0;
        }
        let matching_texts: Vec<String> = self
            .get_text_metadata()
            .iter()
            .filter(|&(_, (_, tag)): &(&String, &(u64, String))| tag == trimmed_category)
            .map(|(text, _): (&String, &(u64, String))| text.clone())
            .collect();
        let mut removed: usize = 0;
        for text in matching_texts {
            if self.forget_entry(&text) {
                removed = removed.saturating_add(1);
            }
        }
        removed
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

    /// Serializes the underlying [`EngramBrain`] together with custom category and key metadata into a checksum-verified `GMEN` envelope.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, EngramError>` - Canonical `GMEN` binary payload or an encoding error.
    pub fn to_bytes(&self) -> Result<Vec<u8>, EngramError> {
        self.get_brain().to_bytes().map(|raw_brain: Vec<u8>| {
            let mut writer: CodecWriter = CodecWriter::with_capacity(
                FACADE_HEADER_LEN.saturating_add(raw_brain.len().saturating_add(128)),
            );
            writer.write_bytes(&[0_u8; FACADE_HEADER_LEN]);
            writer.write_len_bytes(&raw_brain);
            let metadata: &BTreeMap<String, (u64, String)> = self.get_text_metadata();
            writer.write_usize_varint(metadata.len());
            for (text, (episode_id, tag)) in metadata {
                writer.write_str(text);
                writer.write_u64_varint(*episode_id);
                writer.write_str(tag);
            }
            let keys: &BTreeMap<String, String> = self.get_key_entries();
            writer.write_usize_varint(keys.len());
            for (key, content) in keys {
                writer.write_str(key);
                writer.write_str(content);
            }
            finalize_facade_envelope(MEMORY_SNAPSHOT_MAGIC, writer)
        })
    }

    /// Restores a [`GroundedMemory`] from a canonical checksum-verified `GMEN` envelope, preserving custom categories and logical keys.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw `GMEN` binary bytes produced by [`GroundedMemory::to_bytes`].
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Restored memory instance or a validation/CRC/corruption error.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EngramError> {
        let payload: &[u8] = decode_facade_envelope(bytes, MEMORY_SNAPSHOT_MAGIC)?;
        let mut reader: CodecReader<'_> = CodecReader::from_slice(payload);
        let raw_brain: &[u8] = reader.read_len_bytes(MAX_PAYLOAD_LEN)?;
        let brain: EngramBrain = EngramBrain::from_bytes(raw_brain)?;
        let meta_count: usize = reader.read_usize_varint(FACADE_MAX_ENTRY_COUNT)?;
        let mut text_metadata: BTreeMap<String, (u64, String)> = BTreeMap::new();
        for _ in 0..meta_count {
            let text: String = reader.read_str(FACADE_MAX_STRING_LEN)?;
            let episode_id: u64 = reader.read_u64_varint()?;
            let tag: String = reader.read_str(FACADE_MAX_STRING_LEN)?;
            let _: Option<(u64, String)> = text_metadata.insert(text, (episode_id, tag));
        }
        let key_count: usize = reader.read_usize_varint(FACADE_MAX_ENTRY_COUNT)?;
        let mut key_entries: BTreeMap<String, String> = BTreeMap::new();
        for _ in 0..key_count {
            let key: String = reader.read_str(FACADE_MAX_STRING_LEN)?;
            let content: String = reader.read_str(FACADE_MAX_STRING_LEN)?;
            let _: Option<String> = key_entries.insert(key, content);
        }
        reader.finish()?;
        let mut restored: Self = Self {
            brain,
            text_metadata,
            key_entries,
        };
        restored.rebuild_metadata_from_brain();
        Ok(restored)
    }

    /// Extracts all stored semantic facts and text/symbol episodes into redactable [`MemoryExchangeRecord`] items.
    ///
    /// # Returns
    ///
    /// - `Vec<MemoryExchangeRecord>` - Deterministic list of triples and text entries ready for redaction.
    #[must_use]
    pub fn export_records(&self) -> Vec<MemoryExchangeRecord> {
        let lexicon: &Lexicon = self.get_brain().get_lexicon();
        let mut records: Vec<MemoryExchangeRecord> = Vec::new();
        let mut triples: Vec<(String, String, String)> = Vec::new();
        for fact in self.get_brain().get_neocortex().get_facts().values() {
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

    /// Annotates low-level [`QueryAnswer`] items with episode identifiers and category tags.
    ///
    /// # Arguments
    ///
    /// - `Vec<QueryAnswer>` - Ranked recall results from [`EngramBrain`].
    ///
    /// # Returns
    ///
    /// - `Vec<MemoryRecallHit>` - Annotated high-level recall hits.
    fn map_query_answers_to_hits(&self, answers: Vec<QueryAnswer>) -> Vec<MemoryRecallHit> {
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

    /// Rebuilds missing `text_metadata` entries from live brain episodes and facts without discarding caller tags.
    fn rebuild_metadata_from_brain(&mut self) {
        let mut entries_to_ensure: Vec<(String, u64, &'static str)> = Vec::new();
        let mut fact_buf: String = String::new();
        {
            let existing: &BTreeMap<String, (u64, String)> = self.get_text_metadata();
            let lexicon: &Lexicon = self.get_brain().get_lexicon();
            for episode in self.get_brain().get_hippocampus().get_episodes().values() {
                let ep_id: u64 = u64::from(episode.get_id());
                match episode.get_payload() {
                    EpisodePayload::Text(lex_id) => {
                        let _: Option<()> = lexicon.resolve(lex_id).map(|text: &str| {
                            if !existing.contains_key(text) {
                                entries_to_ensure.push((
                                    text.to_string(),
                                    ep_id,
                                    FACADE_TAG_EPISODE,
                                ));
                            }
                        });
                    }
                    EpisodePayload::Symbol(lex_id) => {
                        let _: Option<()> = lexicon.resolve(lex_id).map(|symbol: &str| {
                            if !existing.contains_key(symbol) {
                                entries_to_ensure.push((
                                    symbol.to_string(),
                                    ep_id,
                                    FACADE_TAG_SYMBOL,
                                ));
                            }
                        });
                    }
                    EpisodePayload::Labelled { label, class_id } => {
                        let resolved_id: u32 = label.unwrap_or(class_id);
                        let _: Option<()> = lexicon.resolve(resolved_id).map(|text: &str| {
                            if !existing.contains_key(text) {
                                entries_to_ensure.push((
                                    text.to_string(),
                                    ep_id,
                                    FACADE_TAG_LABELLED,
                                ));
                            }
                        });
                    }
                    _ => {}
                }
            }
            for fact in self.get_brain().get_neocortex().get_facts().values() {
                let _: Option<()> = lexicon
                    .resolve(fact.get_subject())
                    .zip(lexicon.resolve(fact.get_relation()))
                    .zip(lexicon.resolve(fact.get_object()))
                    .map(|((subject, relation), object): ((&str, &str), &str)| {
                        fact_buf.clear();
                        fact_buf.push_str(subject);
                        fact_buf.push(' ');
                        fact_buf.push_str(relation);
                        fact_buf.push(' ');
                        fact_buf.push_str(object);
                        if !existing.contains_key(fact_buf.as_str()) {
                            entries_to_ensure.push((fact_buf.clone(), 0, FACADE_TAG_FACT));
                        }
                    });
            }
        }
        if !entries_to_ensure.is_empty() {
            let metadata: &mut BTreeMap<String, (u64, String)> = self.get_mut_text_metadata();
            for (text, ep_id, tag) in entries_to_ensure {
                let _: &mut (u64, String) = metadata
                    .entry(text)
                    .or_insert_with(|| (ep_id, tag.to_string()));
            }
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

/// Generic synonym/bilingual registration, token-indexed query expansion, batch matching, and persistence for [`AliasRouter`].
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
            token_aliases: HashMap::new(),
            phrase_aliases: Vec::new(),
        }
    }

    /// Creates an empty [`AliasRouter`] configured with a validated [`TextSparseRouterConfig`].
    ///
    /// # Arguments
    ///
    /// - `TextSparseRouterConfig` - Startup geometry, encoder, and dispatch policy configuration.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Configured alias router or [`EngramError::InvalidConfig`].
    pub fn with_config(config: TextSparseRouterConfig) -> Result<Self, EngramError> {
        let router: TextSparseRouter = TextSparseRouter::with_config(config)?;
        Ok(Self {
            router,
            aliases: Vec::new(),
            token_aliases: HashMap::new(),
            phrase_aliases: Vec::new(),
        })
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

    /// Appends a `(trigger, expansion)` alias rule to this router and updates its token index.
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
        let lower_trigger: String = trimmed_trigger.to_lowercase();
        let idx: usize = self.get_aliases().len();
        if is_single_ascii_alias_trigger(&lower_trigger) {
            self.get_mut_token_aliases()
                .entry(lower_trigger.clone())
                .or_default()
                .push(idx);
        } else {
            self.get_mut_phrase_aliases().push(idx);
        }
        self.get_mut_aliases()
            .push((lower_trigger, trimmed_expansion.to_string()));
    }

    /// Removes all alias rules matching `trigger` (case-insensitively) and rebuilds the token index.
    ///
    /// # Arguments
    ///
    /// - `&str` - Trigger term or phrase to remove.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one alias rule was removed.
    pub fn remove_alias(&mut self, trigger: &str) -> bool {
        let normalized: String = trigger.trim().to_lowercase();
        if normalized.is_empty() {
            return false;
        }
        let before: usize = self.get_aliases().len();
        self.get_mut_aliases()
            .retain(|(existing, _): &(String, String)| existing != &normalized);
        let removed: bool = self.get_aliases().len() != before;
        if removed {
            self.rebuild_alias_index();
        }
        removed
    }

    /// Returns the number of configured alias rules.
    ///
    /// # Returns
    ///
    /// - `usize` - Total active alias rule count.
    #[must_use]
    pub fn alias_count(&self) -> usize {
        self.get_aliases().len()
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

    /// Removes a previously registered item by identifier.
    ///
    /// # Arguments
    ///
    /// - `&str` - External item identifier to remove.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `id` existed and was removed.
    pub fn remove(&mut self, id: &str) -> bool {
        self.get_mut_router().remove(id)
    }

    /// Appends the alias-expanded form of `query` into `out` while reusing `matched` scratch storage.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw user query or item descriptor.
    /// - `&mut Vec<usize>` - Reusable matched alias index buffer.
    /// - `&mut String` - Destination flat string buffer.
    fn expand_query_into(&self, query: &str, matched: &mut Vec<usize>, out: &mut String) {
        let trimmed: &str = query.trim();
        if trimmed.is_empty() {
            return;
        }
        let aliases: &[(String, String)] = self.get_aliases();
        if aliases.is_empty() {
            out.push_str(trimmed);
            return;
        }
        let mut stack_lower: [u8; 256] = [0u8; 256];
        let needs_lower: bool = trimmed
            .bytes()
            .any(|b: u8| b.is_ascii_uppercase() || !b.is_ascii());
        let owned_lower: String;
        let lower: &str = if !needs_lower {
            trimmed
        } else if trimmed.is_ascii() && trimmed.len() <= stack_lower.len() {
            let bytes: &[u8] = trimmed.as_bytes();
            let mut idx: usize = 0;
            while idx < bytes.len() {
                stack_lower[idx] = bytes[idx].to_ascii_lowercase();
                idx += 1;
            }
            // SAFETY: Every byte in `stack_lower[..bytes.len()]` is valid ASCII.
            unsafe { from_utf8_unchecked(&stack_lower[..bytes.len()]) }
        } else {
            owned_lower = trimmed.to_lowercase();
            owned_lower.as_str()
        };
        let mut first_match: Option<usize> = None;
        matched.clear();
        if !self.get_token_aliases().is_empty() {
            let token_aliases: &HashMap<String, Vec<usize>> = self.get_token_aliases();
            for token in lower.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
                if let Some(indices) = token_aliases.get(token) {
                    for &idx in indices {
                        if let Some(prev) = first_match {
                            if matched.is_empty() {
                                if prev == idx {
                                    continue;
                                }
                                matched.push(prev);
                            }
                            matched.push(idx);
                        } else {
                            first_match = Some(idx);
                        }
                    }
                }
            }
        }
        for &idx in self.get_phrase_aliases() {
            if lower.contains(aliases[idx].0.as_str()) {
                if let Some(prev) = first_match {
                    if matched.is_empty() {
                        matched.push(prev);
                    }
                    matched.push(idx);
                } else {
                    first_match = Some(idx);
                }
            }
        }
        out.push_str(trimmed);
        let Some(single_idx) = first_match else {
            return;
        };
        if matched.is_empty() {
            out.push(' ');
            out.push_str(aliases[single_idx].1.as_str());
            return;
        }
        matched.sort_unstable();
        matched.dedup();
        let mut seen: Vec<&str> = Vec::with_capacity(matched.len());
        for &idx in matched.iter() {
            let expansion: &str = aliases[idx].1.as_str();
            if !seen.contains(&expansion) {
                seen.push(expansion);
                out.push(' ');
                out.push_str(expansion);
            }
        }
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
        let mut out: String = String::with_capacity(query.len().saturating_add(32));
        let mut matched: Vec<usize> = Vec::new();
        self.expand_query_into(query, &mut matched, &mut out);
        out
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

    /// Matches a batch of queries after applying alias expansion and batch dispatch.
    ///
    /// # Arguments
    ///
    /// - `&[&str]` - Ordered slice of user query strings.
    /// - `usize` - Maximum number of top-ranked matches per query.
    ///
    /// # Returns
    ///
    /// - `(Vec<Vec<SparseSearchHit>>, ComputeBackend)` - Per-query ranked hit lists and executed backend.
    #[must_use]
    pub fn match_batch(
        &self,
        queries: &[&str],
        top_k: usize,
    ) -> (Vec<Vec<SparseSearchHit>>, ComputeBackend) {
        let mut flat: String = String::with_capacity(queries.len().saturating_mul(64));
        let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(queries.len());
        let mut matched: Vec<usize> = Vec::new();
        for &query in queries {
            let start: usize = flat.len();
            self.expand_query_into(query, &mut matched, &mut flat);
            ranges.push((start, flat.len()));
        }
        let refs: Vec<&str> = ranges
            .iter()
            .map(|&(start, end): &(usize, usize)| &flat[start..end])
            .collect();
        self.get_router()
            .query_batch(&refs, FACADE_MIN_OVERLAP_FLOOR, top_k)
    }

    /// Serializes this alias router and its configured alias rules into canonical CRC32-verified `SEAL` bytes.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - Canonical deterministic binary snapshot starting with `SEAL`.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let router_bytes: Vec<u8> = self.get_router().to_bytes();
        let mut writer: CodecWriter = CodecWriter::with_capacity(
            FACADE_HEADER_LEN.saturating_add(router_bytes.len().saturating_add(64)),
        );
        writer.write_bytes(&[0_u8; FACADE_HEADER_LEN]);
        writer.write_len_bytes(&router_bytes);
        let aliases: &[(String, String)] = self.get_aliases();
        writer.write_usize_varint(aliases.len());
        for (trigger, expansion) in aliases {
            writer.write_str(trigger);
            writer.write_str(expansion);
        }
        finalize_facade_envelope(ALIAS_SNAPSHOT_MAGIC, writer)
    }

    /// Restores an [`AliasRouter`] from canonical `SEAL` snapshot bytes with detailed [`EngramError`] diagnostics.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw snapshot byte slice produced by [`AliasRouter::to_bytes`].
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Restored alias router or a validation/CRC/corruption error.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, EngramError> {
        let payload: &[u8] = decode_facade_envelope(bytes, ALIAS_SNAPSHOT_MAGIC)?;
        let mut reader: CodecReader<'_> = CodecReader::from_slice(payload);
        let router_bytes: &[u8] = reader.read_len_bytes(MAX_PAYLOAD_LEN)?;
        let router: TextSparseRouter = TextSparseRouter::from_bytes(router_bytes)?;
        let alias_count: usize = reader.read_usize_varint(FACADE_MAX_ENTRY_COUNT)?;
        let mut aliases: Vec<(String, String)> = Vec::with_capacity(alias_count.min(1024));
        for _ in 0..alias_count {
            let trigger: String = reader.read_str(FACADE_MAX_STRING_LEN)?;
            let expansion: String = reader.read_str(FACADE_MAX_STRING_LEN)?;
            let invalid: bool = trigger.trim().is_empty() | expansion.trim().is_empty();
            if invalid {
                return Err(EngramError::CorruptData(FACADE_ERR_EMPTY_ALIAS.to_string()));
            }
            aliases.push((trigger.trim().to_lowercase(), expansion.trim().to_string()));
        }
        reader.finish()?;
        let mut restored: Self = Self {
            router,
            aliases,
            token_aliases: HashMap::new(),
            phrase_aliases: Vec::new(),
        };
        restored.rebuild_alias_index();
        Ok(restored)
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

    /// Rebuilds `token_aliases` and `phrase_aliases` from the canonical `aliases` rule list.
    fn rebuild_alias_index(&mut self) {
        let mut token_aliases: HashMap<String, Vec<usize>> = HashMap::new();
        let mut phrase_aliases: Vec<usize> = Vec::new();
        for (idx, (trigger, _)) in self.get_aliases().iter().enumerate() {
            if is_single_ascii_alias_trigger(trigger) {
                token_aliases.entry(trigger.clone()).or_default().push(idx);
            } else {
                phrase_aliases.push(idx);
            }
        }
        *self.get_mut_token_aliases() = token_aliases;
        *self.get_mut_phrase_aliases() = phrase_aliases;
    }
}
