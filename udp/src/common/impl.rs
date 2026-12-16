use super::*;

/// Shared synchronization lock wrapper helpers for [`LockUtils`].
impl LockUtils {
    /// Helper function to wrap data in an `Arc<RwLock<T>>`.
    ///
    /// # Arguments
    ///
    /// - `T` - The data to wrap.
    ///
    /// # Returns
    ///
    /// - `Arc<RwLock<T>>` - The wrapped data.
    #[inline(always)]
    pub fn arc_rwlock<T>(data: T) -> Arc<RwLock<T>> {
        Arc::new(RwLock::new(data))
    }
}
