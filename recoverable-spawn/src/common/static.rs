use super::*;

/// One-time guard ensuring the process-wide silent panic hook is installed once.
pub(crate) static SILENT_PANIC_HOOK: Once = Once::new();
