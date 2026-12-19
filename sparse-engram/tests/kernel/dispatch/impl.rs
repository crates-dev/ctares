use super::*;

impl MockAccelerator {
    pub(super) fn new(available: bool, resident_rev: Option<u64>, mode: MockMode) -> Self {
        Self {
            available,
            resident_rev,
            mode,
            resident_calls: AtomicU64::new(0),
            query_calls: AtomicU64::new(0),
            last_min_overlap: AtomicU64::new(0),
            custom_rows: Vec::new(),
        }
    }

    pub(super) fn with_rows(resident_rev: u64, custom_rows: Vec<Vec<BitOverlap>>) -> Self {
        Self {
            available: true,
            resident_rev: Some(resident_rev),
            mode: MockMode::Custom,
            resident_calls: AtomicU64::new(0),
            query_calls: AtomicU64::new(0),
            last_min_overlap: AtomicU64::new(0),
            custom_rows,
        }
    }
}

impl SdrAccelerator for MockAccelerator {
    fn is_available(&self) -> bool {
        self.available
    }

    fn is_resident(&self, index: &InvertedBitIndex) -> bool {
        let _: u64 = self.resident_calls.fetch_add(1, Ordering::Relaxed);
        self.resident_rev == Some(index.get_revision())
    }

    fn query_batch(
        &self,
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
    ) -> Option<Vec<Vec<BitOverlap>>> {
        let _: u64 = self.query_calls.fetch_add(1, Ordering::Relaxed);
        self.last_min_overlap
            .store(min_overlap as u64, Ordering::Relaxed);
        match self.mode {
            MockMode::FallbackNone => None,
            MockMode::WrongLen => Some(Vec::new()),
            MockMode::Custom => Some(self.custom_rows.clone()),
            MockMode::Unsorted => {
                let threshold: u32 = min_overlap.max(1) as u32;
                let mut rows: Vec<Vec<BitOverlap>> = Vec::with_capacity(queries.len());
                for query in queries {
                    let mut hits: Vec<BitOverlap> = index.query_overlaps_min(query, threshold);
                    hits.reverse();
                    rows.push(hits);
                }
                Some(rows)
            }
        }
    }
}
