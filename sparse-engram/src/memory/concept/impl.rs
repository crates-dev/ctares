use super::*;

/// Compares two [`ConceptAssembly`] instances by canonical fields, ignoring derived weight sums.
impl PartialEq for ConceptAssembly {
    /// Returns `true` when all canonical concept fields match, skipping `proto_weight_sum` and `total_weight_sum`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other concept assembly to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether canonical concept state matches.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        (
            self.get_id(),
            self.get_level(),
            self.try_get_label_id(),
            self.get_prototype(),
            self.get_bit_support(),
            self.get_member_count(),
            self.try_get_parent_id(),
            self.get_child_ids(),
            self.get_activation_count(),
            self.get_strength_bps(),
        ) == (
            other.get_id(),
            other.get_level(),
            other.try_get_label_id(),
            other.get_prototype(),
            other.get_bit_support(),
            other.get_member_count(),
            other.try_get_parent_id(),
            other.get_child_ids(),
            other.get_activation_count(),
            other.get_strength_bps(),
        )
    }
}

/// Hashes the canonical fields of [`ConceptAssembly`], ignoring derived weight sums.
impl Hash for ConceptAssembly {
    /// Feeds all canonical concept fields into `state`, matching [`PartialEq`].
    ///
    /// # Arguments
    ///
    /// - `&mut H` - Destination hasher state.
    #[inline(always)]
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        self.get_id().hash(state);
        self.get_level().hash(state);
        self.try_get_label_id().hash(state);
        self.get_prototype().hash(state);
        self.get_bit_support().hash(state);
        self.get_member_count().hash(state);
        self.try_get_parent_id().hash(state);
        self.get_child_ids().hash(state);
        self.get_activation_count().hash(state);
        self.get_strength_bps().hash(state);
    }
}
