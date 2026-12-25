use super::*;

/// Coordinate tuple `(start_line, start_col, end_line, end_col)` uniquely identifying a coverage span.
pub(crate) type CoverageSpanKey = (usize, usize, usize, usize);

/// Fast non-cryptographic hash map keyed by [`CoverageSpanKey`].
pub(crate) type SpanHashMap<V> = HashMap<CoverageSpanKey, V, BuildHasherDefault<SpanHasher>>;

/// Pair of raw JSON object slice vectors for `data[].files[]` and `data[].functions[]`.
pub(crate) type JsonSpanPair<'a> = (Vec<&'a [u8]>, Vec<&'a [u8]>);
