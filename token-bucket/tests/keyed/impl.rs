use super::*;

impl Hash for CollidingKey {
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        state.write_u64(0);
    }
}
