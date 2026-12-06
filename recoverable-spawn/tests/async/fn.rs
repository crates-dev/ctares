use super::*;

#[tokio::test]
async fn test_async_recoverable_spawn() {
    let msg: &str = "test";
    let res: Result<(), JoinError> = async_recoverable_spawn(move || async move {
        panic!("{}", msg);
    })
    .await;
    println!("test_async_recoverable_spawn handle res {res:?}");
}

#[tokio::test]
async fn test_async_recoverable_spawn_catch() {
    let msg: &str = "test";
    let res: Result<(), JoinError> = async_recoverable_spawn_catch(
        move || async move {
            panic!("{}", msg);
        },
        move |err: Arc<String>| async move {
            println!("async handle error => {err}");
        },
    )
    .await;
    println!("test_async_recoverable_spawn_catch handle res {res:?}");
}

#[tokio::test]
async fn test_async_recoverable_spawn_catch_finally() {
    let msg: &str = "test";
    let res: Result<(), JoinError> = async_recoverable_spawn_catch_finally(
        move || async move {
            panic!("{}", msg);
        },
        move |err: Arc<String>| async move {
            println!("async handle error => {err}");
            panic!("{}", err);
        },
        move || async move {
            println!("finally");
        },
    )
    .await;
    println!("test_async_recoverable_spawn_catch_finally handle res {res:?}");
}

#[tokio::test]
async fn test_async_success_pre_future_panic_and_catch_unwind_paths() {
    struct ReadyThenPanicDrop;
    impl Future for ReadyThenPanicDrop {
        type Output = ();
        fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
            Poll::Ready(())
        }
    }
    impl Drop for ReadyThenPanicDrop {
        fn drop(&mut self) {
            panic!("drop panic after ready");
        }
    }
    struct PanicOnPollNoDrop;
    impl Future for PanicOnPollNoDrop {
        type Output = ();
        fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
            panic!("poll panic without drop glue");
        }
    }
    struct PendingNoDrop;
    impl Future for PendingNoDrop {
        type Output = ();
        fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
            Poll::Pending
        }
    }
    struct PendingWithDrop(Arc<AtomicBool>);
    impl Future for PendingWithDrop {
        type Output = ();
        fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
            Poll::Pending
        }
    }
    impl Drop for PendingWithDrop {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
    assert!(async_recoverable_spawn(|| ready(())).await.is_ok());
    assert!(
        async_recoverable_spawn(|| async {
            yield_now().await;
        })
        .await
        .is_ok()
    );
    let trigger: bool = true;
    let pre_panic: Result<(), JoinError> = async_recoverable_spawn(move || {
        if trigger {
            panic!("pre-future panic");
        }
        ready(())
    })
    .await;
    assert!(pre_panic.is_err());
    let drop_panic: Result<(), JoinError> = async_recoverable_spawn(|| ReadyThenPanicDrop).await;
    assert!(drop_panic.is_err());
    let no_drop_poll_panic: Result<(), JoinError> =
        async_recoverable_spawn(|| PanicOnPollNoDrop).await;
    assert!(no_drop_poll_panic.is_err());
    let ok_catch: Result<(), JoinError> =
        async_recoverable_spawn_catch(|| ready(()), |_err: Arc<String>| ready(())).await;
    assert!(ok_catch.is_ok());
    let handler_pre_panic: Result<(), JoinError> = async_recoverable_spawn_catch(
        || async {
            panic!("boom");
        },
        move |_err: Arc<String>| {
            if trigger {
                panic!("handler pre-future panic");
            }
            ready(())
        },
    )
    .await;
    assert!(handler_pre_panic.is_err());
    let ok_finally: Result<(), JoinError> = async_recoverable_spawn_catch_finally(
        || ready(()),
        |_err: Arc<String>| ready(()),
        || ready(()),
    )
    .await;
    assert!(ok_finally.is_ok());
    let waker: &'static Waker = Waker::noop();
    let mut cx: Context<'_> = Context::from_waker(waker);
    {
        let mut fut_no_drop: Pin<Box<dyn Future<Output = Result<(), JoinError>>>> =
            Box::pin(async_run_function(|| PendingNoDrop));
        let poll_res: Poll<Result<(), JoinError>> = fut_no_drop.as_mut().poll(&mut cx);
        assert!(poll_res.is_pending());
    }
    let dropped_flag: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let dropped_clone: Arc<AtomicBool> = Arc::clone(&dropped_flag);
    {
        let mut fut_with_drop: Pin<Box<dyn Future<Output = Result<(), JoinError>>>> =
            Box::pin(async_run_function(move || PendingWithDrop(dropped_clone)));
        let poll_res: Poll<Result<(), JoinError>> = fut_with_drop.as_mut().poll(&mut cx);
        assert!(poll_res.is_pending());
    }
    assert!(dropped_flag.load(Ordering::SeqCst));
}
