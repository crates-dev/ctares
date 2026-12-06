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
            nodes: Vec::new(),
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
        let Self { nodes, .. } = self;
        nodes.len()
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

    /// Rebuilds the 1025-entry radix prefix boundary table over sorted `ring_hashes`.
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
        let Self { nodes, .. } = self;
        if let Some(existing) = nodes.iter_mut().find(|n: &&mut RingNode<N>| n.id == id_str) {
            let same_weight: bool = existing.weight == effective_weight;
            existing.value = value;
            existing.weight = effective_weight;
            if !same_weight {
                self.rebuild_ring();
            }
            return;
        }
        let node_idx: usize = nodes.len();
        nodes.push(RingNode {
            id: id_str,
            weight: effective_weight,
            value,
        });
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
        let Self { nodes, .. } = self;
        let pos: usize = nodes.iter().position(|n: &RingNode<N>| n.id == id)?;
        let removed: RingNode<N> = nodes.swap_remove(pos);
        self.rebuild_ring();
        Some(removed.value)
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
        let Self {
            nodes,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        if ring_hashes.is_empty() {
            return None;
        }
        let slot: usize = self.locate_slot(hash_bytes(key));
        let node_idx: usize = unsafe { *ring_nodes.get_unchecked(slot) as usize };
        Some(unsafe { &nodes.get_unchecked(node_idx).value })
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
    pub fn get_replicas(&self, key: &[u8], count: usize) -> Vec<&N> {
        let Self {
            nodes,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let node_count: usize = nodes.len();
        let wanted: usize = count.min(node_count);
        let ring_len: usize = ring_hashes.len();
        if wanted == 0 {
            return Vec::new();
        }
        let mut slot: usize = self.locate_slot(hash_bytes(key));
        let mut out: Vec<&N> = Vec::with_capacity(wanted);
        if node_count <= 256 {
            let mut seen: [u64; 4] = [0u64; 4];
            let mut visited: usize = 0;
            while visited < ring_len && out.len() < wanted {
                let node_idx: usize = unsafe { *ring_nodes.get_unchecked(slot) as usize };
                let word: &mut u64 = unsafe { seen.get_unchecked_mut(node_idx >> 6) };
                let bit: u64 = 1u64 << (node_idx & 63);
                if (*word & bit) == 0 {
                    *word |= bit;
                    out.push(unsafe { &nodes.get_unchecked(node_idx).value });
                }
                slot += 1;
                if slot == ring_len {
                    slot = 0;
                }
                visited += 1;
            }
            return out;
        }
        let mut seen: HashSet<usize> = HashSet::with_capacity(wanted);
        let mut visited: usize = 0;
        while visited < ring_len && out.len() < wanted {
            let node_idx: usize = unsafe { *ring_nodes.get_unchecked(slot) as usize };
            if seen.insert(node_idx) {
                out.push(&nodes[node_idx].value);
            }
            slot += 1;
            if slot == ring_len {
                slot = 0;
            }
            visited += 1;
        }
        out
    }

    /// Incrementally merges virtual points for one newly appended physical node into the sorted ring.
    ///
    /// # Arguments
    ///
    /// - `usize` - Index of the newly appended node in `self.nodes`.
    fn merge_new_node(&mut self, node_idx: usize) {
        let Self {
            virtual_nodes,
            nodes,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let vcount: usize = nodes[node_idx].weight.saturating_mul(*virtual_nodes);
        let id_bytes: &[u8] = nodes[node_idx].id.as_bytes();
        let mut new_points: Vec<u64> = Vec::with_capacity(vcount);
        for v in 0..vcount {
            new_points.push(hash_bytes_seeded(id_bytes, (v as u64).wrapping_add(1)));
        }
        new_points.sort_unstable();
        let old_len: usize = ring_hashes.len();
        let node_u32: u32 = node_idx as u32;
        if old_len == 0 {
            *ring_hashes = new_points;
            *ring_nodes = vec![node_u32; vcount];
            self.rebuild_radix_index();
            return;
        }
        let total: usize = old_len + vcount;
        let mut merged_hashes: Vec<u64> = Vec::with_capacity(total);
        let mut merged_nodes: Vec<u32> = Vec::with_capacity(total);
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < old_len && j < vcount {
            let oh: u64 = ring_hashes[i];
            let nh: u64 = new_points[j];
            if oh <= nh {
                merged_hashes.push(oh);
                merged_nodes.push(ring_nodes[i]);
                i += 1;
            } else {
                merged_hashes.push(nh);
                merged_nodes.push(node_u32);
                j += 1;
            }
        }
        if i < old_len {
            merged_hashes.extend_from_slice(&ring_hashes[i..]);
            merged_nodes.extend_from_slice(&ring_nodes[i..]);
        } else {
            merged_hashes.extend_from_slice(&new_points[j..]);
            merged_nodes.resize(total, node_u32);
        }
        *ring_hashes = merged_hashes;
        *ring_nodes = merged_nodes;
        self.rebuild_radix_index();
    }

    /// Rebuilds and sorts all virtual node hash points across physical nodes.
    fn rebuild_ring(&mut self) {
        let Self {
            virtual_nodes,
            nodes,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let vnodes_per_weight: usize = *virtual_nodes;
        let total_vnodes: usize = nodes
            .iter()
            .map(|n: &RingNode<N>| n.weight.saturating_mul(vnodes_per_weight))
            .sum();
        let mut pairs: Vec<(u64, u32)> = Vec::with_capacity(total_vnodes);
        for (node_idx, node) in nodes.iter().enumerate() {
            let vcount: usize = node.weight.saturating_mul(vnodes_per_weight);
            let id_bytes: &[u8] = node.id.as_bytes();
            let node_u32: u32 = node_idx as u32;
            for v in 0..vcount {
                let point: u64 = hash_bytes_seeded(id_bytes, (v as u64).wrapping_add(1));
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
