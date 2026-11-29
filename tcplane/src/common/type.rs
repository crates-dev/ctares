use super::*;

/// A type alias for a hash map with `Arc<dyn Any + Send + Sync>` values.
pub type HashMapArcAnySendSync = HashMap<String, Arc<dyn Any + Send + Sync>>;

/// A type alias for server hook handler function.
pub type ServerHookHandler =
    Arc<dyn Fn(Context) -> Pin<Box<dyn Future<Output = ()> + Send + 'static>> + Send + Sync>;

/// A type alias for the boxed future returned by a server control hook.
pub type ServerControlFuture = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// A type alias for a server control hook closure.
pub type ServerControlHookFn = Arc<dyn Fn() -> ServerControlFuture + Send + Sync>;
