/// Result of attempting a direct biased-owner burst send before falling back to staged chunks.
pub(crate) type DirectBurstResult<K, T> = Result<(usize, Option<(K, T)>), (T, T)>;
