/// Epistemic provenance status of a neocortical [`SemanticFact`](crate::SemanticFact).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum FactStatus {
    /// Directly observed fact not yet promoted by offline consolidation.
    #[default]
    Observed,
    /// Fact reinforced and promoted during sleep consolidation.
    Consolidated,
    /// Novel candidate fact inferred by an induced Horn rule.
    Hypothesis,
}
