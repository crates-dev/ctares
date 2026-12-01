use super::*;

/// Single 64-byte cache-line-aligned 512-bit Bloom block.
#[repr(align(64))]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct BloomBlock {
    /// Eight 64-bit bitset words totaling 512 bits.
    pub(crate) words: [u64; BLOCK_WORDS],
}

/// Cache-line-blocked Bloom filter where every lookup and insert touches at most one 64-byte cache line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockedBloomFilter {
    /// Vector of 512-bit cache-line-aligned blocks.
    pub(crate) blocks: Vec<BloomBlock>,
    /// Number of hash probes applied inside the selected 512-bit block (`1..=16`).
    pub(crate) hash_count: u32,
}
