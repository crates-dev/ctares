use super::*;

/// Inherent implementation of [`FuncTypeFlags`].
impl FuncTypeFlags {
    /// Inserts `func_type` into the bitmask set.
    ///
    /// # Arguments
    ///
    /// - `FuncType` - The function type flag to set.
    #[inline(always)]
    pub(crate) fn insert(&mut self, func_type: FuncType) {
        self.0 |= func_type.bit();
    }

    /// Checks whether `func_type` is present in the bitmask set.
    ///
    /// # Arguments
    ///
    /// - `FuncType` - The function type flag to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the bit is set.
    #[inline(always)]
    pub(crate) fn contains(&self, func_type: FuncType) -> bool {
        (self.0 & func_type.bit()) != 0
    }

    /// Merges all flags from `other` into `self`.
    ///
    /// # Arguments
    ///
    /// - `FuncTypeFlags` - Other flag set to union into `self`.
    #[inline(always)]
    pub(crate) fn union_with(&mut self, other: FuncTypeFlags) {
        self.0 |= other.0;
    }
}
