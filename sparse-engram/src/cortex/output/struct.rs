use super::*;

/// Depolarized cortical column predicted for the next time step.
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, Ord, PartialEq, PartialOrd)]
#[new(pub(crate))]
pub struct PredictedColumn {
    /// Zero-based cortical minicolumn index.
    #[get(type(copy))]
    pub(crate) column: u16,
    /// Aggregated prediction score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) score_bps: u16,
    /// Number of active distal segments depolarizing cells in this column.
    #[get(type(copy))]
    pub(crate) active_segments: u16,
}

/// Summary of synaptic downscaling and pruning performed by a homeostatic pass.
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, PartialEq)]
pub struct CortexPruneReport {
    /// Number of synapses removed below the prune threshold.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) synapses_pruned: u32,
    /// Number of empty dendritic segments removed after synaptic pruning.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) segments_pruned: u32,
    /// Number of weak synapses whose permanence was reduced.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) synapses_downscaled: u32,
}

/// Observable neural state, surprise signal, and predictions produced by a cortical step.
#[derive(Clone, Data, Debug, Default, Eq, Hash, PartialEq)]
pub struct CortexStepOutput {
    /// Sorted unique active cortical cell identifiers after processing the input.
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) active_cells: Vec<u16>,
    /// Sorted unique winner cortical cell identifiers selected for learning.
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) winner_cells: Vec<u16>,
    /// Predicted columns for the next step, sorted ascending by column index.
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) predicted_columns: Vec<PredictedColumn>,
    /// Sparse distributed representation containing the predicted column indices.
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) predictive_sdr: Sdr,
    /// Number of active input columns that had at least one predictive cell.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) predicted_column_count: u16,
    /// Number of active input columns that burst because they were unpredicted.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) burst_column_count: u16,
    /// Fraction of active columns that burst, scaled to basis points (`0..=10_000`).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) surprise_bps: u16,
    /// Number of new dendritic segments minted during this step.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) segments_grown: u16,
}

/// Structural and memory-footprint telemetry snapshot for a cortical instance.
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, PartialEq)]
pub struct CortexStats {
    /// Number of cortical minicolumns (equal to the SDR width).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) num_columns: u16,
    /// Number of cells per minicolumn.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) cells_per_column: u16,
    /// Total addressable cortical cells (`num_columns * cells_per_column`).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) total_cells: u16,
    /// Current count of allocated distal dendritic segments.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) distal_segments: u32,
    /// Current count of allocated apical dendritic segments.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) apical_segments: u32,
    /// Total synapse count across all distal and apical segments.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) total_synapses: u32,
    /// Synapse count whose permanence meets or exceeds the connected threshold.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) connected_synapses: u32,
    /// Number of active neuromodulatory eligibility traces currently buffered.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) active_traces: u32,
    /// Total number of steps processed since initialization.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) step_count: u64,
    /// Estimated heap and struct footprint in bytes, including transient indices.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) estimated_ram_bytes: usize,
}

/// Canonical serializable snapshot of cortical state used by `engram-codec`.
#[derive(Clone, Data, Debug, Default, Eq, Hash, PartialEq)]
pub struct CortexState {
    /// Next segment identifier to allocate (strictly greater than all stored IDs).
    #[get(type(copy))]
    pub(crate) next_segment_id: u32,
    /// Total number of steps executed by the cortex.
    #[get(type(copy))]
    pub(crate) step_count: u64,
    /// Internal 64-bit state of the deterministic SplitMix64 generator.
    #[get(type(copy))]
    pub(crate) rng_state: u64,
    /// Distal dendritic segments sorted canonically by `(cell, id)`.
    pub(crate) distal_segments: Vec<DendriticSegment>,
    /// Apical dendritic segments sorted canonically by `(cell, id)`.
    pub(crate) apical_segments: Vec<DendriticSegment>,
    /// Sorted unique active cell identifiers from the most recent step.
    pub(crate) prev_active_cells: Vec<u16>,
    /// Sorted unique winner cell identifiers from the most recent step.
    pub(crate) prev_winner_cells: Vec<u16>,
    /// Sorted unique predictive cell identifiers queued for the upcoming step.
    pub(crate) prev_predictive_cells: Vec<u16>,
}
