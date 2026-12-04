use super::*;

/// Branchless Granlund-Montgomery remainder implementation for [`FastDivU64`].
impl FastDivU64 {
    /// Precomputes exact unsigned reciprocal parameters for `divisor >= 1`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Positive divisor (`0` is clamped to `1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Precomputed exact divider.
    #[inline(always)]
    pub(crate) const fn new(divisor: u64) -> Self {
        let d: u64 = if divisor == 0 { 1 } else { divisor };
        if d == 1 {
            return Self {
                divisor: 1,
                mul: 0,
                sh1: 0,
                sh2: 0,
            };
        }
        let l: u32 = 64 - (d - 1).leading_zeros();
        let sh1: u32 = 1;
        let sh2: u32 = l - 1;
        let num: u128 = (1u128 << 64) * ((1u128 << l) - (d as u128));
        let mul: u64 = ((num / (d as u128)) as u64) + 1;
        Self {
            divisor: d,
            mul,
            sh1,
            sh2,
        }
    }

    /// Computes exact `n % divisor` without hardware integer division.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned dividend.
    ///
    /// # Returns
    ///
    /// - `usize` - Exact remainder `n % divisor`.
    #[inline(always)]
    pub(crate) fn rem(&self, n: u64) -> usize {
        let Self {
            divisor,
            mul,
            sh1,
            sh2,
        } = *self;
        let t1: u64 = (((mul as u128).wrapping_mul(n as u128)) >> 64) as u64;
        let q: u64 = (((n.wrapping_sub(t1)) >> sh1).wrapping_add(t1)) >> sh2;
        n.wrapping_sub(q.wrapping_mul(divisor)) as usize
    }
}

/// Construction and O(1) lookup operations for [`MaglevHash`].
impl<N> MaglevHash<N> {
    /// Builds a Maglev lookup table with [`DEFAULT_MAGLEV_TABLE_SIZE`] slots.
    ///
    /// # Arguments
    ///
    /// - `Vec<(String, N)>` - Named backend nodes `(id, value)`.
    ///
    /// # Returns
    ///
    /// - `Self` - Populated Maglev consistent hash table.
    pub fn new(nodes: Vec<(String, N)>) -> Self {
        Self::with_table_size(nodes, DEFAULT_MAGLEV_TABLE_SIZE)
    }

    /// Builds a Maglev lookup table with a prime table size `>= min_table_size`.
    ///
    /// # Arguments
    ///
    /// - `Vec<(String, N)>` - Named backend nodes `(id, value)`.
    /// - `usize` - Minimum lookup table size (rounded up to the next prime).
    ///
    /// # Returns
    ///
    /// - `Self` - Populated Maglev consistent hash table.
    pub fn with_table_size(nodes: Vec<(String, N)>, min_table_size: usize) -> Self {
        let m: usize = next_prime(min_table_size);
        let fast_div: FastDivU64 = FastDivU64::new(m as u64);
        let lookup: MaglevTable = Self::populate(&nodes, m);
        let values: Vec<N> = nodes.into_iter().map(|(_, v): (String, N)| v).collect();
        Self {
            table_size: m,
            fast_div,
            values,
            lookup,
        }
    }

    /// Returns the prime lookup table size `M`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of entries in the Maglev lookup table.
    #[inline(always)]
    pub fn table_size(&self) -> usize {
        let Self { table_size, .. } = self;
        *table_size
    }

    /// Returns the number of backend nodes.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of backend nodes.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self { values, .. } = self;
        values.len()
    }

    /// Returns whether zero backend nodes are configured.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Performs an O(1) Maglev lookup for `key`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Key bytes to route.
    ///
    /// # Returns
    ///
    /// - `Option<&N>` - Selected backend node or `None` if empty.
    #[inline(always)]
    pub fn get(&self, key: &[u8]) -> Option<&N> {
        let Self {
            fast_div,
            values,
            lookup,
            ..
        } = self;
        let idx: usize = match lookup {
            MaglevTable::Empty => return None,
            MaglevTable::U8(table) => {
                let slot: usize = fast_div.rem(hash_bytes(key));
                unsafe { usize::from(*table.get_unchecked(slot)) }
            }
            MaglevTable::U16(table) => {
                let slot: usize = fast_div.rem(hash_bytes(key));
                unsafe { usize::from(*table.get_unchecked(slot)) }
            }
            MaglevTable::U32(table) => {
                let slot: usize = fast_div.rem(hash_bytes(key));
                unsafe { *table.get_unchecked(slot) as usize }
            }
        };
        values.get(idx)
    }

    /// Advances `cursor` by `skip` modulo `m` using guaranteed branchless arithmetic.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current slot index (`< m`).
    /// - `u32` - Per-node step stride (`1..m`).
    /// - `u32` - Prime table size (`< 2^31`).
    ///
    /// # Returns
    ///
    /// - `u32` - Next slot index `(cursor + skip) % m`.
    #[inline(always)]
    fn step_mod_u32(cursor: u32, skip: u32, m: u32) -> u32 {
        let diff: u32 = cursor.wrapping_add(skip).wrapping_sub(m);
        let mask: u32 = ((diff as i32) >> 31) as u32;
        diff.wrapping_add(m & mask)
    }

    /// Populates the compact Maglev preference table of prime size `m` using 4-way parallel branchless probing.
    ///
    /// # Arguments
    ///
    /// - `&[(String, N)]` - Backend nodes.
    /// - `usize` - Prime table size `m`.
    ///
    /// # Returns
    ///
    /// - `MaglevTable` - Compact populated lookup table of length `m`.
    fn populate(nodes: &[(String, N)], m: usize) -> MaglevTable {
        let n: usize = nodes.len();
        if n == 0 {
            return MaglevTable::Empty;
        }
        let m_u32: u32 = m as u32;
        let mut cursors: Vec<u32> = Vec::with_capacity(n);
        let mut strides: Vec<[u32; 4]> = Vec::with_capacity(n);
        for (name, _) in nodes {
            let bytes: &[u8] = name.as_bytes();
            let offset: u32 = ((hash_bytes_seeded(bytes, MAGLEV_SEED_OFFSET) as usize) % m) as u32;
            let s1: u32 =
                ((hash_bytes_seeded(bytes, MAGLEV_SEED_SKIP) as usize) % (m - 1) + 1) as u32;
            let s2: u32 = Self::step_mod_u32(s1, s1, m_u32);
            let s3: u32 = Self::step_mod_u32(s2, s1, m_u32);
            let s4: u32 = Self::step_mod_u32(s3, s1, m_u32);
            cursors.push(offset);
            strides.push([s1, s2, s3, s4]);
        }
        let cur_ptr: *mut u32 = cursors.as_mut_ptr();
        let stride_ptr: *const [u32; 4] = strides.as_ptr();
        if n < usize::from(u8::MAX) {
            let empty: u8 = u8::MAX;
            let mut entry: Vec<u8> = vec![empty; m];
            let entry_ptr: *mut u8 = entry.as_mut_ptr();
            let mut filled: usize = 0;
            while filled < m {
                let mut i: usize = 0;
                while i < n {
                    let cur_slot: &mut u32 = unsafe { &mut *cur_ptr.add(i) };
                    let [s1, s2, s3, s4]: [u32; 4] = unsafe { *stride_ptr.add(i) };
                    let mut c: u32 = *cur_slot;
                    loop {
                        let c1: u32 = Self::step_mod_u32(c, s1, m_u32);
                        if unsafe { *entry_ptr.add(c as usize) } == empty {
                            unsafe {
                                *entry_ptr.add(c as usize) = i as u8;
                            }
                            *cur_slot = c1;
                            break;
                        }
                        let c2: u32 = Self::step_mod_u32(c, s2, m_u32);
                        if unsafe { *entry_ptr.add(c1 as usize) } == empty {
                            unsafe {
                                *entry_ptr.add(c1 as usize) = i as u8;
                            }
                            *cur_slot = c2;
                            break;
                        }
                        let c3: u32 = Self::step_mod_u32(c, s3, m_u32);
                        if unsafe { *entry_ptr.add(c2 as usize) } == empty {
                            unsafe {
                                *entry_ptr.add(c2 as usize) = i as u8;
                            }
                            *cur_slot = c3;
                            break;
                        }
                        let c4: u32 = Self::step_mod_u32(c, s4, m_u32);
                        if unsafe { *entry_ptr.add(c3 as usize) } == empty {
                            unsafe {
                                *entry_ptr.add(c3 as usize) = i as u8;
                            }
                            *cur_slot = c4;
                            break;
                        }
                        c = c4;
                    }
                    filled += 1;
                    if filled == m {
                        break;
                    }
                    i += 1;
                }
            }
            return MaglevTable::U8(entry);
        }
        if n < usize::from(u16::MAX) {
            let empty: u16 = u16::MAX;
            let mut entry: Vec<u16> = vec![empty; m];
            let entry_ptr: *mut u16 = entry.as_mut_ptr();
            let mut filled: usize = 0;
            while filled < m {
                let mut i: usize = 0;
                while i < n {
                    let cur_slot: &mut u32 = unsafe { &mut *cur_ptr.add(i) };
                    let [s1, s2, s3, s4]: [u32; 4] = unsafe { *stride_ptr.add(i) };
                    let mut c: u32 = *cur_slot;
                    loop {
                        let c1: u32 = Self::step_mod_u32(c, s1, m_u32);
                        if unsafe { *entry_ptr.add(c as usize) } == empty {
                            unsafe {
                                *entry_ptr.add(c as usize) = i as u16;
                            }
                            *cur_slot = c1;
                            break;
                        }
                        let c2: u32 = Self::step_mod_u32(c, s2, m_u32);
                        if unsafe { *entry_ptr.add(c1 as usize) } == empty {
                            unsafe {
                                *entry_ptr.add(c1 as usize) = i as u16;
                            }
                            *cur_slot = c2;
                            break;
                        }
                        let c3: u32 = Self::step_mod_u32(c, s3, m_u32);
                        if unsafe { *entry_ptr.add(c2 as usize) } == empty {
                            unsafe {
                                *entry_ptr.add(c2 as usize) = i as u16;
                            }
                            *cur_slot = c3;
                            break;
                        }
                        let c4: u32 = Self::step_mod_u32(c, s4, m_u32);
                        if unsafe { *entry_ptr.add(c3 as usize) } == empty {
                            unsafe {
                                *entry_ptr.add(c3 as usize) = i as u16;
                            }
                            *cur_slot = c4;
                            break;
                        }
                        c = c4;
                    }
                    filled += 1;
                    if filled == m {
                        break;
                    }
                    i += 1;
                }
            }
            return MaglevTable::U16(entry);
        }
        let empty: u32 = u32::MAX;
        let mut entry: Vec<u32> = vec![empty; m];
        let entry_ptr: *mut u32 = entry.as_mut_ptr();
        let mut filled: usize = 0;
        while filled < m {
            let mut i: usize = 0;
            while i < n {
                let cur_slot: &mut u32 = unsafe { &mut *cur_ptr.add(i) };
                let [s1, s2, s3, s4]: [u32; 4] = unsafe { *stride_ptr.add(i) };
                let mut c: u32 = *cur_slot;
                loop {
                    let c1: u32 = Self::step_mod_u32(c, s1, m_u32);
                    if unsafe { *entry_ptr.add(c as usize) } == empty {
                        unsafe {
                            *entry_ptr.add(c as usize) = i as u32;
                        }
                        *cur_slot = c1;
                        break;
                    }
                    let c2: u32 = Self::step_mod_u32(c, s2, m_u32);
                    if unsafe { *entry_ptr.add(c1 as usize) } == empty {
                        unsafe {
                            *entry_ptr.add(c1 as usize) = i as u32;
                        }
                        *cur_slot = c2;
                        break;
                    }
                    let c3: u32 = Self::step_mod_u32(c, s3, m_u32);
                    if unsafe { *entry_ptr.add(c2 as usize) } == empty {
                        unsafe {
                            *entry_ptr.add(c2 as usize) = i as u32;
                        }
                        *cur_slot = c3;
                        break;
                    }
                    let c4: u32 = Self::step_mod_u32(c, s4, m_u32);
                    if unsafe { *entry_ptr.add(c3 as usize) } == empty {
                        unsafe {
                            *entry_ptr.add(c3 as usize) = i as u32;
                        }
                        *cur_slot = c4;
                        break;
                    }
                    c = c4;
                }
                filled += 1;
                if filled == m {
                    break;
                }
                i += 1;
            }
        }
        MaglevTable::U32(entry)
    }
}
