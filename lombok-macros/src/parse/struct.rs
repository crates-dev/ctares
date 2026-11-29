use super::*;

/// Lightweight derive header containing only item identifier and generics,
/// skipping all outer attributes and struct or enum bodies in O(1).
pub(crate) struct ItemHeader {
    /// Name of the item being derived for.
    pub(crate) ident: Ident,
    /// Generic parameters and optional `where` clause of the item.
    pub(crate) generics: Generics,
}
