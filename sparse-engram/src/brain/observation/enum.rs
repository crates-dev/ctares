/// Provenance category identifying which subsystem produced a [`QueryAnswer`](crate::QueryAnswer).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AnswerSource {
    /// Direct match retrieved from hippocampal episodic memory.
    #[default]
    Episode,
    /// Direct one-hop observed or consolidated neocortical semantic fact.
    SemanticFact,
    /// Multi-hop derivation or REM-induced hypothesis fact.
    InferredFact,
    /// Neocortical concept prototype or classifier match.
    Concept,
    /// Next-step predictive readout from the cortex or episodic chain.
    Prediction,
}
