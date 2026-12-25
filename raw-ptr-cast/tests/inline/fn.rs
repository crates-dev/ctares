use super::*;

struct ReadyFuture {
    value: usize,
    drops: Arc<AtomicUsize>,
}

impl Future for ReadyFuture {
    type Output = usize;

    fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> {
        Poll::Ready(self.value)
    }
}

impl Drop for ReadyFuture {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}

#[repr(align(32))]
struct OverAligned {
    _data: [u8; 32],
}

#[test]
fn inline_storage_and_drop_guard_lifecycle() {
    assert_eq!(
        InlineStorage::<4>::capacity_bytes(),
        mem::size_of::<[usize; 4]>()
    );
    assert!(InlineStorage::<4>::fits::<ReadyFuture>());
    assert!(!InlineStorage::<1>::fits::<[usize; 8]>());
    assert!(!InlineStorage::<16>::fits::<OverAligned>());
    assert!(InlineStorage::<4>::fits_in_bytes::<u64>(16));
    assert!(!InlineStorage::<4>::fits_in_bytes::<[u64; 8]>(16));
    assert!(!InlineStorage::<4>::fits_in_bytes::<OverAligned>(64));
    let drops: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut storage: InlineStorage<8> = InlineStorage::uninit();
    let ptr: RawPtr<ReadyFuture> = unsafe {
        storage.write_in_place(ReadyFuture {
            value: 55,
            drops: Arc::clone(&drops),
        })
    };
    let guard: InlineDropGuard<ReadyFuture> = unsafe { InlineDropGuard::new(ptr) };
    assert_eq!(guard.as_ptr(), ptr);
    let waker: Waker = Waker::noop().clone();
    let mut cx: Context<'_> = Context::from_waker(&waker);
    let polled: Poll<usize> = unsafe {
        InlineStorage::<8>::poll_in_place::<ReadyFuture>(storage.as_mut_bytes_ptr(), &mut cx)
    };
    assert_eq!(polled, Poll::Ready(55));
    drop(guard);
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    let ptr2: RawPtr<ReadyFuture> = unsafe {
        storage.write_in_place(ReadyFuture {
            value: 88,
            drops: Arc::clone(&drops),
        })
    };
    let guard2: InlineDropGuard<ReadyFuture> = unsafe { InlineDropGuard::new(ptr2) };
    guard2.disarm();
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    unsafe {
        InlineStorage::<8>::drop_in_place::<ReadyFuture>(storage.as_mut_bytes_ptr());
    }
    assert_eq!(drops.load(Ordering::SeqCst), 2);
}

#[test]
fn inline_value_safe_lifecycle_and_overflow_rejection() {
    let drops: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    {
        let mut val: InlineValue<ReadyFuture, 8> = InlineValue::try_new(ReadyFuture {
            value: 11,
            drops: Arc::clone(&drops),
        })
        .ok()
        .unwrap();
        assert_eq!(val.as_ref().value, 11);
        val.as_mut().value = 22;
        assert_eq!(val.as_ref().value, 22);
    }
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    let val2: InlineValue<ReadyFuture, 8> = InlineValue::try_new(ReadyFuture {
        value: 33,
        drops: Arc::clone(&drops),
    })
    .ok()
    .unwrap();
    let owned: ReadyFuture = val2.into_inner();
    assert_eq!(owned.value, 33);
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    drop(owned);
    assert_eq!(drops.load(Ordering::SeqCst), 2);
    let too_big: Result<InlineValue<[usize; 8], 1>, [usize; 8]> = InlineValue::try_new([7usize; 8]);
    assert!(too_big.is_err());
    let over_aligned: Result<InlineValue<OverAligned, 16>, OverAligned> =
        InlineValue::try_new(OverAligned { _data: [0u8; 32] });
    assert!(over_aligned.is_err());
}
