use super::*;

/// Re-throws a captured panic payload on a spawned Tokio task to produce an authentic `JoinError`.
///
/// # Arguments
///
/// - `Box<dyn Any + Send>` - Captured panic payload.
///
/// # Returns
///
/// - `Result<(), JoinError>` - `Err(JoinError)` wrapping the original panic payload.
#[cold]
#[inline(never)]
pub(crate) async fn spawn_panic_join_error(payload: Box<dyn Any + Send>) -> Result<(), JoinError> {
    spawn(async move {
        resume_unwind(payload);
    })
    .await
}
