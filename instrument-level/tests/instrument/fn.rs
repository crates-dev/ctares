use super::*;

#[instrument_trace]
fn traced_add(a: i32, b: i32) -> i32 {
    a + b
}

#[instrument_trace]
extern "Rust" fn traced_extern(a: i32) -> i32 {
    a + 1
}

#[instrument_trace]
async fn traced_async(a: i32) -> i32 {
    a + 2
}

#[instrument_trace(name = "custom_trace_span")]
fn traced_named(a: i32) -> i32 {
    a + 3
}

#[instrument_debug(skip(secret))]
fn debug_with_skip(x: i32, secret: &str) -> usize {
    x as usize + secret.len()
}

#[instrument_info(name = "custom_info_span")]
fn info_named(v: u64) -> u64 {
    v * 2
}

#[instrument_warn]
fn warn_fn(flag: bool) -> bool {
    !flag
}

#[instrument_error(skip_all)]
fn error_skip_all(v: &str) -> usize {
    v.len()
}

#[test]
fn test_all_instrument_levels() {
    let sum: i32 = traced_add(3, 4);
    assert_eq!(sum, 7);
    let skipped: usize = debug_with_skip(2, "abc");
    assert_eq!(skipped, 5);
    let doubled: u64 = info_named(21);
    assert_eq!(doubled, 42);
    let flipped: bool = warn_fn(false);
    assert!(flipped);
    let len: usize = error_skip_all("hello");
    assert_eq!(len, 5);
    assert_eq!(traced_extern(4), 5);
    assert_eq!(traced_named(4), 7);
    let mut fut: Pin<Box<dyn Future<Output = i32>>> = Box::pin(traced_async(4));
    let mut cx: Context<'_> = Context::from_waker(Waker::noop());
    let poll_val: Poll<i32> = fut.as_mut().poll(&mut cx);
    assert_eq!(poll_val, Poll::Ready(6));
}
