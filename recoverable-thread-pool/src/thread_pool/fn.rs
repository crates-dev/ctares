use super::*;

/// Advances a non-zero xorshift64 PRNG state for randomized 2-choice work stealing.
///
/// # Arguments
///
/// - `&mut u64` - Mutable per-worker PRNG state.
///
/// # Returns
///
/// - `u64` - Next pseudo-random 64-bit word.
#[inline(always)]
pub(crate) fn next_steal_rand(state: &mut u64) -> u64 {
    let mut x: u64 = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

/// Acquires a boolean spin-flag using test-and-test-and-set to avoid cache-line invalidation storms.
///
/// # Arguments
///
/// - `&AtomicBool` - Spin-flag to acquire.
#[inline(always)]
pub(crate) fn acquire_flag(flag: &AtomicBool) {
    if flag.swap(true, Ordering::Acquire) {
        acquire_flag_slow(flag);
    }
}

/// Cold TTAS backoff loop when [`acquire_flag`] encounters contention.
///
/// # Arguments
///
/// - `&AtomicBool` - Contended spin-flag.
#[cold]
#[inline(never)]
fn acquire_flag_slow(flag: &AtomicBool) {
    let mut spins: u32 = 0;
    loop {
        while flag.load(Ordering::Relaxed) {
            if spins < 32 {
                spin_loop();
                spins += 1;
            } else {
                thread::yield_now();
            }
        }
        if !flag.swap(true, Ordering::Acquire) {
            return;
        }
    }
}

/// Attempts to acquire a boolean spin-flag once without spinning, returning `true` on success.
///
/// # Arguments
///
/// - `&AtomicBool` - Spin-flag to try acquiring.
///
/// # Returns
///
/// - `bool` - `true` when the flag was acquired, `false` if already held.
#[inline(always)]
pub(crate) fn try_acquire_flag(flag: &AtomicBool) -> bool {
    !flag.swap(true, Ordering::Acquire)
}

/// Releases a cold boolean spin-flag with `Release` ordering.
///
/// # Arguments
///
/// - `&AtomicBool` - Spin-flag to release.
#[inline(always)]
pub(crate) fn release_flag(flag: &AtomicBool) {
    flag.store(false, Ordering::Release);
}

/// Invokes or drops an inline task stored directly in `storage`.
///
/// Worker loops wrap drained batches in an amortized `catch_unwind` frame so non-panicking
/// tasks execute without per-task unwind setup.
///
/// # Arguments
///
/// - `*mut u8` - Pointer to the inline closure storage.
/// - `bool` - `true` to invoke the closure, `false` to drop it without running.
pub(crate) unsafe fn invoke_inline_task<F>(storage: *mut u8, execute: bool)
where
    F: RecoverableFunction,
{
    let job: F = unsafe { ptr::read(storage.cast::<F>()) };
    if execute {
        job();
    }
}

/// Invokes or drops a boxed task stored as a raw pointer in `storage`.
///
/// # Arguments
///
/// - `*mut u8` - Pointer to the inline storage holding `*mut F`.
/// - `bool` - `true` to invoke the boxed closure, `false` to drop it without running.
pub(crate) unsafe fn invoke_boxed_task<F>(storage: *mut u8, execute: bool)
where
    F: RecoverableFunction,
{
    let raw: *mut F = unsafe { ptr::read(storage.cast::<*mut F>()) };
    let job: Box<F> = unsafe { Box::from_raw(raw) };
    if execute {
        (*job)();
    }
}

/// Executes or drops a chunk of homogeneous unguarded tasks stored inline as `Vec<F>`.
///
/// Amortizes indirect dispatch and `catch_unwind` across the entire chunk while resuming
/// immediately at the next task if any individual closure unwinds.
///
/// # Arguments
///
/// - `*mut u8` - Pointer to the inline `Vec<F>` storage.
/// - `bool` - `true` to execute all tasks in the chunk, `false` to drop them without running.
pub(crate) unsafe fn invoke_chunk_raw<F>(storage: *mut u8, execute: bool)
where
    F: RecoverableFunction,
{
    let mut jobs: Vec<F> = unsafe { ptr::read(storage.cast::<Vec<F>>()) };
    if !execute {
        return;
    }
    let len: usize = jobs.len();
    let base: *mut F = jobs.as_mut_ptr();
    unsafe {
        jobs.set_len(0);
    }
    let mut idx: usize = 0;
    loop {
        let res: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(|| {
            let start_cur: usize = idx;
            let mut guard: ResumeIndexGuard<'_> = ResumeIndexGuard {
                out: &mut idx,
                cur: start_cur,
            };
            let mut cur: usize = start_cur;
            while cur + 3 < len {
                guard.cur = cur + 1;
                let j0: F = unsafe { ptr::read(base.add(cur)) };
                j0();
                guard.cur = cur + 2;
                let j1: F = unsafe { ptr::read(base.add(cur + 1)) };
                j1();
                guard.cur = cur + 3;
                let j2: F = unsafe { ptr::read(base.add(cur + 2)) };
                j2();
                guard.cur = cur + 4;
                let j3: F = unsafe { ptr::read(base.add(cur + 3)) };
                j3();
                cur += 4;
            }
            while cur < len {
                guard.cur = cur + 1;
                let job: F = unsafe { ptr::read(base.add(cur)) };
                job();
                cur += 1;
            }
        }));
        if res.is_ok() {
            break;
        }
    }
}

/// Returns the cached current-thread Tokio runtime, initializing it once on first async job.
///
/// # Arguments
///
/// - `&OnceCell<Runtime>` - Thread-local cell storing the worker's cached runtime.
///
/// # Returns
///
/// - `Option<&Runtime>` - Borrowed runtime reference if available.
fn get_or_create_worker_runtime(cell: &OnceCell<Runtime>) -> Option<&Runtime> {
    if let Some(runtime) = cell.get() {
        return Some(runtime);
    }
    Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()
        .map(|runtime: Runtime| cell.get_or_init(|| runtime))
}

/// Drives an async future to completion on the calling worker thread's cached Tokio runtime.
///
/// # Arguments
///
/// - `F` - The future to execute on the worker's cached runtime.
#[inline(always)]
pub(crate) fn block_on_worker_runtime<F, R>(future: F)
where
    F: Future<Output = R>,
{
    WORKER_RUNTIME.with(|cell: &OnceCell<Runtime>| {
        let _: Option<R> =
            get_or_create_worker_runtime(cell).map(|runtime: &Runtime| runtime.block_on(future));
    });
}
