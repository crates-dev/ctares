use super::*;

/// Stateless double-hashing helpers for [`BloomHasher`].
impl BloomHasher {
    /// Computes two independent 64-bit digests for any [`Hash`] key.
    ///
    /// # Arguments
    ///
    /// - `&K` - Key reference implementing [`Hash`].
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Two independent 64-bit hashes.
    #[inline(always)]
    pub fn hash_key_pair<K>(key: &K) -> (u64, u64)
    where
        K: Hash + ?Sized,
    {
        let mut hasher: DefaultHasher = DefaultHasher::new();
        key.hash(&mut hasher);
        let raw: u64 = hasher.finish();
        (mix64(raw), mix64(raw ^ SECOND_SEED))
    }
}
