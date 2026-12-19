use super::*;

impl SdrAccelerator for NeoMockAccelerator {
    fn is_available(&self) -> bool {
        true
    }

    fn is_resident(&self, _index: &InvertedBitIndex) -> bool {
        true
    }

    fn query_batch(
        &self,
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
    ) -> Option<Vec<Vec<BitOverlap>>> {
        let thr: u32 = min_overlap.max(1) as u32;
        Some(
            queries
                .iter()
                .map(|q: &&Sdr| index.query_overlaps_min(q, thr))
                .collect(),
        )
    }
}
