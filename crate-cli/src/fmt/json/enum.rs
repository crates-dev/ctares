/// Compact stack-allocated AST node for the Prettier-compatible standard JSON fast path.
#[derive(Clone, Copy)]
pub(crate) enum FastJsonNode {
    /// Primitive scalar byte slice `(start, end)` in the source buffer.
    Scalar(u32, u32),
    /// Primitive-only array slice `(first_item, count, flat_len)` in the item pool.
    Array(u16, u16, u32),
    /// Object entry slice `(first_entry, count, flat_len, force_break)` in the entry pool.
    Object(u16, u16, u32, bool),
}
