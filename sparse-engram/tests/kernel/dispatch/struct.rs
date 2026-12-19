use super::*;

pub(super) struct MockAccelerator {
    pub(super) available: bool,
    pub(super) resident_rev: Option<u64>,
    pub(super) mode: MockMode,
    pub(super) resident_calls: AtomicU64,
    pub(super) query_calls: AtomicU64,
    pub(super) last_min_overlap: AtomicU64,
    pub(super) custom_rows: Vec<Vec<BitOverlap>>,
}
