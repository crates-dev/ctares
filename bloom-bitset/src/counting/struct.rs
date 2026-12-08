/// A 4-bit saturating Counting Bloom filter supporting insertion, membership queries, and deletion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CountingBloomFilter {
    /// Packed 4-bit counters (eight counters per `u32` word).
    pub(crate) nibbles: Vec<u32>,
    /// Total number of 4-bit counter slots.
    pub(crate) slot_count: usize,
    /// Bitmask (`slot_count - 1`) when `slot_count` is a power of two, else `0`.
    pub(crate) slot_mask: usize,
    /// Number of 128-nibble (64-byte) cache-line blocks (`slot_count >> 7`) when 128-aligned, else `0`.
    pub(crate) block_count: usize,
    /// Number of hash probes per element (`1..=16`).
    pub(crate) hash_count: u32,
}
