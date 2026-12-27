use super::*;

/// Mutable extraction state `(depth, vals, seen, remaining)` shared across scalar JSON range scans.
pub(crate) type JsonMultiExtractState<'a, 'b> = (
    &'b mut usize,
    &'b mut [Option<&'a str>; 3],
    &'b mut [bool; 3],
    &'b mut usize,
);
