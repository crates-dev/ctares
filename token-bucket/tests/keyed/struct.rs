use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct CollidingKey(pub(super) u32);

#[derive(Clone, Debug)]
pub(super) struct BlockingEqKey {
    pub(super) id: u32,
    pub(super) hold: Arc<AtomicBool>,
    pub(super) entered: Arc<AtomicUsize>,
}
