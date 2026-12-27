use super::*;

/// Default empty `IpCidrSet`.
impl Default for IpCidrSet {
    /// Creates an empty `IpCidrSet`.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// Core lookup and construction operations for `IpCidrSet`.
impl IpCidrSet {
    /// Creates an empty `IpCidrSet`.
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            v4_ranges: Vec::new(),
            v4_sub_buckets: Vec::new(),
            v4_any: false,
            v6_fast_prefix_val: 0,
            v6_fast_prefix_mask: 0,
            v6_fast_rem_mask: 0,
            v6_fast_shift: 0,
            v6_fast_mask: 0,
            v6_fast_table: Vec::new(),
            v6_ranges: Vec::new(),
            v6_buckets: None,
            v6_sub_meta: Vec::new(),
            v6_sub_buckets: Vec::new(),
            v6_any: false,
            v4_buckets: [V4_LEAF_EMPTY; RADIX_BUCKET_COUNT],
        }
    }

    /// Creates a new `IpCidrSetBuilder` for incremental insertion.
    ///
    /// # Returns
    ///
    /// - `IpCidrSetBuilder` - An empty set builder.
    #[inline(always)]
    pub fn builder() -> IpCidrSetBuilder {
        IpCidrSetBuilder::new()
    }

    /// Builds an `IpCidrSet` from a slice of `IpCidr` entries.
    ///
    /// # Arguments
    ///
    /// - `&[IpCidr]` - CIDR blocks to include in the set.
    #[inline(always)]
    pub fn from_cidrs(cidrs: &[IpCidr]) -> Self {
        let (v4_cap, v6_cap): (usize, usize) = match cidrs.first() {
            Some(IpCidr::V4(_)) => (cidrs.len(), 0),
            Some(IpCidr::V6(_)) => (0, cidrs.len()),
            None => (0, 0),
        };
        let mut builder: IpCidrSetBuilder = IpCidrSetBuilder::with_capacities(v4_cap, v6_cap);
        for cidr in cidrs {
            builder.insert(*cidr);
        }
        builder.build()
    }

    /// Parses an iterable of CIDR strings (`addr/prefix`) into an `IpCidrSet`.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterable yielding CIDR string slices.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The compiled `IpCidrSet` or the first parse error.
    pub fn parse_list<I, S>(iter: I) -> Result<Self, IpCidrError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut it: I::IntoIter = iter.into_iter();
        let (lower, _): (usize, Option<usize>) = it.size_hint();
        let Some(first) = it.next() else {
            return Ok(Self::new());
        };
        let first_cidr: IpCidr = IpCidr::parse(first.as_ref())?;
        let (v4_cap, v6_cap): (usize, usize) = match first_cidr {
            IpCidr::V4(_) => (lower.max(1), 0),
            IpCidr::V6(_) => (0, lower.max(1)),
        };
        let mut builder: IpCidrSetBuilder = IpCidrSetBuilder::with_capacities(v4_cap, v6_cap);
        builder.insert(first_cidr);
        for entry in it {
            let cidr: IpCidr = IpCidr::parse(entry.as_ref())?;
            builder.insert(cidr);
        }
        Ok(builder.build())
    }

    /// Parses an iterable of CIDR or bare host IP strings into an `IpCidrSet`.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterable yielding CIDR or host IP strings.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IpCidrError>` - The compiled `IpCidrSet` or the first parse error.
    pub fn parse_list_or_hosts<I, S>(iter: I) -> Result<Self, IpCidrError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut it: I::IntoIter = iter.into_iter();
        let (lower, _): (usize, Option<usize>) = it.size_hint();
        let Some(first) = it.next() else {
            return Ok(Self::new());
        };
        let first_cidr: IpCidr = IpCidr::parse_or_host(first.as_ref())?;
        let (v4_cap, v6_cap): (usize, usize) = match first_cidr {
            IpCidr::V4(_) => (lower.max(1), 0),
            IpCidr::V6(_) => (0, lower.max(1)),
        };
        let mut builder: IpCidrSetBuilder = IpCidrSetBuilder::with_capacities(v4_cap, v6_cap);
        builder.insert(first_cidr);
        for entry in it {
            let cidr: IpCidr = IpCidr::parse_or_host(entry.as_ref())?;
            builder.insert(cidr);
        }
        Ok(builder.build())
    }

    /// Returns the coalesced IPv4 interval slice.
    ///
    /// # Returns
    ///
    /// - `&[(u32, u32)]` - Sorted, disjoint IPv4 intervals.
    #[inline(always)]
    pub(crate) fn get_v4_ranges(&self) -> &[(u32, u32)] {
        &self.v4_ranges
    }

    /// Returns the inline IPv4 `/8` radix bucket directory.
    ///
    /// # Returns
    ///
    /// - `&[u64; RADIX_BUCKET_COUNT]` - Fixed 256-entry bucket array.
    #[inline(always)]
    pub(crate) fn get_v4_buckets(&self) -> &[u64; RADIX_BUCKET_COUNT] {
        &self.v4_buckets
    }

    /// Returns the adaptive IPv4 L2 sub-bucket storage slice.
    ///
    /// # Returns
    ///
    /// - `&[u64]` - Packed L2 IPv4 sub-table entries.
    #[inline(always)]
    pub(crate) fn get_v4_sub_buckets(&self) -> &[u64] {
        &self.v4_sub_buckets
    }

    /// Returns whether all IPv4 addresses are covered.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `0.0.0.0/0` is covered.
    #[inline(always)]
    pub(crate) fn get_v4_any(&self) -> bool {
        self.v4_any
    }

    /// Returns the coalesced IPv6 interval slice.
    ///
    /// # Returns
    ///
    /// - `&[(u128, u128)]` - Sorted, disjoint IPv6 intervals.
    #[inline(always)]
    pub(crate) fn get_v6_ranges(&self) -> &[(u128, u128)] {
        &self.v6_ranges
    }

    /// Returns the optional IPv6 `/8` radix bucket directory.
    ///
    /// # Returns
    ///
    /// - `Option<&[u64; RADIX_BUCKET_COUNT]>` - Optional fixed 256-entry bucket array.
    #[inline(always)]
    pub(crate) fn get_v6_buckets(&self) -> Option<&[u64; RADIX_BUCKET_COUNT]> {
        self.v6_buckets.as_deref()
    }

    /// Returns the common-prefix IPv6 sub-table descriptor slice.
    ///
    /// # Returns
    ///
    /// - `&[V6SubTableMeta]` - Descriptor tuples for promoted IPv6 `/8` buckets.
    #[inline(always)]
    pub(crate) fn get_v6_sub_meta(&self) -> &[V6SubTableMeta] {
        &self.v6_sub_meta
    }

    /// Returns the adaptive IPv6 L2 sub-bucket storage slice.
    ///
    /// # Returns
    ///
    /// - `&[u64]` - Packed L2 IPv6 sub-table entries.
    #[inline(always)]
    pub(crate) fn get_v6_sub_buckets(&self) -> &[u64] {
        &self.v6_sub_buckets
    }

    /// Returns whether all IPv6 addresses are covered.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `::/0` is covered.
    #[inline(always)]
    pub(crate) fn get_v6_any(&self) -> bool {
        self.v6_any
    }

    /// Returns the flat IPv6 fast-table common prefix value.
    ///
    /// # Returns
    ///
    /// - `u64` - Common upper-64-bit prefix value.
    #[inline(always)]
    pub(crate) fn get_v6_fast_prefix_val(&self) -> u64 {
        self.v6_fast_prefix_val
    }

    /// Returns the flat IPv6 fast-table common prefix mask.
    ///
    /// # Returns
    ///
    /// - `u64` - Common upper-64-bit prefix mask.
    #[inline(always)]
    pub(crate) fn get_v6_fast_prefix_mask(&self) -> u64 {
        self.v6_fast_prefix_mask
    }

    /// Returns the flat IPv6 fast-table inline remainder mask.
    ///
    /// # Returns
    ///
    /// - `u64` - Inline host remainder bitmask.
    #[inline(always)]
    pub(crate) fn get_v6_fast_rem_mask(&self) -> u64 {
        self.v6_fast_rem_mask
    }

    /// Returns the flat IPv6 fast-table right-shift count.
    ///
    /// # Returns
    ///
    /// - `u32` - Bit shift extracting the fast-table index.
    #[inline(always)]
    pub(crate) fn get_v6_fast_shift(&self) -> u32 {
        self.v6_fast_shift
    }

    /// Returns the flat IPv6 fast-table index mask.
    ///
    /// # Returns
    ///
    /// - `usize` - Power-of-two table index mask.
    #[inline(always)]
    pub(crate) fn get_v6_fast_mask(&self) -> usize {
        self.v6_fast_mask
    }

    /// Returns the single-level flat IPv6 fast-table slice.
    ///
    /// # Returns
    ///
    /// - `&[u64]` - Packed branchless leaf/slice entries.
    #[inline(always)]
    pub(crate) fn get_v6_fast_table(&self) -> &[u64] {
        &self.v6_fast_table
    }

    /// Returns `true` if this set contains neither IPv4 nor IPv6 ranges.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the set is empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.get_v4_ranges().is_empty() && self.get_v6_ranges().is_empty()
    }

    /// Returns the total number of coalesced IPv4 and IPv6 ranges in the set.
    ///
    /// # Returns
    ///
    /// - `usize` - Total coalesced interval count.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.v4_range_count() + self.v6_range_count()
    }

    /// Returns the number of coalesced disjoint IPv4 ranges in the set.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of coalesced IPv4 ranges.
    #[inline(always)]
    pub fn v4_range_count(&self) -> usize {
        self.get_v4_ranges().len()
    }

    /// Returns the number of coalesced disjoint IPv6 ranges in the set.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of coalesced IPv6 ranges.
    #[inline(always)]
    pub fn v6_range_count(&self) -> usize {
        self.get_v6_ranges().len()
    }

    /// Issues a non-temporal L1D read prefetch hint for `ptr` on supported architectures.
    ///
    /// # Arguments
    ///
    /// - `*const T` - Target memory address to prefetch into L1D cache.
    #[inline(always)]
    pub(crate) unsafe fn prefetch_l1<T>(ptr: *const T) {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            asm!("prfm pldl1keep, [{p}]", p = in(reg) ptr, options(nostack, readonly, preserves_flags));
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            _mm_prefetch(ptr.cast::<i8>(), _MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let _: *const T = ptr;
    }

    /// Evaluates IPv4 membership given a preloaded `/8` bucket entry to avoid reloading `v4_buckets`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Host-order IPv4 address.
    /// - `u64` - Preloaded L1 `/8` bucket entry.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `ip` is matched by this set.
    #[inline(always)]
    fn contains_v4_u32_with_entry(&self, ip: u32, mut entry: u64) -> bool {
        if (entry as i64) < 0 {
            let table_offset: usize = (entry as u32) as usize;
            let o2_idx: usize = ((ip >> IPV4_SECOND_OCTET_SHIFT) as usize) & IPV4_SECOND_OCTET_MASK;
            entry = unsafe {
                *self
                    .get_v4_sub_buckets()
                    .get_unchecked(table_offset + o2_idx)
            };
        }
        if (entry & BUCKET_SLICE_FLAG) == 0 {
            let host: u32 = ip & IPV4_BUCKET_HOST_MASK;
            let lo: u32 = (entry as u32) & V4_LEAF_LO_MASK;
            let span: u32 = ((entry >> V4_LEAF_SPAN_SHIFT) as u32) & V4_LEAF_SPAN_MASK;
            return host.wrapping_sub(lo) <= span;
        }
        let lo: usize = (entry & SLICE_LO_MASK) as usize;
        let hi: usize = ((entry >> SLICE_HI_SHIFT) & SLICE_LO_MASK) as usize;
        Self::search_v4_slice(unsafe { self.get_v4_ranges().get_unchecked(lo..hi) }, ip)
    }

    /// Evaluates a slice of IPv4 items into `out` with 8-ahead L2 sub-bucket prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Input IPv4 items.
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated in input order.
    /// - `F` - Conversion closure from `T` to host-order `u32`.
    #[inline(always)]
    fn contains_v4_batch_core<T, F>(&self, items: &[T], out: &mut Vec<bool>, to_u32: F)
    where
        T: Copy,
        F: Fn(T) -> u32,
    {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        if len < BATCH_PREFETCH_AHEAD {
            let mut i: usize = 0;
            while i < len {
                let ip: u32 = to_u32(unsafe { *items.get_unchecked(i) });
                unsafe {
                    dst.add(i).write(self.contains_v4_u32(ip));
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let buckets: &[u64] = self.get_v4_buckets();
        let sub_ptr: *const u64 = self.get_v4_sub_buckets().as_ptr();
        let mut ring: [(u32, u64); BATCH_PREFETCH_AHEAD] = [(0, 0); BATCH_PREFETCH_AHEAD];
        let mut init: usize = 0;
        while init < BATCH_PREFETCH_AHEAD {
            let ip: u32 = to_u32(unsafe { *items.get_unchecked(init) });
            let b_entry: u64 =
                unsafe { *buckets.get_unchecked((ip >> IPV4_FIRST_OCTET_SHIFT) as usize) };
            ring[init] = (ip, b_entry);
            if (b_entry as i64) < 0 {
                let o2_idx: usize =
                    ((ip >> IPV4_SECOND_OCTET_SHIFT) as usize) & IPV4_SECOND_OCTET_MASK;
                unsafe {
                    Self::prefetch_l1(sub_ptr.add((b_entry as u32) as usize + o2_idx));
                }
            }
            init += 1;
        }
        let mut i: usize = 0;
        while i < len {
            let slot: usize = i & (BATCH_PREFETCH_AHEAD - 1);
            let (ip, b_entry): (u32, u64) = ring[slot];
            let next: usize = i + BATCH_PREFETCH_AHEAD;
            if next < len {
                let nip: u32 = to_u32(unsafe { *items.get_unchecked(next) });
                let nb_entry: u64 =
                    unsafe { *buckets.get_unchecked((nip >> IPV4_FIRST_OCTET_SHIFT) as usize) };
                ring[slot] = (nip, nb_entry);
                if (nb_entry as i64) < 0 {
                    let o2_idx: usize =
                        ((nip >> IPV4_SECOND_OCTET_SHIFT) as usize) & IPV4_SECOND_OCTET_MASK;
                    unsafe {
                        Self::prefetch_l1(sub_ptr.add((nb_entry as u32) as usize + o2_idx));
                    }
                }
            }
            let hit: bool = self.contains_v4_u32_with_entry(ip, b_entry);
            unsafe {
                dst.add(i).write(hit);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Tests a batch of host-order `u32` IPv4 addresses into `out` with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[u32]` - Host-order IPv4 addresses to test.
    /// - `&mut Vec<bool>` - Reusable destination buffer cleared and filled in input order.
    pub fn contains_v4_u32_batch_into(&self, ips: &[u32], out: &mut Vec<bool>) {
        self.contains_v4_batch_core(ips, out, |ip: u32| ip);
    }

    /// Tests a batch of host-order `u32` IPv4 addresses with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[u32]` - Host-order IPv4 addresses to test.
    ///
    /// # Returns
    ///
    /// - `Vec<bool>` - Per-address membership results.
    pub fn contains_v4_u32_batch(&self, ips: &[u32]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(ips.len());
        self.contains_v4_u32_batch_into(ips, &mut out);
        out
    }

    /// Tests a batch of `Ipv4Addr` addresses into `out` with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[Ipv4Addr]` - IPv4 addresses to test.
    /// - `&mut Vec<bool>` - Reusable destination buffer cleared and filled in input order.
    pub fn contains_v4_batch_into(&self, addrs: &[Ipv4Addr], out: &mut Vec<bool>) {
        self.contains_v4_batch_core(addrs, out, |addr: Ipv4Addr| u32::from(addr));
    }

    /// Tests a batch of `Ipv4Addr` addresses with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[Ipv4Addr]` - IPv4 addresses to test.
    ///
    /// # Returns
    ///
    /// - `Vec<bool>` - Per-address membership results.
    pub fn contains_v4_batch(&self, addrs: &[Ipv4Addr]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(addrs.len());
        self.contains_v4_batch_into(addrs, &mut out);
        out
    }

    /// Evaluates a slice of IPv6 items into `out` with 8-ahead flat-table or sub-table prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Input IPv6 items.
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated in input order.
    /// - `F` - Conversion closure from `T` to host-order `u128`.
    #[inline(always)]
    fn contains_v6_batch_core<T, F>(&self, items: &[T], out: &mut Vec<bool>, to_u128: F)
    where
        T: Copy,
        F: Fn(T) -> u128,
    {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        let fast_table: &[u64] = self.get_v6_fast_table();
        if !fast_table.is_empty() {
            out.reserve(len);
            let dst: *mut bool = out.as_mut_ptr();
            let prefix_mask: u64 = self.get_v6_fast_prefix_mask();
            let prefix_val: u64 = self.get_v6_fast_prefix_val();
            let rem_mask: u64 = self.get_v6_fast_rem_mask();
            let shift: u32 = self.get_v6_fast_shift();
            let mask: usize = self.get_v6_fast_mask();
            let ranges: &[(u128, u128)] = self.get_v6_ranges();
            if len < BATCH_PREFETCH_AHEAD {
                let mut i: usize = 0;
                while i < len {
                    let ip: u128 = to_u128(unsafe { *items.get_unchecked(i) });
                    unsafe {
                        dst.add(i).write(self.contains_v6_u128(ip));
                    }
                    i += 1;
                }
                unsafe {
                    out.set_len(len);
                }
                return;
            }
            let fast_ptr: *const u64 = fast_table.as_ptr();
            let mut ring: [(u128, usize, bool); BATCH_PREFETCH_AHEAD] =
                [(0, 0, false); BATCH_PREFETCH_AHEAD];
            let mut init: usize = 0;
            while init < BATCH_PREFETCH_AHEAD {
                let ip: u128 = to_u128(unsafe { *items.get_unchecked(init) });
                let ip_hi: u64 = (ip >> 64) as u64;
                let in_prefix: bool = (ip_hi & prefix_mask) == prefix_val;
                let sub_idx: usize = ((ip_hi >> shift) as usize) & mask;
                ring[init] = (ip, sub_idx, in_prefix);
                if in_prefix {
                    unsafe {
                        Self::prefetch_l1(fast_ptr.add(sub_idx));
                    }
                }
                init += 1;
            }
            let mut i: usize = 0;
            while i < len {
                let slot: usize = i & (BATCH_PREFETCH_AHEAD - 1);
                let (ip, sub_idx, in_prefix): (u128, usize, bool) = ring[slot];
                let next: usize = i + BATCH_PREFETCH_AHEAD;
                if next < len {
                    let nip: u128 = to_u128(unsafe { *items.get_unchecked(next) });
                    let nip_hi: u64 = (nip >> 64) as u64;
                    let nin_prefix: bool = (nip_hi & prefix_mask) == prefix_val;
                    let nsub_idx: usize = ((nip_hi >> shift) as usize) & mask;
                    ring[slot] = (nip, nsub_idx, nin_prefix);
                    if nin_prefix {
                        unsafe {
                            Self::prefetch_l1(fast_ptr.add(nsub_idx));
                        }
                    }
                }
                let hit: bool = if !in_prefix {
                    false
                } else {
                    let entry: u64 = unsafe { *fast_ptr.add(sub_idx) };
                    if (entry & BUCKET_SLICE_FLAG) == 0 {
                        let host: u64 = ((ip >> 64) as u64) & rem_mask;
                        let lo: u64 = entry & V6_LEAF_LO_MASK;
                        let span: u64 = (entry >> V6_LEAF_SPAN_SHIFT) & V6_LEAF_SPAN_MASK;
                        host.wrapping_sub(lo) <= span
                    } else {
                        let lo: usize = (entry & SLICE_LO_MASK) as usize;
                        let hi: usize = ((entry >> SLICE_HI_SHIFT) & SLICE_LO_MASK) as usize;
                        Self::search_v6_slice(unsafe { ranges.get_unchecked(lo..hi) }, ip)
                    }
                };
                unsafe {
                    dst.add(i).write(hit);
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let Some(buckets) = self.get_v6_buckets() else {
            out.resize(len, false);
            return;
        };
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        let sub_meta: &[(u128, u128, u32, u32)] = self.get_v6_sub_meta();
        let sub_buckets: &[u64] = self.get_v6_sub_buckets();
        let ranges: &[(u128, u128)] = self.get_v6_ranges();
        if len < BATCH_PREFETCH_AHEAD {
            let mut i: usize = 0;
            while i < len {
                let ip: u128 = to_u128(unsafe { *items.get_unchecked(i) });
                unsafe {
                    dst.add(i).write(self.contains_v6_u128(ip));
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let sub_ptr: *const u64 = sub_buckets.as_ptr();
        let mut ring: [(u128, u64, bool); BATCH_PREFETCH_AHEAD] =
            [(0, 0, false); BATCH_PREFETCH_AHEAD];
        let mut init: usize = 0;
        while init < BATCH_PREFETCH_AHEAD {
            let ip: u128 = to_u128(unsafe { *items.get_unchecked(init) });
            let b_entry: u64 =
                unsafe { *buckets.get_unchecked((ip >> IPV6_FIRST_BYTE_SHIFT) as usize) };
            if (b_entry & BUCKET_SUBTABLE_FLAG) != 0 {
                let meta_idx: usize = (b_entry & BUCKET_LO_MASK) as usize;
                let (p_val, p_mask, s_and_m, t_off): (u128, u128, u32, u32) =
                    unsafe { *sub_meta.get_unchecked(meta_idx) };
                if (ip & p_mask) == p_val {
                    let s_shift: u32 = s_and_m & IPV6_META_SHIFT_MASK;
                    let s_mask: usize = (s_and_m >> IPV6_META_MASK_POS) as usize;
                    let sub_pos: usize = (t_off as usize) + (((ip >> s_shift) as usize) & s_mask);
                    ring[init] = (ip, sub_pos as u64, true);
                    unsafe {
                        Self::prefetch_l1(sub_ptr.add(sub_pos));
                    }
                } else {
                    ring[init] = (ip, BUCKET_EMPTY, false);
                }
            } else {
                ring[init] = (ip, b_entry, false);
            }
            init += 1;
        }
        let mut i: usize = 0;
        while i < len {
            let slot: usize = i & (BATCH_PREFETCH_AHEAD - 1);
            let (ip, entry_or_idx, is_sub): (u128, u64, bool) = ring[slot];
            let next: usize = i + BATCH_PREFETCH_AHEAD;
            if next < len {
                let nip: u128 = to_u128(unsafe { *items.get_unchecked(next) });
                let nb_entry: u64 =
                    unsafe { *buckets.get_unchecked((nip >> IPV6_FIRST_BYTE_SHIFT) as usize) };
                if (nb_entry & BUCKET_SUBTABLE_FLAG) != 0 {
                    let meta_idx: usize = (nb_entry & BUCKET_LO_MASK) as usize;
                    let (p_val, p_mask, s_and_m, t_off): (u128, u128, u32, u32) =
                        unsafe { *sub_meta.get_unchecked(meta_idx) };
                    if (nip & p_mask) == p_val {
                        let s_shift: u32 = s_and_m & IPV6_META_SHIFT_MASK;
                        let s_mask: usize = (s_and_m >> IPV6_META_MASK_POS) as usize;
                        let sub_pos: usize =
                            (t_off as usize) + (((nip >> s_shift) as usize) & s_mask);
                        ring[slot] = (nip, sub_pos as u64, true);
                        unsafe {
                            Self::prefetch_l1(sub_ptr.add(sub_pos));
                        }
                    } else {
                        ring[slot] = (nip, BUCKET_EMPTY, false);
                    }
                } else {
                    ring[slot] = (nip, nb_entry, false);
                }
            }
            let entry: u64 = if is_sub {
                unsafe { *sub_ptr.add(entry_or_idx as usize) }
            } else {
                entry_or_idx
            };
            let hit: bool = if entry == BUCKET_EMPTY {
                false
            } else if entry == BUCKET_FULL {
                true
            } else {
                let lo: usize = (entry & BUCKET_LO_MASK) as usize;
                let hi: usize = (entry >> BUCKET_HI_SHIFT) as usize;
                Self::search_v6_slice(unsafe { ranges.get_unchecked(lo..hi) }, ip)
            };
            unsafe {
                dst.add(i).write(hit);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Tests a batch of host-order `u128` IPv6 addresses into `out` with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[u128]` - Host-order IPv6 addresses to test.
    /// - `&mut Vec<bool>` - Reusable destination buffer cleared and filled in input order.
    pub fn contains_v6_u128_batch_into(&self, ips: &[u128], out: &mut Vec<bool>) {
        self.contains_v6_batch_core(ips, out, |ip: u128| ip);
    }

    /// Tests a batch of host-order `u128` IPv6 addresses with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[u128]` - Host-order IPv6 addresses to test.
    ///
    /// # Returns
    ///
    /// - `Vec<bool>` - Per-address membership results.
    pub fn contains_v6_u128_batch(&self, ips: &[u128]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(ips.len());
        self.contains_v6_u128_batch_into(ips, &mut out);
        out
    }

    /// Tests a batch of `Ipv6Addr` addresses into `out` with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[Ipv6Addr]` - IPv6 addresses to test.
    /// - `&mut Vec<bool>` - Reusable destination buffer cleared and filled in input order.
    pub fn contains_v6_batch_into(&self, addrs: &[Ipv6Addr], out: &mut Vec<bool>) {
        self.contains_v6_batch_core(addrs, out, |addr: Ipv6Addr| u128::from(addr));
    }

    /// Tests a batch of `Ipv6Addr` addresses with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[Ipv6Addr]` - IPv6 addresses to test.
    ///
    /// # Returns
    ///
    /// - `Vec<bool>` - Per-address membership results.
    pub fn contains_v6_batch(&self, addrs: &[Ipv6Addr]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(addrs.len());
        self.contains_v6_batch_into(addrs, &mut out);
        out
    }

    /// Tests a mixed batch of `IpAddr` addresses into `out` with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[IpAddr]` - Mixed IPv4/IPv6 addresses to test.
    /// - `&mut Vec<bool>` - Reusable destination buffer cleared and filled in input order.
    pub fn contains_batch_into(&self, addrs: &[IpAddr], out: &mut Vec<bool>) {
        out.clear();
        let len: usize = addrs.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        let v4_buckets: &[u64] = self.get_v4_buckets();
        let v4_sub: *const u64 = self.get_v4_sub_buckets().as_ptr();
        let v6_fast: &[u64] = self.get_v6_fast_table();
        let v6_shift: u32 = self.get_v6_fast_shift();
        let v6_mask: usize = self.get_v6_fast_mask();
        let mut i: usize = 0;
        while i < len {
            let next: usize = i + BATCH_PREFETCH_AHEAD;
            if next < len {
                match unsafe { *addrs.get_unchecked(next) } {
                    IpAddr::V4(v4) => {
                        let ip: u32 = u32::from(v4);
                        let b_entry: u64 = unsafe {
                            *v4_buckets.get_unchecked((ip >> IPV4_FIRST_OCTET_SHIFT) as usize)
                        };
                        if (b_entry as i64) < 0 {
                            let o2_idx: usize =
                                ((ip >> IPV4_SECOND_OCTET_SHIFT) as usize) & IPV4_SECOND_OCTET_MASK;
                            unsafe {
                                Self::prefetch_l1(v4_sub.add((b_entry as u32) as usize + o2_idx));
                            }
                        }
                    }
                    IpAddr::V6(v6) => {
                        if !v6_fast.is_empty() {
                            let ip_hi: u64 = (u128::from(v6) >> 64) as u64;
                            let sub_idx: usize = ((ip_hi >> v6_shift) as usize) & v6_mask;
                            unsafe {
                                Self::prefetch_l1(v6_fast.as_ptr().add(sub_idx));
                            }
                        }
                    }
                }
            }
            let hit: bool = self.contains(unsafe { *addrs.get_unchecked(i) });
            unsafe {
                dst.add(i).write(hit);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Tests a mixed batch of `IpAddr` addresses with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[IpAddr]` - Mixed IPv4/IPv6 addresses to test.
    ///
    /// # Returns
    ///
    /// - `Vec<bool>` - Per-address membership results.
    pub fn contains_batch(&self, addrs: &[IpAddr]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(addrs.len());
        self.contains_batch_into(addrs, &mut out);
        out
    }

    /// Checks whether an `IpAddr` matches any CIDR block in the set.
    ///
    /// # Arguments
    ///
    /// - `IpAddr` - The IP address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` is matched.
    #[inline(always)]
    pub fn contains(&self, addr: IpAddr) -> bool {
        match addr {
            IpAddr::V4(v4) => self.contains_v4(v4),
            IpAddr::V6(v6) => self.contains_v6(v6),
        }
    }

    /// Checks whether an `IpAddr` matches any CIDR block, also checking IPv4-mapped IPv6 addresses (`::ffff:a.b.c.d`) against IPv4 blocks.
    ///
    /// # Arguments
    ///
    /// - `IpAddr` - The IP address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` (or its mapped IPv4 form) is matched.
    #[inline(always)]
    pub fn contains_mapped(&self, addr: IpAddr) -> bool {
        match addr {
            IpAddr::V4(v4) => self.contains_v4(v4),
            IpAddr::V6(v6) => {
                if self.contains_v6(v6) {
                    return true;
                }
                match v6.to_ipv4_mapped() {
                    Some(mapped) => self.contains_v4(mapped),
                    None => false,
                }
            }
        }
    }

    /// Checks whether an `Ipv4Addr` matches any IPv4 CIDR block in the set.
    ///
    /// # Arguments
    ///
    /// - `Ipv4Addr` - The IPv4 address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` is matched.
    #[inline(always)]
    pub fn contains_v4(&self, addr: Ipv4Addr) -> bool {
        self.contains_v4_u32(u32::from(addr))
    }

    /// Checks whether a host-order `u32` IPv4 address matches any IPv4 CIDR block in the set.
    ///
    /// # Arguments
    ///
    /// - `u32` - The host-order IPv4 address.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `ip` is matched.
    #[inline(always)]
    pub fn contains_v4_u32(&self, ip: u32) -> bool {
        let bucket_idx: usize = (ip >> IPV4_FIRST_OCTET_SHIFT) as usize;
        let o2_idx: usize = ((ip >> IPV4_SECOND_OCTET_SHIFT) as usize) & IPV4_SECOND_OCTET_MASK;
        let mut entry: u64 = unsafe { *self.get_v4_buckets().get_unchecked(bucket_idx) };
        if (entry as i64) < 0 {
            let table_offset: usize = (entry as u32) as usize;
            entry = unsafe {
                *self
                    .get_v4_sub_buckets()
                    .get_unchecked(table_offset + o2_idx)
            };
        }
        if (entry & BUCKET_SLICE_FLAG) == 0 {
            let host: u32 = ip & IPV4_BUCKET_HOST_MASK;
            let lo: u32 = (entry as u32) & V4_LEAF_LO_MASK;
            let span: u32 = ((entry >> V4_LEAF_SPAN_SHIFT) as u32) & V4_LEAF_SPAN_MASK;
            return host.wrapping_sub(lo) <= span;
        }
        let lo: usize = (entry & SLICE_LO_MASK) as usize;
        let hi: usize = ((entry >> SLICE_HI_SHIFT) & SLICE_LO_MASK) as usize;
        Self::search_v4_slice(unsafe { self.get_v4_ranges().get_unchecked(lo..hi) }, ip)
    }

    /// Checks whether an entire `Ipv4Cidr` block is completely covered by this set.
    ///
    /// # Arguments
    ///
    /// - `Ipv4Cidr` - The candidate IPv4 CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if every address in `cidr` is matched by this set.
    #[inline(always)]
    pub fn contains_v4_cidr(&self, cidr: Ipv4Cidr) -> bool {
        if self.get_v4_any() {
            return true;
        }
        let start: u32 = cidr.get_network_u32();
        let end: u32 = cidr.get_last_u32();
        let bucket_idx: usize = (start >> IPV4_FIRST_OCTET_SHIFT) as usize;
        let mut entry: u64 = unsafe { *self.get_v4_buckets().get_unchecked(bucket_idx) };
        let mut active_shift: u32 = IPV4_FIRST_OCTET_SHIFT;
        if (entry as i64) < 0 {
            let table_offset: usize = (entry as u32) as usize;
            let sub_idx: usize =
                ((start >> IPV4_SECOND_OCTET_SHIFT) as usize) & IPV4_SECOND_OCTET_MASK;
            entry = unsafe {
                *self
                    .get_v4_sub_buckets()
                    .get_unchecked(table_offset + sub_idx)
            };
            active_shift = IPV4_SECOND_OCTET_SHIFT;
        }
        if entry == V4_LEAF_EMPTY {
            return false;
        }
        if (entry & BUCKET_SLICE_FLAG) == 0 {
            if (start >> active_shift) == (end >> active_shift) {
                let s_host: u32 = start & IPV4_BUCKET_HOST_MASK;
                let e_host: u32 = end & IPV4_BUCKET_HOST_MASK;
                let lo: u32 = (entry as u32) & V4_LEAF_LO_MASK;
                let span: u32 = ((entry >> V4_LEAF_SPAN_SHIFT) as u32) & V4_LEAF_SPAN_MASK;
                return s_host >= lo && (e_host - lo) <= span;
            }
            return Self::contains_v4_range_in_slice(self.get_v4_ranges(), start, end);
        }
        let lo: usize = (entry & SLICE_LO_MASK) as usize;
        let hi: usize = ((entry >> SLICE_HI_SHIFT) & SLICE_LO_MASK) as usize;
        Self::contains_v4_range_in_slice(
            unsafe { self.get_v4_ranges().get_unchecked(lo..hi) },
            start,
            end,
        )
    }

    /// Checks whether an `Ipv6Addr` matches any IPv6 CIDR block in the set.
    ///
    /// # Arguments
    ///
    /// - `Ipv6Addr` - The IPv6 address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` is matched.
    #[inline(always)]
    pub fn contains_v6(&self, addr: Ipv6Addr) -> bool {
        let fast_table: &[u64] = self.get_v6_fast_table();
        if !fast_table.is_empty() {
            let octets: [u8; 16] = addr.octets();
            let ip_hi: u64 = u64::from_be_bytes([
                octets[0], octets[1], octets[2], octets[3], octets[4], octets[5], octets[6],
                octets[7],
            ]);
            if (ip_hi & self.get_v6_fast_prefix_mask()) != self.get_v6_fast_prefix_val() {
                return false;
            }
            let sub_idx: usize =
                ((ip_hi >> self.get_v6_fast_shift()) as usize) & self.get_v6_fast_mask();
            let entry: u64 = unsafe { *fast_table.get_unchecked(sub_idx) };
            if (entry & BUCKET_SLICE_FLAG) == 0 {
                let host: u64 = ip_hi & self.get_v6_fast_rem_mask();
                let lo: u64 = entry & V6_LEAF_LO_MASK;
                let span: u64 = (entry >> V6_LEAF_SPAN_SHIFT) & V6_LEAF_SPAN_MASK;
                return host.wrapping_sub(lo) <= span;
            }
            let lo: usize = (entry & SLICE_LO_MASK) as usize;
            let hi: usize = ((entry >> SLICE_HI_SHIFT) & SLICE_LO_MASK) as usize;
            return Self::search_v6_slice(
                unsafe { self.get_v6_ranges().get_unchecked(lo..hi) },
                u128::from(addr),
            );
        }
        self.contains_v6_u128(u128::from(addr))
    }

    /// Checks whether a host-order `u128` IPv6 address matches any IPv6 CIDR block in the set.
    ///
    /// # Arguments
    ///
    /// - `u128` - The host-order IPv6 address.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `ip` is matched.
    #[inline(always)]
    pub fn contains_v6_u128(&self, ip: u128) -> bool {
        let fast_table: &[u64] = self.get_v6_fast_table();
        if !fast_table.is_empty() {
            let ip_hi: u64 = (ip >> 64) as u64;
            if (ip_hi & self.get_v6_fast_prefix_mask()) != self.get_v6_fast_prefix_val() {
                return false;
            }
            let sub_idx: usize =
                ((ip_hi >> self.get_v6_fast_shift()) as usize) & self.get_v6_fast_mask();
            let entry: u64 = unsafe { *fast_table.get_unchecked(sub_idx) };
            if (entry & BUCKET_SLICE_FLAG) == 0 {
                let host: u64 = ip_hi & self.get_v6_fast_rem_mask();
                let lo: u64 = entry & V6_LEAF_LO_MASK;
                let span: u64 = (entry >> V6_LEAF_SPAN_SHIFT) & V6_LEAF_SPAN_MASK;
                return host.wrapping_sub(lo) <= span;
            }
            let lo: usize = (entry & SLICE_LO_MASK) as usize;
            let hi: usize = ((entry >> SLICE_HI_SHIFT) & SLICE_LO_MASK) as usize;
            return Self::search_v6_slice(
                unsafe { self.get_v6_ranges().get_unchecked(lo..hi) },
                ip,
            );
        }
        let Some(buckets) = self.get_v6_buckets() else {
            return false;
        };
        let bucket_idx: usize = (ip >> IPV6_FIRST_BYTE_SHIFT) as usize;
        let mut entry: u64 = unsafe { *buckets.get_unchecked(bucket_idx) };
        if (entry & BUCKET_SUBTABLE_FLAG) != 0 {
            let meta_idx: usize = (entry & BUCKET_LO_MASK) as usize;
            let (prefix_val, prefix_mask, shift_and_mask, table_offset): (u128, u128, u32, u32) =
                unsafe { *self.get_v6_sub_meta().get_unchecked(meta_idx) };
            if (ip & prefix_mask) != prefix_val {
                return false;
            }
            let sub_shift: u32 = shift_and_mask & IPV6_META_SHIFT_MASK;
            let sub_mask: usize = (shift_and_mask >> IPV6_META_MASK_POS) as usize;
            let sub_idx: usize = ((ip >> sub_shift) as usize) & sub_mask;
            entry = unsafe {
                *self
                    .get_v6_sub_buckets()
                    .get_unchecked((table_offset as usize) + sub_idx)
            };
        }
        if entry == BUCKET_EMPTY {
            return false;
        }
        if entry == BUCKET_FULL {
            return true;
        }
        let lo: usize = (entry & BUCKET_LO_MASK) as usize;
        let hi: usize = (entry >> BUCKET_HI_SHIFT) as usize;
        Self::search_v6_slice(unsafe { self.get_v6_ranges().get_unchecked(lo..hi) }, ip)
    }

    /// Checks whether an entire `Ipv6Cidr` block is completely covered by this set.
    ///
    /// # Arguments
    ///
    /// - `Ipv6Cidr` - The candidate IPv6 CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if every address in `cidr` is matched by this set.
    #[inline(always)]
    pub fn contains_v6_cidr(&self, cidr: Ipv6Cidr) -> bool {
        if self.get_v6_any() {
            return true;
        }
        let start: u128 = cidr.get_network_u128();
        let end: u128 = cidr.get_last_u128();
        let fast_table: &[u64] = self.get_v6_fast_table();
        if !fast_table.is_empty() {
            let start_hi: u64 = (start >> 64) as u64;
            let end_hi: u64 = (end >> 64) as u64;
            let prefix_mask: u64 = self.get_v6_fast_prefix_mask();
            let prefix_val: u64 = self.get_v6_fast_prefix_val();
            if (start_hi & prefix_mask) != prefix_val || (end_hi & prefix_mask) != prefix_val {
                return false;
            }
            let shift: u32 = self.get_v6_fast_shift();
            if (start_hi >> shift) == (end_hi >> shift) {
                let sub_idx: usize = ((start_hi >> shift) as usize) & self.get_v6_fast_mask();
                let entry: u64 = unsafe { *fast_table.get_unchecked(sub_idx) };
                if entry == V6_LEAF_EMPTY {
                    return false;
                }
                if (entry & BUCKET_SLICE_FLAG) == 0 {
                    let rem_mask: u64 = self.get_v6_fast_rem_mask();
                    let s_host: u64 = start_hi & rem_mask;
                    let e_host: u64 = end_hi & rem_mask;
                    let lo: u64 = entry & V6_LEAF_LO_MASK;
                    let span: u64 = (entry >> V6_LEAF_SPAN_SHIFT) & V6_LEAF_SPAN_MASK;
                    return s_host >= lo && (e_host - lo) <= span;
                }
                let lo: usize = (entry & SLICE_LO_MASK) as usize;
                let hi: usize = ((entry >> SLICE_HI_SHIFT) & SLICE_LO_MASK) as usize;
                return Self::contains_v6_range_in_slice(
                    unsafe { self.get_v6_ranges().get_unchecked(lo..hi) },
                    start,
                    end,
                );
            }
            return Self::contains_v6_range_in_slice(self.get_v6_ranges(), start, end);
        }
        let Some(buckets) = self.get_v6_buckets() else {
            return false;
        };
        let bucket_idx: usize = (start >> IPV6_FIRST_BYTE_SHIFT) as usize;
        let mut entry: u64 = unsafe { *buckets.get_unchecked(bucket_idx) };
        let mut active_shift: u32 = IPV6_FIRST_BYTE_SHIFT;
        if (entry & BUCKET_SUBTABLE_FLAG) != 0 {
            let meta_idx: usize = (entry & BUCKET_LO_MASK) as usize;
            let (prefix_val, prefix_mask, shift_and_mask, table_offset): (u128, u128, u32, u32) =
                unsafe { *self.get_v6_sub_meta().get_unchecked(meta_idx) };
            if (start & prefix_mask) != prefix_val {
                return false;
            }
            let sub_shift: u32 = shift_and_mask & IPV6_META_SHIFT_MASK;
            let sub_mask: usize = (shift_and_mask >> IPV6_META_MASK_POS) as usize;
            let sub_idx: usize = ((start >> sub_shift) as usize) & sub_mask;
            entry = unsafe {
                *self
                    .get_v6_sub_buckets()
                    .get_unchecked((table_offset as usize) + sub_idx)
            };
            active_shift = sub_shift;
        }
        if entry == BUCKET_EMPTY {
            return false;
        }
        if entry == BUCKET_FULL {
            if (start >> active_shift) == (end >> active_shift) {
                return true;
            }
            return Self::contains_v6_range_in_slice(self.get_v6_ranges(), start, end);
        }
        let lo: usize = (entry & BUCKET_LO_MASK) as usize;
        let hi: usize = (entry >> BUCKET_HI_SHIFT) as usize;
        Self::contains_v6_range_in_slice(
            unsafe { self.get_v6_ranges().get_unchecked(lo..hi) },
            start,
            end,
        )
    }

    /// Checks whether an entire `IpCidr` block is completely covered by this set.
    ///
    /// # Arguments
    ///
    /// - `IpCidr` - The candidate IPv4 or IPv6 CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if every address in `cidr` is matched by this set.
    #[inline(always)]
    pub fn contains_cidr(&self, cidr: IpCidr) -> bool {
        match cidr {
            IpCidr::V4(v4) => self.contains_v4_cidr(v4),
            IpCidr::V6(v6) => self.contains_v6_cidr(v6),
        }
    }

    /// Returns `true` if `cidr` shares at least one address with any range in `self`.
    ///
    /// # Arguments
    ///
    /// - `IpCidr` - Candidate IPv4 or IPv6 CIDR block.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any overlap exists.
    pub fn overlaps_cidr(&self, cidr: IpCidr) -> bool {
        match cidr {
            IpCidr::V4(v4) => {
                if self.get_v4_any() {
                    return true;
                }
                let ranges: &[(u32, u32)] = self.get_v4_ranges();
                if ranges.is_empty() {
                    return false;
                }
                let start: u32 = v4.get_network_u32();
                let end: u32 = v4.get_last_u32();
                let bucket_idx: usize = (start >> IPV4_FIRST_OCTET_SHIFT) as usize;
                let mut entry: u64 = unsafe { *self.get_v4_buckets().get_unchecked(bucket_idx) };
                let mut active_shift: u32 = IPV4_FIRST_OCTET_SHIFT;
                if (entry as i64) < 0 {
                    let table_offset: usize = (entry as u32) as usize;
                    let sub_idx: usize =
                        ((start >> IPV4_SECOND_OCTET_SHIFT) as usize) & IPV4_SECOND_OCTET_MASK;
                    entry = unsafe {
                        *self
                            .get_v4_sub_buckets()
                            .get_unchecked(table_offset + sub_idx)
                    };
                    active_shift = IPV4_SECOND_OCTET_SHIFT;
                }
                if (start >> active_shift) == (end >> active_shift) {
                    if entry == V4_LEAF_EMPTY {
                        return false;
                    }
                    if (entry & BUCKET_SLICE_FLAG) == 0 {
                        let s_host: u32 = start & IPV4_BUCKET_HOST_MASK;
                        let e_host: u32 = end & IPV4_BUCKET_HOST_MASK;
                        let lo: u32 = (entry as u32) & V4_LEAF_LO_MASK;
                        let span: u32 = ((entry >> V4_LEAF_SPAN_SHIFT) as u32) & V4_LEAF_SPAN_MASK;
                        return s_host <= lo + span && e_host >= lo;
                    }
                    let lo: usize = (entry & SLICE_LO_MASK) as usize;
                    let hi: usize = ((entry >> SLICE_HI_SHIFT) & SLICE_LO_MASK) as usize;
                    let slice: &[(u32, u32)] = unsafe { ranges.get_unchecked(lo..hi) };
                    let idx: usize = Self::lower_bound_v4(slice, start);
                    return (slice[idx].0 <= end && slice[idx].1 >= start)
                        || (idx + 1 < slice.len() && slice[idx + 1].0 <= end);
                }
                let idx: usize = Self::lower_bound_v4(ranges, start);
                (ranges[idx].0 <= end && ranges[idx].1 >= start)
                    || (idx + 1 < ranges.len() && ranges[idx + 1].0 <= end)
            }
            IpCidr::V6(v6) => {
                if self.get_v6_any() {
                    return true;
                }
                let ranges: &[(u128, u128)] = self.get_v6_ranges();
                if ranges.is_empty() {
                    return false;
                }
                let start: u128 = v6.get_network_u128();
                let end: u128 = v6.get_last_u128();
                let fast_table: &[u64] = self.get_v6_fast_table();
                if !fast_table.is_empty() {
                    let start_hi: u64 = (start >> 64) as u64;
                    let end_hi: u64 = (end >> 64) as u64;
                    let prefix_mask: u64 = self.get_v6_fast_prefix_mask();
                    if (start_hi & prefix_mask) == (end_hi & prefix_mask) {
                        if (start_hi & prefix_mask) != self.get_v6_fast_prefix_val() {
                            return false;
                        }
                        let shift: u32 = self.get_v6_fast_shift();
                        if (start_hi >> shift) == (end_hi >> shift) {
                            let sub_idx: usize =
                                ((start_hi >> shift) as usize) & self.get_v6_fast_mask();
                            let entry: u64 = unsafe { *fast_table.get_unchecked(sub_idx) };
                            if entry == V6_LEAF_EMPTY {
                                return false;
                            }
                            if (entry & BUCKET_SLICE_FLAG) == 0 {
                                let rem_mask: u64 = self.get_v6_fast_rem_mask();
                                let s_host: u64 = start_hi & rem_mask;
                                let e_host: u64 = end_hi & rem_mask;
                                let lo: u64 = entry & V6_LEAF_LO_MASK;
                                let span: u64 = (entry >> V6_LEAF_SPAN_SHIFT) & V6_LEAF_SPAN_MASK;
                                return s_host <= lo + span && e_host >= lo;
                            }
                            let lo: usize = (entry & SLICE_LO_MASK) as usize;
                            let hi: usize = ((entry >> SLICE_HI_SHIFT) & SLICE_LO_MASK) as usize;
                            let slice: &[(u128, u128)] = unsafe { ranges.get_unchecked(lo..hi) };
                            let idx: usize = Self::lower_bound_v6(slice, start);
                            return (slice[idx].0 <= end && slice[idx].1 >= start)
                                || (idx + 1 < slice.len() && slice[idx + 1].0 <= end);
                        }
                    }
                } else if (start >> IPV6_FIRST_BYTE_SHIFT) == (end >> IPV6_FIRST_BYTE_SHIFT) {
                    // SAFETY: `!v6_any && !ranges.is_empty() && fast_table.is_empty()` guarantees `build_v6_index` populated `v6_buckets`.
                    let buckets: &[u64; RADIX_BUCKET_COUNT] =
                        unsafe { self.get_v6_buckets().unwrap_unchecked() };
                    let bucket_idx: usize = (start >> IPV6_FIRST_BYTE_SHIFT) as usize;
                    let mut entry: u64 = unsafe { *buckets.get_unchecked(bucket_idx) };
                    let mut narrow_ready: bool = true;
                    if (entry & BUCKET_SUBTABLE_FLAG) != 0 {
                        let meta_idx: usize = (entry & BUCKET_LO_MASK) as usize;
                        let (prefix_val, prefix_mask, shift_and_mask, table_offset): (
                            u128,
                            u128,
                            u32,
                            u32,
                        ) = unsafe { *self.get_v6_sub_meta().get_unchecked(meta_idx) };
                        if (start & prefix_mask) == (end & prefix_mask) {
                            if (start & prefix_mask) != prefix_val {
                                return false;
                            }
                            let sub_shift: u32 = shift_and_mask & IPV6_META_SHIFT_MASK;
                            if (start >> sub_shift) == (end >> sub_shift) {
                                let sub_mask: usize =
                                    (shift_and_mask >> IPV6_META_MASK_POS) as usize;
                                let sub_idx: usize = ((start >> sub_shift) as usize) & sub_mask;
                                entry = unsafe {
                                    *self
                                        .get_v6_sub_buckets()
                                        .get_unchecked((table_offset as usize) + sub_idx)
                                };
                            } else {
                                narrow_ready = false;
                            }
                        } else {
                            narrow_ready = false;
                        }
                    }
                    if narrow_ready {
                        if entry == BUCKET_EMPTY {
                            return false;
                        }
                        if entry == BUCKET_FULL {
                            return true;
                        }
                        let lo: usize = (entry & BUCKET_LO_MASK) as usize;
                        let hi: usize = (entry >> BUCKET_HI_SHIFT) as usize;
                        let slice: &[(u128, u128)] = unsafe { ranges.get_unchecked(lo..hi) };
                        let idx: usize = Self::lower_bound_v6(slice, start);
                        return (slice[idx].0 <= end && slice[idx].1 >= start)
                            || (idx + 1 < slice.len() && slice[idx + 1].0 <= end);
                    }
                }
                let idx: usize = Self::lower_bound_v6(ranges, start);
                (ranges[idx].0 <= end && ranges[idx].1 >= start)
                    || (idx + 1 < ranges.len() && ranges[idx + 1].0 <= end)
            }
        }
    }

    /// Merges and coalesces two sorted disjoint IPv4 interval slices using galloping disjoint-run and tail bulk copies.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32)]` - First sorted disjoint inclusive IPv4 interval slice.
    /// - `&[(u32, u32)]` - Second sorted disjoint inclusive IPv4 interval slice.
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, u32)>` - Coalesced sorted disjoint IPv4 intervals.
    fn merge_coalesce_v4(a: &[(u32, u32)], b: &[(u32, u32)]) -> Vec<(u32, u32)> {
        let a_len: usize = a.len();
        let b_len: usize = b.len();
        if a_len == 0 {
            return b.to_vec();
        }
        if b_len == 0 {
            return a.to_vec();
        }
        let mut out: Vec<(u32, u32)> = Vec::with_capacity(a_len + b_len);
        let a_ptr: *const (u32, u32) = a.as_ptr();
        let b_ptr: *const (u32, u32) = b.as_ptr();
        let out_ptr: *mut (u32, u32) = out.as_mut_ptr();
        let mut out_len: usize = 0;
        let mut i: usize = 0;
        let mut j: usize = 0;
        let (mut cur_start, mut cur_end): (u32, u32) = if unsafe { (*a_ptr).0 <= (*b_ptr).0 } {
            i = 1;
            unsafe { *a_ptr }
        } else {
            j = 1;
            unsafe { *b_ptr }
        };
        unsafe {
            while i < a_len && j < b_len {
                let a_item: (u32, u32) = *a_ptr.add(i);
                let b_item: (u32, u32) = *b_ptr.add(j);
                if a_item.0 <= b_item.0 {
                    if a_item.0 <= cur_end.saturating_add(1) {
                        if a_item.1 > cur_end {
                            cur_end = a_item.1;
                        }
                        i += 1;
                    } else {
                        out_ptr.add(out_len).write((cur_start, cur_end));
                        out_len += 1;
                        if a_item.1.saturating_add(1) < b_item.0 {
                            let run_end: usize =
                                Self::advance_sorted_end_lt(a, i + 1, b_item.0 - 1);
                            let run_len: usize = run_end - i;
                            copy_nonoverlapping(a_ptr.add(i), out_ptr.add(out_len), run_len);
                            out_len += run_len;
                            i = run_end;
                            if i < a_len && (*a_ptr.add(i)).0 <= b_item.0 {
                                let next_a: (u32, u32) = *a_ptr.add(i);
                                cur_start = next_a.0;
                                cur_end = next_a.1;
                                i += 1;
                            } else {
                                cur_start = b_item.0;
                                cur_end = b_item.1;
                                j += 1;
                            }
                        } else {
                            cur_start = a_item.0;
                            cur_end = a_item.1;
                            i += 1;
                        }
                    }
                } else if b_item.0 <= cur_end.saturating_add(1) {
                    if b_item.1 > cur_end {
                        cur_end = b_item.1;
                    }
                    j += 1;
                } else {
                    out_ptr.add(out_len).write((cur_start, cur_end));
                    out_len += 1;
                    if b_item.1.saturating_add(1) < a_item.0 {
                        let run_end: usize = Self::advance_sorted_end_lt(b, j + 1, a_item.0 - 1);
                        let run_len: usize = run_end - j;
                        copy_nonoverlapping(b_ptr.add(j), out_ptr.add(out_len), run_len);
                        out_len += run_len;
                        j = run_end;
                        if j < b_len && (*b_ptr.add(j)).0 < a_item.0 {
                            let next_b: (u32, u32) = *b_ptr.add(j);
                            cur_start = next_b.0;
                            cur_end = next_b.1;
                            j += 1;
                        } else {
                            cur_start = a_item.0;
                            cur_end = a_item.1;
                            i += 1;
                        }
                    } else {
                        cur_start = b_item.0;
                        cur_end = b_item.1;
                        j += 1;
                    }
                }
            }
            let (rem_ptr, mut rem_i, rem_len): (*const (u32, u32), usize, usize) = if i < a_len {
                (a_ptr, i, a_len)
            } else {
                (b_ptr, j, b_len)
            };
            while rem_i < rem_len {
                let item: (u32, u32) = *rem_ptr.add(rem_i);
                if item.0 <= cur_end.saturating_add(1) {
                    if item.1 > cur_end {
                        cur_end = item.1;
                    }
                    rem_i += 1;
                } else {
                    break;
                }
            }
            out_ptr.add(out_len).write((cur_start, cur_end));
            out_len += 1;
            let tail: usize = rem_len - rem_i;
            if tail > 0 {
                copy_nonoverlapping(rem_ptr.add(rem_i), out_ptr.add(out_len), tail);
                out_len += tail;
            }
            out.set_len(out_len);
        }
        out
    }

    /// Merges and coalesces two sorted disjoint IPv6 interval slices using galloping disjoint-run and tail bulk copies.
    ///
    /// # Arguments
    ///
    /// - `&[(u128, u128)]` - First sorted disjoint inclusive IPv6 interval slice.
    /// - `&[(u128, u128)]` - Second sorted disjoint inclusive IPv6 interval slice.
    ///
    /// # Returns
    ///
    /// - `Vec<(u128, u128)>` - Coalesced sorted disjoint IPv6 intervals.
    fn merge_coalesce_v6(a: &[(u128, u128)], b: &[(u128, u128)]) -> Vec<(u128, u128)> {
        let a_len: usize = a.len();
        let b_len: usize = b.len();
        if a_len == 0 {
            return b.to_vec();
        }
        if b_len == 0 {
            return a.to_vec();
        }
        let mut out: Vec<(u128, u128)> = Vec::with_capacity(a_len + b_len);
        let a_ptr: *const (u128, u128) = a.as_ptr();
        let b_ptr: *const (u128, u128) = b.as_ptr();
        let out_ptr: *mut (u128, u128) = out.as_mut_ptr();
        let mut out_len: usize = 0;
        let mut i: usize = 0;
        let mut j: usize = 0;
        let (mut cur_start, mut cur_end): (u128, u128) = if unsafe { (*a_ptr).0 <= (*b_ptr).0 } {
            i = 1;
            unsafe { *a_ptr }
        } else {
            j = 1;
            unsafe { *b_ptr }
        };
        unsafe {
            while i < a_len && j < b_len {
                let a_item: (u128, u128) = *a_ptr.add(i);
                let b_item: (u128, u128) = *b_ptr.add(j);
                if a_item.0 <= b_item.0 {
                    if a_item.0 <= cur_end.saturating_add(1) {
                        if a_item.1 > cur_end {
                            cur_end = a_item.1;
                        }
                        i += 1;
                    } else {
                        out_ptr.add(out_len).write((cur_start, cur_end));
                        out_len += 1;
                        if a_item.1.saturating_add(1) < b_item.0 {
                            let run_end: usize =
                                Self::advance_sorted_end_lt(a, i + 1, b_item.0 - 1);
                            let run_len: usize = run_end - i;
                            copy_nonoverlapping(a_ptr.add(i), out_ptr.add(out_len), run_len);
                            out_len += run_len;
                            i = run_end;
                            if i < a_len && (*a_ptr.add(i)).0 <= b_item.0 {
                                let next_a: (u128, u128) = *a_ptr.add(i);
                                cur_start = next_a.0;
                                cur_end = next_a.1;
                                i += 1;
                            } else {
                                cur_start = b_item.0;
                                cur_end = b_item.1;
                                j += 1;
                            }
                        } else {
                            cur_start = a_item.0;
                            cur_end = a_item.1;
                            i += 1;
                        }
                    }
                } else if b_item.0 <= cur_end.saturating_add(1) {
                    if b_item.1 > cur_end {
                        cur_end = b_item.1;
                    }
                    j += 1;
                } else {
                    out_ptr.add(out_len).write((cur_start, cur_end));
                    out_len += 1;
                    if b_item.1.saturating_add(1) < a_item.0 {
                        let run_end: usize = Self::advance_sorted_end_lt(b, j + 1, a_item.0 - 1);
                        let run_len: usize = run_end - j;
                        copy_nonoverlapping(b_ptr.add(j), out_ptr.add(out_len), run_len);
                        out_len += run_len;
                        j = run_end;
                        if j < b_len && (*b_ptr.add(j)).0 < a_item.0 {
                            let next_b: (u128, u128) = *b_ptr.add(j);
                            cur_start = next_b.0;
                            cur_end = next_b.1;
                            j += 1;
                        } else {
                            cur_start = a_item.0;
                            cur_end = a_item.1;
                            i += 1;
                        }
                    } else {
                        cur_start = b_item.0;
                        cur_end = b_item.1;
                        j += 1;
                    }
                }
            }
            let (rem_ptr, mut rem_i, rem_len): (*const (u128, u128), usize, usize) = if i < a_len {
                (a_ptr, i, a_len)
            } else {
                (b_ptr, j, b_len)
            };
            while rem_i < rem_len {
                let item: (u128, u128) = *rem_ptr.add(rem_i);
                if item.0 <= cur_end.saturating_add(1) {
                    if item.1 > cur_end {
                        cur_end = item.1;
                    }
                    rem_i += 1;
                } else {
                    break;
                }
            }
            out_ptr.add(out_len).write((cur_start, cur_end));
            out_len += 1;
            let tail: usize = rem_len - rem_i;
            if tail > 0 {
                copy_nonoverlapping(rem_ptr.add(rem_i), out_ptr.add(out_len), tail);
                out_len += tail;
            }
            out.set_len(out_len);
        }
        out
    }

    /// Compiles an [`IpCidrSet`] directly from already-sorted, non-adjacent coalesced intervals.
    ///
    /// # Arguments
    ///
    /// - `Vec<(u32, u32)>` - Sorted, strictly disjoint, non-adjacent IPv4 intervals.
    /// - `Vec<(u128, u128)>` - Sorted, strictly disjoint, non-adjacent IPv6 intervals.
    ///
    /// # Returns
    ///
    /// - `Self` - Indexed CIDR lookup set.
    pub(crate) fn build_from_coalesced(
        v4_ranges: Vec<(u32, u32)>,
        v6_ranges: Vec<(u128, u128)>,
    ) -> Self {
        let v4_any: bool = v4_ranges.len() == 1 && v4_ranges[0] == (0, u32::MAX);
        let (v4_buckets, v4_sub_buckets): V4RadixIndex = if v4_any {
            ([V4_LEAF_FULL; RADIX_BUCKET_COUNT], Vec::new())
        } else {
            Self::build_v4_index(&v4_ranges)
        };
        let v6_any: bool = v6_ranges.len() == 1 && v6_ranges[0] == (0, u128::MAX);
        let (
            (
                v6_fast_prefix_val,
                v6_fast_prefix_mask,
                v6_fast_rem_mask,
                v6_fast_shift,
                v6_fast_mask,
                v6_fast_table,
            ),
            (v6_buckets, v6_sub_meta, v6_sub_buckets),
        ): V6CompiledIndex = if v6_any {
            (
                (0, 0, 0, 0, 0, vec![V6_LEAF_FULL]),
                (None, Vec::new(), Vec::new()),
            )
        } else if let Some(fast) = Self::build_v6_fast_index(&v6_ranges) {
            (fast, (None, Vec::new(), Vec::new()))
        } else {
            (
                (0, 0, 0, 0, 0, Vec::new()),
                Self::build_v6_index(&v6_ranges),
            )
        };
        Self {
            v4_ranges,
            v4_sub_buckets,
            v4_any,
            v6_fast_prefix_val,
            v6_fast_prefix_mask,
            v6_fast_rem_mask,
            v6_fast_shift,
            v6_fast_mask,
            v6_fast_table,
            v6_ranges,
            v6_buckets,
            v6_sub_meta,
            v6_sub_buckets,
            v6_any,
            v4_buckets,
        }
    }

    /// Returns a new [`IpCidrSet`] representing the union (`self ∪ other`).
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other CIDR set to combine with `self`.
    ///
    /// # Returns
    ///
    /// - `Self` - Coalesced union set.
    pub fn union(&self, other: &Self) -> Self {
        let v4_ranges: Vec<(u32, u32)> =
            Self::merge_coalesce_v4(self.get_v4_ranges(), other.get_v4_ranges());
        let v6_ranges: Vec<(u128, u128)> =
            Self::merge_coalesce_v6(self.get_v6_ranges(), other.get_v6_ranges());
        Self::build_from_coalesced(v4_ranges, v6_ranges)
    }

    /// Advances `idx` past all sorted disjoint intervals whose inclusive end is strictly less than `target` via galloping search.
    ///
    /// # Arguments
    ///
    /// - `&[(T, T)]` - Sorted disjoint inclusive intervals.
    /// - `usize` - Starting index within `slice`.
    /// - `T` - Lower bound threshold.
    ///
    /// # Returns
    ///
    /// - `usize` - First index `>= idx` with `slice[i].1 >= target`, or `slice.len()`.
    #[inline(always)]
    fn advance_sorted_end_lt<T>(slice: &[(T, T)], mut idx: usize, target: T) -> usize
    where
        T: Copy + Ord,
    {
        let len: usize = slice.len();
        if idx >= len || unsafe { slice.get_unchecked(idx).1 } >= target {
            return idx;
        }
        let mut step: usize = 1;
        while idx + step < len && unsafe { slice.get_unchecked(idx + step).1 } < target {
            idx += step;
            step <<= 1;
        }
        let mut lo: usize = idx + 1;
        let mut hi: usize = (idx + step).min(len);
        while lo < hi {
            let mid: usize = lo + ((hi - lo) >> 1);
            if unsafe { slice.get_unchecked(mid).1 } < target {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// Intersects two sorted disjoint interval slices using exponential galloping in `O(min(m, n) log(max/min))`.
    ///
    /// # Arguments
    ///
    /// - `&[(T, T)]` - First sorted disjoint inclusive interval slice.
    /// - `&[(T, T)]` - Second sorted disjoint inclusive interval slice.
    ///
    /// # Returns
    ///
    /// - `Vec<(T, T)>` - Sorted disjoint intersection intervals.
    fn intersect_sorted<T>(a: &[(T, T)], b: &[(T, T)]) -> Vec<(T, T)>
    where
        T: Copy + Ord,
    {
        let a_len: usize = a.len();
        let b_len: usize = b.len();
        if a_len == 0 || b_len == 0 {
            return Vec::new();
        }
        let mut out: Vec<(T, T)> = Vec::with_capacity(a_len.min(b_len));
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < a_len && j < b_len {
            let (a0, a1): (T, T) = unsafe { *a.get_unchecked(i) };
            let (b0, b1): (T, T) = unsafe { *b.get_unchecked(j) };
            if a1 < b0 {
                i = Self::advance_sorted_end_lt(a, i + 1, b0);
                continue;
            }
            if b1 < a0 {
                j = Self::advance_sorted_end_lt(b, j + 1, a0);
                continue;
            }
            out.push((a0.max(b0), a1.min(b1)));
            if a1 < b1 {
                i += 1;
            } else {
                j += 1;
            }
        }
        out
    }

    /// Returns a new [`IpCidrSet`] representing the intersection (`self ∩ other`).
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other CIDR set to intersect with `self`.
    ///
    /// # Returns
    ///
    /// - `Self` - Coalesced intersection set.
    pub fn intersect(&self, other: &Self) -> Self {
        let v4_ranges: Vec<(u32, u32)> =
            Self::intersect_sorted(self.get_v4_ranges(), other.get_v4_ranges());
        let v6_ranges: Vec<(u128, u128)> =
            Self::intersect_sorted(self.get_v6_ranges(), other.get_v6_ranges());
        Self::build_from_coalesced(v4_ranges, v6_ranges)
    }

    /// Subtracts sorted disjoint `u32` intervals (`a \ b`) using galloping skips and bulk tail copies.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32)]` - Minuend sorted disjoint IPv4 intervals.
    /// - `&[(u32, u32)]` - Subtrahend sorted disjoint IPv4 intervals.
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, u32)>` - Remaining intervals in `a` not covered by `b`.
    fn diff_sorted_v4(a: &[(u32, u32)], b: &[(u32, u32)]) -> Vec<(u32, u32)> {
        if a.is_empty() {
            return Vec::new();
        }
        if b.is_empty() {
            return a.to_vec();
        }
        let mut out: Vec<(u32, u32)> = Vec::with_capacity(a.len());
        let mut j: usize = 0;
        let b_len: usize = b.len();
        for (ai, &(start, end)) in a.iter().enumerate() {
            let mut cur: u32 = start;
            let mut exhausted: bool = false;
            j = Self::advance_sorted_end_lt(b, j, cur);
            if j == b_len {
                out.extend_from_slice(&a[ai..]);
                break;
            }
            let mut k: usize = j;
            while k < b_len && b[k].0 <= end {
                if b[k].0 > cur {
                    out.push((cur, b[k].0 - 1));
                }
                if b[k].1 >= end {
                    exhausted = true;
                    break;
                }
                cur = b[k].1 + 1;
                k += 1;
            }
            j = k;
            if !exhausted {
                out.push((cur, end));
            }
        }
        out
    }

    /// Subtracts sorted disjoint `u128` intervals (`a \ b`) using galloping skips and bulk tail copies.
    ///
    /// # Arguments
    ///
    /// - `&[(u128, u128)]` - Minuend sorted disjoint IPv6 intervals.
    /// - `&[(u128, u128)]` - Subtrahend sorted disjoint IPv6 intervals.
    ///
    /// # Returns
    ///
    /// - `Vec<(u128, u128)>` - Remaining intervals in `a` not covered by `b`.
    fn diff_sorted_v6(a: &[(u128, u128)], b: &[(u128, u128)]) -> Vec<(u128, u128)> {
        if a.is_empty() {
            return Vec::new();
        }
        if b.is_empty() {
            return a.to_vec();
        }
        let mut out: Vec<(u128, u128)> = Vec::with_capacity(a.len());
        let mut j: usize = 0;
        let b_len: usize = b.len();
        for (ai, &(start, end)) in a.iter().enumerate() {
            let mut cur: u128 = start;
            let mut exhausted: bool = false;
            j = Self::advance_sorted_end_lt(b, j, cur);
            if j == b_len {
                out.extend_from_slice(&a[ai..]);
                break;
            }
            let mut k: usize = j;
            while k < b_len && b[k].0 <= end {
                if b[k].0 > cur {
                    out.push((cur, b[k].0 - 1));
                }
                if b[k].1 >= end {
                    exhausted = true;
                    break;
                }
                cur = b[k].1 + 1;
                k += 1;
            }
            j = k;
            if !exhausted {
                out.push((cur, end));
            }
        }
        out
    }

    /// Returns a new [`IpCidrSet`] representing the set difference (`self \ other`).
    ///
    /// # Arguments
    ///
    /// - `&Self` - CIDR set to subtract from `self`.
    ///
    /// # Returns
    ///
    /// - `Self` - Remaining CIDR set not covered by `other`.
    pub fn difference(&self, other: &Self) -> Self {
        let v4_ranges: Vec<(u32, u32)> =
            Self::diff_sorted_v4(self.get_v4_ranges(), other.get_v4_ranges());
        let v6_ranges: Vec<(u128, u128)> =
            Self::diff_sorted_v6(self.get_v6_ranges(), other.get_v6_ranges());
        Self::build_from_coalesced(v4_ranges, v6_ranges)
    }

    /// Verifies whether a sorted disjoint IPv4 slice contains an interval covering `[start, end]`.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32)]` - Non-empty sorted disjoint IPv4 intervals.
    /// - `u32` - Query range start.
    /// - `u32` - Query range inclusive end.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if one interval covers `[start, end]`.
    #[inline(always)]
    fn contains_v4_range_in_slice(slice: &[(u32, u32)], start: u32, end: u32) -> bool {
        let len: usize = slice.len();
        if len <= LINEAR_SCAN_THRESHOLD {
            for &(r_start, r_end) in slice {
                if start < r_start {
                    return false;
                }
                if start <= r_end {
                    return end <= r_end;
                }
            }
            return false;
        }
        let idx: usize = Self::lower_bound_v4(slice, start);
        let (r_start, r_end): (u32, u32) = unsafe { *slice.get_unchecked(idx) };
        start >= r_start && end <= r_end
    }

    /// Verifies whether a sorted disjoint IPv6 slice contains an interval covering `[start, end]`.
    ///
    /// # Arguments
    ///
    /// - `&[(u128, u128)]` - Non-empty sorted disjoint IPv6 intervals.
    /// - `u128` - Query range start.
    /// - `u128` - Query range inclusive end.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if one interval covers `[start, end]`.
    #[inline(always)]
    fn contains_v6_range_in_slice(slice: &[(u128, u128)], start: u128, end: u128) -> bool {
        let len: usize = slice.len();
        if len <= LINEAR_SCAN_THRESHOLD {
            for &(r_start, r_end) in slice {
                if start < r_start {
                    return false;
                }
                if start <= r_end {
                    return end <= r_end;
                }
            }
            return false;
        }
        let idx: usize = Self::lower_bound_v6(slice, start);
        let (r_start, r_end): (u128, u128) = unsafe { *slice.get_unchecked(idx) };
        start >= r_start && end <= r_end
    }

    /// Performs branchless binary search locating the greatest index with `slice[idx].0 <= ip`.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32)]` - Non-empty sorted disjoint IPv4 intervals.
    /// - `u32` - Host-order IPv4 address.
    ///
    /// # Returns
    ///
    /// - `usize` - Candidate interval index (`0` when `ip < slice[0].0`).
    #[inline(always)]
    pub(crate) fn lower_bound_v4(slice: &[(u32, u32)], ip: u32) -> usize {
        let mut size: usize = slice.len();
        let mut base: usize = 0;
        while size > 1 {
            let half: usize = size >> 1;
            let mid: usize = base + half;
            let mid_start: u32 = unsafe { slice.get_unchecked(mid).0 };
            base = if mid_start <= ip { mid } else { base };
            size -= half;
        }
        base
    }

    /// Performs branchless binary search locating the greatest index with `slice[idx].0 <= ip`.
    ///
    /// # Arguments
    ///
    /// - `&[(u128, u128)]` - Non-empty sorted disjoint IPv6 intervals.
    /// - `u128` - Host-order IPv6 address.
    ///
    /// # Returns
    ///
    /// - `usize` - Candidate interval index (`0` when `ip < slice[0].0`).
    #[inline(always)]
    pub(crate) fn lower_bound_v6(slice: &[(u128, u128)], ip: u128) -> usize {
        let mut size: usize = slice.len();
        let mut base: usize = 0;
        while size > 1 {
            let half: usize = size >> 1;
            let mid: usize = base + half;
            let mid_start: u128 = unsafe { slice.get_unchecked(mid).0 };
            base = if mid_start <= ip { mid } else { base };
            size -= half;
        }
        base
    }

    /// Searches a sorted, disjoint IPv4 range slice for membership of `ip`.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32)]` - Non-empty disjoint sorted `[start, end]` intervals.
    /// - `u32` - Host-order IPv4 address to find.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `ip` lies inside any interval.
    #[inline(always)]
    pub(crate) fn search_v4_slice(slice: &[(u32, u32)], ip: u32) -> bool {
        let len: usize = slice.len();
        if len <= LINEAR_SCAN_THRESHOLD {
            for &(start, end) in slice {
                if ip < start {
                    return false;
                }
                if ip <= end {
                    return true;
                }
            }
            return false;
        }
        let base: usize = Self::lower_bound_v4(slice, ip);
        let (start, end): (u32, u32) = unsafe { *slice.get_unchecked(base) };
        ip >= start && ip <= end
    }

    /// Searches a sorted, disjoint IPv6 range slice for membership of `ip`.
    ///
    /// # Arguments
    ///
    /// - `&[(u128, u128)]` - Non-empty disjoint sorted `[start, end]` intervals.
    /// - `u128` - Host-order IPv6 address to find.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `ip` lies inside any interval.
    #[inline(always)]
    pub(crate) fn search_v6_slice(slice: &[(u128, u128)], ip: u128) -> bool {
        let len: usize = slice.len();
        if len == 1 {
            let (start, end): (u128, u128) = unsafe { *slice.get_unchecked(0) };
            return ip >= start && ip <= end;
        }
        if len <= LINEAR_SCAN_THRESHOLD {
            for &(start, end) in slice {
                if ip < start {
                    return false;
                }
                if ip <= end {
                    return true;
                }
            }
            return false;
        }
        let base: usize = Self::lower_bound_v6(slice, ip);
        let (start, end): (u128, u128) = unsafe { *slice.get_unchecked(base) };
        ip >= start && ip <= end
    }

    /// Sorts and coalesces overlapping or adjacent IPv4 intervals in place.
    ///
    /// # Arguments
    ///
    /// - `Vec<(u32, u32)>` - Raw unsorted intervals.
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, u32)>` - Strictly disjoint sorted intervals.
    pub(crate) fn coalesce_v4(mut raw: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
        let len: usize = raw.len();
        if len <= 1 {
            return raw;
        }
        if len < V4_COALESCE_RADIX_THRESHOLD {
            raw.sort_unstable_by_key(|range: &(u32, u32)| range.0);
            let mut write: usize = 0;
            let mut cur_start: u32 = raw[0].0;
            let mut cur_end: u32 = raw[0].1;
            let mut read: usize = 1;
            while read < len {
                let (start, end): (u32, u32) = raw[read];
                if start <= cur_end.saturating_add(1) {
                    if end > cur_end {
                        cur_end = end;
                    }
                } else {
                    raw[write] = (cur_start, cur_end);
                    write += 1;
                    cur_start = start;
                    cur_end = end;
                }
                read += 1;
            }
            raw[write] = (cur_start, cur_end);
            raw.truncate(write + 1);
            return raw;
        }
        let first_start: u32 = raw[0].0;
        let mut diff: u32 = 0;
        for &(start, _) in &raw {
            diff |= start ^ first_start;
        }
        if diff == 0 {
            let mut max_end: u32 = raw[0].1;
            for &(_, end) in &raw[1..] {
                if end > max_end {
                    max_end = end;
                }
            }
            raw[0] = (first_start, max_end);
            raw.truncate(1);
            return raw;
        }
        let shift: u32 = (32u32 - diff.leading_zeros()).saturating_sub(8);
        let mut counts: [u32; RADIX_BUCKET_COUNT] = [0u32; RADIX_BUCKET_COUNT];
        for &(start, _) in &raw {
            unsafe {
                *counts.get_unchecked_mut(((start >> shift) & 0xFF) as usize) += 1;
            }
        }
        let mut offsets: [usize; RADIX_BUCKET_COUNT] = [0usize; RADIX_BUCKET_COUNT];
        let mut acc: usize = 0;
        let mut b: usize = 0;
        while b < RADIX_BUCKET_COUNT {
            offsets[b] = acc;
            acc += counts[b] as usize;
            b += 1;
        }
        let mut buckets: Vec<(u32, u32)> = Vec::with_capacity(len);
        let spare: &mut [MaybeUninit<(u32, u32)>] = buckets.spare_capacity_mut();
        let mut cursors: [usize; RADIX_BUCKET_COUNT] = offsets;
        for &range in &raw {
            let bucket: usize = ((range.0 >> shift) & 0xFF) as usize;
            unsafe {
                let pos: usize = *cursors.get_unchecked(bucket);
                *cursors.get_unchecked_mut(bucket) = pos + 1;
                spare.get_unchecked_mut(pos).write(range);
            }
        }
        // SAFETY: Every slot in `0..len` was initialized exactly once by the prefix-sum scatter.
        unsafe {
            buckets.set_len(len);
        }
        let mut write: usize = 0;
        let mut has_cur: bool = false;
        let mut cur_start: u32 = 0;
        let mut cur_end: u32 = 0;
        let mut bi: usize = 0;
        while bi < RADIX_BUCKET_COUNT {
            let start_idx: usize = offsets[bi];
            let end_idx: usize = cursors[bi];
            if start_idx < end_idx {
                let slice: &mut [(u32, u32)] = &mut buckets[start_idx..end_idx];
                slice.sort_unstable_by_key(|range: &(u32, u32)| range.0);
                for &(start, end) in slice.iter() {
                    if !has_cur {
                        cur_start = start;
                        cur_end = end;
                        has_cur = true;
                    } else if start <= cur_end.saturating_add(1) {
                        if end > cur_end {
                            cur_end = end;
                        }
                    } else {
                        unsafe {
                            *raw.get_unchecked_mut(write) = (cur_start, cur_end);
                        }
                        write += 1;
                        cur_start = start;
                        cur_end = end;
                    }
                }
            }
            bi += 1;
        }
        unsafe {
            *raw.get_unchecked_mut(write) = (cur_start, cur_end);
        }
        raw.truncate(write + 1);
        raw
    }

    /// Sorts and coalesces overlapping or adjacent IPv6 intervals in place.
    ///
    /// # Arguments
    ///
    /// - `Vec<(u128, u128)>` - Raw unsorted intervals.
    ///
    /// # Returns
    ///
    /// - `Vec<(u128, u128)>` - Strictly disjoint sorted intervals.
    pub(crate) fn coalesce_v6(mut raw: Vec<(u128, u128)>) -> Vec<(u128, u128)> {
        let len: usize = raw.len();
        if len <= 1 {
            return raw;
        }
        if len < V6_COALESCE_RADIX_THRESHOLD {
            raw.sort_unstable_by_key(|range: &(u128, u128)| range.0);
            let mut write: usize = 0;
            let mut cur_start: u128 = raw[0].0;
            let mut cur_end: u128 = raw[0].1;
            let mut read: usize = 1;
            while read < len {
                let (start, end): (u128, u128) = raw[read];
                if start <= cur_end.saturating_add(1) {
                    if end > cur_end {
                        cur_end = end;
                    }
                } else {
                    raw[write] = (cur_start, cur_end);
                    write += 1;
                    cur_start = start;
                    cur_end = end;
                }
                read += 1;
            }
            raw[write] = (cur_start, cur_end);
            raw.truncate(write + 1);
            return raw;
        }
        let first_start: u128 = raw[0].0;
        let mut diff: u128 = 0;
        for &(start, _) in &raw {
            diff |= start ^ first_start;
        }
        if diff == 0 {
            let mut max_end: u128 = raw[0].1;
            for &(_, end) in &raw[1..] {
                if end > max_end {
                    max_end = end;
                }
            }
            raw[0] = (first_start, max_end);
            raw.truncate(1);
            return raw;
        }
        let shift: u32 = (128u32 - diff.leading_zeros()).saturating_sub(8);
        let mut counts: [u32; RADIX_BUCKET_COUNT] = [0u32; RADIX_BUCKET_COUNT];
        for &(start, _) in &raw {
            unsafe {
                *counts.get_unchecked_mut(((start >> shift) & 0xFF) as usize) += 1;
            }
        }
        let mut offsets: [usize; RADIX_BUCKET_COUNT] = [0usize; RADIX_BUCKET_COUNT];
        let mut acc: usize = 0;
        let mut b: usize = 0;
        while b < RADIX_BUCKET_COUNT {
            offsets[b] = acc;
            acc += counts[b] as usize;
            b += 1;
        }
        let mut buckets: Vec<(u128, u128)> = Vec::with_capacity(len);
        let spare: &mut [MaybeUninit<(u128, u128)>] = buckets.spare_capacity_mut();
        let mut cursors: [usize; RADIX_BUCKET_COUNT] = offsets;
        for &range in &raw {
            let bucket: usize = ((range.0 >> shift) & 0xFF) as usize;
            unsafe {
                let pos: usize = *cursors.get_unchecked(bucket);
                *cursors.get_unchecked_mut(bucket) = pos + 1;
                spare.get_unchecked_mut(pos).write(range);
            }
        }
        // SAFETY: Every slot in `0..len` was initialized exactly once by the prefix-sum scatter.
        unsafe {
            buckets.set_len(len);
        }
        let mut write: usize = 0;
        let mut has_cur: bool = false;
        let mut cur_start: u128 = 0;
        let mut cur_end: u128 = 0;
        let mut bi: usize = 0;
        while bi < RADIX_BUCKET_COUNT {
            let start_idx: usize = offsets[bi];
            let end_idx: usize = cursors[bi];
            if start_idx < end_idx {
                let slice: &mut [(u128, u128)] = &mut buckets[start_idx..end_idx];
                slice.sort_unstable_by_key(|range: &(u128, u128)| range.0);
                for &(start, end) in slice.iter() {
                    if !has_cur {
                        cur_start = start;
                        cur_end = end;
                        has_cur = true;
                    } else if start <= cur_end.saturating_add(1) {
                        if end > cur_end {
                            cur_end = end;
                        }
                    } else {
                        unsafe {
                            *raw.get_unchecked_mut(write) = (cur_start, cur_end);
                        }
                        write += 1;
                        cur_start = start;
                        cur_end = end;
                    }
                }
            }
            bi += 1;
        }
        unsafe {
            *raw.get_unchecked_mut(write) = (cur_start, cur_end);
        }
        raw.truncate(write + 1);
        raw
    }

    /// Selects the adaptive L2 sub-table stride bit width for an IPv4 `/8` bucket.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of disjoint intervals intersecting the `/8` bucket.
    ///
    /// # Returns
    ///
    /// - `u32` - Stride width (`0` when no sub-table is needed).
    #[inline(always)]
    fn v4_subtable_bits(count: usize) -> u32 {
        if count < V4_SUBTABLE_MIN_RANGES {
            0
        } else {
            SUBTABLE_MEDIUM_BITS
        }
    }

    /// Builds the 256-entry `/8` directory and adaptive L2 sub-tables for coalesced IPv4 ranges.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32)]` - Strictly disjoint sorted IPv4 ranges.
    ///
    /// # Returns
    ///
    /// - `V4RadixIndex` - Inline L1 directory and L2 sub-tables.
    pub(crate) fn build_v4_index(ranges: &[(u32, u32)]) -> V4RadixIndex {
        let len: usize = ranges.len();
        if len == 0 {
            return ([V4_LEAF_EMPTY; RADIX_BUCKET_COUNT], Vec::new());
        }
        let mut spans: [(usize, usize); RADIX_BUCKET_COUNT] = [(0, 0); RADIX_BUCKET_COUNT];
        let mut total_sub_slots: usize = 0;
        let mut lo: usize = 0;
        let mut hi: usize = 0;
        let mut b: usize = 0;
        while b < RADIX_BUCKET_COUNT {
            let b_start: u32 = (b as u32) << IPV4_FIRST_OCTET_SHIFT;
            let b_end: u32 = b_start | IPV4_BUCKET_HOST_MASK;
            while lo < len && ranges[lo].1 < b_start {
                lo += 1;
            }
            while hi < len && ranges[hi].0 <= b_end {
                hi += 1;
            }
            if lo == hi {
                if hi == len {
                    break;
                }
                b = (ranges[hi].0 >> IPV4_FIRST_OCTET_SHIFT) as usize;
                continue;
            }
            spans[b] = (lo, hi);
            let k: u32 = Self::v4_subtable_bits(hi - lo);
            if k > 0 {
                total_sub_slots += 1usize << k;
            }
            b += 1;
        }
        let mut buckets: V4RadixBuckets = [V4_LEAF_EMPTY; RADIX_BUCKET_COUNT];
        let mut sub_buckets: Vec<u64> = vec![V4_LEAF_EMPTY; total_sub_slots];
        let mut write_offset: usize = 0;
        let mut idx: usize = 0;
        while idx < RADIX_BUCKET_COUNT {
            let (b_lo, b_hi): (usize, usize) = spans[idx];
            if b_lo < b_hi {
                let b_start: u32 = (idx as u32) << IPV4_FIRST_OCTET_SHIFT;
                let b_end: u32 = b_start | IPV4_BUCKET_HOST_MASK;
                let count: usize = b_hi - b_lo;
                if count == 1 {
                    let (r_start, r_end): (u32, u32) = ranges[b_lo];
                    if r_start <= b_start && r_end >= b_end {
                        buckets[idx] = V4_LEAF_FULL;
                    } else {
                        let c_lo: u64 = (r_start.max(b_start) & IPV4_BUCKET_HOST_MASK) as u64;
                        let c_hi: u64 = (r_end.min(b_end) & IPV4_BUCKET_HOST_MASK) as u64;
                        buckets[idx] = ((c_hi - c_lo) << V4_LEAF_SPAN_SHIFT) | c_lo;
                    }
                } else {
                    let k: u32 = Self::v4_subtable_bits(count);
                    if k == 0 {
                        buckets[idx] =
                            BUCKET_SLICE_FLAG | ((b_hi as u64) << SLICE_HI_SHIFT) | (b_lo as u64);
                    } else {
                        let table_len: usize = 1usize << k;
                        let sub_shift: u32 = IPV4_FIRST_OCTET_SHIFT - k;
                        let sub_host_mask: u32 = (1u32 << sub_shift) - 1;
                        let table_offset: usize = write_offset;
                        write_offset += table_len;
                        let sub_slice: &mut [u64] =
                            &mut sub_buckets[table_offset..table_offset + table_len];
                        let mut sub_lo: usize = b_lo;
                        let mut sub_hi: usize = b_lo;
                        let mut s: usize = 0;
                        while s < table_len {
                            let s_start: u32 = b_start | ((s as u32) << sub_shift);
                            let s_end: u32 = s_start | sub_host_mask;
                            while sub_lo < b_hi
                                && unsafe { ranges.get_unchecked(sub_lo).1 } < s_start
                            {
                                sub_lo += 1;
                            }
                            while sub_hi < b_hi
                                && unsafe { ranges.get_unchecked(sub_hi).0 } <= s_end
                            {
                                sub_hi += 1;
                            }
                            if sub_lo == sub_hi {
                                if sub_hi == b_hi {
                                    break;
                                }
                                s = ((unsafe { ranges.get_unchecked(sub_hi).0 }
                                    & IPV4_BUCKET_HOST_MASK)
                                    >> sub_shift) as usize;
                                continue;
                            }
                            if sub_hi == sub_lo + 1 {
                                let (r_start, r_end): (u32, u32) =
                                    unsafe { *ranges.get_unchecked(sub_lo) };
                                if r_start <= s_start && r_end >= s_end {
                                    let clamped_end: u32 = r_end.min(b_end);
                                    let end_slot: usize = ((clamped_end & IPV4_BUCKET_HOST_MASK)
                                        >> sub_shift)
                                        as usize;
                                    let full_end: usize =
                                        if (clamped_end & sub_host_mask) == sub_host_mask {
                                            end_slot
                                        } else {
                                            end_slot - 1
                                        };
                                    sub_slice[s..=full_end].fill(V4_LEAF_FULL);
                                    s = full_end + 1;
                                    continue;
                                }
                                let c_lo: u64 =
                                    (r_start.max(s_start) & IPV4_BUCKET_HOST_MASK) as u64;
                                let c_hi: u64 = (r_end.min(s_end) & IPV4_BUCKET_HOST_MASK) as u64;
                                // SAFETY: `s < table_len == sub_slice.len()`.
                                unsafe {
                                    *sub_slice.get_unchecked_mut(s) =
                                        ((c_hi - c_lo) << V4_LEAF_SPAN_SHIFT) | c_lo;
                                }
                            } else {
                                // SAFETY: `s < table_len == sub_slice.len()`.
                                unsafe {
                                    *sub_slice.get_unchecked_mut(s) = BUCKET_SLICE_FLAG
                                        | ((sub_hi as u64) << SLICE_HI_SHIFT)
                                        | (sub_lo as u64);
                                }
                            }
                            s += 1;
                        }
                        buckets[idx] = V4_SUBTABLE_FLAG | (table_offset as u64);
                    }
                }
            }
            idx += 1;
        }
        (buckets, sub_buckets)
    }

    /// Builds a single-level branchless IPv6 fast index when all ranges are `/64`-aligned within a tight prefix span.
    ///
    /// # Arguments
    ///
    /// - `&[(u128, u128)]` - Strictly disjoint sorted IPv6 ranges.
    ///
    /// # Returns
    ///
    /// - `Option<V6FastIndex>` - Flat fast index when eligible, or `None` to use the general 2-level index.
    pub(crate) fn build_v6_fast_index(ranges: &[(u128, u128)]) -> Option<V6FastIndex> {
        let len: usize = ranges.len();
        if len == 0 {
            return None;
        }
        for &(s, e) in ranges {
            if (s as u64) != 0 || (e as u64) != u64::MAX {
                return None;
            }
        }
        let lo_hi: u64 = (ranges[0].0 >> 64) as u64;
        let hi_hi: u64 = (ranges[len - 1].1 >> 64) as u64;
        let diff: u64 = lo_hi ^ hi_hi;
        if diff == 0 {
            return Some((lo_hi, u64::MAX, 0, 0, 0, vec![V6_LEAF_FULL]));
        }
        let varying_bits: u32 = 64 - diff.leading_zeros();
        if varying_bits > V6_FAST_MAX_VARYING_BITS {
            return None;
        }
        let desired_k: u32 = if len >= SUBTABLE_MEDIUM_RANGES {
            V6_FAST_LARGE_BITS
        } else if len >= 16 {
            V6_FAST_MEDIUM_BITS
        } else {
            V6_FAST_SMALL_BITS
        };
        let k: u32 = desired_k.min(varying_bits);
        let sub_shift: u32 = varying_bits - k;
        if sub_shift > V6_FAST_MAX_REM_BITS {
            return None;
        }
        let prefix_mask: u64 = u64::MAX << varying_bits;
        let prefix_val: u64 = lo_hi & prefix_mask;
        let table_len: usize = 1usize << k;
        let rem_mask: u64 = if sub_shift == 0 {
            0
        } else {
            (1u64 << sub_shift) - 1
        };
        let mut table: Vec<u64> = vec![V6_LEAF_EMPTY; table_len];
        let mut sub_lo: usize = 0;
        let mut sub_hi: usize = 0;
        let mut s: usize = 0;
        while s < table_len {
            let s_start_hi: u64 = prefix_val | ((s as u64) << sub_shift);
            let s_end_hi: u64 = s_start_hi | rem_mask;
            while sub_lo < len
                && ((unsafe { ranges.get_unchecked(sub_lo).1 } >> 64) as u64) < s_start_hi
            {
                sub_lo += 1;
            }
            while sub_hi < len
                && ((unsafe { ranges.get_unchecked(sub_hi).0 } >> 64) as u64) <= s_end_hi
            {
                sub_hi += 1;
            }
            if sub_lo == sub_hi {
                if sub_hi == len {
                    break;
                }
                let next_hi: u64 = (unsafe { ranges.get_unchecked(sub_hi).0 } >> 64) as u64;
                s = ((next_hi - prefix_val) >> sub_shift) as usize;
                continue;
            }
            if sub_hi == sub_lo + 1 {
                let (rs, re): (u128, u128) = unsafe { *ranges.get_unchecked(sub_lo) };
                let r_start_hi: u64 = (rs >> 64) as u64;
                let r_end_hi: u64 = (re >> 64) as u64;
                if r_start_hi <= s_start_hi && r_end_hi >= s_end_hi {
                    let end_slot: usize = ((r_end_hi - prefix_val) >> sub_shift) as usize;
                    let full_end: usize = if (r_end_hi & rem_mask) == rem_mask {
                        end_slot
                    } else {
                        end_slot - 1
                    };
                    table[s..=full_end].fill(V6_LEAF_FULL);
                    s = full_end + 1;
                    continue;
                }
                let c_lo: u64 = r_start_hi.max(s_start_hi) & rem_mask;
                let c_hi: u64 = r_end_hi.min(s_end_hi) & rem_mask;
                // SAFETY: `s < table_len == table.len()`.
                unsafe {
                    *table.get_unchecked_mut(s) = ((c_hi - c_lo) << V6_LEAF_SPAN_SHIFT) | c_lo;
                }
            } else {
                // SAFETY: `s < table_len == table.len()`.
                unsafe {
                    *table.get_unchecked_mut(s) =
                        BUCKET_SLICE_FLAG | ((sub_hi as u64) << SLICE_HI_SHIFT) | (sub_lo as u64);
                }
            }
            s += 1;
        }
        Some((
            prefix_val,
            prefix_mask,
            rem_mask,
            sub_shift,
            table_len - 1,
            table,
        ))
    }

    /// Selects the adaptive L2 sub-table stride bit width for an IPv6 `/8` bucket.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of disjoint intervals intersecting the `/8` bucket.
    ///
    /// # Returns
    ///
    /// - `u32` - Stride width (`0` when no sub-table is needed).
    #[inline(always)]
    fn v6_subtable_bits(count: usize) -> u32 {
        if count <= SUBTABLE_MIN_RANGES {
            0
        } else if count >= SUBTABLE_LARGE_RANGES {
            SUBTABLE_LARGE_BITS_V6
        } else if count >= SUBTABLE_MEDIUM_RANGES {
            SUBTABLE_MEDIUM_BITS
        } else {
            SUBTABLE_SMALL_BITS
        }
    }

    /// Builds the 256-entry `/8` directory and common-prefix L2 sub-tables for coalesced IPv6 ranges.
    ///
    /// # Arguments
    ///
    /// - `&[(u128, u128)]` - Strictly disjoint sorted IPv6 ranges.
    ///
    /// # Returns
    ///
    /// - `V6RadixIndex` - L1 directory, L2 metadata, and L2 tables.
    pub(crate) fn build_v6_index(ranges: &[(u128, u128)]) -> V6RadixIndex {
        let len: usize = ranges.len();
        if len == 0 {
            return (None, Vec::new(), Vec::new());
        }
        let mut spans: [(usize, usize, u32); RADIX_BUCKET_COUNT] = [(0, 0, 0); RADIX_BUCKET_COUNT];
        let mut total_sub_slots: usize = 0;
        let mut total_meta: usize = 0;
        let mut lo: usize = 0;
        let mut hi: usize = 0;
        let mut b: usize = 0;
        while b < RADIX_BUCKET_COUNT {
            let b_start: u128 = (b as u128) << IPV6_FIRST_BYTE_SHIFT;
            let b_end: u128 = b_start | IPV6_BUCKET_HOST_MASK;
            while lo < len && ranges[lo].1 < b_start {
                lo += 1;
            }
            while hi < len && ranges[hi].0 <= b_end {
                hi += 1;
            }
            if lo == hi {
                if hi == len {
                    break;
                }
                b = (ranges[hi].0 >> IPV6_FIRST_BYTE_SHIFT) as usize;
                continue;
            }
            let count: usize = hi - lo;
            let desired_k: u32 = Self::v6_subtable_bits(count);
            let k: u32 = if desired_k > 0 {
                let clamped_lo: u128 = ranges[lo].0.max(b_start);
                let clamped_hi: u128 = ranges[hi - 1].1.min(b_end);
                let remaining_bits: u32 = 128 - (clamped_lo ^ clamped_hi).leading_zeros();
                let clamped_k: u32 = desired_k.min(remaining_bits);
                total_sub_slots += 1usize << clamped_k;
                total_meta += 1;
                clamped_k
            } else {
                0
            };
            spans[b] = (lo, hi, k);
            b += 1;
        }
        let mut buckets: Box<[u64; RADIX_BUCKET_COUNT]> =
            Box::new([BUCKET_EMPTY; RADIX_BUCKET_COUNT]);
        let mut sub_meta: Vec<V6SubTableMeta> = Vec::with_capacity(total_meta);
        let mut sub_buckets: Vec<u64> = vec![BUCKET_EMPTY; total_sub_slots];
        let mut write_offset: usize = 0;
        let mut idx: usize = 0;
        while idx < RADIX_BUCKET_COUNT {
            let (b_lo, b_hi, k): (usize, usize, u32) = spans[idx];
            if b_lo < b_hi {
                let b_start: u128 = (idx as u128) << IPV6_FIRST_BYTE_SHIFT;
                let b_end: u128 = b_start | IPV6_BUCKET_HOST_MASK;
                let count: usize = b_hi - b_lo;
                if count == 1 && ranges[b_lo].0 <= b_start && ranges[b_lo].1 >= b_end {
                    buckets[idx] = BUCKET_FULL;
                } else if k == 0 {
                    buckets[idx] = ((b_hi as u64) << BUCKET_HI_SHIFT) | (b_lo as u64);
                } else {
                    let clamped_lo: u128 = ranges[b_lo].0.max(b_start);
                    let clamped_hi: u128 = ranges[b_hi - 1].1.min(b_end);
                    let remaining_bits: u32 = 128 - (clamped_lo ^ clamped_hi).leading_zeros();
                    let prefix_mask: u128 = u128::MAX << remaining_bits;
                    let prefix_val: u128 = clamped_lo & prefix_mask;
                    let sub_shift: u32 = remaining_bits - k;
                    let table_len: usize = 1usize << k;
                    let sub_host_mask: u128 = if sub_shift == 0 {
                        0
                    } else {
                        (1u128 << sub_shift) - 1
                    };
                    let table_offset: usize = write_offset;
                    write_offset += table_len;
                    let sub_slice: &mut [u64] =
                        &mut sub_buckets[table_offset..table_offset + table_len];
                    let mut sub_lo: usize = b_lo;
                    let mut sub_hi: usize = b_lo;
                    let mut s: usize = 0;
                    while s < table_len {
                        let s_start: u128 = prefix_val | ((s as u128) << sub_shift);
                        let s_end: u128 = s_start | sub_host_mask;
                        while sub_lo < b_hi && unsafe { ranges.get_unchecked(sub_lo).1 } < s_start {
                            sub_lo += 1;
                        }
                        while sub_hi < b_hi && unsafe { ranges.get_unchecked(sub_hi).0 } <= s_end {
                            sub_hi += 1;
                        }
                        if sub_lo == sub_hi {
                            if sub_hi == b_hi {
                                break;
                            }
                            s = ((unsafe { ranges.get_unchecked(sub_hi).0 } - prefix_val)
                                >> sub_shift) as usize;
                            continue;
                        }
                        if sub_hi == sub_lo + 1 {
                            let (r_start, r_end): (u128, u128) =
                                unsafe { *ranges.get_unchecked(sub_lo) };
                            if r_start <= s_start && r_end >= s_end {
                                let clamped_end: u128 = r_end.min(b_end);
                                let end_slot: usize =
                                    ((clamped_end - prefix_val) >> sub_shift) as usize;
                                let full_end: usize =
                                    if (clamped_end & sub_host_mask) == sub_host_mask {
                                        end_slot
                                    } else {
                                        end_slot - 1
                                    };
                                sub_slice[s..=full_end].fill(BUCKET_FULL);
                                s = full_end + 1;
                                continue;
                            }
                        }
                        // SAFETY: `s < table_len == sub_slice.len()`.
                        unsafe {
                            *sub_slice.get_unchecked_mut(s) =
                                ((sub_hi as u64) << BUCKET_HI_SHIFT) | (sub_lo as u64);
                        }
                        s += 1;
                    }
                    let meta_idx: usize = sub_meta.len();
                    let sub_mask: u32 = (table_len - 1) as u32;
                    let shift_and_mask: u32 = sub_shift | (sub_mask << IPV6_META_MASK_POS);
                    sub_meta.push((prefix_val, prefix_mask, shift_and_mask, table_offset as u32));
                    buckets[idx] = BUCKET_SUBTABLE_FLAG | (meta_idx as u64);
                }
            }
            idx += 1;
        }
        (Some(buckets), sub_meta, sub_buckets)
    }
}

/// Builds an `IpCidrSet` by collecting any iterator of `IpCidr`.
impl FromIterator<IpCidr> for IpCidrSet {
    /// Collects CIDR blocks into an optimized `IpCidrSet`.
    ///
    /// # Arguments
    ///
    /// - `T` - Iterator of `IpCidr` items.
    fn from_iter<T>(iter: T) -> Self
    where
        T: IntoIterator<Item = IpCidr>,
    {
        let mut it: T::IntoIter = iter.into_iter();
        let (lower, _): (usize, Option<usize>) = it.size_hint();
        let Some(first) = it.next() else {
            return Self::new();
        };
        let (v4_cap, v6_cap): (usize, usize) = match first {
            IpCidr::V4(_) => (lower.max(1), 0),
            IpCidr::V6(_) => (0, lower.max(1)),
        };
        let mut builder: IpCidrSetBuilder = IpCidrSetBuilder::with_capacities(v4_cap, v6_cap);
        builder.insert(first);
        for cidr in it {
            builder.insert(cidr);
        }
        builder.build()
    }
}

/// Builder methods for `IpCidrSetBuilder`.
impl IpCidrSetBuilder {
    /// Creates an empty `IpCidrSetBuilder`.
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            v4_raw: Vec::new(),
            v6_raw: Vec::new(),
        }
    }

    /// Creates an `IpCidrSetBuilder` with preallocated raw interval buffers.
    ///
    /// # Arguments
    ///
    /// - `usize` - Initial IPv4 interval capacity.
    /// - `usize` - Initial IPv6 interval capacity.
    ///
    /// # Returns
    ///
    /// - `Self` - Preallocated builder instance.
    #[inline(always)]
    pub(crate) fn with_capacities(v4_cap: usize, v6_cap: usize) -> Self {
        Self {
            v4_raw: Vec::with_capacity(v4_cap),
            v6_raw: Vec::with_capacity(v6_cap),
        }
    }

    /// Returns mutable access to the collected raw IPv4 ranges.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<(u32, u32)>` - Mutable reference to raw IPv4 ranges.
    #[inline(always)]
    pub(crate) fn get_v4_raw_mut(&mut self) -> &mut Vec<(u32, u32)> {
        &mut self.v4_raw
    }

    /// Returns mutable access to the collected raw IPv6 ranges.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<(u128, u128)>` - Mutable reference to raw IPv6 ranges.
    #[inline(always)]
    pub(crate) fn get_v6_raw_mut(&mut self) -> &mut Vec<(u128, u128)> {
        &mut self.v6_raw
    }

    /// Inserts an `IpCidr` into the builder.
    ///
    /// # Arguments
    ///
    /// - `IpCidr` - The CIDR block to add.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - Self reference for method chaining.
    #[inline(always)]
    pub fn insert(&mut self, cidr: IpCidr) -> &mut Self {
        match cidr {
            IpCidr::V4(v4) => self.insert_v4(v4),
            IpCidr::V6(v6) => self.insert_v6(v6),
        }
    }

    /// Inserts an `Ipv4Cidr` into the builder.
    ///
    /// # Arguments
    ///
    /// - `Ipv4Cidr` - The IPv4 CIDR block to add.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - Self reference for method chaining.
    #[inline(always)]
    pub fn insert_v4(&mut self, cidr: Ipv4Cidr) -> &mut Self {
        let start: u32 = cidr.get_network_u32();
        let end: u32 = cidr.get_last_u32();
        self.get_v4_raw_mut().push((start, end));
        self
    }

    /// Inserts an `Ipv6Cidr` into the builder.
    ///
    /// # Arguments
    ///
    /// - `Ipv6Cidr` - The IPv6 CIDR block to add.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - Self reference for method chaining.
    #[inline(always)]
    pub fn insert_v6(&mut self, cidr: Ipv6Cidr) -> &mut Self {
        let start: u128 = cidr.get_network_u128();
        let end: u128 = cidr.get_last_u128();
        self.get_v6_raw_mut().push((start, end));
        self
    }

    /// Parses and inserts a CIDR string (`addr/prefix`) into the builder.
    ///
    /// # Arguments
    ///
    /// - `&str` - The CIDR string to parse and add.
    ///
    /// # Returns
    ///
    /// - `Result<&mut Self, IpCidrError>` - Self reference for chaining or a parse error.
    #[inline(always)]
    pub fn insert_str(&mut self, input: &str) -> Result<&mut Self, IpCidrError> {
        let cidr: IpCidr = IpCidr::parse(input)?;
        Ok(self.insert(cidr))
    }

    /// Parses and inserts a CIDR or bare host IP string into the builder.
    ///
    /// # Arguments
    ///
    /// - `&str` - The CIDR or bare IP string to parse and add.
    ///
    /// # Returns
    ///
    /// - `Result<&mut Self, IpCidrError>` - Self reference for chaining or a parse error.
    #[inline(always)]
    pub fn insert_str_or_host(&mut self, input: &str) -> Result<&mut Self, IpCidrError> {
        let cidr: IpCidr = IpCidr::parse_or_host(input)?;
        Ok(self.insert(cidr))
    }

    /// Compiles all inserted ranges into a coalesced, radix-indexed `IpCidrSet`.
    ///
    /// # Returns
    ///
    /// - `IpCidrSet` - The compiled lookup set.
    pub fn build(mut self) -> IpCidrSet {
        let raw_v4: Vec<(u32, u32)> = mem::take(self.get_v4_raw_mut());
        let raw_v6: Vec<(u128, u128)> = mem::take(self.get_v6_raw_mut());
        let v4_ranges: Vec<(u32, u32)> = IpCidrSet::coalesce_v4(raw_v4);
        let v6_ranges: Vec<(u128, u128)> = IpCidrSet::coalesce_v6(raw_v6);
        IpCidrSet::build_from_coalesced(v4_ranges, v6_ranges)
    }
}
