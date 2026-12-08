use super::*;

impl ServerHook for EchoHandler {
    async fn new(_ctx: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let request: Vec<u8> = ctx.get_request().await;
        let response: String = format!("Echo: {request:?}");
        let _: Result<(), ResponseError> = ctx.send(response).await;
    }
}

impl ServerHook for PanicHandler {
    async fn new(_ctx: &Context) -> Self {
        Self
    }

    async fn handle(self, _ctx: &Context) {
        println!("A task panic occurred");
    }
}

impl ServerHook for PendingEchoHandler {
    async fn new(_ctx: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        yield_now().await;
        let request: Vec<u8> = ctx.get_request().await;
        let _: Result<(), ResponseError> = ctx.send(request).await;
    }
}

impl ServerHook for AttrEchoHandler {
    async fn new(_ctx: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let request: Vec<u8> = ctx.get_request().await;
        if request == b"with_attr" {
            let _: &Context = ctx.set_attribute("tag", "v1".to_owned()).await;
        }
        let _: Result<(), ResponseError> = ctx.send(request).await;
    }
}

impl ServerHook for CloneRetainHandler {
    async fn new(_ctx: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let request: Vec<u8> = ctx.get_request().await;
        if request == b"retain" {
            *RETAINED_CTX.lock().unwrap() = Some(ctx.clone());
        } else {
            *RETAINED_CTX.lock().unwrap() = None;
        }
        let _: Result<(), ResponseError> = ctx.send(request).await;
    }
}

impl ServerHook for AbortingHandler {
    async fn new(_ctx: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let request: Vec<u8> = ctx.get_request().await;
        if request == b"abort" {
            ctx.aborted().await;
            let _: Result<(), ResponseError> = ctx.send(b"aborted").await;
        }
    }
}

impl ServerHook for SecondStageHandler {
    async fn new(_ctx: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        SECOND_STAGE_HITS.fetch_add(1, Ordering::Relaxed);
        let _: Result<(), ResponseError> = ctx.send(b"stage2").await;
    }
}

impl ServerHook for ConnectErrTriggerHandler {
    async fn new(_ctx: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let dead: UdpSocket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let dead_addr: SocketAddr = dead.local_addr().unwrap();
        drop(dead);
        let sock: ArcRwLockUdpSocket = ctx.get_socket().await;
        let guard: RwLockWriteGuard<'_, UdpSocket> = sock.get_write_lock().await;
        let _: Result<(), io::Error> = guard.connect(dead_addr).await;
        let _: Result<usize, io::Error> = guard.send(b"x").await;
        sleep(Duration::from_millis(20)).await;
        drop(guard);
        if let Some(notify) = RECV_ERR_DONE.get() {
            notify.notify_one();
        }
    }
}

impl ServerHook for SelfShutdownHandler {
    async fn new(_ctx: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let hook_opt: Option<ServerControlHook> = SHUTDOWN_CONTROL.lock().unwrap().take();
        if let Some(hook) = hook_opt {
            hook.shutdown().await;
        }
        let _: Result<(), ResponseError> = ctx.send(b"bye").await;
    }
}
