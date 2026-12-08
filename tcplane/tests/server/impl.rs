use super::*;

impl ServerHook for GreetingHandler {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let _: () = ctx.send("Hello from GreetingHandler!").await;
    }
}

impl ServerHook for EchoHandler {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let request: Vec<u8> = ctx.get_request().await;
        let response: String = format!("Echo: {request:?}");
        let _: () = ctx.send(response).await;
    }
}

impl ServerHook for PanicHandler {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let _: () = ctx.send("Panic occurred!").await;
    }
}

impl ServerHook for ErrorHandler {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        if let Some(error) = ctx.try_get_data::<String, _>("error").await {
            eprintln!("{error}");
            let _: Result<(), Error> = Write::flush(&mut stderr());
        }
    }
}

impl ServerHook for InlineEchoHandler {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let req: Vec<u8> = ctx.get_request().await;
        if req == b"attr" {
            let _: &Context = ctx.set_data("k", 1u8).await;
        } else if req == b"retain" {
            *RETAINED_CTX.lock().unwrap() = Some(ctx.clone());
        } else if req == b"release" {
            *RETAINED_CTX.lock().unwrap() = None;
        }
        let mut resp: Vec<u8> = b"ok:".to_vec();
        resp.extend_from_slice(&req);
        let _: Result<(), ResponseError> = ctx.try_send(resp).await;
        let _: Result<(), ResponseError> = ctx.try_shutdown().await;
    }
}

impl ServerHook for PendingEchoHandler {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        yield_now().await;
        let req: Vec<u8> = ctx.get_request().await;
        let _: Result<(), ResponseError> = ctx.try_send(req).await;
        let _: Result<(), ResponseError> = ctx.try_shutdown().await;
    }
}

impl ServerHook for PanickingHook {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, _: &Context) {
        panic!("intentional hook panic");
    }
}

impl ServerHook for BlockingInlineHook {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let req: Vec<u8> = ctx.get_request().await;
        if req == b"hold" {
            thread::sleep(Duration::from_millis(40));
        }
        let _: Result<(), ResponseError> = ctx.try_send(b"done").await;
        let _: Result<(), ResponseError> = ctx.try_shutdown().await;
    }
}

impl ServerHook for SelfShutdownHook {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let ctrl_opt: Option<ServerControlHook> = SHUTDOWN_CONTROL.lock().unwrap().take();
        if let Some(ctrl) = ctrl_opt {
            ctrl.shutdown().await;
        }
        let _: Result<(), ResponseError> = ctx.try_send(b"bye").await;
        let _: Result<(), ResponseError> = ctx.try_shutdown().await;
    }
}

impl ServerHook for ForeverPendingHook {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, _: &Context) {
        pending::<()>().await;
    }
}

impl ServerHook for ReadErrCounterHook {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        if ctx.try_get_data::<String, _>("error").await.is_some() {
            READ_ERR_HITS.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl ServerHook for PanicCounterHook {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        PANIC_HANDLER_HITS.fetch_add(1, Ordering::Relaxed);
        let _: Result<(), ResponseError> = ctx.try_send(b"recovered").await;
        let _: Result<(), ResponseError> = ctx.try_shutdown().await;
    }
}

impl ServerHook for SecondHook {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        SECOND_HOOK_HITS.fetch_add(1, Ordering::Relaxed);
        let _: Result<(), ResponseError> = ctx.try_send(b"second").await;
        let _: Result<(), ResponseError> = ctx.try_shutdown().await;
    }
}
