use super::*;

/// Compact lazy-grown inverted posting-list operations for [`SlotIndex`].
impl SlotIndex {
    /// Returns `true` when no key currently holds a non-empty posting list.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the index is empty.
    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.get_lists().len() == self.get_free().len()
    }

    /// Returns the sorted posting slice associated with `key`, or an empty slice when absent.
    ///
    /// # Arguments
    ///
    /// - `u16` - Lookup key (presynaptic cell, apical bit, or postsynaptic cell).
    ///
    /// # Returns
    ///
    /// - `&[u32]` - Borrowed sorted posting slice.
    #[inline(always)]
    pub(crate) fn get(&self, key: u16) -> &[u32] {
        let idx: usize = usize::from(key);
        let Some(&bucket) = self.get_lookup().get(idx) else {
            return &[];
        };
        if bucket == EMPTY_BUCKET {
            &[]
        } else {
            self.get_lists()[bucket as usize].as_slice()
        }
    }

    /// Inserts a packed `(slot << 1) | connected` entry for a `(key, slot)` not yet present.
    ///
    /// # Arguments
    ///
    /// - `u16` - Presynaptic cell or apical bit key.
    /// - `u32` - Dense segment slot index not yet stored under `key`.
    /// - `bool` - Whether the synapse currently meets `connected_threshold`.
    pub(crate) fn insert_packed(&mut self, key: u16, slot: u32, connected: bool) {
        let packed: u32 = (slot << SLOT_INDEX_SHIFT) | u32::from(connected);
        let bucket: usize = self.ensure_bucket(key);
        let list: &mut Vec<u32> = &mut self.get_mut_lists()[bucket];
        match list.last().copied() {
            Some(last) if (last >> SLOT_INDEX_SHIFT) > slot => {
                let pos: usize =
                    list.partition_point(|&entry: &u32| (entry >> SLOT_INDEX_SHIFT) < slot);
                list.insert(pos, packed);
            }
            _ => list.push(packed),
        }
    }

    /// Updates the packed connected flag for an existing `(key, slot)` posting entry.
    ///
    /// # Arguments
    ///
    /// - `u16` - Presynaptic cell or apical bit key.
    /// - `u32` - Dense segment slot index present under `key`.
    /// - `bool` - Updated connected-synapse state.
    pub(crate) fn set_packed_connected(&mut self, key: u16, slot: u32, connected: bool) {
        let bucket: usize = self.get_lookup()[usize::from(key)] as usize;
        let list: &mut Vec<u32> = &mut self.get_mut_lists()[bucket];
        let pos: usize = list.partition_point(|&entry: &u32| (entry >> SLOT_INDEX_SHIFT) < slot);
        list[pos] = (slot << SLOT_INDEX_SHIFT) | u32::from(connected);
    }

    /// Removes the existing packed entry matching `slot` under `key`, recycling empty buckets.
    ///
    /// # Arguments
    ///
    /// - `u16` - Presynaptic cell or apical bit key.
    /// - `u32` - Dense segment slot index present under `key`.
    pub(crate) fn remove_packed(&mut self, key: u16, slot: u32) {
        let bucket: u32 = self.get_lookup()[usize::from(key)];
        let is_empty: bool = {
            let list: &mut Vec<u32> = &mut self.get_mut_lists()[bucket as usize];
            let pos: usize =
                list.partition_point(|&entry: &u32| (entry >> SLOT_INDEX_SHIFT) < slot);
            let _: u32 = list.remove(pos);
            list.is_empty()
        };
        if is_empty {
            self.release_bucket(key, bucket);
        }
    }

    /// Inserts a plain dense slot index not yet present into the sorted list under `key`.
    ///
    /// # Arguments
    ///
    /// - `u16` - Postsynaptic cell identifier.
    /// - `u32` - Dense segment slot index not yet stored under `key`.
    pub(crate) fn insert_slot(&mut self, key: u16, slot: u32) {
        let bucket: usize = self.ensure_bucket(key);
        let list: &mut Vec<u32> = &mut self.get_mut_lists()[bucket];
        match list.last().copied() {
            Some(last) if last > slot => {
                let pos: usize = list.partition_point(|&entry: &u32| entry < slot);
                list.insert(pos, slot);
            }
            _ => list.push(slot),
        }
    }

    /// Removes an existing plain dense slot index under `key`, recycling empty buckets.
    ///
    /// # Arguments
    ///
    /// - `u16` - Postsynaptic cell identifier.
    /// - `u32` - Dense segment slot index present under `key`.
    pub(crate) fn remove_slot(&mut self, key: u16, slot: u32) {
        let bucket: u32 = self.get_lookup()[usize::from(key)];
        let is_empty: bool = {
            let list: &mut Vec<u32> = &mut self.get_mut_lists()[bucket as usize];
            let pos: usize = list.partition_point(|&entry: &u32| entry < slot);
            let _: u32 = list.remove(pos);
            list.is_empty()
        };
        if is_empty {
            self.release_bucket(key, bucket);
        }
    }

    /// Estimates the heap footprint occupied by lookup entries, bucket headers, and postings.
    ///
    /// # Returns
    ///
    /// - `usize` - Estimated heap bytes owned by this index.
    #[must_use]
    pub(crate) fn estimated_ram_bytes(&self) -> usize {
        let mut total: usize = self
            .get_lookup()
            .capacity()
            .saturating_mul(size_of::<u32>());
        total = total.saturating_add(
            self.get_lists()
                .capacity()
                .saturating_mul(size_of::<Vec<u32>>()),
        );
        total = total.saturating_add(self.get_free().capacity().saturating_mul(size_of::<u32>()));
        for list in self.get_lists() {
            total = total.saturating_add(list.capacity().saturating_mul(size_of::<u32>()));
        }
        total
    }

    /// Returns the bucket index for `key`, lazily growing `lookup` and reusing freed buckets.
    ///
    /// # Arguments
    ///
    /// - `u16` - Lookup key.
    ///
    /// # Returns
    ///
    /// - `usize` - Index into `lists` assigned to `key`.
    fn ensure_bucket(&mut self, key: u16) -> usize {
        let idx: usize = usize::from(key);
        if self.get_lookup().len() <= idx {
            self.get_mut_lookup().resize(idx + 1, EMPTY_BUCKET);
        }
        let existing: u32 = self.get_lookup()[idx];
        if existing != EMPTY_BUCKET {
            return existing as usize;
        }
        let bucket: u32 = if let Some(reused) = self.get_mut_free().pop() {
            reused
        } else {
            let next: u32 = self.get_lists().len() as u32;
            self.get_mut_lists().push(Vec::new());
            next
        };
        self.get_mut_lookup()[idx] = bucket;
        bucket as usize
    }

    /// Detaches an empty bucket from `key` and returns it to `free` for reuse.
    ///
    /// # Arguments
    ///
    /// - `u16` - Lookup key whose bucket became empty.
    /// - `u32` - Bucket index to recycle.
    #[inline(always)]
    fn release_bucket(&mut self, key: u16, bucket: u32) {
        self.get_mut_lookup()[usize::from(key)] = EMPTY_BUCKET;
        self.get_mut_free().push(bucket);
    }
}

/// Semantic equality ignoring dense slot numbering, index layout, and transient scratch capacity.
impl PartialEq for Cortex {
    /// Compares two cortices by canonical configuration, segments, sequence history, and traces.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other cortex instance to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both cortices hold identical canonical cortical state.
    fn eq(&self, other: &Self) -> bool {
        if self.get_sdr_config() != other.get_sdr_config()
            || self.get_config() != other.get_config()
            || self.get_neuromod_config() != other.get_neuromod_config()
            || self.get_next_segment_id() != other.get_next_segment_id()
            || self.get_step_count() != other.get_step_count()
            || self.get_rng() != other.get_rng()
            || self.get_prev_active_cells() != other.get_prev_active_cells()
            || self.get_prev_winner_cells() != other.get_prev_winner_cells()
            || self.get_prev_predictive_cells() != other.get_prev_predictive_cells()
            || self.get_traces() != other.get_traces()
            || self.get_last_predicted_columns() != other.get_last_predicted_columns()
            || self.get_seg_id_to_slot().len() != other.get_seg_id_to_slot().len()
        {
            return false;
        }
        let self_segs: &[DendriticSegment] = self.get_segments().as_slice();
        let other_segs: &[DendriticSegment] = other.get_segments().as_slice();
        for (&id, &slot) in self.get_seg_id_to_slot() {
            let Some(&other_slot) = other.get_seg_id_to_slot().get(&id) else {
                return false;
            };
            if self_segs[slot as usize] != other_segs[other_slot as usize] {
                return false;
            }
        }
        let mut self_act: Vec<u32> = self
            .get_prev_active_segments()
            .iter()
            .map(|&(_, id): &(u32, u32)| id)
            .collect();
        let mut other_act: Vec<u32> = other
            .get_prev_active_segments()
            .iter()
            .map(|&(_, id): &(u32, u32)| id)
            .collect();
        self_act.sort_unstable();
        other_act.sort_unstable();
        if self_act != other_act {
            return false;
        }
        let mut self_match: Vec<(u32, u16)> = self
            .get_prev_matching_segments()
            .iter()
            .map(|&(_, id, ov): &(u32, u32, u16)| (id, ov))
            .collect();
        let mut other_match: Vec<(u32, u16)> = other
            .get_prev_matching_segments()
            .iter()
            .map(|&(_, id, ov): &(u32, u32, u16)| (id, ov))
            .collect();
        self_match.sort_unstable();
        other_match.sort_unstable();
        self_match == other_match
    }
}

/// Construction, predictive step dynamics, three-factor plasticity, and snapshot logic for [`Cortex`].
impl Cortex {
    /// Creates an empty cortex validated against the supplied SDR, cortical, and neuromodulator configs.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Shared SDR width and block geometry configuration.
    /// - `CortexConfig` - Minicolumn, dendritic threshold, and plasticity parameters.
    /// - `NeuromodConfig` - Eligibility trace buffer and decay parameters.
    /// - `u64` - Deterministic 64-bit seed for homeostatic tie-breaking.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Initialized cortex or `Err(EngramError::InvalidConfig(_))`.
    pub fn with_config(
        sdr_config: SdrConfig,
        config: CortexConfig,
        neuromod_config: NeuromodConfig,
        seed: u64,
    ) -> EngramResult<Self> {
        let _: u16 = Self::validate_configs(sdr_config, config, neuromod_config)?;
        Ok(Self::new_unchecked(
            sdr_config,
            config,
            neuromod_config,
            seed,
        ))
    }

    /// Creates an empty cortex from already-validated configurations without re-checking invariants.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Validated shared SDR width and block geometry configuration.
    /// - `CortexConfig` - Validated minicolumn, dendritic threshold, and plasticity parameters.
    /// - `NeuromodConfig` - Validated eligibility trace buffer and decay parameters.
    /// - `u64` - Deterministic 64-bit seed for homeostatic tie-breaking.
    #[inline]
    pub(crate) fn new_unchecked(
        sdr_config: SdrConfig,
        config: CortexConfig,
        neuromod_config: NeuromodConfig,
        seed: u64,
    ) -> Self {
        let width: u16 = sdr_config.get_width();
        let total_cells: u16 = (u32::from(width) * u32::from(config.get_cells_per_column())) as u16;
        Self {
            sdr_config,
            config,
            neuromod_config,
            total_cells,
            segments: Vec::new(),
            free_slots: Vec::new(),
            seg_id_to_slot: BTreeMap::new(),
            distal_index: SlotIndex::default(),
            apical_index: SlotIndex::default(),
            cell_segments: SlotIndex::default(),
            next_segment_id: 1,
            step_count: 0,
            rng: SeededRng::from_seed(seed),
            prev_active_cells: Vec::new(),
            prev_winner_cells: Vec::new(),
            prev_predictive_cells: Vec::new(),
            prev_active_segments: Vec::new(),
            prev_matching_segments: Vec::new(),
            traces: Vec::new(),
            last_predicted_columns: Vec::new(),
            last_predictive_sdr: Sdr::empty(width),
            scratch_conn_counts: Vec::new(),
            scratch_conn_touched: Vec::new(),
            scratch_pot_counts: Vec::new(),
            scratch_pot_touched: Vec::new(),
        }
    }

    /// Restores a cortex from a validated canonical snapshot and rebuilds transient indices.
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - Shared SDR width and block geometry configuration.
    /// - `CortexConfig` - Minicolumn, dendritic threshold, and plasticity parameters.
    /// - `NeuromodConfig` - Eligibility trace buffer and decay parameters.
    /// - `CortexState` - Canonical serialized cortical state snapshot.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Restored cortex or an error describing any violated invariant.
    pub fn from_state(
        sdr_config: SdrConfig,
        config: CortexConfig,
        neuromod_config: NeuromodConfig,
        state: CortexState,
    ) -> EngramResult<Self> {
        let total_cells: u16 = Self::validate_configs(sdr_config, config, neuromod_config)?;
        let width: u16 = sdr_config.get_width();
        let max_segments: usize = config.get_max_segments() as usize;
        let max_per_cell: usize = usize::from(config.get_max_segments_per_cell());
        let max_synapses: usize = usize::from(config.get_max_synapses_per_segment());
        let connected_thr: u8 = config.get_connected_threshold();
        let total_incoming: usize =
            state.get_distal_segments().len() + state.get_apical_segments().len();
        if total_incoming > max_segments {
            return Err(EngramError::CorruptData(
                ERR_CORTEX_TOO_MANY_SEG.to_string(),
            ));
        }
        Self::validate_sorted_cells(state.get_prev_active_cells(), total_cells)?;
        Self::validate_sorted_cells(state.get_prev_winner_cells(), total_cells)?;
        Self::validate_sorted_cells(state.get_prev_predictive_cells(), total_cells)?;
        let mut segments: Vec<DendriticSegment> = Vec::with_capacity(total_incoming);
        let mut seg_id_to_slot: BTreeMap<u32, u32> = BTreeMap::new();
        let mut distal_index: SlotIndex = SlotIndex::default();
        let mut apical_index: SlotIndex = SlotIndex::default();
        let mut cell_segments: SlotIndex = SlotIndex::default();
        let mut cell_kind_counts: BTreeMap<(u16, SegmentKind), usize> = BTreeMap::new();
        let mut max_id: Option<u32> = None;
        for seg in state.get_distal_segments() {
            Self::validate_segment(
                seg,
                SegmentKind::Distal,
                total_cells,
                total_cells,
                max_synapses,
            )?;
            let id: u32 = seg.get_id();
            if seg_id_to_slot.contains_key(&id) {
                return Err(EngramError::CorruptData(ERR_DUP_SEG_ID.to_string()));
            }
            let kind_count: &mut usize = cell_kind_counts
                .entry((seg.get_cell(), SegmentKind::Distal))
                .or_insert(0);
            *kind_count += 1;
            if *kind_count > max_per_cell {
                return Err(EngramError::CorruptData(
                    ERR_CORTEX_CELL_SEG_CAP.to_string(),
                ));
            }
            max_id = Some(max_id.map_or(id, |cur: u32| cur.max(id)));
            let slot: u32 = segments.len() as u32;
            for syn in seg.get_synapses() {
                distal_index.insert_packed(
                    syn.get_presynaptic(),
                    slot,
                    syn.get_permanence() >= connected_thr,
                );
            }
            cell_segments.insert_slot(seg.get_cell(), slot);
            let _: Option<u32> = seg_id_to_slot.insert(id, slot);
            segments.push(seg.clone());
        }
        for seg in state.get_apical_segments() {
            Self::validate_segment(seg, SegmentKind::Apical, total_cells, width, max_synapses)?;
            let id: u32 = seg.get_id();
            if seg_id_to_slot.contains_key(&id) {
                return Err(EngramError::CorruptData(ERR_DUP_SEG_ID.to_string()));
            }
            let kind_count: &mut usize = cell_kind_counts
                .entry((seg.get_cell(), SegmentKind::Apical))
                .or_insert(0);
            *kind_count += 1;
            if *kind_count > max_per_cell {
                return Err(EngramError::CorruptData(
                    ERR_CORTEX_CELL_SEG_CAP.to_string(),
                ));
            }
            max_id = Some(max_id.map_or(id, |cur: u32| cur.max(id)));
            let slot: u32 = segments.len() as u32;
            for syn in seg.get_synapses() {
                apical_index.insert_packed(
                    syn.get_presynaptic(),
                    slot,
                    syn.get_permanence() >= connected_thr,
                );
            }
            cell_segments.insert_slot(seg.get_cell(), slot);
            let _: Option<u32> = seg_id_to_slot.insert(id, slot);
            segments.push(seg.clone());
        }
        if let Some(highest) = max_id
            && state.get_next_segment_id() <= highest
        {
            return Err(EngramError::CorruptData(ERR_NEXT_SEG_ID.to_string()));
        }
        let slot_count: usize = segments.len();
        let prev_active: Vec<u16> = state.get_prev_active_cells().clone();
        let prev_winner: Vec<u16> = state.get_prev_winner_cells().clone();
        let prev_predictive: Vec<u16> = state.get_prev_predictive_cells().clone();
        let needs_refresh: bool = !prev_active.is_empty() || !prev_winner.is_empty();
        let mut cortex: Self = Self {
            sdr_config,
            config,
            neuromod_config,
            total_cells,
            segments,
            free_slots: Vec::new(),
            seg_id_to_slot,
            distal_index,
            apical_index,
            cell_segments,
            next_segment_id: state.get_next_segment_id(),
            step_count: state.get_step_count(),
            rng: SeededRng::from_seed(state.get_rng_state()),
            prev_active_cells: prev_active,
            prev_winner_cells: prev_winner,
            prev_predictive_cells: Vec::new(),
            prev_active_segments: Vec::new(),
            prev_matching_segments: Vec::new(),
            traces: Vec::new(),
            last_predicted_columns: Vec::new(),
            last_predictive_sdr: Sdr::empty(width),
            scratch_conn_counts: vec![0; slot_count],
            scratch_conn_touched: Vec::new(),
            scratch_pot_counts: vec![0; slot_count],
            scratch_pot_touched: Vec::new(),
        };
        if needs_refresh {
            cortex.refresh_predictive_state(None);
        }
        cortex.set_prev_predictive_cells(prev_predictive);
        Ok(cortex)
    }

    /// Exports a canonical deterministic snapshot of this cortex for serialization.
    ///
    /// # Returns
    ///
    /// - `CortexState` - Snapshot with distal and apical segments sorted by `(cell, id)`.
    #[must_use]
    pub fn to_state(&self) -> CortexState {
        let mut distal: Vec<DendriticSegment> = Vec::new();
        let mut apical: Vec<DendriticSegment> = Vec::new();
        for seg in self.get_segments() {
            if seg.get_synapses().is_empty() {
                continue;
            }
            match seg.get_kind() {
                SegmentKind::Distal => distal.push(seg.clone()),
                SegmentKind::Apical => apical.push(seg.clone()),
            }
        }
        distal.sort_unstable_by_key(|seg: &DendriticSegment| (seg.get_cell(), seg.get_id()));
        apical.sort_unstable_by_key(|seg: &DendriticSegment| (seg.get_cell(), seg.get_id()));
        let mut state: CortexState = CortexState::default();
        state
            .set_next_segment_id(self.get_next_segment_id())
            .set_step_count(self.get_step_count())
            .set_rng_state(self.get_rng().get_state())
            .set_distal_segments(distal)
            .set_apical_segments(apical)
            .set_prev_active_cells(self.get_prev_active_cells().clone())
            .set_prev_winner_cells(self.get_prev_winner_cells().clone())
            .set_prev_predictive_cells(self.get_prev_predictive_cells().clone());
        state
    }

    /// Advances the cortex by one time step given active input columns and optional apical context.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Active input minicolumns whose width must match `sdr_config.width`.
    /// - `Option<&Sdr>` - Optional top-down apical feedback SDR of matching width.
    /// - `NeuromodulatorState` - Current neuromodulatory tone gating plasticity.
    /// - `bool` - When `true`, updates synapses, segments, and eligibility traces.
    ///
    /// # Returns
    ///
    /// - `EngramResult<CortexStepOutput>` - Active cells, surprise, and next-step predictions.
    pub fn step(
        &mut self,
        active_columns: &Sdr,
        apical: Option<&Sdr>,
        modulator: NeuromodulatorState,
        learn: bool,
    ) -> EngramResult<CortexStepOutput> {
        let width: u16 = self.get_sdr_config().get_width();
        if active_columns.get_width() != width {
            return Err(EngramError::DimensionMismatch {
                expected: width,
                actual: active_columns.get_width(),
            });
        }
        if let Some(apical_sdr) = apical
            && apical_sdr.get_width() != width
        {
            return Err(EngramError::DimensionMismatch {
                expected: width,
                actual: apical_sdr.get_width(),
            });
        }
        let cells_per_col: u16 = self.get_config().get_cells_per_column();
        let eff_inc: u8 = Self::effective_increment(
            self.get_config().get_permanence_increment(),
            modulator.get_ach_bps(),
        );
        let perm_dec: u8 = self.get_config().get_permanence_decrement();
        let pred_dec: u8 = self.get_config().get_predicted_decrement();
        let prev_active: Vec<u16> = take(self.get_mut_prev_active_cells());
        let prev_winners: Vec<u16> = take(self.get_mut_prev_winner_cells());
        let prev_predictive: Vec<u16> = take(self.get_mut_prev_predictive_cells());
        let prev_active_segs: Vec<(u32, u32)> = take(self.get_mut_prev_active_segments());
        let prev_matching: Vec<(u32, u32, u16)> = take(self.get_mut_prev_matching_segments());
        let col_count: usize = active_columns.len();
        let mut active_cells: Vec<u16> = Vec::with_capacity(col_count);
        let mut winner_cells: Vec<u16> = Vec::with_capacity(col_count);
        let mut new_traces: Vec<EligibilityTrace> = if learn {
            Vec::with_capacity(col_count)
        } else {
            Vec::new()
        };
        let mut cell_active_slots: Vec<(u32, u32)> = Vec::new();
        let mut pred_cursor: usize = 0;
        let mut predicted_count: u16 = 0;
        let mut burst_count: u16 = 0;
        let mut segments_grown: u16 = 0;
        for &col in active_columns.get_bits() {
            let start_cell: u16 = col.saturating_mul(cells_per_col);
            let end_cell: u16 = start_cell.saturating_add(cells_per_col);
            while pred_cursor < prev_predictive.len() && prev_predictive[pred_cursor] < start_cell {
                pred_cursor += 1;
            }
            let pred_start: usize = pred_cursor;
            while pred_cursor < prev_predictive.len() && prev_predictive[pred_cursor] < end_cell {
                pred_cursor += 1;
            }
            let col_predicted: &[u16] = &prev_predictive[pred_start..pred_cursor];
            if !col_predicted.is_empty() {
                predicted_count = predicted_count.saturating_add(1);
                let mut contextual_override: Option<(u16, u32, u32)> = None;
                if learn && prev_active.len() > prev_winners.len() {
                    let any_pred_matches: bool = col_predicted.iter().any(|&cell: &u16| {
                        self.get_cell_segments()
                            .get(cell)
                            .iter()
                            .any(|&slot: &u32| {
                                Self::lookup_live_active_slot(&prev_active_segs, slot).is_some()
                                    && Self::lookup_live_matching_slot(&prev_matching, slot)
                                        .is_some()
                            })
                    });
                    if !any_pred_matches {
                        contextual_override =
                            self.best_matching_in_column(start_cell, end_cell, &prev_matching);
                    }
                }
                if let Some((match_cell, match_slot, match_seg)) = contextual_override {
                    let fired: Vec<u16> =
                        self.adapt_segment(match_slot, &prev_active, eff_inc, perm_dec);
                    if !fired.is_empty() {
                        self.grow_missing_synapses(match_slot, &prev_winners, usize::from(col));
                        new_traces.push(EligibilityTrace::new(match_seg, BPS_SCALE, fired));
                    }
                    active_cells.push(match_cell);
                    winner_cells.push(match_cell);
                } else {
                    for &cell in col_predicted {
                        active_cells.push(cell);
                        winner_cells.push(cell);
                        if learn {
                            cell_active_slots.clear();
                            for &slot in self.get_cell_segments().get(cell) {
                                if let Some(seg_id) =
                                    Self::lookup_live_active_slot(&prev_active_segs, slot)
                                {
                                    cell_active_slots.push((slot, seg_id));
                                }
                            }
                            for &(slot, seg_id) in &cell_active_slots {
                                let fired: Vec<u16> =
                                    self.adapt_segment(slot, &prev_active, eff_inc, perm_dec);
                                if !fired.is_empty() {
                                    self.grow_missing_synapses(
                                        slot,
                                        &prev_winners,
                                        usize::from(col),
                                    );
                                    new_traces
                                        .push(EligibilityTrace::new(seg_id, BPS_SCALE, fired));
                                }
                            }
                        }
                    }
                }
            } else {
                burst_count = burst_count.saturating_add(1);
                for cell in start_cell..end_cell {
                    active_cells.push(cell);
                }
                let best_match: Option<(u16, u32, u32)> =
                    self.best_matching_in_column(start_cell, end_cell, &prev_matching);
                let winner: u16 = if let Some((best_cell, best_slot, best_seg)) = best_match {
                    if learn {
                        let fired: Vec<u16> =
                            self.adapt_segment(best_slot, &prev_active, eff_inc, perm_dec);
                        if !fired.is_empty() {
                            self.grow_missing_synapses(best_slot, &prev_winners, usize::from(col));
                            new_traces.push(EligibilityTrace::new(best_seg, BPS_SCALE, fired));
                        }
                    }
                    best_cell
                } else {
                    let chosen: u16 = self.select_least_used_cell(start_cell, end_cell);
                    if learn
                        && !prev_winners.is_empty()
                        && let Some((seg_id, chosen_pre)) = self.create_segment(
                            chosen,
                            SegmentKind::Distal,
                            &prev_winners,
                            usize::from(col),
                        )
                    {
                        segments_grown = segments_grown.saturating_add(1);
                        new_traces.push(EligibilityTrace::new(seg_id, BPS_SCALE, chosen_pre));
                    }
                    chosen
                };
                winner_cells.push(winner);
            }
        }
        if learn {
            if pred_dec > 0 && !prev_matching.is_empty() {
                self.punish_inactive_matching(
                    &prev_matching,
                    &prev_active,
                    active_columns.get_bits(),
                    pred_dec,
                );
            }
            if let Some(apical_sdr) = apical
                && !apical_sdr.is_empty()
            {
                let apical_grown: u16 =
                    self.learn_apical_segments(&winner_cells, apical_sdr.get_bits(), eff_inc);
                segments_grown = segments_grown.saturating_add(apical_grown);
            }
            self.update_traces(new_traces);
            let next_step: u64 = self.get_step_count().saturating_add(1);
            self.set_step_count(next_step);
        }
        let mut reuse_pred: Vec<u16> = prev_predictive;
        reuse_pred.clear();
        self.set_prev_predictive_cells(reuse_pred);
        let mut reuse_act: Vec<(u32, u32)> = prev_active_segs;
        reuse_act.clear();
        self.set_prev_active_segments(reuse_act);
        let mut reuse_match: Vec<(u32, u32, u16)> = prev_matching;
        reuse_match.clear();
        self.set_prev_matching_segments(reuse_match);
        let out_active: Vec<u16> = active_cells.clone();
        let out_winners: Vec<u16> = winner_cells.clone();
        self.set_prev_active_cells(active_cells);
        self.set_prev_winner_cells(winner_cells);
        self.refresh_predictive_state(apical);
        let pred_cols: Vec<PredictedColumn> = self.get_last_predicted_columns().clone();
        let pred_sdr: Sdr = self.get_last_predictive_sdr().clone();
        let total_active_cols: u32 = u32::from(predicted_count) + u32::from(burst_count);
        let surprise_bps: u16 = (u32::from(burst_count) * u32::from(BPS_SCALE))
            .checked_div(total_active_cols)
            .unwrap_or(0) as u16;
        let mut output: CortexStepOutput = CortexStepOutput::default();
        output
            .set_active_cells(out_active)
            .set_winner_cells(out_winners)
            .set_predicted_columns(pred_cols)
            .set_predictive_sdr(pred_sdr)
            .set_predicted_column_count(predicted_count)
            .set_burst_column_count(burst_count)
            .set_surprise_bps(surprise_bps)
            .set_segments_grown(segments_grown);
        Ok(output)
    }

    /// Applies a signed dopamine reward prediction error to active distal eligibility traces.
    ///
    /// # Arguments
    ///
    /// - `i16` - Signed reward prediction error in basis points (clamped to `-10_000..=10_000`).
    ///
    /// # Returns
    ///
    /// - `u32` - Number of synapses whose quantized permanence changed.
    pub fn apply_reward(&mut self, rpe_bps: i16) -> u32 {
        let limit: i16 = BPS_SCALE as i16;
        let rpe: i64 = i64::from(rpe_bps.clamp(-limit, limit));
        if rpe == 0 {
            return 0;
        }
        let base_inc: i64 = i64::from(self.get_config().get_permanence_increment());
        let prune_floor: i64 = i64::from(self.get_config().get_prune_threshold());
        let connected_thr: u8 = self.get_config().get_connected_threshold();
        let traces: Vec<EligibilityTrace> = take(self.get_mut_traces());
        let mut updated: u32 = 0;
        let mut changed_conn: Vec<(u16, u32, bool)> = Vec::new();
        for trace in &traces {
            let strength: i64 = i64::from(trace.get_strength_bps());
            let delta_p: i64 = (rpe * strength * base_inc) / BPS_SCALE_SQ;
            let delta_v: i64 = (rpe * strength * VALUE_BIAS_GAIN) / BPS_SCALE_SQ;
            let seg_id: u32 = trace.get_segment_id();
            let slot: u32 = self.get_seg_id_to_slot()[&seg_id];
            let seg: &mut DendriticSegment = &mut self.get_mut_segments()[slot as usize];
            let next_bias: i8 = (i64::from(seg.get_value_bias()) + delta_v)
                .clamp(i64::from(VALUE_BIAS_MIN), i64::from(VALUE_BIAS_MAX))
                as i8;
            seg.set_value_bias(next_bias);
            let active_pre: &[u16] = trace.get_active_presynaptic().as_slice();
            let mut act_idx: usize = 0;
            for syn in seg.get_mut_synapses() {
                let pre: u16 = syn.get_presynaptic();
                while act_idx < active_pre.len() && active_pre[act_idx] < pre {
                    act_idx += 1;
                }
                if act_idx < active_pre.len() && active_pre[act_idx] == pre {
                    let old_perm: u8 = syn.get_permanence();
                    let next_perm: u8 = if delta_p < 0 {
                        (i64::from(old_perm) + delta_p).max(prune_floor) as u8
                    } else {
                        (i64::from(old_perm) + delta_p).min(i64::from(u8::MAX)) as u8
                    };
                    if next_perm != old_perm {
                        syn.set_permanence(next_perm);
                        if (old_perm >= connected_thr) != (next_perm >= connected_thr) {
                            changed_conn.push((pre, slot, next_perm >= connected_thr));
                        }
                        updated = updated.saturating_add(1);
                    }
                }
            }
        }
        self.set_traces(traces);
        for (pre, slot, is_conn) in changed_conn {
            self.get_mut_distal_index()
                .set_packed_connected(pre, slot, is_conn);
        }
        if !self.get_prev_active_cells().is_empty() {
            self.refresh_predictive_state(None);
        }
        updated
    }

    /// Clears transient sequence history, active predictions, and eligibility traces.
    pub fn reset_sequence(&mut self) {
        let width: u16 = self.get_sdr_config().get_width();
        self.get_mut_prev_active_cells().clear();
        self.get_mut_prev_winner_cells().clear();
        self.get_mut_prev_predictive_cells().clear();
        self.get_mut_prev_active_segments().clear();
        self.get_mut_prev_matching_segments().clear();
        self.get_mut_last_predicted_columns().clear();
        self.set_last_predictive_sdr(Sdr::empty(width));
        self.get_mut_traces().clear();
    }

    /// Discards all buffered eligibility traces without altering temporal sequence state.
    pub fn clear_traces(&mut self) {
        self.get_mut_traces().clear();
    }

    /// Downscales weak synapses, protects strong synapses, and removes empty segments.
    ///
    /// # Arguments
    ///
    /// - `u8` - Maximum permanence eligible for homeostatic downscaling.
    /// - `u8` - Amount subtracted from each eligible weak synapse permanence.
    /// - `u8` - Minimum permanence protected from downscaling.
    /// - `u8` - Minimum permanence retained; synapses strictly below this value are pruned.
    ///
    /// # Returns
    ///
    /// - `CortexPruneReport` - Counts of downscaled synapses, pruned synapses, and pruned segments.
    pub fn homeostatic_prune(
        &mut self,
        weak_threshold: u8,
        downscale: u8,
        strong_threshold: u8,
        prune_threshold: u8,
    ) -> CortexPruneReport {
        let connected_thr: u8 = self.get_config().get_connected_threshold();
        let slot_len: usize = self.get_segments().len();
        let mut report: CortexPruneReport = CortexPruneReport::default();
        let mut empty_slots: Vec<u32> = Vec::new();
        let mut removed_pre: Vec<u16> = Vec::new();
        let mut changed_conn: Vec<(u16, bool)> = Vec::new();
        for slot_idx in 0..slot_len {
            if self.get_segments()[slot_idx].get_synapses().is_empty() {
                continue;
            }
            let slot: u32 = slot_idx as u32;
            removed_pre.clear();
            changed_conn.clear();
            let (seg_kind, is_empty, downscaled): (SegmentKind, bool, u32) = {
                let seg: &mut DendriticSegment = &mut self.get_mut_segments()[slot_idx];
                let kind: SegmentKind = seg.get_kind();
                let synapses: &mut Vec<Synapse> = seg.get_mut_synapses();
                let mut write_idx: usize = 0;
                let mut downscaled: u32 = 0;
                for read_idx in 0..synapses.len() {
                    let syn: Synapse = synapses[read_idx];
                    let pre: u16 = syn.get_presynaptic();
                    let old_perm: u8 = syn.get_permanence();
                    let next_perm: u8 = if old_perm < strong_threshold && old_perm <= weak_threshold
                    {
                        old_perm.saturating_sub(downscale)
                    } else {
                        old_perm
                    };
                    if next_perm != old_perm {
                        downscaled = downscaled.saturating_add(1);
                    }
                    if next_perm >= prune_threshold {
                        synapses[write_idx] = Synapse::new(pre, next_perm);
                        write_idx += 1;
                        if (old_perm >= connected_thr) != (next_perm >= connected_thr) {
                            changed_conn.push((pre, next_perm >= connected_thr));
                        }
                    } else {
                        removed_pre.push(pre);
                    }
                }
                synapses.truncate(write_idx);
                (kind, write_idx == 0, downscaled)
            };
            if downscaled > 0 {
                let count: u32 = report.get_synapses_downscaled().saturating_add(downscaled);
                report.set_synapses_downscaled(count);
            }
            for &(pre, is_conn) in &changed_conn {
                self.set_compartment_connected(seg_kind, pre, slot, is_conn);
            }
            for &pre in &removed_pre {
                self.remove_from_compartment_index(seg_kind, pre, slot);
                let count: u32 = report.get_synapses_pruned().saturating_add(1);
                report.set_synapses_pruned(count);
            }
            if is_empty {
                empty_slots.push(slot);
            }
        }
        for slot in empty_slots {
            self.remove_segment(slot);
            let count: u32 = report.get_segments_pruned().saturating_add(1);
            report.set_segments_pruned(count);
        }
        report
    }

    /// Computes structural telemetry and an estimated byte footprint for this cortex.
    ///
    /// # Returns
    ///
    /// - `CortexStats` - Counts of columns, cells, segments, synapses, traces, and RAM bytes.
    #[must_use]
    pub fn stats(&self) -> CortexStats {
        let connected_thr: u8 = self.get_config().get_connected_threshold();
        let mut distal_count: u32 = 0;
        let mut apical_count: u32 = 0;
        let mut total_synapses: u32 = 0;
        let mut connected_synapses: u32 = 0;
        let mut ram: usize = size_of::<Self>();
        ram = ram.saturating_add(
            self.get_segments()
                .capacity()
                .saturating_mul(size_of::<DendriticSegment>()),
        );
        ram = ram.saturating_add(
            self.get_free_slots()
                .capacity()
                .saturating_mul(size_of::<u32>()),
        );
        ram = ram.saturating_add(
            self.get_seg_id_to_slot()
                .len()
                .saturating_mul(size_of::<u32>() * 2),
        );
        for seg in self.get_segments() {
            if seg.get_synapses().is_empty() {
                continue;
            }
            match seg.get_kind() {
                SegmentKind::Distal => distal_count = distal_count.saturating_add(1),
                SegmentKind::Apical => apical_count = apical_count.saturating_add(1),
            }
            ram = ram.saturating_add(seg.get_synapses().capacity() * size_of::<Synapse>());
            total_synapses = total_synapses.saturating_add(seg.get_synapses().len() as u32);
            for syn in seg.get_synapses() {
                if syn.get_permanence() >= connected_thr {
                    connected_synapses = connected_synapses.saturating_add(1);
                }
            }
        }
        ram = ram.saturating_add(self.get_distal_index().estimated_ram_bytes());
        ram = ram.saturating_add(self.get_apical_index().estimated_ram_bytes());
        ram = ram.saturating_add(self.get_cell_segments().estimated_ram_bytes());
        ram = ram.saturating_add(self.get_prev_active_cells().capacity() * size_of::<u16>());
        ram = ram.saturating_add(self.get_prev_winner_cells().capacity() * size_of::<u16>());
        ram = ram.saturating_add(self.get_prev_predictive_cells().capacity() * size_of::<u16>());
        ram = ram
            .saturating_add(self.get_prev_active_segments().capacity() * size_of::<(u32, u32)>());
        ram = ram.saturating_add(
            self.get_prev_matching_segments().capacity() * size_of::<(u32, u32, u16)>(),
        );
        ram = ram.saturating_add(self.get_traces().capacity() * size_of::<EligibilityTrace>());
        for trace in self.get_traces() {
            ram = ram.saturating_add(trace.get_active_presynaptic().capacity() * size_of::<u16>());
        }
        ram = ram.saturating_add(
            self.get_last_predicted_columns().capacity() * size_of::<PredictedColumn>(),
        );
        ram = ram.saturating_add(
            self.get_last_predictive_sdr().get_bits().capacity() * size_of::<u16>(),
        );
        ram = ram.saturating_add(self.get_scratch_conn_counts().capacity() * size_of::<u16>());
        ram = ram.saturating_add(self.get_scratch_conn_touched().capacity() * size_of::<u32>());
        ram = ram.saturating_add(self.get_scratch_pot_counts().capacity() * size_of::<u16>());
        ram = ram.saturating_add(self.get_scratch_pot_touched().capacity() * size_of::<u32>());
        let mut stats: CortexStats = CortexStats::default();
        stats
            .set_num_columns(self.get_sdr_config().get_width())
            .set_cells_per_column(self.get_config().get_cells_per_column())
            .set_total_cells(self.get_total_cells())
            .set_distal_segments(distal_count)
            .set_apical_segments(apical_count)
            .set_total_synapses(total_synapses)
            .set_connected_synapses(connected_synapses)
            .set_active_traces(self.get_traces().len() as u32)
            .set_step_count(self.get_step_count())
            .set_estimated_ram_bytes(ram);
        stats
    }

    /// Validates SDR, cortical, and neuromodulator configs via [`BrainConfig::validate`].
    ///
    /// # Arguments
    ///
    /// - `SdrConfig` - SDR width and block-code parameters.
    /// - `CortexConfig` - Cortical parameters.
    /// - `NeuromodConfig` - Neuromodulator and trace parameters.
    ///
    /// # Returns
    ///
    /// - `EngramResult<u16>` - Total addressable cortical cell count when valid.
    fn validate_configs(
        sdr_config: SdrConfig,
        config: CortexConfig,
        neuromod_config: NeuromodConfig,
    ) -> EngramResult<u16> {
        let mut brain: BrainConfig = BrainConfig::default();
        brain
            .set_sdr(sdr_config)
            .set_cortex(config)
            .set_neuromod(neuromod_config);
        brain.validate()?;
        let total: u32 =
            u32::from(sdr_config.get_width()) * u32::from(config.get_cells_per_column());
        Ok(total as u16)
    }

    /// Validates a single restored dendritic segment against bounds and ordering invariants.
    ///
    /// # Arguments
    ///
    /// - `&DendriticSegment` - Segment to inspect.
    /// - `SegmentKind` - Expected compartment kind for the enclosing list.
    /// - `u16` - Exclusive upper bound for postsynaptic cell IDs.
    /// - `u16` - Exclusive upper bound for presynaptic indices.
    /// - `usize` - Maximum allowed synapse count per segment.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` when all invariants hold.
    fn validate_segment(
        seg: &DendriticSegment,
        expected_kind: SegmentKind,
        total_cells: u16,
        pre_limit: u16,
        max_synapses: usize,
    ) -> EngramResult<()> {
        if seg.get_kind() != expected_kind {
            return Err(EngramError::CorruptData(ERR_SEG_KIND.to_string()));
        }
        if seg.get_cell() >= total_cells {
            return Err(EngramError::CellOutOfRange {
                cell: seg.get_cell(),
                total: total_cells,
            });
        }
        if seg.get_value_bias() < VALUE_BIAS_MIN || seg.get_value_bias() > VALUE_BIAS_MAX {
            return Err(EngramError::CorruptData(ERR_VALUE_BIAS.to_string()));
        }
        let synapses: &Vec<Synapse> = seg.get_synapses();
        if synapses.is_empty() {
            return Err(EngramError::CorruptData(ERR_EMPTY_SEG.to_string()));
        }
        if synapses.len() > max_synapses {
            return Err(EngramError::CorruptData(ERR_TOO_MANY_SYN.to_string()));
        }
        let mut previous: Option<u16> = None;
        for syn in synapses {
            let pre: u16 = syn.get_presynaptic();
            if pre >= pre_limit {
                return match expected_kind {
                    SegmentKind::Distal => Err(EngramError::CellOutOfRange {
                        cell: pre,
                        total: pre_limit,
                    }),
                    SegmentKind::Apical => Err(EngramError::BitOutOfRange {
                        bit: pre,
                        width: pre_limit,
                    }),
                };
            }
            if let Some(prev) = previous
                && pre <= prev
            {
                return Err(EngramError::CorruptData(ERR_SYN_SORTED.to_string()));
            }
            previous = Some(pre);
        }
        Ok(())
    }

    /// Validates that a cell index list is strictly ascending, unique, and in range.
    ///
    /// # Arguments
    ///
    /// - `&[u16]` - Candidate cell identifier slice.
    /// - `u16` - Exclusive upper bound for valid cell identifiers.
    ///
    /// # Returns
    ///
    /// - `EngramResult<()>` - `Ok(())` when strictly sorted and in bounds.
    fn validate_sorted_cells(cells: &[u16], total_cells: u16) -> EngramResult<()> {
        let mut previous: Option<u16> = None;
        for &cell in cells {
            if cell >= total_cells {
                return Err(EngramError::CellOutOfRange {
                    cell,
                    total: total_cells,
                });
            }
            if let Some(prev) = previous
                && cell <= prev
            {
                return Err(EngramError::CorruptData(ERR_PREV_SORTED.to_string()));
            }
            previous = Some(cell);
        }
        Ok(())
    }

    /// Scales the base permanence increment using the acetylcholine novelty tone.
    ///
    /// # Arguments
    ///
    /// - `u8` - Configured base permanence increment.
    /// - `u16` - Acetylcholine level in basis points.
    ///
    /// # Returns
    ///
    /// - `u8` - Effective clamped permanence increment.
    #[inline(always)]
    fn effective_increment(base_inc: u8, ach_bps: u16) -> u8 {
        let ach: u32 = u32::from(ach_bps.min(BPS_SCALE));
        let scaled: u32 =
            (u32::from(base_inc) * (u32::from(BPS_HALF) + ach)) / u32::from(BPS_SCALE);
        scaled.clamp(MIN_EFF_INC, MAX_EFF_INC) as u8
    }

    /// Looks up a currently owned segment slot in the prior step's active segment list.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32)]` - Sorted `(slot, segment_id)` entries from the prior step.
    /// - `u32` - Candidate live dense slot index obtained from `cell_segments`.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Matching live segment identifier, if active at the prior step.
    #[inline(always)]
    fn lookup_live_active_slot(prev_active: &[(u32, u32)], slot: u32) -> Option<u32> {
        let idx: usize = prev_active
            .binary_search_by_key(&slot, |&(entry_slot, _): &(u32, u32)| entry_slot)
            .ok()?;
        Some(prev_active[idx].1)
    }

    /// Looks up a currently owned segment slot in the prior step's matching segment list.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32, u16)]` - Sorted `(slot, segment_id, overlap)` entries from the prior step.
    /// - `u32` - Candidate live dense slot index obtained from `cell_segments`.
    ///
    /// # Returns
    ///
    /// - `Option<(u32, u16)>` - Matching live `(segment_id, overlap)`, if matched at the prior step.
    #[inline(always)]
    fn lookup_live_matching_slot(
        prev_matching: &[(u32, u32, u16)],
        slot: u32,
    ) -> Option<(u32, u16)> {
        let idx: usize = prev_matching
            .binary_search_by_key(&slot, |&(entry_slot, _, _): &(u32, u32, u16)| entry_slot)
            .ok()?;
        let (_, seg_id, overlap): (u32, u32, u16) = prev_matching[idx];
        Some((seg_id, overlap))
    }

    /// Allocates a dense slot index, recycling freed slots and keeping scratch counters aligned.
    ///
    /// # Returns
    ///
    /// - `u32` - Assigned dense slot index.
    fn alloc_slot(&mut self) -> u32 {
        if let Some(reused) = self.get_mut_free_slots().pop() {
            return reused;
        }
        let next: usize = self.get_segments().len();
        self.get_mut_segments().push(DendriticSegment::default());
        self.get_mut_scratch_conn_counts().push(0);
        self.get_mut_scratch_pot_counts().push(0);
        next as u32
    }

    /// Removes a packed segment reference from the distal or apical inverted index.
    ///
    /// # Arguments
    ///
    /// - `SegmentKind` - Compartment identifying which index to update.
    /// - `u16` - Presynaptic cell or apical bit key.
    /// - `u32` - Dense segment slot index to remove.
    #[inline(always)]
    fn remove_from_compartment_index(&mut self, kind: SegmentKind, pre: u16, slot: u32) {
        match kind {
            SegmentKind::Distal => self.get_mut_distal_index().remove_packed(pre, slot),
            SegmentKind::Apical => self.get_mut_apical_index().remove_packed(pre, slot),
        }
    }

    /// Inserts a packed segment reference into the distal or apical inverted index.
    ///
    /// # Arguments
    ///
    /// - `SegmentKind` - Compartment identifying which index to update.
    /// - `u16` - Presynaptic cell or apical bit key.
    /// - `u32` - Dense segment slot index to insert.
    /// - `bool` - Whether the synapse meets `connected_threshold`.
    #[inline(always)]
    fn insert_into_compartment_index(
        &mut self,
        kind: SegmentKind,
        pre: u16,
        slot: u32,
        connected: bool,
    ) {
        match kind {
            SegmentKind::Distal => self
                .get_mut_distal_index()
                .insert_packed(pre, slot, connected),
            SegmentKind::Apical => self
                .get_mut_apical_index()
                .insert_packed(pre, slot, connected),
        }
    }

    /// Updates the packed connected flag for an existing synapse in a compartment index.
    ///
    /// # Arguments
    ///
    /// - `SegmentKind` - Compartment identifying which index to update.
    /// - `u16` - Presynaptic cell or apical bit key.
    /// - `u32` - Dense segment slot index.
    /// - `bool` - Updated connected-synapse state.
    #[inline(always)]
    fn set_compartment_connected(
        &mut self,
        kind: SegmentKind,
        pre: u16,
        slot: u32,
        connected: bool,
    ) {
        match kind {
            SegmentKind::Distal => {
                self.get_mut_distal_index()
                    .set_packed_connected(pre, slot, connected);
            }
            SegmentKind::Apical => {
                self.get_mut_apical_index()
                    .set_packed_connected(pre, slot, connected);
            }
        }
    }

    /// Returns `true` when `cell` owns at least one distal segment.
    ///
    /// # Arguments
    ///
    /// - `u16` - Postsynaptic cell identifier.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `cell` has any distal segment attached.
    #[inline(always)]
    fn has_distal_segment(&self, cell: u16) -> bool {
        let segments: &[DendriticSegment] = self.get_segments().as_slice();
        for &slot in self.get_cell_segments().get(cell) {
            if segments[slot as usize].get_kind() == SegmentKind::Distal {
                return true;
            }
        }
        false
    }

    /// Counts segments of a specific compartment kind owned by a cell.
    ///
    /// # Arguments
    ///
    /// - `u16` - Postsynaptic cell identifier.
    /// - `SegmentKind` - Compartment kind to count.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of matching segments attached to the cell.
    #[inline(always)]
    fn owned_kind_count(&self, cell: u16, kind: SegmentKind) -> usize {
        let segments: &[DendriticSegment] = self.get_segments().as_slice();
        let mut count: usize = 0;
        for &slot in self.get_cell_segments().get(cell) {
            if segments[slot as usize].get_kind() == kind {
                count += 1;
            }
        }
        count
    }

    /// Finds the highest-overlap matching distal segment within a column cell range.
    ///
    /// # Arguments
    ///
    /// - `u16` - Inclusive start cell identifier of the minicolumn.
    /// - `u16` - Exclusive end cell identifier of the minicolumn.
    /// - `&[(u32, u32, u16)]` - Sorted `(slot, segment_id, overlap)` previous-step matches.
    ///
    /// # Returns
    ///
    /// - `Option<(u16, u32, u32)>` - Winning `(cell, slot, segment_id)` if any cell matched.
    fn best_matching_in_column(
        &self,
        start_cell: u16,
        end_cell: u16,
        prev_matching: &[(u32, u32, u16)],
    ) -> Option<(u16, u32, u32)> {
        if prev_matching.is_empty() {
            return None;
        }
        let cell_index: &SlotIndex = self.get_cell_segments();
        let mut best: Option<(u16, u32, u32, u16)> = None;
        for cell in start_cell..end_cell {
            for &slot in cell_index.get(cell) {
                if let Some((seg_id, overlap)) =
                    Self::lookup_live_matching_slot(prev_matching, slot)
                {
                    let is_better: bool = match best {
                        None => true,
                        Some((best_ov, best_id, _, _)) => {
                            (overlap, Reverse(seg_id)) > (best_ov, Reverse(best_id))
                        }
                    };
                    if is_better {
                        best = Some((overlap, seg_id, slot, cell));
                    }
                }
            }
        }
        best.map(|(_, seg_id, slot, cell): (u16, u32, u32, u16)| (cell, slot, seg_id))
    }

    /// Picks the lowest-index cell in a minicolumn with the fewest distal segments.
    ///
    /// # Arguments
    ///
    /// - `u16` - Inclusive start cell identifier of the minicolumn.
    /// - `u16` - Exclusive end cell identifier of the minicolumn.
    ///
    /// # Returns
    ///
    /// - `u16` - Selected winner cell identifier.
    fn select_least_used_cell(&self, start_cell: u16, end_cell: u16) -> u16 {
        let mut min_count: usize = usize::MAX;
        let mut chosen: u16 = start_cell;
        for cell in start_cell..end_cell {
            let count: usize = self.owned_kind_count(cell, SegmentKind::Distal);
            if count < min_count {
                min_count = count;
                chosen = cell;
                if count == 0 {
                    break;
                }
            }
        }
        chosen
    }

    /// Selects a deterministic interleaved subset of presynaptic candidates for motif sharing.
    ///
    /// # Arguments
    ///
    /// - `&[u16]` - Sorted candidate presynaptic indices.
    /// - `usize` - Maximum number of indices to select.
    /// - `usize` - Deterministic bucket seed (e.g. postsynaptic column index).
    ///
    /// # Returns
    ///
    /// - `Vec<u16>` - Strictly ascending selected presynaptic indices.
    fn select_motif_subset(candidates: &[u16], max_count: usize, bucket_seed: usize) -> Vec<u16> {
        if candidates.len() <= max_count {
            return candidates.to_vec();
        }
        let bucket: usize = bucket_seed % SUBSET_BUCKETS;
        let mut order: Vec<usize> = (0..candidates.len()).collect();
        order.sort_by_key(|&idx: &usize| ((idx + bucket) % SUBSET_BUCKETS, idx));
        order.truncate(max_count);
        let mut selected: Vec<u16> = order
            .into_iter()
            .map(|idx: usize| candidates[idx])
            .collect();
        selected.sort_unstable();
        selected
    }

    /// Reinforces active synapses, weakens inactive ones, and prunes dead synapses in place.
    ///
    /// # Arguments
    ///
    /// - `u32` - Live dense slot index of the segment to adapt.
    /// - `&[u16]` - Sorted presynaptic indices that were active.
    /// - `u8` - Permanence increment for active synapses.
    /// - `u8` - Permanence decrement for inactive synapses.
    ///
    /// # Returns
    ///
    /// - `Vec<u16>` - Sorted presynaptic indices that fired and survived adaptation.
    fn adapt_segment(&mut self, slot: u32, active_pre: &[u16], inc: u8, dec: u8) -> Vec<u16> {
        let prune_thr: u8 = self.get_config().get_prune_threshold();
        let connected_thr: u8 = self.get_config().get_connected_threshold();
        let mut fired: Vec<u16> = Vec::new();
        let mut removed_pre: Vec<u16> = Vec::new();
        let mut changed_conn: Vec<(u16, bool)> = Vec::new();
        let (seg_kind, is_empty): (SegmentKind, bool) = {
            let seg: &mut DendriticSegment = &mut self.get_mut_segments()[slot as usize];
            let kind: SegmentKind = seg.get_kind();
            let synapses: &mut Vec<Synapse> = seg.get_mut_synapses();
            fired.reserve(synapses.len().min(active_pre.len()));
            let mut write_idx: usize = 0;
            let mut act_idx: usize = 0;
            for read_idx in 0..synapses.len() {
                let syn: Synapse = synapses[read_idx];
                let pre: u16 = syn.get_presynaptic();
                while act_idx < active_pre.len() && active_pre[act_idx] < pre {
                    act_idx += 1;
                }
                let is_active: bool = act_idx < active_pre.len() && active_pre[act_idx] == pre;
                let old_perm: u8 = syn.get_permanence();
                let next_perm: u8 = if is_active {
                    old_perm.saturating_add(inc)
                } else {
                    old_perm.saturating_sub(dec)
                };
                if next_perm >= prune_thr {
                    synapses[write_idx] = Synapse::new(pre, next_perm);
                    write_idx += 1;
                    if (old_perm >= connected_thr) != (next_perm >= connected_thr) {
                        changed_conn.push((pre, next_perm >= connected_thr));
                    }
                    if is_active {
                        fired.push(pre);
                    }
                } else {
                    removed_pre.push(pre);
                }
            }
            synapses.truncate(write_idx);
            (kind, write_idx == 0)
        };
        for (pre, is_conn) in changed_conn {
            self.set_compartment_connected(seg_kind, pre, slot, is_conn);
        }
        for pre in removed_pre {
            self.remove_from_compartment_index(seg_kind, pre, slot);
        }
        if is_empty {
            self.remove_segment(slot);
            return Vec::new();
        }
        fired
    }

    /// Appends up to the configured synapse cap from candidate presynaptic indices onto a segment.
    ///
    /// # Arguments
    ///
    /// - `u32` - Dense slot index of the segment to expand if still live.
    /// - `&[u16]` - Sorted candidate presynaptic indices.
    /// - `usize` - Deterministic bucket seed for interleaved sampling.
    fn grow_missing_synapses(&mut self, slot: u32, candidates: &[u16], bucket_seed: usize) {
        let max_syn: usize = usize::from(self.get_config().get_max_synapses_per_segment());
        let init_perm: u8 = self.get_config().get_initial_permanence();
        let is_conn: bool = init_perm >= self.get_config().get_connected_threshold();
        let seg: &DendriticSegment = &self.get_segments()[slot as usize];
        let existing: &[Synapse] = seg.get_synapses().as_slice();
        if existing.is_empty() || existing.len() >= max_syn {
            return;
        }
        let kind: SegmentKind = seg.get_kind();
        let existing_len: usize = existing.len();
        let mut missing: Vec<u16> = Vec::new();
        let mut ex_idx: usize = 0;
        for &cand in candidates {
            while ex_idx < existing_len && existing[ex_idx].get_presynaptic() < cand {
                ex_idx += 1;
            }
            if ex_idx >= existing_len || existing[ex_idx].get_presynaptic() != cand {
                missing.push(cand);
            }
        }
        let room: usize = max_syn.saturating_sub(existing_len);
        let to_add: Vec<u16> = Self::select_motif_subset(&missing, room, bucket_seed);
        if to_add.is_empty() {
            return;
        }
        let synapses: &mut Vec<Synapse> = self.get_mut_segments()[slot as usize].get_mut_synapses();
        for &pre in &to_add {
            synapses.push(Synapse::new(pre, init_perm));
        }
        synapses.sort_unstable_by_key(|syn: &Synapse| syn.get_presynaptic());
        for pre in to_add {
            self.insert_into_compartment_index(kind, pre, slot, is_conn);
        }
    }

    /// Allocates a new dendritic segment, evicting the weakest segment if a cap is reached.
    ///
    /// # Arguments
    ///
    /// - `u16` - Postsynaptic cell identifier.
    /// - `SegmentKind` - Compartment kind (`Distal` or `Apical`).
    /// - `&[u16]` - Sorted candidate presynaptic indices.
    /// - `usize` - Deterministic bucket seed for interleaved sampling.
    ///
    /// # Returns
    ///
    /// - `Option<(u32, Vec<u16>)>` - Allocated segment ID and chosen presynaptic list if non-empty.
    fn create_segment(
        &mut self,
        cell: u16,
        kind: SegmentKind,
        candidates: &[u16],
        bucket_seed: usize,
    ) -> Option<(u32, Vec<u16>)> {
        let max_syn: usize = usize::from(self.get_config().get_max_synapses_per_segment());
        let init_perm: u8 = self.get_config().get_initial_permanence();
        let is_conn: bool = init_perm >= self.get_config().get_connected_threshold();
        let chosen: Vec<u16> = Self::select_motif_subset(candidates, max_syn, bucket_seed);
        let max_per_cell: usize = usize::from(self.get_config().get_max_segments_per_cell());
        if self.owned_kind_count(cell, kind) >= max_per_cell {
            let victim: u32 = self.weakest_segment_slot(Some((cell, kind)));
            self.remove_segment(victim);
        }
        let max_global: usize = self.get_config().get_max_segments() as usize;
        if self.get_seg_id_to_slot().len() >= max_global {
            let victim: u32 = self.weakest_segment_slot(None);
            self.remove_segment(victim);
        }
        let seg_id: u32 = self.get_next_segment_id();
        let next_id: u32 = seg_id.checked_add(1)?;
        let slot: u32 = self.alloc_slot();
        self.set_next_segment_id(next_id);
        let synapses: Vec<Synapse> = chosen
            .iter()
            .map(|&pre: &u16| Synapse::new(pre, init_perm))
            .collect();
        let segment: DendriticSegment = DendriticSegment::new(seg_id, cell, kind, 0, synapses);
        for &pre in &chosen {
            self.insert_into_compartment_index(kind, pre, slot, is_conn);
        }
        self.get_mut_cell_segments().insert_slot(cell, slot);
        let _: Option<u32> = self.get_mut_seg_id_to_slot().insert(seg_id, slot);
        self.get_mut_segments()[slot as usize] = segment;
        Some((seg_id, chosen))
    }

    /// Identifies the weakest dendritic segment slot by total permanence sum, tie-breaking by lowest ID.
    ///
    /// # Arguments
    ///
    /// - `Option<(u16, SegmentKind)>` - Optional `(cell, kind)` filter; `None` scans globally.
    ///
    /// # Returns
    ///
    /// - `u32` - Weakest matching dense slot index.
    fn weakest_segment_slot(&self, filter: Option<(u16, SegmentKind)>) -> u32 {
        let mut best_key: (u32, u32) = (u32::MAX, u32::MAX);
        let mut best_slot: u32 = 0;
        for (slot_idx, seg) in self.get_segments().iter().enumerate() {
            if seg.get_synapses().is_empty() {
                continue;
            }
            if let Some((cell, kind)) = filter
                && (seg.get_cell() != cell || seg.get_kind() != kind)
            {
                continue;
            }
            let sum: u32 = seg
                .get_synapses()
                .iter()
                .map(|syn: &Synapse| u32::from(syn.get_permanence()))
                .sum();
            let key: (u32, u32) = (sum, seg.get_id());
            if key < best_key {
                best_key = key;
                best_slot = slot_idx as u32;
            }
        }
        best_slot
    }

    /// Removes a segment slot and cleans all index entries, temporal caches, and traces referencing it.
    ///
    /// # Arguments
    ///
    /// - `u32` - Live dense slot index to delete.
    fn remove_segment(&mut self, slot: u32) {
        let seg: DendriticSegment = take(&mut self.get_mut_segments()[slot as usize]);
        let seg_id: u32 = seg.get_id();
        let kind: SegmentKind = seg.get_kind();
        let cell: u16 = seg.get_cell();
        for syn in seg.get_synapses() {
            self.remove_from_compartment_index(kind, syn.get_presynaptic(), slot);
        }
        self.get_mut_cell_segments().remove_slot(cell, slot);
        let _: Option<u32> = self.get_mut_seg_id_to_slot().remove(&seg_id);
        self.get_mut_free_slots().push(slot);
        self.get_mut_prev_active_segments()
            .retain(|&(_, id): &(u32, u32)| id != seg_id);
        self.get_mut_prev_matching_segments()
            .retain(|&(_, id, _): &(u32, u32, u16)| id != seg_id);
        self.get_mut_traces()
            .retain(|trace: &EligibilityTrace| trace.get_segment_id() != seg_id);
    }

    /// Gently weakens active synapses on matching distal segments whose column did not activate.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32, u16)]` - Previous-step matching `(slot, segment_id, overlap)` tuples.
    /// - `&[u16]` - Sorted previous-step active cell IDs.
    /// - `&[u16]` - Sorted current-step active column indices.
    /// - `u8` - Permanence decrement applied to firing synapses.
    fn punish_inactive_matching(
        &mut self,
        prev_matching: &[(u32, u32, u16)],
        prev_active: &[u16],
        active_columns: &[u16],
        pred_dec: u8,
    ) {
        let cells_per_col: u16 = self.get_config().get_cells_per_column();
        let prune_thr: u8 = self.get_config().get_prune_threshold();
        let connected_thr: u8 = self.get_config().get_connected_threshold();
        let mut to_remove: Vec<u32> = Vec::new();
        let mut removed_pre: Vec<u16> = Vec::new();
        let mut changed_conn: Vec<(u16, bool)> = Vec::new();
        for &(slot, expected_id, _) in prev_matching {
            let seg: &DendriticSegment = &self.get_segments()[slot as usize];
            if seg.get_synapses().is_empty() || seg.get_id() != expected_id {
                continue;
            }
            let col: u16 = seg.get_cell() / cells_per_col;
            if active_columns.binary_search(&col).is_ok() {
                continue;
            }
            removed_pre.clear();
            changed_conn.clear();
            let is_empty: bool = {
                let synapses: &mut Vec<Synapse> =
                    self.get_mut_segments()[slot as usize].get_mut_synapses();
                let mut write_idx: usize = 0;
                let mut act_idx: usize = 0;
                for read_idx in 0..synapses.len() {
                    let syn: Synapse = synapses[read_idx];
                    let pre: u16 = syn.get_presynaptic();
                    while act_idx < prev_active.len() && prev_active[act_idx] < pre {
                        act_idx += 1;
                    }
                    let old_perm: u8 = syn.get_permanence();
                    let next_perm: u8 =
                        if act_idx < prev_active.len() && prev_active[act_idx] == pre {
                            old_perm.saturating_sub(pred_dec)
                        } else {
                            old_perm
                        };
                    if next_perm >= prune_thr {
                        synapses[write_idx] = Synapse::new(pre, next_perm);
                        write_idx += 1;
                        if (old_perm >= connected_thr) != (next_perm >= connected_thr) {
                            changed_conn.push((pre, next_perm >= connected_thr));
                        }
                    } else {
                        removed_pre.push(pre);
                    }
                }
                synapses.truncate(write_idx);
                write_idx == 0
            };
            for &(pre, is_conn) in &changed_conn {
                self.get_mut_distal_index()
                    .set_packed_connected(pre, slot, is_conn);
            }
            for &pre in &removed_pre {
                self.get_mut_distal_index().remove_packed(pre, slot);
            }
            if is_empty {
                to_remove.push(slot);
            }
        }
        for slot in to_remove {
            self.remove_segment(slot);
        }
    }

    /// Reinforces or creates apical feedback segments on winner cells for the current context.
    ///
    /// # Arguments
    ///
    /// - `&[u16]` - Sorted current-step winner cell identifiers.
    /// - `&[u16]` - Sorted active apical context SDR bit indices.
    /// - `u8` - Effective permanence increment.
    ///
    /// # Returns
    ///
    /// - `u16` - Number of newly grown apical segments.
    fn learn_apical_segments(&mut self, winners: &[u16], apical_bits: &[u16], eff_inc: u8) -> u16 {
        let min_thr: u16 = self.get_config().get_min_threshold();
        let apical_dec: u8 = self.get_config().get_permanence_decrement() / 2;
        let mut grown: u16 = 0;
        for &winner in winners {
            let mut best: Option<(u16, u32, u32)> = None;
            let segments: &[DendriticSegment] = self.get_segments().as_slice();
            for &slot in self.get_cell_segments().get(winner) {
                let seg: &DendriticSegment = &segments[slot as usize];
                if seg.get_kind() == SegmentKind::Apical {
                    let mut overlap: u16 = 0;
                    let mut ap_idx: usize = 0;
                    for syn in seg.get_synapses() {
                        let pre: u16 = syn.get_presynaptic();
                        while ap_idx < apical_bits.len() && apical_bits[ap_idx] < pre {
                            ap_idx += 1;
                        }
                        if ap_idx < apical_bits.len() && apical_bits[ap_idx] == pre {
                            overlap = overlap.saturating_add(1);
                        }
                    }
                    if overlap >= min_thr {
                        let seg_id: u32 = seg.get_id();
                        let is_better: bool = match best {
                            None => true,
                            Some((best_ov, best_id, _)) => {
                                (overlap, Reverse(seg_id)) > (best_ov, Reverse(best_id))
                            }
                        };
                        if is_better {
                            best = Some((overlap, seg_id, slot));
                        }
                    }
                }
            }
            if let Some((_, _, best_slot)) = best {
                let _: Vec<u16> = self.adapt_segment(best_slot, apical_bits, eff_inc, apical_dec);
                self.grow_missing_synapses(best_slot, apical_bits, usize::from(winner));
            } else if self
                .create_segment(
                    winner,
                    SegmentKind::Apical,
                    apical_bits,
                    usize::from(winner),
                )
                .is_some()
            {
                grown = grown.saturating_add(1);
            }
        }
        grown
    }

    /// Decays existing eligibility traces, merges newly created traces, and enforces `max_traces`.
    ///
    /// # Arguments
    ///
    /// - `Vec<EligibilityTrace>` - Newly created eligibility traces from the current step.
    fn update_traces(&mut self, incoming: Vec<EligibilityTrace>) {
        let decay: u32 = u32::from(self.get_neuromod_config().get_trace_decay_bps());
        let min_strength: u16 = self.get_neuromod_config().get_min_trace_strength_bps();
        let max_traces: usize = self.get_neuromod_config().get_max_traces() as usize;
        if max_traces == 0 {
            self.get_mut_traces().clear();
            return;
        }
        let existing: Vec<EligibilityTrace> = take(self.get_mut_traces());
        let live: &BTreeMap<u32, u32> = self.get_seg_id_to_slot();
        let mut combined: Vec<(u32, bool, EligibilityTrace)> =
            Vec::with_capacity(existing.len().saturating_add(incoming.len()));
        for mut trace in existing {
            let seg_id: u32 = trace.get_segment_id();
            let next_str: u16 =
                ((u32::from(trace.get_strength_bps()) * decay) / u32::from(BPS_SCALE)) as u16;
            if next_str >= min_strength {
                trace.set_strength_bps(next_str);
                combined.push((seg_id, false, trace));
            }
        }
        for trace in incoming {
            let seg_id: u32 = trace.get_segment_id();
            if live.contains_key(&seg_id) {
                combined.push((seg_id, true, trace));
            }
        }
        combined.sort_unstable_by_key(|(seg_id, is_new, _): &(u32, bool, EligibilityTrace)| {
            (*seg_id, *is_new)
        });
        let mut next_traces: Vec<EligibilityTrace> = Vec::with_capacity(combined.len());
        for (_, _, trace) in combined {
            if let Some(last) = next_traces.last_mut()
                && last.get_segment_id() == trace.get_segment_id()
            {
                *last = trace;
            } else {
                next_traces.push(trace);
            }
        }
        if next_traces.len() > max_traces {
            next_traces.sort_unstable_by_key(|trace: &EligibilityTrace| {
                (Reverse(trace.get_strength_bps()), trace.get_segment_id())
            });
            next_traces.truncate(max_traces);
        }
        self.set_traces(next_traces);
    }

    /// Recomputes distal and apical depolarization in place from `prev_active_cells` using reusable scratch buffers.
    ///
    /// # Arguments
    ///
    /// - `Option<&Sdr>` - Optional active top-down apical feedback SDR.
    fn refresh_predictive_state(&mut self, apical: Option<&Sdr>) {
        let width: u16 = self.get_sdr_config().get_width();
        self.get_mut_prev_predictive_cells().clear();
        self.get_mut_prev_active_segments().clear();
        self.get_mut_prev_matching_segments().clear();
        self.get_mut_last_predicted_columns().clear();
        if self.get_distal_index().is_empty()
            || (self.get_prev_active_cells().is_empty() && self.get_prev_winner_cells().is_empty())
        {
            self.set_last_predictive_sdr(Sdr::empty(width));
            return;
        }
        let cells_per_col: u16 = self.get_config().get_cells_per_column();
        let act_thr: u16 = self.get_config().get_activation_threshold();
        let min_thr: u16 = self.get_config().get_min_threshold();
        let max_syn: u16 = self.get_config().get_max_synapses_per_segment();
        let apical_cap: u16 = self.get_config().get_apical_bonus_cap();
        let mut conn_counts: Vec<u16> = take(self.get_mut_scratch_conn_counts());
        let mut conn_touched: Vec<u32> = take(self.get_mut_scratch_conn_touched());
        let mut pot_counts: Vec<u16> = take(self.get_mut_scratch_pot_counts());
        let mut pot_touched: Vec<u32> = take(self.get_mut_scratch_pot_touched());
        let mut predictive_cells: Vec<u16> = take(self.get_mut_prev_predictive_cells());
        let mut active_segments: Vec<(u32, u32)> = take(self.get_mut_prev_active_segments());
        let mut matching_segments: Vec<(u32, u32, u16)> =
            take(self.get_mut_prev_matching_segments());
        let mut predicted_columns: Vec<PredictedColumn> =
            take(self.get_mut_last_predicted_columns());
        let segments: &[DendriticSegment] = self.get_segments().as_slice();
        let distal_index: &SlotIndex = self.get_distal_index();
        let apical_index: &SlotIndex = self.get_apical_index();
        let mut apical_by_cell: BTreeMap<u16, u16> = BTreeMap::new();
        if let Some(apical_sdr) = apical
            && !apical_index.is_empty()
        {
            let mut apical_seg_hits: BTreeMap<u32, u16> = BTreeMap::new();
            for &bit in apical_sdr.get_bits() {
                for &entry in apical_index.get(bit) {
                    if (entry & SLOT_CONN_MASK) != 0 {
                        let slot: u32 = entry >> SLOT_INDEX_SHIFT;
                        let count: &mut u16 = apical_seg_hits.entry(slot).or_insert(0);
                        *count = count.saturating_add(1);
                    }
                }
            }
            for (slot, connected) in apical_seg_hits {
                let seg: &DendriticSegment = &segments[slot as usize];
                let count: &mut u16 = apical_by_cell.entry(seg.get_cell()).or_insert(0);
                *count = (*count).max(connected);
            }
        }
        let prev_active: &[u16] = self.get_prev_active_cells().as_slice();
        let prev_winners: &[u16] = self.get_prev_winner_cells().as_slice();
        let has_contextual_winners: bool = !prev_winners.is_empty()
            && prev_winners
                .iter()
                .any(|&cell: &u16| self.has_distal_segment(cell));
        if !has_contextual_winners {
            for &cell in prev_active {
                for &entry in distal_index.get(cell) {
                    let slot: u32 = entry >> SLOT_INDEX_SHIFT;
                    let idx: usize = slot as usize;
                    if pot_counts[idx] == 0 {
                        pot_touched.push(slot);
                    }
                    pot_counts[idx] = pot_counts[idx].saturating_add(1);
                    if (entry & SLOT_CONN_MASK) != 0 {
                        if conn_counts[idx] == 0 {
                            conn_touched.push(slot);
                        }
                        conn_counts[idx] = conn_counts[idx].saturating_add(1);
                    }
                }
            }
        } else {
            for &cell in prev_active {
                for &entry in distal_index.get(cell) {
                    if (entry & SLOT_CONN_MASK) != 0 {
                        let slot: u32 = entry >> SLOT_INDEX_SHIFT;
                        let idx: usize = slot as usize;
                        if conn_counts[idx] == 0 {
                            conn_touched.push(slot);
                        }
                        conn_counts[idx] = conn_counts[idx].saturating_add(1);
                    }
                }
            }
            for &cell in prev_winners {
                for &entry in distal_index.get(cell) {
                    let slot: u32 = entry >> SLOT_INDEX_SHIFT;
                    let idx: usize = slot as usize;
                    if pot_counts[idx] == 0 {
                        pot_touched.push(slot);
                    }
                    pot_counts[idx] = pot_counts[idx].saturating_add(1);
                }
            }
        }
        for slot in pot_touched.drain(..) {
            let idx: usize = slot as usize;
            let potential: u16 = pot_counts[idx];
            pot_counts[idx] = 0;
            if potential >= min_thr {
                matching_segments.push((slot, segments[idx].get_id(), potential));
            }
        }
        matching_segments.sort_unstable_by_key(|&(slot, _, _): &(u32, u32, u16)| slot);
        let mut col_hits: Vec<(u16, u16)> = Vec::new();
        let has_apical: bool = !apical_by_cell.is_empty();
        for slot in conn_touched.drain(..) {
            let idx: usize = slot as usize;
            let connected: u16 = conn_counts[idx];
            conn_counts[idx] = 0;
            let seg: &DendriticSegment = &segments[idx];
            let apical_bonus: u16 = if has_apical {
                let ov: u16 = apical_by_cell.get(&seg.get_cell()).copied().unwrap_or(0);
                (ov / APICAL_DIVISOR).min(apical_cap)
            } else {
                0
            };
            if connected.saturating_add(apical_bonus) >= act_thr {
                active_segments.push((slot, seg.get_id()));
                predictive_cells.push(seg.get_cell());
                let base: i32 = (i32::from(connected) * SCORE_BASE_BPS) / i32::from(max_syn.max(1));
                let bias: i32 = i32::from(seg.get_value_bias()) * SCORE_BIAS_STEP;
                let apical_term: i32 = (i32::from(apical_bonus) * SCORE_APICAL_BPS)
                    .checked_div(i32::from(apical_cap))
                    .unwrap_or(0);
                let score_bps: u16 =
                    (base + bias + apical_term).clamp(0, i32::from(BPS_SCALE)) as u16;
                let col: u16 = seg.get_cell() / cells_per_col;
                col_hits.push((col, score_bps));
            }
        }
        active_segments.sort_unstable_by_key(|&(slot, _): &(u32, u32)| slot);
        predictive_cells.sort_unstable();
        predictive_cells.dedup();
        col_hits.sort_unstable_by_key(|&(col, _): &(u16, u16)| col);
        let mut col_bits: Vec<u16> = Vec::with_capacity(col_hits.len());
        predicted_columns.reserve(col_hits.len());
        let mut hit_idx: usize = 0;
        while hit_idx < col_hits.len() {
            let col: u16 = col_hits[hit_idx].0;
            let mut max_score: u16 = col_hits[hit_idx].1;
            let mut seg_count: u16 = 1;
            hit_idx += 1;
            while hit_idx < col_hits.len() && col_hits[hit_idx].0 == col {
                max_score = max_score.max(col_hits[hit_idx].1);
                seg_count = seg_count.saturating_add(1);
                hit_idx += 1;
            }
            predicted_columns.push(PredictedColumn::new(col, max_score, seg_count));
            col_bits.push(col);
        }
        let predictive_sdr: Sdr =
            Sdr::from_bits(width, col_bits).unwrap_or_else(|_: EngramError| Sdr::empty(width));
        self.set_scratch_conn_counts(conn_counts);
        self.set_scratch_conn_touched(conn_touched);
        self.set_scratch_pot_counts(pot_counts);
        self.set_scratch_pot_touched(pot_touched);
        self.set_prev_predictive_cells(predictive_cells);
        self.set_prev_active_segments(active_segments);
        self.set_prev_matching_segments(matching_segments);
        self.set_last_predicted_columns(predicted_columns);
        self.set_last_predictive_sdr(predictive_sdr);
    }
}
