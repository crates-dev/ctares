use super::*;

/// Internal task wrapper distinguishing unguarded user closures from already panic-guarded tasks.
pub(crate) enum PoolTask {
    /// Raw user closure that the worker wraps in `catch_unwind`.
    Raw(Box<dyn RecoverableFunction>),
    /// Closure already handling its own panic recovery internally.
    Guarded(Box<dyn RecoverableFunction>),
}
