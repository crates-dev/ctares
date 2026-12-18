use super::*;

/// Closed-world, deterministic query evaluator enforcing a [`GroundPolicy`] over [`EngramBrain`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, New, PartialEq)]
pub struct GroundedQuery {
    /// Active verification, overlap, confidence, and conflict-margin policy.
    pub(crate) policy: GroundPolicy,
}
