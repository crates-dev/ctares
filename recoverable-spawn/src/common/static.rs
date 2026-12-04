use super::*;

/// One-time guard ensuring the process-wide silent panic hook is installed once.
pub(crate) static SILENT_PANIC_HOOK: Once = Once::new();

/// Fast-path atomic flag avoiding `Once` checks once the silent panic hook is installed.
pub(crate) static SILENT_PANIC_HOOK_READY: AtomicBool = AtomicBool::new(false);
