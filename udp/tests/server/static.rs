use super::*;

pub(crate) static RETAINED_CTX: Mutex<Option<Context>> = Mutex::new(None);
pub(crate) static SHUTDOWN_CONTROL: Mutex<Option<ServerControlHook>> = Mutex::new(None);
pub(crate) static SECOND_STAGE_HITS: AtomicUsize = AtomicUsize::new(0);
pub(crate) static RECV_ERR_DONE: OnceLock<Arc<Notify>> = OnceLock::new();
