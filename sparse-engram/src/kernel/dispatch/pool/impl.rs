use super::*;

#[cfg(not(target_arch = "wasm32"))]
unsafe impl Send for WorkerPoolShared {}

#[cfg(not(target_arch = "wasm32"))]
unsafe impl Sync for WorkerPoolShared {}

/// Release guard for `PoolDispatchGuard`.
#[cfg(not(target_arch = "wasm32"))]
/// Implements [`Drop`] for [`PoolDispatchGuard`].
impl Drop for PoolDispatchGuard<'_> {
    /// Releases the exclusive pool dispatch flag with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { busy }: &mut Self = self;
        busy.store(false, Ordering::Release);
    }
}

/// Persistent spin-then-park batch execution helpers for [`WorkerPoolShared`].
#[cfg(not(target_arch = "wasm32"))]
/// Inherent implementation of [`WorkerPoolShared`].
impl WorkerPoolShared {
    /// Executes chunk `chunk_idx` of `job` directly into its disjoint output slice.
    ///
    /// # Arguments
    ///
    /// - `&BatchDispatchJob` - Active borrowed job descriptor.
    /// - `usize` - Zero-based chunk index (`0` = caller thread, `1..active_workers` = pool workers).
    #[inline]
    unsafe fn run_chunk(job: &BatchDispatchJob, chunk_idx: usize) {
        let start: usize = chunk_idx * job.chunk_len;
        let end: usize = (start + job.chunk_len).min(job.queries_len);
        let slice_len: usize = end - start;
        // SAFETY: Caller keeps `index`, `matrix`, `queries`, and `out` alive until `remaining == 0`, and each `chunk_idx` owns a disjoint `[start..end)` subslice.
        let q_chunk: &[&Sdr] =
            unsafe { from_raw_parts((job.queries_ptr as *const &Sdr).add(start), slice_len) };
        let out_chunk: &mut [Vec<BitOverlap>] = unsafe {
            from_raw_parts_mut((job.out_ptr as *mut Vec<BitOverlap>).add(start), slice_len)
        };
        if job.matrix_ptr != 0 {
            let matrix: &BitPlaneMatrix = unsafe { &*(job.matrix_ptr as *const BitPlaneMatrix) };
            matrix.query_overlaps_batch_swar_into(q_chunk, job.clamped_min, job.top_k, out_chunk);
        } else {
            let index: &InvertedBitIndex = unsafe { &*(job.index_ptr as *const InvertedBitIndex) };
            let mut scratch: DenseScratch = DenseScratch::default();
            for (slot, query) in out_chunk.iter_mut().zip(q_chunk.iter()) {
                *slot = index.query_top_k_min_with_scratch(
                    query,
                    job.min_overlap,
                    job.top_k,
                    &mut scratch,
                );
            }
        }
    }

    /// Runs the persistent spin-then-park event loop for background worker `slot_idx`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Zero-based background worker slot index (executes chunk `slot_idx + 1`).
    fn worker_loop(&self, slot_idx: usize) {
        let Self {
            remaining, slots, ..
        }: &Self = self;
        let chunk_idx: usize = slot_idx + 1;
        let slot: &WorkerSlot = &slots[slot_idx];
        let epoch: &AtomicU64 = &slot.epoch;
        let park_flag: &AtomicBool = &slot.parked;
        let mut seen_epoch: u64 = 0;
        loop {
            let mut spins: u32 = 0;
            let mut parked_armed: bool = false;
            let mut next_epoch: u64 = epoch.load(Ordering::Acquire);
            while next_epoch == seen_epoch {
                if spins < WORKER_SPIN_LIMIT {
                    spin_loop();
                    spins += 1;
                    next_epoch = epoch.load(Ordering::Acquire);
                } else if !parked_armed {
                    park_flag.store(true, Ordering::SeqCst);
                    parked_armed = true;
                    next_epoch = epoch.load(Ordering::SeqCst);
                } else {
                    park();
                    park_flag.store(false, Ordering::Relaxed);
                    parked_armed = false;
                    spins = 0;
                    next_epoch = epoch.load(Ordering::Acquire);
                }
            }
            park_flag.store(false, Ordering::Relaxed);
            seen_epoch = next_epoch;
            // SAFETY: Observing `slot.epoch` with `Acquire` establishes happens-before with the caller's write to `slot.job`, and the caller never overwrites `slot.job` until after `remaining.fetch_sub(1, Release)` is observed.
            let current_job: BatchDispatchJob = unsafe { *slot.job.get() };
            unsafe {
                Self::run_chunk(&current_job, chunk_idx);
            }
            let _: usize = remaining.fetch_sub(1, Ordering::Release);
        }
    }
}

/// Lazily initialized persistent CPU worker pool implementation for [`CpuBatchWorkerPool`].
#[cfg(not(target_arch = "wasm32"))]
/// Inherent implementation of [`CpuBatchWorkerPool`].
impl CpuBatchWorkerPool {
    /// Returns the process-wide persistent CPU worker pool, spawning background workers once.
    ///
    /// # Returns
    ///
    /// - `&'static Self` - Shared persistent worker pool instance.
    #[inline]
    pub(crate) fn global() -> &'static Self {
        CPU_BATCH_POOL.get_or_init(Self::spawn_default)
    }

    /// Spawns `available_parallelism().saturating_sub(1).max(1)` persistent background workers.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized worker pool.
    fn spawn_default() -> Self {
        let bg_count: usize = thread::available_parallelism()
            .map_or(1, usize::from)
            .saturating_sub(1)
            .max(1);
        let empty_job: BatchDispatchJob = BatchDispatchJob {
            index_ptr: 0,
            matrix_ptr: 0,
            queries_ptr: 0,
            queries_len: 0,
            out_ptr: 0,
            min_overlap: 1,
            clamped_min: 1,
            top_k: None,
            active_workers: 0,
            chunk_len: 1,
        };
        let mut slots_vec: Vec<WorkerSlot> = Vec::with_capacity(bg_count);
        for _ in 0..bg_count {
            slots_vec.push(WorkerSlot {
                epoch: AtomicU64::new(0),
                parked: AtomicBool::new(false),
                job: UnsafeCell::new(empty_job),
            });
        }
        let shared: Arc<WorkerPoolShared> = Arc::new(WorkerPoolShared {
            remaining: AtomicUsize::new(0),
            dispatch_busy: AtomicBool::new(false),
            slots: slots_vec.into_boxed_slice(),
        });
        let mut threads_vec: Vec<Thread> = Vec::with_capacity(bg_count);
        for slot_idx in 0..bg_count {
            let shared_clone: Arc<WorkerPoolShared> = Arc::clone(&shared);
            let builder: Builder = Builder::new().stack_size(WORKER_STACK_BYTES);
            threads_vec.extend(
                builder
                    .spawn(move || {
                        shared_clone.worker_loop(slot_idx);
                    })
                    .ok()
                    .map(|handle: JoinHandle<()>| handle.thread().clone()),
            );
        }
        Self {
            shared,
            threads: threads_vec.into_boxed_slice(),
        }
    }

    /// Dispatches `job` across the caller thread (`chunk 0`) and `active_workers - 1` persistent workers.
    ///
    /// # Arguments
    ///
    /// - `BatchDispatchJob` - Borrowed batch job whose pointers remain valid for the duration of this call.
    pub(crate) fn execute(&self, mut job: BatchDispatchJob) {
        let Self { shared, threads }: &Self = self;
        let max_chunks: usize = threads.len() + 1;
        let total_chunks: usize = job.active_workers.min(max_chunks);
        job.active_workers = total_chunks;
        job.chunk_len = job.queries_len.div_ceil(total_chunks);
        let actual_chunks: usize = job.queries_len.div_ceil(job.chunk_len);
        job.active_workers = actual_chunks;
        let bg_needed: usize = actual_chunks - 1;
        while shared.dispatch_busy.swap(true, Ordering::Acquire) {
            yield_now();
        }
        let _guard: PoolDispatchGuard<'_> = PoolDispatchGuard {
            busy: &shared.dispatch_busy,
        };
        shared.remaining.store(bg_needed, Ordering::Release);
        for idx in 0..bg_needed {
            let slot: &WorkerSlot = &shared.slots[idx];
            // SAFETY: Exclusive `dispatch_busy` guard ensures the prior job completed (`remaining == 0`), so no worker is reading `slot.job`.
            unsafe {
                *slot.job.get() = job;
            }
            let _: u64 = slot.epoch.fetch_add(1, Ordering::SeqCst);
            if slot.parked.load(Ordering::SeqCst) {
                threads[idx].unpark();
            }
        }
        unsafe {
            WorkerPoolShared::run_chunk(&job, 0);
        }
        while shared.remaining.load(Ordering::Acquire) != 0 {
            spin_loop();
        }
    }
}
