use super::*;

/// Factory methods for creating TCP handlers and server hooks.
impl HandlerFactory {
    /// Creates a handler function from an async function.
    ///
    /// # Arguments
    ///
    /// - `F` - The async function to wrap, satisfying `Fn(Context) -> Fut` where
    ///   `Fut: Future<Output = ()> + Send + 'static`.
    ///
    /// # Returns
    ///
    /// - `HandlerFunc` - A boxed handler function.
    pub fn handler_fn<F, Fut>(func: F) -> HandlerFunc
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        Box::new(move |ctx: Context| Box::pin(func(ctx)))
    }

    /// Creates a server hook handler factory from a type implementing `ServerHook`.
    ///
    /// # Returns
    ///
    /// - `ServerHookHandler` - A boxed handler function.
    pub fn server_hook_factory<H>() -> ServerHookHandler
    where
        H: ServerHook,
    {
        Arc::new(|ctx: Context| {
            Box::pin(async move {
                let hook: H = H::new(&ctx).await;
                hook.handle(&ctx).await;
            })
        })
    }
}

/// Implements [`ServerHook`] for [`DefaultHook`].
impl ServerHook for DefaultHook {
    /// Creates a new `DefaultHook` instance.
    ///
    /// # Arguments
    ///
    /// - `&Context` - The context (unused).
    ///
    /// # Returns
    ///
    /// - `Self` - A new instance of `DefaultHook`.
    async fn new(_: &Context) -> Self {
        Self
    }

    /// Handles the hook execution (no-op).
    ///
    /// # Arguments
    ///
    /// - `&Context` - The context (unused).
    async fn handle(self, _: &Context) {}
}
