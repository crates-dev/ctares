use super::*;

thread_local! {
    /// Per-thread cached [`BitPlaneMatrix`] keyed by `(instance_id, revision)` to amortize repeated SWAR batch queries.
    pub(crate) static THREAD_SWAR_MATRIX: RefCell<Option<(u64, u64, BitPlaneMatrix)>> = const { RefCell::new(None) };
}
