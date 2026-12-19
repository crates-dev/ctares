use super::*;

/// Pluggable thread-safe accelerator contract for optional GPU-backed batch SDR overlap queries.
pub trait SdrAccelerator: Send + Sync {
    /// Returns `true` when the underlying accelerator backend is present and ready to accept work.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether GPU dispatch is currently available.
    fn is_available(&self) -> bool;

    /// Returns `true` when the accelerator holds a synchronized copy of `index` at `revision`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current [`InvertedBitIndex::get_revision`] mutation counter.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the index corpus is already resident on the accelerator.
    fn is_resident(&self, revision: u64) -> bool;

    /// Computes exact per-query overlap hits meeting `min_overlap`, or returns `None` to trigger CPU fallback.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index (enables resident backends to skip rebuilding bit-planes).
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum shared active-bit overlap threshold.
    ///
    /// # Returns
    ///
    /// - `Option<Vec<Vec<BitOverlap>>>` - One hit list per query (sorted deterministically by the caller), or `None` on fallback.
    fn query_batch(
        &self,
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
    ) -> Option<Vec<Vec<BitOverlap>>>;
}
