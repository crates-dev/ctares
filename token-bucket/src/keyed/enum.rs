use super::*;

/// Unified rate-limiting algorithm policy applied to every key in a `KeyedRateLimiter`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RateLimitPolicy {
    /// Generic Cell Rate Algorithm (smooth leaky-bucket arrival scheduling).
    Gcra(GcraConfig),
    /// Lock-free packed fixed-window counter.
    FixedWindow(FixedWindowConfig),
    /// Lock-free packed token bucket with discrete or smooth refill steps.
    TokenBucket(TokenBucketConfig),
}

/// Internal inline-or-heap UTF-8 representation backing [`InlineKey`].
#[derive(Clone)]
pub(crate) enum InlineKeyRepr {
    /// Stack-inline UTF-8 bytes (`len <= INLINE_KEY_CAP`) eliminating heap pointer chases.
    Inline {
        /// Active UTF-8 byte length in `0..=INLINE_KEY_CAP`.
        len: u8,
        /// Zero-padded inline UTF-8 storage.
        bytes: [u8; INLINE_KEY_CAP],
    },
    /// Heap-allocated UTF-8 string fallback for keys exceeding `INLINE_KEY_CAP` bytes.
    Heap(Box<str>),
}
