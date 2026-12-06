/// Coordinate tuple `(start_line, start_col, end_line, end_col)` uniquely identifying a coverage span.
pub(crate) type CoverageSpanKey = (usize, usize, usize, usize);
