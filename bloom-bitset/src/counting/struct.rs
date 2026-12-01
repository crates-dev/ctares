/// A 4-bit saturating Counting Bloom filter supporting insertion, membership queries, and deletion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CountingBloomFilter {
    /// Packed 4-bit counters (two counters per byte).
    pub(crate) nibbles: Vec<u8>,
    /// Total number of 4-bit counter slots.
    pub(crate) slot_count: usize,
    /// Number of hash probes per element (`1..=16`).
    pub(crate) hash_count: u32,
}
