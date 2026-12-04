use super::*;

/// Installs the silent panic hook once per process to avoid repeated global lock contention.
#[inline(always)]
pub(crate) fn ensure_silent_panic_hook() {
    if SILENT_PANIC_HOOK_READY.load(Ordering::Relaxed) {
        return;
    }
    install_silent_panic_hook_slow();
}

/// Cold slow path performing one-time silent panic hook registration.
#[cold]
#[inline(never)]
fn install_silent_panic_hook_slow() {
    SILENT_PANIC_HOOK.call_once(|| {
        set_hook(Box::new(|_: &PanicHookInfo<'_>| {}));
        SILENT_PANIC_HOOK_READY.store(true, Ordering::Release);
    });
}

/// Borrows a panic payload as a string slice without allocating for `&str` and `String` payloads.
///
/// # Arguments
///
/// - `&(dyn Any + Send)` - The captured panic payload.
///
/// # Returns
///
/// - `Cow<'_, str>` - Borrowed message for string payloads or formatted debug output otherwise.
#[inline(always)]
pub(crate) fn spawn_error_as_str(err: &(dyn Any + Send)) -> Cow<'_, str> {
    if let Some(str_slice) = err.downcast_ref::<&str>() {
        return Cow::Borrowed(str_slice);
    }
    if let Some(string) = err.downcast_ref::<String>() {
        return Cow::Borrowed(string.as_str());
    }
    Cow::Owned(format!("{err:?}"))
}
