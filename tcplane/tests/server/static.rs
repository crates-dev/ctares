use super::*;

pub(crate) static SHUTDOWN_CONTROL: Mutex<Option<ServerControlHook>> = Mutex::new(None);
pub(crate) static RETAINED_CTX: Mutex<Option<Context>> = Mutex::new(None);
pub(crate) static READ_ERR_HITS: AtomicUsize = AtomicUsize::new(0);
pub(crate) static PANIC_HANDLER_HITS: AtomicUsize = AtomicUsize::new(0);
pub(crate) static SECOND_HOOK_HITS: AtomicUsize = AtomicUsize::new(0);
