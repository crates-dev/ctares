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
