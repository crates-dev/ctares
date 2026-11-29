use super::*;

/// A type alias for a handler function.
///
/// This type represents a boxed async function that processes a context.
pub type HandlerFunc =
    Box<dyn Fn(Context) -> Pin<Box<dyn Future<Output = ()> + Send + 'static>> + Send + Sync>;
