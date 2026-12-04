use super::*;

/// Construction helper for `CatchUnwindFuture`.
impl<F> CatchUnwindFuture<F> {
    /// Wraps a future so polls and drops are guarded by `catch_unwind`.
    ///
    /// # Arguments
    ///
    /// - `F` - The future to wrap.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped panic-catching future.
    #[inline(always)]
    pub(crate) fn new(future: F) -> Self {
        Self(ManuallyDrop::new(future), false)
    }
}

/// Future implementation polling the inner future inside a panic boundary.
impl<F> Future for CatchUnwindFuture<F>
where
    F: Future,
{
    type Output = Result<F::Output, Box<dyn Any + Send>>;

    /// Polls the inner future while catching any unwinding panic.
    ///
    /// # Arguments
    ///
    /// - `Pin<&mut Self>` - Pinned mutable reference to this wrapper.
    /// - `&mut Context<'_>` - Asynchronous task context.
    ///
    /// # Returns
    ///
    /// - `Poll<Self::Output>` - Pending, Ready(Ok(output)), or Ready(Err(panic_payload)).
    #[inline(always)]
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this: &mut Self = unsafe { self.get_unchecked_mut() };
        let inner: Pin<&mut F> = unsafe { Pin::new_unchecked(&mut *this.0) };
        match catch_unwind(AssertUnwindSafe(|| inner.poll(cx))) {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(output)) => {
                this.1 = true;
                if mem::needs_drop::<F>() {
                    match catch_unwind(AssertUnwindSafe(|| unsafe {
                        ManuallyDrop::drop(&mut this.0);
                    })) {
                        Ok(()) => Poll::Ready(Ok(output)),
                        Err(payload) => Poll::Ready(Err(payload)),
                    }
                } else {
                    Poll::Ready(Ok(output))
                }
            }
            Err(payload) => {
                this.1 = true;
                if mem::needs_drop::<F>() {
                    let _: Result<(), Box<dyn Any + Send>> =
                        catch_unwind(AssertUnwindSafe(|| unsafe {
                            ManuallyDrop::drop(&mut this.0);
                        }));
                }
                Poll::Ready(Err(payload))
            }
        }
    }
}

/// Ensures cancelled futures are dropped in place without propagating drop panics.
impl<F> Drop for CatchUnwindFuture<F> {
    /// Drops the inner future if it was not already dropped upon completion.
    #[inline(always)]
    fn drop(&mut self) {
        if !self.1 {
            self.1 = true;
            if mem::needs_drop::<F>() {
                let _: Result<(), Box<dyn Any + Send>> =
                    catch_unwind(AssertUnwindSafe(|| unsafe {
                        ManuallyDrop::drop(&mut self.0);
                    }));
            }
        }
    }
}
