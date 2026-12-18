/// Compartment kind of a cortical dendritic segment.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SegmentKind {
    /// Lateral contextual segment integrating previous-step cortical cells.
    #[default]
    Distal,
    /// Top-down feedback segment integrating contextual apical SDR bits.
    Apical,
}
