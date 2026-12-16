use super::*;

/// Namespace for panic-safe asynchronous task execution helpers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AsyncRecoverableSpawn;

/// Inline panic-catching future wrapper that avoids spawning a Tokio task on the happy path.
pub(crate) struct CatchUnwindFuture<F>(
    /// The wrapped future dropped in place inside a panic boundary.
    pub(crate) ManuallyDrop<F>,
    /// Tracks whether the inner future has already been dropped.
    pub(crate) bool,
);
