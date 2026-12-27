/// Block category tracked by the fast-path CommonMark formatter.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum FastMdBlockKind {
    /// No block emitted yet.
    None,
    /// ATX heading (`# ...`).
    Heading,
    /// Tight unordered list (`- ...`).
    UnorderedList,
    /// Tight ordered list (`1. ...`).
    OrderedList,
    /// GFM pipe table.
    Table,
    /// Top-level fenced code block.
    CodeFence,
    /// Single-line plain ASCII paragraph.
    Paragraph,
}

/// Column alignment in a GFM pipe table.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum FastMdTableAlign {
    /// Default / unspecified alignment (`---`).
    None,
    /// Left alignment (`:---`).
    Left,
    /// Center alignment (`:---:`).
    Center,
    /// Right alignment (`---:`).
    Right,
}
