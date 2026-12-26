/// Number of 64-bit words per 512-bit (64-byte) CPU cache-line Bloom block.
pub const BLOCK_WORDS: usize = 8;
/// Total bits per cache-line Bloom block (`512`).
pub const BLOCK_BITS: usize = 512;
/// Software prefetch lookahead distance for batched Bloom filter operations.
pub(crate) const BLOOM_BATCH_PREFETCH: usize = 32;
