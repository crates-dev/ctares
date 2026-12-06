use super::*;

/// Internal lifetime-erased `TypeId` helper enabling zero-allocation specialization on `T: ToString`.
pub(crate) trait NonStaticTypeId {
    /// Returns the `TypeId` of the lifetime-erased carrier type.
    ///
    /// # Returns
    ///
    /// - `TypeId` - Compiler-assigned type identifier.
    fn non_static_type_id(&self) -> TypeId
    where
        Self: 'static;
}
