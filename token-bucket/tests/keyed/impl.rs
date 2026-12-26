use super::*;

impl Hash for CollidingKey {
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        if self.0 < 10_000 {
            state.write_u64(0);
        } else {
            state.write_u64(u64::from(self.0));
        }
    }
}

impl Hash for BlockingEqKey {
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        state.write_u64(0);
    }
}

impl PartialEq for BlockingEqKey {
    fn eq(&self, other: &Self) -> bool {
        if self.hold.load(Ordering::Acquire) {
            let _: usize = self.entered.fetch_add(1, Ordering::AcqRel);
            while self.hold.load(Ordering::Acquire) {
                thread::yield_now();
            }
        }
        self.id == other.id
    }
}

impl Eq for BlockingEqKey {}
