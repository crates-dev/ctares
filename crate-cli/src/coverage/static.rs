use super::*;

/// Monotonic sequence counter disambiguating concurrent temporary LLVM coverage export files.
pub(crate) static COVERAGE_TMP_SEQ: AtomicUsize = AtomicUsize::new(0);
