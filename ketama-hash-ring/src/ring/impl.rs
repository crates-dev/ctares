use super::*;

/// Default construction for [`ConsistentHashRing`].
impl<N> Default for ConsistentHashRing<N> {
    /// Creates an empty ring with [`DEFAULT_VIRTUAL_NODES`] virtual nodes per unit weight.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty consistent hash ring.
    fn default() -> Self {
        Self::new(DEFAULT_VIRTUAL_NODES)
    }
}

/// Core ring management and lookup operations for [`ConsistentHashRing`].
impl<N> ConsistentHashRing<N> {
    /// Creates an empty consistent hash ring with `virtual_nodes` virtual slots per unit weight.
    ///
    /// # Arguments
    ///
    /// - `usize` - Virtual nodes per weight unit (clamped to `>= 1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Empty ring.
    pub fn new(virtual_nodes: usize) -> Self {
        Self {
            virtual_nodes: virtual_nodes.max(1),
            node_meta: Vec::new(),
            node_index: HashMap::new(),
            values: Vec::new(),
            ring_hashes: Vec::new(),
            ring_nodes: Vec::new(),
            radix_offsets: Vec::new(),
        }
    }

    /// Returns the number of physical nodes currently in the ring.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of physical nodes.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self { values, .. } = self;
        values.len()
    }

    /// Returns whether the ring has zero physical nodes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the total number of virtual points on the hash ring.
    ///
    /// # Returns
    ///
    /// - `usize` - Virtual ring entry count.
    #[inline(always)]
    pub fn virtual_len(&self) -> usize {
        let Self { ring_hashes, .. } = self;
        ring_hashes.len()
    }

    /// Rebuilds the 4097-entry radix prefix boundary table over sorted `ring_hashes`.
    fn rebuild_radix_index(&mut self) {
        let Self {
            ring_hashes,
            radix_offsets,
            ..
        } = self;
        let len: usize = ring_hashes.len();
        if len == 0 {
            radix_offsets.clear();
            return;
        }
        radix_offsets.clear();
        radix_offsets.resize(RADIX_BUCKETS + 1, 0);
        let mut cursor: usize = 0;
        let mut bucket: usize = 0;
        while bucket < RADIX_BUCKETS {
            radix_offsets[bucket] = cursor as u32;
            while cursor < len && ((ring_hashes[cursor] >> RADIX_SHIFT) as usize) == bucket {
                cursor += 1;
            }
            bucket += 1;
        }
        radix_offsets[RADIX_BUCKETS] = len as u32;
    }

    /// Resolves the first ring index `>= target` in O(1) expected steps via `radix_offsets`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Target key hash.
    ///
    /// # Returns
    ///
    /// - `usize` - Ring slot index in `0..ring_hashes.len()`.
    #[inline(always)]
    fn locate_slot(&self, target: u64) -> usize {
        let Self {
            ring_hashes,
            radix_offsets,
            ..
        } = self;
        let ring_len: usize = ring_hashes.len();
        let b: usize = (target >> RADIX_SHIFT) as usize;
        let mut idx: usize = unsafe { *radix_offsets.get_unchecked(b) as usize };
        let hi: usize = unsafe { *radix_offsets.get_unchecked(b + 1) as usize };
        if hi - idx <= 16 {
            while idx < hi {
                if unsafe { *ring_hashes.get_unchecked(idx) } >= target {
                    return idx;
                }
                idx += 1;
            }
            return if hi == ring_len { 0 } else { hi };
        }
        let mut size: usize = hi - idx;
        let mut base: usize = idx;
        while size > 1 {
            let half: usize = size >> 1;
            let mid: usize = base + half;
            let cmp: bool = unsafe { *ring_hashes.get_unchecked(mid) < target };
            base = if cmp { mid } else { base };
            size -= half;
        }
        let pos: usize = base + usize::from(unsafe { *ring_hashes.get_unchecked(base) < target });
        if pos == ring_len { 0 } else { pos }
    }

    /// Inserts or replaces a physical node with unit weight (`1`).
    ///
    /// # Arguments
    ///
    /// - `S` - Stable node identifier string.
    /// - `N` - Node payload value.
    pub fn add_node<S>(&mut self, id: S, value: N)
    where
        S: Into<String>,
    {
        self.add_weighted_node(id, value, 1);
    }

    /// Inserts or replaces a physical node with an explicit relative `weight` (`>= 1`).
    ///
    /// # Arguments
    ///
    /// - `S` - Stable node identifier string.
    /// - `N` - Node payload value.
    /// - `usize` - Positive weight scaling virtual node count.
    pub fn add_weighted_node<S>(&mut self, id: S, value: N, weight: usize)
    where
        S: Into<String>,
    {
        let id_str: String = id.into();
        let effective_weight: usize = weight.max(1);
        let Self {
            node_meta,
            node_index,
            values,
            ..
        } = self;
        if let Some(&pos) = node_index.get(&id_str) {
            let same_weight: bool = node_meta[pos].weight == effective_weight;
            values[pos] = value;
            node_meta[pos].weight = effective_weight;
            if !same_weight {
                self.rebuild_ring();
            }
            return;
        }
        let node_idx: usize = node_meta.len();
        let _: Option<usize> = node_index.insert(id_str.clone(), node_idx);
        node_meta.push(RingNodeMeta {
            id: id_str,
            weight: effective_weight,
        });
        values.push(value);
        self.merge_new_node(node_idx);
    }

    /// Removes the physical node matching `id` if present.
    ///
    /// # Arguments
    ///
    /// - `&str` - Node identifier to remove.
    ///
    /// # Returns
    ///
    /// - `Option<N>` - The removed node payload, or `None` if absent.
    pub fn remove_node(&mut self, id: &str) -> Option<N> {
        let Self {
            node_meta,
            node_index,
            values,
            ..
        } = self;
        let pos: usize = node_index.remove(id)?;
        let _: RingNodeMeta = node_meta.swap_remove(pos);
        let removed: N = values.swap_remove(pos);
        let moved_from: u32 = node_meta.len() as u32;
        if pos < node_meta.len() {
            let _: Option<usize> = node_index.insert(node_meta[pos].id.clone(), pos);
        }
        self.compact_after_swap_remove(pos as u32, moved_from);
        Some(removed)
    }

    /// Compacts sorted ring arrays in-place after `swap_remove(removed_idx)` without rehashing or resorting.
    ///
    /// # Arguments
    ///
    /// - `u32` - Removed node index that now holds the formerly last node (if `removed_idx < moved_from`).
    /// - `u32` - Former index of the last node prior to `swap_remove`.
    fn compact_after_swap_remove(&mut self, removed_idx: u32, moved_from: u32) {
        let Self {
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let old_len: usize = ring_hashes.len();
        let mut write: usize = 0;
        let mut read: usize = 0;
        while read < old_len {
            let node: u32 = unsafe { *ring_nodes.get_unchecked(read) };
            if node != removed_idx {
                let remapped: u32 = if node == moved_from {
                    removed_idx
                } else {
                    node
                };
                unsafe {
                    *ring_hashes.get_unchecked_mut(write) = *ring_hashes.get_unchecked(read);
                    *ring_nodes.get_unchecked_mut(write) = remapped;
                }
                write += 1;
            }
            read += 1;
        }
        ring_hashes.truncate(write);
        ring_nodes.truncate(write);
        self.rebuild_radix_index();
    }

    /// Builds a consistent hash ring from an iterator of `(id, value, weight)` entries in a single `O(N*V log(N*V))` sort.
    ///
    /// # Arguments
    ///
    /// - `usize` - Virtual nodes per weight unit (clamped to `>= 1`).
    /// - `I` - Iterator yielding `(id, value, weight)` tuples.
    ///
    /// # Returns
    ///
    /// - `Self` - Populated consistent hash ring.
    pub fn from_nodes<I, S>(virtual_nodes: usize, nodes: I) -> Self
    where
        I: IntoIterator<Item = (S, N, usize)>,
        S: Into<String>,
    {
        let mut ring: Self = Self::new(virtual_nodes);
        ring.add_nodes_batch(nodes);
        ring
    }

    /// Inserts or replaces a batch of `(id, value, weight)` entries and rebuilds the ring once.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding `(id, value, weight)` tuples.
    pub fn add_nodes_batch<I, S>(&mut self, nodes: I)
    where
        I: IntoIterator<Item = (S, N, usize)>,
        S: Into<String>,
    {
        let mut changed: bool = false;
        let Self {
            node_meta,
            node_index,
            values,
            ..
        } = self;
        for (id, value, weight) in nodes {
            let id_str: String = id.into();
            let effective_weight: usize = weight.max(1);
            if let Some(&pos) = node_index.get(&id_str) {
                if node_meta[pos].weight != effective_weight {
                    node_meta[pos].weight = effective_weight;
                    changed = true;
                }
                values[pos] = value;
            } else {
                let node_idx: usize = node_meta.len();
                let _: Option<usize> = node_index.insert(id_str.clone(), node_idx);
                node_meta.push(RingNodeMeta {
                    id: id_str,
                    weight: effective_weight,
                });
                values.push(value);
                changed = true;
            }
        }
        if changed {
            self.rebuild_ring();
        }
    }

    /// Returns whether a physical node with identifier `id` is present in the ring.
    ///
    /// # Arguments
    ///
    /// - `&str` - Node identifier to check.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `id` exists.
    pub fn contains_node(&self, id: &str) -> bool {
        let Self { node_index, .. } = self;
        node_index.contains_key(id)
    }

    /// Returns a borrowed reference to the payload of physical node `id`, if present.
    ///
    /// # Arguments
    ///
    /// - `&str` - Node identifier to look up.
    ///
    /// # Returns
    ///
    /// - `Option<&N>` - Borrowed node payload, or `None` if absent.
    pub fn get_node(&self, id: &str) -> Option<&N> {
        let Self {
            node_index, values, ..
        } = self;
        let &pos: &usize = node_index.get(id)?;
        Some(&values[pos])
    }

    /// Iterates over all physical nodes currently in the ring as `(id, value, weight)`.
    ///
    /// # Returns
    ///
    /// - `impl Iterator<Item = (&str, &N, usize)>` - Iterator over physical node metadata and payloads.
    pub fn iter_nodes(&self) -> impl Iterator<Item = (&str, &N, usize)> {
        let Self {
            node_meta, values, ..
        } = self;
        node_meta
            .iter()
            .zip(values.iter())
            .map(|(meta, val): (&RingNodeMeta, &N)| (meta.id.as_str(), val, meta.weight))
    }

    /// Resolves the primary physical node responsible for a precomputed 64-bit `hash`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit key hash.
    ///
    /// # Returns
    ///
    /// - `Option<&N>` - Borrowed reference to the owning node, or `None` if empty.
    #[inline(always)]
    pub fn get_by_hash(&self, hash: u64) -> Option<&N> {
        let Self {
            values,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        if ring_hashes.is_empty() {
            return None;
        }
        let slot: usize = self.locate_slot(hash);
        let node_idx: usize = unsafe { *ring_nodes.get_unchecked(slot) as usize };
        Some(unsafe { values.get_unchecked(node_idx) })
    }

    /// Resolves the primary physical node responsible for `key`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Key bytes to route.
    ///
    /// # Returns
    ///
    /// - `Option<&N>` - Borrowed reference to the owning node, or `None` if empty.
    #[inline(always)]
    pub fn get(&self, key: &[u8]) -> Option<&N> {
        self.get_by_hash(KetamaHasher::hash_bytes(key))
    }

    /// Resolves up to `count` distinct physical nodes clockwise around the ring for `key`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Key bytes to route.
    /// - `usize` - Desired number of distinct replica nodes.
    ///
    /// # Returns
    ///
    /// - `Vec<&N>` - Up to `count.min(self.len())` distinct nodes in preference order.
    #[inline]
    pub fn get_replicas(&self, key: &[u8], count: usize) -> Vec<&N> {
        let mut out: Vec<&N> = Vec::with_capacity(count.min(self.len()));
        self.get_replicas_into(key, count, &mut out);
        out
    }

    /// Resolves up to `count` distinct physical nodes clockwise into a caller-reusable `out` buffer.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Hash ring instance.
    /// - `&[u8]` - Key bytes to route.
    /// - `usize` - Desired number of distinct replica nodes.
    /// - `&mut Vec<&'a N>` - Reusable output buffer cleared and populated in preference order.
    #[inline]
    pub fn get_replicas_into<'a>(&'a self, key: &[u8], count: usize, out: &mut Vec<&'a N>) {
        out.clear();
        let Self {
            values,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let node_count: usize = values.len();
        let wanted: usize = count.min(node_count);
        let ring_len: usize = ring_hashes.len();
        if wanted == 0 {
            return;
        }
        out.reserve(wanted);
        let mut slot: usize = self.locate_slot(KetamaHasher::hash_bytes(key));
        let first_idx: usize = unsafe { *ring_nodes.get_unchecked(slot) as usize };
        out.push(unsafe { values.get_unchecked(first_idx) });
        let mut found: usize = 1;
        slot += 1;
        if slot == ring_len {
            slot = 0;
        }
        if node_count <= 64 {
            let mut seen: u64 = 1u64 << first_idx;
            while found < wanted {
                let node_idx: usize = unsafe { *ring_nodes.get_unchecked(slot) as usize };
                let bit: u64 = 1u64 << node_idx;
                if (seen & bit) == 0 {
                    seen |= bit;
                    out.push(unsafe { values.get_unchecked(node_idx) });
                    found += 1;
                }
                slot += 1;
                if slot == ring_len {
                    slot = 0;
                }
            }
            return;
        }
        if node_count <= 256 {
            let mut seen: [u64; 4] = [0u64; 4];
            seen[first_idx >> 6] = 1u64 << (first_idx & 63);
            while found < wanted {
                let node_idx: usize = unsafe { *ring_nodes.get_unchecked(slot) as usize };
                let word: &mut u64 = unsafe { seen.get_unchecked_mut(node_idx >> 6) };
                let bit: u64 = 1u64 << (node_idx & 63);
                if (*word & bit) == 0 {
                    *word |= bit;
                    out.push(unsafe { values.get_unchecked(node_idx) });
                    found += 1;
                }
                slot += 1;
                if slot == ring_len {
                    slot = 0;
                }
            }
            return;
        }
        if wanted <= 16 {
            let mut seen: [usize; 16] = [0usize; 16];
            seen[0] = first_idx;
            while found < wanted {
                let node_idx: usize = unsafe { *ring_nodes.get_unchecked(slot) as usize };
                let mut duplicate: bool = false;
                let mut k: usize = 0;
                while k < found {
                    if unsafe { *seen.get_unchecked(k) } == node_idx {
                        duplicate = true;
                        break;
                    }
                    k += 1;
                }
                if !duplicate {
                    unsafe {
                        *seen.get_unchecked_mut(found) = node_idx;
                    }
                    out.push(unsafe { values.get_unchecked(node_idx) });
                    found += 1;
                }
                slot += 1;
                if slot == ring_len {
                    slot = 0;
                }
            }
            return;
        }
        let mut seen: HashSet<usize> = HashSet::with_capacity(wanted);
        let _: bool = seen.insert(first_idx);
        while found < wanted {
            let node_idx: usize = unsafe { *ring_nodes.get_unchecked(slot) as usize };
            if seen.insert(node_idx) {
                out.push(unsafe { values.get_unchecked(node_idx) });
                found += 1;
            }
            slot += 1;
            if slot == ring_len {
                slot = 0;
            }
        }
    }

    /// Incrementally merges virtual points for one newly appended physical node into the sorted ring.
    ///
    /// # Arguments
    ///
    /// - `usize` - Index of the newly appended node in `self.node_meta`.
    fn merge_new_node(&mut self, node_idx: usize) {
        let Self {
            virtual_nodes,
            node_meta,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let vcount: usize = node_meta[node_idx].weight.saturating_mul(*virtual_nodes);
        let id_bytes: &[u8] = node_meta[node_idx].id.as_bytes();
        let mut new_points: Vec<u64> = Vec::with_capacity(vcount);
        for v in 0..vcount {
            new_points.push(KetamaHasher::hash_bytes_seeded(
                id_bytes,
                (v as u64).wrapping_add(1),
            ));
        }
        new_points.sort_unstable();
        let old_len: usize = ring_hashes.len();
        let node_u32: u32 = node_idx as u32;
        if old_len == 0 {
            *ring_hashes = new_points;
            ring_nodes.clear();
            ring_nodes.resize(vcount, node_u32);
            self.rebuild_radix_index();
            return;
        }
        let total: usize = old_len + vcount;
        ring_hashes.resize(total, 0);
        ring_nodes.resize(total, node_u32);
        let mut i: usize = old_len;
        let mut j: usize = vcount;
        let mut dst: usize = total;
        while i > 0 && j > 0 {
            dst -= 1;
            let oh: u64 = unsafe { *ring_hashes.get_unchecked(i - 1) };
            let nh: u64 = unsafe { *new_points.get_unchecked(j - 1) };
            if oh > nh {
                unsafe {
                    *ring_hashes.get_unchecked_mut(dst) = oh;
                    *ring_nodes.get_unchecked_mut(dst) = *ring_nodes.get_unchecked(i - 1);
                }
                i -= 1;
            } else {
                unsafe {
                    *ring_hashes.get_unchecked_mut(dst) = nh;
                    *ring_nodes.get_unchecked_mut(dst) = node_u32;
                }
                j -= 1;
            }
        }
        while j > 0 {
            dst -= 1;
            j -= 1;
            unsafe {
                *ring_hashes.get_unchecked_mut(dst) = *new_points.get_unchecked(j);
                *ring_nodes.get_unchecked_mut(dst) = node_u32;
            }
        }
        self.rebuild_radix_index();
    }

    /// Rebuilds and sorts all virtual node hash points across physical nodes.
    fn rebuild_ring(&mut self) {
        let Self {
            virtual_nodes,
            node_meta,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let vnodes_per_weight: usize = *virtual_nodes;
        let total_vnodes: usize = node_meta
            .iter()
            .map(|m: &RingNodeMeta| m.weight.saturating_mul(vnodes_per_weight))
            .sum();
        let mut pairs: Vec<(u64, u32)> = Vec::with_capacity(total_vnodes);
        for (node_idx, meta) in node_meta.iter().enumerate() {
            let vcount: usize = meta.weight.saturating_mul(vnodes_per_weight);
            let id_bytes: &[u8] = meta.id.as_bytes();
            let node_u32: u32 = node_idx as u32;
            for v in 0..vcount {
                let point: u64 =
                    KetamaHasher::hash_bytes_seeded(id_bytes, (v as u64).wrapping_add(1));
                pairs.push((point, node_u32));
            }
        }
        pairs.sort_unstable_by_key(|(h, idx): &(u64, u32)| (*h, *idx));
        ring_hashes.clear();
        ring_nodes.clear();
        ring_hashes.reserve(pairs.len());
        ring_nodes.reserve(pairs.len());
        for (h, idx) in pairs {
            ring_hashes.push(h);
            ring_nodes.push(idx);
        }
        self.rebuild_radix_index();
    }
}
