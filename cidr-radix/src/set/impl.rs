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
        let mut i: usize = 0;
        while i < len {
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
                        let s_idx: usize = ((nip >> s_shift) as usize) & s_mask;
                        unsafe {
                            Self::prefetch_l1(sub_buckets.as_ptr().add((t_off as usize) + s_idx));
                        }
                    }
                }
            }
            let ip: u128 = to_u128(unsafe { *items.get_unchecked(i) });
            let bucket_idx: usize = (ip >> IPV6_FIRST_BYTE_SHIFT) as usize;
            let mut entry: u64 = unsafe { *buckets.get_unchecked(bucket_idx) };
            let mut hit: bool = false;
            let mut skip: bool = false;
            if (entry & BUCKET_SUBTABLE_FLAG) != 0 {
                let meta_idx: usize = (entry & BUCKET_LO_MASK) as usize;
                let (p_val, p_mask, s_and_m, t_off): (u128, u128, u32, u32) =
                    unsafe { *sub_meta.get_unchecked(meta_idx) };
                if (ip & p_mask) != p_val {
                    skip = true;
                } else {
                    let s_shift: u32 = s_and_m & IPV6_META_SHIFT_MASK;
                    let s_mask: usize = (s_and_m >> IPV6_META_MASK_POS) as usize;
                    let s_idx: usize = ((ip >> s_shift) as usize) & s_mask;
                    entry = unsafe { *sub_buckets.get_unchecked((t_off as usize) + s_idx) };
                }
            }
            if !skip && entry != BUCKET_EMPTY {
                if entry == BUCKET_FULL {
                    hit = true;
                } else {
                    let lo: usize = (entry & BUCKET_LO_MASK) as usize;
                    let hi: usize = (entry >> BUCKET_HI_SHIFT) as usize;
                    hit = Self::search_v6_slice(unsafe { ranges.get_unchecked(lo..hi) }, ip);
                }
            }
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
                let ranges: &[(u128, u128)] = self.get_v6_ranges();
                if ranges.is_empty() {
                    return false;
                }
                let start: u128 = v6.get_network_u128();
                let end: u128 = v6.get_last_u128();
                let idx: usize = Self::lower_bound_v6(ranges, start);
                (ranges[idx].0 <= end && ranges[idx].1 >= start)
                    || (idx + 1 < ranges.len() && ranges[idx + 1].0 <= end)
            }
        }
    }

    /// Merges and coalesces two sorted disjoint IPv4 interval slices in `O(len(a) + len(b))`.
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
        let mut out: Vec<(u32, u32)> = Vec::with_capacity(a.len() + b.len());
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < a.len() || j < b.len() {
            let next: (u32, u32) = if j == b.len() || (i < a.len() && a[i].0 <= b[j].0) {
                let item: (u32, u32) = a[i];
                i += 1;
                item
            } else {
                let item: (u32, u32) = b[j];
                j += 1;
                item
            };
            if let Some(last) = out.last_mut()
                && next.0 <= last.1.saturating_add(1)
            {
                if next.1 > last.1 {
                    last.1 = next.1;
                }
            } else {
                out.push(next);
            }
        }
        out
    }

    /// Merges and coalesces two sorted disjoint IPv6 interval slices in `O(len(a) + len(b))`.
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
        let mut out: Vec<(u128, u128)> = Vec::with_capacity(a.len() + b.len());
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < a.len() || j < b.len() {
            let next: (u128, u128) = if j == b.len() || (i < a.len() && a[i].0 <= b[j].0) {
                let item: (u128, u128) = a[i];
                i += 1;
                item
            } else {
                let item: (u128, u128) = b[j];
                j += 1;
                item
            };
            if let Some(last) = out.last_mut()
                && next.0 <= last.1.saturating_add(1)
            {
                if next.1 > last.1 {
                    last.1 = next.1;
                }
            } else {
                out.push(next);
            }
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

    /// Intersects two sorted disjoint interval slices in `O(len(a) + len(b))`.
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
        let mut out: Vec<(T, T)> = Vec::new();
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < a.len() && j < b.len() {
            let lo: T = a[i].0.max(b[j].0);
            let hi: T = a[i].1.min(b[j].1);
            if lo <= hi {
                out.push((lo, hi));
            }
            if a[i].1 < b[j].1 {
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

    /// Subtracts sorted disjoint `u32` intervals (`a \ b`) in `O(len(a) + len(b))`.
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
        let mut out: Vec<(u32, u32)> = Vec::new();
        let mut j: usize = 0;
        for &(start, end) in a {
            let mut cur: u32 = start;
            let mut exhausted: bool = false;
            while j < b.len() && b[j].1 < cur {
                j += 1;
            }
            let mut k: usize = j;
            while k < b.len() && b[k].0 <= end {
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

    /// Subtracts sorted disjoint `u128` intervals (`a \ b`) in `O(len(a) + len(b))`.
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
        let mut out: Vec<(u128, u128)> = Vec::new();
        let mut j: usize = 0;
        for &(start, end) in a {
            let mut cur: u128 = start;
            let mut exhausted: bool = false;
            while j < b.len() && b[j].1 < cur {
                j += 1;
            }
            let mut k: usize = j;
            while k < b.len() && b[k].0 <= end {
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
                            if sub_lo < sub_hi {
                                let sub_entry: u64 = if sub_hi == sub_lo + 1 {
                                    let (r_start, r_end): (u32, u32) =
                                        unsafe { *ranges.get_unchecked(sub_lo) };
                                    if r_start <= s_start && r_end >= s_end {
                                        V4_LEAF_FULL
                                    } else {
                                        let c_lo: u64 =
                                            (r_start.max(s_start) & IPV4_BUCKET_HOST_MASK) as u64;
                                        let c_hi: u64 =
                                            (r_end.min(s_end) & IPV4_BUCKET_HOST_MASK) as u64;
                                        ((c_hi - c_lo) << V4_LEAF_SPAN_SHIFT) | c_lo
                                    }
                                } else {
                                    BUCKET_SLICE_FLAG
                                        | ((sub_hi as u64) << SLICE_HI_SHIFT)
                                        | (sub_lo as u64)
                                };
                                unsafe {
                                    *sub_slice.get_unchecked_mut(s) = sub_entry;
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
            if sub_lo < sub_hi {
                let entry: u64 = if sub_hi == sub_lo + 1 {
                    let (rs, re): (u128, u128) = unsafe { *ranges.get_unchecked(sub_lo) };
                    let r_start_hi: u64 = (rs >> 64) as u64;
                    let r_end_hi: u64 = (re >> 64) as u64;
                    if r_start_hi <= s_start_hi && r_end_hi >= s_end_hi {
                        V6_LEAF_FULL
                    } else {
                        let c_lo: u64 = r_start_hi.max(s_start_hi) & rem_mask;
                        let c_hi: u64 = r_end_hi.min(s_end_hi) & rem_mask;
                        ((c_hi - c_lo) << V6_LEAF_SPAN_SHIFT) | c_lo
                    }
                } else {
                    BUCKET_SLICE_FLAG | ((sub_hi as u64) << SLICE_HI_SHIFT) | (sub_lo as u64)
                };
                unsafe {
                    *table.get_unchecked_mut(s) = entry;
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
            let mut k: u32 = 0;
            if lo < hi {
                let count: usize = hi - lo;
                let desired_k: u32 = Self::v6_subtable_bits(count);
                if desired_k > 0 {
                    let clamped_lo: u128 = ranges[lo].0.max(b_start);
                    let clamped_hi: u128 = ranges[hi - 1].1.min(b_end);
                    let remaining_bits: u32 = 128 - (clamped_lo ^ clamped_hi).leading_zeros();
                    k = desired_k.min(remaining_bits);
                    total_sub_slots += 1usize << k;
                    total_meta += 1;
                }
            }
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
                        if sub_lo < sub_hi {
                            let sub_entry: u64 = if sub_hi == sub_lo + 1 {
                                let (r_start, r_end): (u128, u128) =
                                    unsafe { *ranges.get_unchecked(sub_lo) };
                                if r_start <= s_start && r_end >= s_end {
                                    BUCKET_FULL
                                } else {
                                    ((sub_hi as u64) << BUCKET_HI_SHIFT) | (sub_lo as u64)
                                }
                            } else {
                                ((sub_hi as u64) << BUCKET_HI_SHIFT) | (sub_lo as u64)
                            };
                            unsafe {
                                *sub_slice.get_unchecked_mut(s) = sub_entry;
                            }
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

/// Construction and bitmap helpers for [`TbmNode`].
impl TbmNode {
    /// Creates an empty 16-byte 4-bit Tree-Bitmap node.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty node with cleared bitmaps and zeroed slots.
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            internal_bitmap: 0,
            child_bitmap: 0,
            val_slot: 0,
            child_slot: 0,
            dir_best: 0,
        }
    }

    /// Computes the bit position (`0..=14`) in `internal_bitmap` for sub-prefix `(sub_len, sub_val)`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Sub-prefix length within the 4-bit stride (`0..=3`).
    /// - `u32` - Sub-prefix bit pattern (`0..(1 << sub_len)`).
    ///
    /// # Returns
    ///
    /// - `u32` - Bit index in `0..=14`.
    #[inline(always)]
    pub(crate) const fn internal_bit_pos(sub_len: u32, sub_val: u32) -> u32 {
        ((1u32 << sub_len) - 1) + sub_val
    }

    /// Returns the packed value handle at logical rank `idx` (`< internal_bitmap.count_ones()`).
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to `TbmTrie::pool`.
    /// - `usize` - Zero-based rank among set bits in `internal_bitmap`.
    ///
    /// # Returns
    ///
    /// - `u32` - Stored value slot index.
    #[inline(always)]
    pub(crate) unsafe fn val_at(&self, pool_ptr: *const u32, idx: usize) -> u32 {
        let Self {
            internal_bitmap,
            val_slot,
            ..
        } = self;
        if (*internal_bitmap & (*internal_bitmap - 1)) == 0 {
            *val_slot
        } else {
            unsafe { *pool_ptr.add((*val_slot as usize) + idx) }
        }
    }

    /// Returns the child node index at logical rank `idx` (`< child_bitmap.count_ones()`).
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to `TbmTrie::pool`.
    /// - `usize` - Zero-based rank among set bits in `child_bitmap`.
    ///
    /// # Returns
    ///
    /// - `u32` - Stored child node arena index.
    #[inline(always)]
    pub(crate) unsafe fn child_at(&self, pool_ptr: *const u32, idx: usize) -> u32 {
        let Self {
            child_bitmap,
            child_slot,
            ..
        } = self;
        if (*child_bitmap & (*child_bitmap - 1)) == 0 {
            *child_slot
        } else {
            unsafe { *pool_ptr.add((*child_slot as usize) + idx) }
        }
    }

    /// Finds the longest matching internal prefix value (`+1`) for `nibble`, or `0` if none matches.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to `TbmTrie::pool`.
    /// - `usize` - 4-bit nibble value (`0..=15`).
    ///
    /// # Returns
    ///
    /// - `u32` - `val_id + 1` of the longest internal match, or `0` when absent.
    #[inline(always)]
    pub(crate) unsafe fn best_internal_for_nibble(
        &self,
        pool_ptr: *const u32,
        nibble: usize,
    ) -> u32 {
        let Self {
            internal_bitmap,
            val_slot,
            ..
        } = self;
        let masked: u16 = *internal_bitmap & unsafe { *TBM_PREFIX_MASKS.get_unchecked(nibble) };
        if masked == 0 {
            return 0;
        }
        if (*internal_bitmap & (*internal_bitmap - 1)) == 0 {
            return *val_slot + 1;
        }
        let bit: u32 = TBM_BITMAP_TOP_BIT - masked.leading_zeros();
        let idx: usize = (*internal_bitmap & ((1u16 << bit) - 1)).count_ones() as usize;
        (unsafe { *pool_ptr.add((*val_slot as usize) + idx) }) + 1
    }

    /// Returns the child node index for `nibble`, or `None` when absent.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to `TbmTrie::pool`.
    /// - `usize` - 4-bit nibble value (`0..=15`).
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Arena index of the child node if present.
    #[inline(always)]
    pub(crate) unsafe fn child_for_nibble(
        &self,
        pool_ptr: *const u32,
        nibble: usize,
    ) -> Option<u32> {
        let Self {
            child_bitmap,
            child_slot,
            ..
        } = self;
        let cbit: u16 = 1u16 << nibble;
        if (*child_bitmap & cbit) == 0 {
            return None;
        }
        if (*child_bitmap & (*child_bitmap - 1)) == 0 {
            return Some(*child_slot);
        }
        let cidx: usize = (*child_bitmap & (cbit - 1)).count_ones() as usize;
        Some(unsafe { *pool_ptr.add((*child_slot as usize) + cidx) })
    }
}

/// Core 4-bit Tree-Bitmap operations shared by IPv4 and IPv6 routing tables.
impl<V> TbmTrie<V> {
    /// Creates an empty zero-allocation [`TbmTrie`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty trie.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            nodes: Vec::new(),
            pool: Vec::new(),
            free_pool: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            values: Vec::new(),
            free_values: Vec::new(),
            free_nodes: Vec::new(),
            dir: Vec::new(),
            dir_l2: Vec::new(),
            free_l2: Vec::new(),
            len: 0,
        }
    }

    /// Maps an entry count (`2..=16`) to its slab size class (`0..=3`, capacity `2 << class`).
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of stored elements (`2..=16`).
    ///
    /// # Returns
    ///
    /// - `usize` - Slab size class index in `0..=3`.
    #[inline(always)]
    const fn pool_class(count: usize) -> usize {
        if count <= 2 {
            0
        } else if count <= 4 {
            1
        } else if count <= 8 {
            2
        } else {
            3
        }
    }

    /// Allocates a pool block of capacity `2 << cls` from `free_pool[cls]` or extends `pool`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u32>` - Flat node payload pool.
    /// - `&mut [Vec<u32>; 4]` - Recycled offset lists per size class.
    /// - `usize` - Size class index (`0..=3`).
    ///
    /// # Returns
    ///
    /// - `u32` - Starting offset in `pool`.
    #[inline(always)]
    fn alloc_pool_block(pool: &mut Vec<u32>, free_pool: &mut [Vec<u32>; 4], cls: usize) -> u32 {
        if let Some(off) = free_pool[cls].pop() {
            return off;
        }
        let off: u32 = pool.len() as u32;
        pool.resize(pool.len() + (2usize << cls), 0);
        off
    }

    /// Inserts `(bit, item)` into a node's `(bitmap, slot)` pair backed by the flat slab pool.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u32>` - Flat node payload pool.
    /// - `&mut [Vec<u32>; 4]` - Recycled offset lists per size class.
    /// - `&mut u16` - Target bitmap (`internal_bitmap` or `child_bitmap`).
    /// - `&mut u32` - Target slot (`val_slot` or `child_slot`).
    /// - `u16` - Single-bit mask not currently set in `bitmap`.
    /// - `u32` - Value or child index to insert.
    fn pool_insert(
        pool: &mut Vec<u32>,
        free_pool: &mut [Vec<u32>; 4],
        bitmap: &mut u16,
        slot: &mut u32,
        bit: u16,
        item: u32,
    ) {
        let prev: u16 = *bitmap;
        *bitmap = prev | bit;
        if prev == 0 {
            *slot = item;
            return;
        }
        if (prev & (prev - 1)) == 0 {
            let off: u32 = Self::alloc_pool_block(pool, free_pool, 0);
            let base: usize = off as usize;
            if bit < prev {
                pool[base] = item;
                pool[base + 1] = *slot;
            } else {
                pool[base] = *slot;
                pool[base + 1] = item;
            }
            *slot = off;
            return;
        }
        let old_len: usize = prev.count_ones() as usize;
        let pos: usize = (prev & (bit - 1)).count_ones() as usize;
        let old_cls: usize = Self::pool_class(old_len);
        let new_cls: usize = Self::pool_class(old_len + 1);
        let old_base: usize = *slot as usize;
        if old_cls == new_cls {
            pool.copy_within(old_base + pos..old_base + old_len, old_base + pos + 1);
            pool[old_base + pos] = item;
        } else {
            let new_off: u32 = Self::alloc_pool_block(pool, free_pool, new_cls);
            let new_base: usize = new_off as usize;
            pool.copy_within(old_base..old_base + pos, new_base);
            pool[new_base + pos] = item;
            pool.copy_within(old_base + pos..old_base + old_len, new_base + pos + 1);
            free_pool[old_cls].push(*slot);
            *slot = new_off;
        }
    }

    /// Removes `bit` from a node's `(bitmap, slot)` pair, collapsing or shrinking its pool block as needed.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u32>` - Flat node payload pool.
    /// - `&mut [Vec<u32>; 4]` - Recycled offset lists per size class.
    /// - `&mut u16` - Target bitmap (`internal_bitmap` or `child_bitmap`).
    /// - `&mut u32` - Target slot (`val_slot` or `child_slot`).
    /// - `u16` - Single-bit mask currently set in `bitmap`.
    ///
    /// # Returns
    ///
    /// - `u32` - Removed value or child index.
    fn pool_remove(
        pool: &mut Vec<u32>,
        free_pool: &mut [Vec<u32>; 4],
        bitmap: &mut u16,
        slot: &mut u32,
        bit: u16,
    ) -> u32 {
        let prev: u16 = *bitmap;
        let next: u16 = prev & !bit;
        *bitmap = next;
        if next == 0 {
            return *slot;
        }
        let old_len: usize = prev.count_ones() as usize;
        let pos: usize = (prev & (bit - 1)).count_ones() as usize;
        let old_base: usize = *slot as usize;
        let removed: u32 = pool[old_base + pos];
        let new_len: usize = old_len - 1;
        let old_cls: usize = Self::pool_class(old_len);
        if new_len == 1 {
            let surviving: u32 = pool[old_base + (1 - pos)];
            free_pool[old_cls].push(*slot);
            *slot = surviving;
            return removed;
        }
        let new_cls: usize = Self::pool_class(new_len);
        if old_cls == new_cls {
            pool.copy_within(old_base + pos + 1..old_base + old_len, old_base + pos);
        } else {
            let new_off: u32 = Self::alloc_pool_block(pool, free_pool, new_cls);
            let new_base: usize = new_off as usize;
            pool.copy_within(old_base..old_base + pos, new_base);
            pool.copy_within(old_base + pos + 1..old_base + old_len, new_base + pos);
            free_pool[old_cls].push(*slot);
            *slot = new_off;
        }
        removed
    }

    /// Returns the number of live routes stored in this trie.
    ///
    /// # Returns
    ///
    /// - `usize` - Active route count.
    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        let Self { len, .. } = self;
        *len
    }

    /// Allocates a fresh or recycled node index in `self.nodes`.
    ///
    /// # Returns
    ///
    /// - `u32` - Allocated node arena index.
    fn alloc_node(&mut self) -> u32 {
        let Self {
            nodes, free_nodes, ..
        } = self;
        if let Some(reused) = free_nodes.pop() {
            nodes[reused as usize] = TbmNode::new();
            return reused;
        }
        let idx: u32 = nodes.len() as u32;
        nodes.push(TbmNode::new());
        idx
    }

    /// Allocates a fresh or recycled value slot in `self.values` and stores `value`.
    ///
    /// # Arguments
    ///
    /// - `V` - Route value to store.
    ///
    /// # Returns
    ///
    /// - `u32` - Allocated value slot index.
    fn alloc_value(&mut self, value: V) -> u32 {
        let Self {
            values,
            free_values,
            ..
        } = self;
        if let Some(reused) = free_values.pop() {
            values[reused as usize] = Some(value);
            return reused;
        }
        let idx: u32 = values.len() as u32;
        values.push(Some(value));
        idx
    }

    /// Allocates a fresh or recycled 256-entry L2 `/24` table slot in `self.dir_l2`.
    ///
    /// # Returns
    ///
    /// - `u32` - Zero-based L2 table slot index (`offset = idx * TBM_V6_L2_ENTRIES`).
    fn alloc_l2(&mut self) -> u32 {
        let Self {
            dir_l2, free_l2, ..
        } = self;
        if let Some(reused) = free_l2.pop() {
            return reused;
        }
        let idx: u32 = (dir_l2.len() / TBM_V6_L2_ENTRIES) as u32;
        dir_l2.resize(dir_l2.len() + TBM_V6_L2_ENTRIES, 0);
        idx
    }

    /// Packs a compact 32-bit direct entry from `best_plus_one` and an optional node at `depth == dir_bits`.
    ///
    /// When the node has deeper routes, records `best_plus_one` directly in `TbmNode::dir_best` and returns
    /// `TBM_DIR_NODE_FLAG | node_idx`; otherwise returns the pure leaf value `best_plus_one`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Best covering route `val_id + 1` from prefixes strictly shorter than `dir_bits`.
    /// - `Option<u32>` - Optional Tree-Bitmap node arena index at `depth == dir_bits`.
    ///
    /// # Returns
    ///
    /// - `u32` - Compact 32-bit tagged direct entry.
    #[inline(always)]
    fn pack_dir_entry(&mut self, mut best_plus_one: u32, node_opt: Option<u32>) -> u32 {
        let Self { nodes, pool, .. } = self;
        let Some(node_idx) = node_opt else {
            return best_plus_one;
        };
        let pool_ptr: *const u32 = pool.as_ptr();
        let node: &mut TbmNode = &mut nodes[node_idx as usize];
        if (node.internal_bitmap & 1) != 0 {
            best_plus_one = unsafe { node.val_at(pool_ptr, 0) } + 1;
        }
        let has_deeper: bool = (node.internal_bitmap > 1) || (node.child_bitmap != 0);
        if has_deeper {
            node.dir_best = best_plus_one;
            TBM_DIR_NODE_FLAG | node_idx
        } else {
            best_plus_one
        }
    }

    /// Frees a 256-entry direct sub-table at `tbl_idx`, recursively reclaiming any nested IPv6 L3 sub-tables when `reclaim_children` is `true`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Zero-based table slot index in `self.dir_l2`.
    /// - `bool` - When `true`, scans all 256 entries for child L3 tables to reclaim.
    fn free_subtable(&mut self, tbl_idx: u32, reclaim_children: bool) {
        let Self {
            dir_l2, free_l2, ..
        } = self;
        if reclaim_children {
            let base: usize = (tbl_idx as usize) * TBM_V6_L2_ENTRIES;
            let mut slot: usize = 0;
            while slot < TBM_V6_L2_ENTRIES {
                let entry: u32 = dir_l2[base + slot];
                if (entry as i32) < 0 {
                    free_l2.push(entry & TBM_DIR_PAYLOAD_MASK);
                    dir_l2[base + slot] = 0;
                }
                slot += 1;
            }
        }
        free_l2.push(tbl_idx);
    }

    /// Recursively fills `self.dir_l2` slots covering 8 bits (`target_depth - 8..target_depth`) beneath `node_opt`.
    ///
    /// When `allow_child_l3` is `true` (IPv6 L2 `/24` tables), dense `/24` leaves promote to nested L3 `/32` tables
    /// in the same `self.dir_l2` pool (`DIR-16+8+8`).
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Current Tree-Bitmap node index at `depths.0`.
    /// - `(u8, u8)` - `(current_depth, target_depth)` where `target_depth` is `24` or `32`.
    /// - `bool` - Whether leaves at `target_depth` may promote to nested L3 tables.
    /// - `usize` - Base offset into `self.dir_l2` (`tbl_idx * TBM_V6_L2_ENTRIES`).
    /// - `usize` - Accumulated sub-prefix offset within `0..256`.
    /// - `u32` - Best inherited route `val_id + 1` from ancestor nodes.
    fn fill_subtable(
        &mut self,
        node_opt: Option<u32>,
        depths: (u8, u8),
        allow_child_l3: bool,
        l2_base: usize,
        sub_prefix: usize,
        best_plus_one: u32,
    ) {
        let (depth, target_depth): (u8, u8) = depths;
        if depth == target_depth {
            if allow_child_l3 {
                let prev: u32 = {
                    let Self { dir_l2, .. } = self;
                    dir_l2[l2_base + sub_prefix]
                };
                let had_l3: bool = (prev as i32) < 0;
                let want_l3: bool = {
                    let Self { nodes, .. } = self;
                    node_opt.is_some_and(|idx: u32| {
                        nodes[idx as usize].child_bitmap.count_ones() >= TBM_V6_L2_MIN_CHILDREN
                    })
                };
                if want_l3 {
                    let l3_idx: u32 = if had_l3 {
                        prev & TBM_DIR_PAYLOAD_MASK
                    } else {
                        self.alloc_l2()
                    };
                    {
                        let Self { dir_l2, .. } = self;
                        dir_l2[l2_base + sub_prefix] = TBM_DIR_L2_FLAG | l3_idx;
                    }
                    self.fill_subtable(
                        node_opt,
                        (target_depth, TBM_V6_L3_DEPTH),
                        false,
                        (l3_idx as usize) * TBM_V6_L2_ENTRIES,
                        0,
                        best_plus_one,
                    );
                    return;
                }
                if had_l3 {
                    self.free_subtable(prev & TBM_DIR_PAYLOAD_MASK, false);
                }
            }
            let packed: u32 = self.pack_dir_entry(best_plus_one, node_opt);
            let Self { dir_l2, .. } = self;
            dir_l2[l2_base + sub_prefix] = packed;
            return;
        }
        let Some(node_idx) = node_opt else {
            let rem_bits: u8 = target_depth - depth;
            let count: usize = 1usize << rem_bits;
            let start: usize = l2_base + (sub_prefix << rem_bits);
            let Self { dir_l2, .. } = self;
            dir_l2[start..start + count].fill(best_plus_one);
            return;
        };
        let mut nibble: usize = 0;
        while nibble < 16 {
            let (next_best, next_child): (u32, Option<u32>) = {
                let Self { nodes, pool, .. } = self;
                let pool_ptr: *const u32 = pool.as_ptr();
                let node: &TbmNode = &nodes[node_idx as usize];
                let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                let eff_best: u32 = if hit != 0 { hit } else { best_plus_one };
                (eff_best, unsafe { node.child_for_nibble(pool_ptr, nibble) })
            };
            self.fill_subtable(
                next_child,
                (depth + TBM_STRIDE_BITS, target_depth),
                allow_child_l3,
                l2_base,
                (sub_prefix << TBM_STRIDE_BITS) | nibble,
                next_best,
            );
            nibble += 1;
        }
    }

    /// Recursively fills `self.dir` slots beneath `node_opt` starting at stride `depth`.
    ///
    /// # Arguments
    ///
    /// - `Option<u32>` - Current Tree-Bitmap node index at `depth` (if present).
    /// - `u8` - Current bit depth (`0, 4, 8, ... <= dir_bits`).
    /// - `u8` - Target direct-table prefix width (`dir_bits`, multiple of 4).
    /// - `u8` - Address bit width (`32` or `128`).
    /// - `usize` - Current direct-table prefix slot accumulator.
    /// - `u32` - Best inherited route `val_id + 1` from ancestor nodes.
    fn fill_dir_subtree(
        &mut self,
        node_opt: Option<u32>,
        depth: u8,
        dir_bits: u8,
        max_bits: u8,
        slot_prefix: usize,
        best_plus_one: u32,
    ) {
        if depth == dir_bits {
            let is_v6: bool = max_bits == TBM_V6_MAX_BITS;
            let min_children: u32 = if is_v6 {
                TBM_V6_L2_MIN_CHILDREN
            } else {
                TBM_V4_L2_MIN_CHILDREN
            };
            let prev: u32 = {
                let Self { dir, .. } = self;
                dir[slot_prefix]
            };
            let had_l2: bool = (prev as i32) < 0;
            let want_l2: bool = {
                let Self { nodes, .. } = self;
                node_opt.is_some_and(|idx: u32| {
                    nodes[idx as usize].child_bitmap.count_ones() >= min_children
                })
            };
            if want_l2 {
                let l2_idx: u32 = if had_l2 {
                    prev & TBM_DIR_PAYLOAD_MASK
                } else {
                    let fresh: u32 = self.alloc_l2();
                    let base: usize = (fresh as usize) * TBM_V6_L2_ENTRIES;
                    let Self { dir_l2, .. } = self;
                    dir_l2[base..base + TBM_V6_L2_ENTRIES].fill(0);
                    fresh
                };
                {
                    let Self { dir, .. } = self;
                    dir[slot_prefix] = TBM_DIR_L2_FLAG | l2_idx;
                }
                self.fill_subtable(
                    node_opt,
                    (dir_bits, TBM_V6_L2_DEPTH),
                    is_v6,
                    (l2_idx as usize) * TBM_V6_L2_ENTRIES,
                    0,
                    best_plus_one,
                );
                return;
            }
            if had_l2 {
                self.free_subtable(prev & TBM_DIR_PAYLOAD_MASK, is_v6);
            }
            let packed: u32 = self.pack_dir_entry(best_plus_one, node_opt);
            let Self { dir, .. } = self;
            dir[slot_prefix] = packed;
            return;
        }
        let Some(node_idx) = node_opt else {
            let rem_bits: u8 = dir_bits - depth;
            let count: usize = 1usize << rem_bits;
            let start: usize = slot_prefix << rem_bits;
            let Self { dir, .. } = self;
            dir[start..start + count].fill(best_plus_one);
            return;
        };
        let mut nibble: usize = 0;
        while nibble < 16 {
            let (next_best, next_child): (u32, Option<u32>) = {
                let Self { nodes, pool, .. } = self;
                let pool_ptr: *const u32 = pool.as_ptr();
                let node: &TbmNode = &nodes[node_idx as usize];
                let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                let eff_best: u32 = if hit != 0 { hit } else { best_plus_one };
                (eff_best, unsafe { node.child_for_nibble(pool_ptr, nibble) })
            };
            self.fill_dir_subtree(
                next_child,
                depth + TBM_STRIDE_BITS,
                dir_bits,
                max_bits,
                (slot_prefix << TBM_STRIDE_BITS) | nibble,
                next_best,
            );
            nibble += 1;
        }
    }

    /// Refreshes the minimal affected slice of `self.dir` or `self.dir_l2` (L2 `/24` and IPv6 L3 `/32`) after inserting or removing `(net, prefix_len)`.
    ///
    /// # Arguments
    ///
    /// - `u128` - Canonical masked network address.
    /// - `u8` - Route prefix length.
    /// - `u8` - Address bit width (`32` or `128`).
    /// - `u8` - Direct-table bit width (`16`).
    fn refresh_dir_for_prefix(&mut self, net: u128, prefix_len: u8, max_bits: u8, dir_bits: u8) {
        let descend_limit: u8 = prefix_len.min(dir_bits) & !(TBM_STRIDE_BITS - 1);
        let mut cur_opt: Option<u32> = Some(0);
        let mut best: u32 = 0;
        let mut slot_prefix: usize = 0;
        let mut depth: u8 = 0;
        while depth < descend_limit {
            let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
            let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
            if let Some(node_idx) = cur_opt {
                let Self { nodes, pool, .. } = self;
                let pool_ptr: *const u32 = pool.as_ptr();
                let node: &TbmNode = &nodes[node_idx as usize];
                let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                if hit != 0 {
                    best = hit;
                }
                cur_opt = unsafe { node.child_for_nibble(pool_ptr, nibble) };
            }
            slot_prefix = (slot_prefix << TBM_STRIDE_BITS) | nibble;
            depth += TBM_STRIDE_BITS;
        }
        if depth == dir_bits && prefix_len >= dir_bits + TBM_STRIDE_BITS {
            let is_v6: bool = max_bits == TBM_V6_MAX_BITS;
            let min_children: u32 = if is_v6 {
                TBM_V6_L2_MIN_CHILDREN
            } else {
                TBM_V4_L2_MIN_CHILDREN
            };
            let existing: u32 = {
                let Self { dir, .. } = self;
                dir[slot_prefix]
            };
            let keep_l2: bool = (existing as i32) < 0 && {
                let Self { nodes, .. } = self;
                cur_opt.is_some_and(|idx: u32| {
                    nodes[idx as usize].child_bitmap.count_ones() >= min_children
                })
            };
            if keep_l2 {
                let l2_base: usize =
                    ((existing & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
                let l2_limit: u8 = prefix_len.min(TBM_V6_L2_DEPTH) & !(TBM_STRIDE_BITS - 1);
                let mut sub_prefix: usize = 0;
                while depth < l2_limit {
                    let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
                    let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
                    if let Some(node_idx) = cur_opt {
                        let Self { nodes, pool, .. } = self;
                        let pool_ptr: *const u32 = pool.as_ptr();
                        let node: &TbmNode = &nodes[node_idx as usize];
                        let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                        if hit != 0 {
                            best = hit;
                        }
                        cur_opt = unsafe { node.child_for_nibble(pool_ptr, nibble) };
                    }
                    sub_prefix = (sub_prefix << TBM_STRIDE_BITS) | nibble;
                    depth += TBM_STRIDE_BITS;
                }
                if is_v6
                    && depth == TBM_V6_L2_DEPTH
                    && prefix_len >= TBM_V6_L2_DEPTH + TBM_STRIDE_BITS
                {
                    let existing_l2: u32 = {
                        let Self { dir_l2, .. } = self;
                        dir_l2[l2_base + sub_prefix]
                    };
                    let keep_l3: bool = (existing_l2 as i32) < 0 && {
                        let Self { nodes, .. } = self;
                        cur_opt.is_some_and(|idx: u32| {
                            nodes[idx as usize].child_bitmap.count_ones() >= TBM_V6_L2_MIN_CHILDREN
                        })
                    };
                    if keep_l3 {
                        let l3_base: usize =
                            ((existing_l2 & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
                        let l3_limit: u8 = prefix_len.min(TBM_V6_L3_DEPTH) & !(TBM_STRIDE_BITS - 1);
                        let mut l3_sub: usize = 0;
                        while depth < l3_limit {
                            let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
                            let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
                            if let Some(node_idx) = cur_opt {
                                let Self { nodes, pool, .. } = self;
                                let pool_ptr: *const u32 = pool.as_ptr();
                                let node: &TbmNode = &nodes[node_idx as usize];
                                let hit: u32 =
                                    unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
                                if hit != 0 {
                                    best = hit;
                                }
                                cur_opt = unsafe { node.child_for_nibble(pool_ptr, nibble) };
                            }
                            l3_sub = (l3_sub << TBM_STRIDE_BITS) | nibble;
                            depth += TBM_STRIDE_BITS;
                        }
                        self.fill_subtable(
                            cur_opt,
                            (depth, TBM_V6_L3_DEPTH),
                            false,
                            l3_base,
                            l3_sub,
                            best,
                        );
                        return;
                    }
                }
                self.fill_subtable(
                    cur_opt,
                    (depth, TBM_V6_L2_DEPTH),
                    is_v6,
                    l2_base,
                    sub_prefix,
                    best,
                );
                return;
            }
        }
        self.fill_dir_subtree(cur_opt, depth, dir_bits, max_bits, slot_prefix, best);
    }

    /// Inserts or replaces `(net, prefix_len) -> value` in this Tree-Bitmap trie.
    ///
    /// # Arguments
    ///
    /// - `u128` - Canonical masked network address.
    /// - `u8` - Prefix length (`0..=max_bits`).
    /// - `u8` - Address bit width (`32` or `128`).
    /// - `u8` - Direct-table bit width (`12` or `8`).
    /// - `V` - Route payload value.
    ///
    /// # Returns
    ///
    /// - `Option<V>` - Replaced previous value if `(net, prefix_len)` already existed.
    pub(crate) fn insert(
        &mut self,
        net: u128,
        prefix_len: u8,
        max_bits: u8,
        dir_bits: u8,
        value: V,
    ) -> Option<V> {
        let is_empty_nodes: bool = {
            let Self { nodes, .. } = self;
            nodes.is_empty()
        };
        if is_empty_nodes {
            let _: u32 = self.alloc_node();
            let Self { dir, .. } = self;
            dir.resize(1usize << dir_bits, 0);
        }
        let mut cur: usize = 0;
        let mut depth: u8 = 0;
        while depth + TBM_STRIDE_BITS <= prefix_len {
            let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
            let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
            let cbit: u16 = 1u16 << nibble;
            let existing: Option<u32> = {
                let Self { nodes, pool, .. } = self;
                unsafe { nodes[cur].child_for_nibble(pool.as_ptr(), nibble) }
            };
            let next_node: u32 = match existing {
                Some(child) => child,
                None => {
                    let created: u32 = self.alloc_node();
                    let Self {
                        nodes,
                        pool,
                        free_pool,
                        ..
                    } = self;
                    let node: &mut TbmNode = &mut nodes[cur];
                    Self::pool_insert(
                        pool,
                        free_pool,
                        &mut node.child_bitmap,
                        &mut node.child_slot,
                        cbit,
                        created,
                    );
                    created
                }
            };
            cur = next_node as usize;
            depth += TBM_STRIDE_BITS;
        }
        let sub_len: u32 = u32::from(prefix_len - depth);
        let sub_val: u32 = if sub_len == 0 {
            0
        } else {
            ((net >> (max_bits - prefix_len)) & ((1u128 << sub_len) - 1)) as u32
        };
        let bit_pos: u32 = TbmNode::internal_bit_pos(sub_len, sub_val);
        let bit: u16 = 1u16 << bit_pos;
        let existing_val_id: Option<usize> = {
            let Self { nodes, pool, .. } = self;
            if (nodes[cur].internal_bitmap & bit) != 0 {
                let v_pos: usize = (nodes[cur].internal_bitmap & (bit - 1)).count_ones() as usize;
                Some(unsafe { nodes[cur].val_at(pool.as_ptr(), v_pos) } as usize)
            } else {
                None
            }
        };
        if let Some(val_id) = existing_val_id {
            let Self { values, .. } = self;
            return values[val_id].replace(value);
        }
        let val_id: u32 = self.alloc_value(value);
        {
            let Self {
                nodes,
                pool,
                free_pool,
                len,
                ..
            } = self;
            let node: &mut TbmNode = &mut nodes[cur];
            Self::pool_insert(
                pool,
                free_pool,
                &mut node.internal_bitmap,
                &mut node.val_slot,
                bit,
                val_id,
            );
            *len += 1;
        }
        self.refresh_dir_for_prefix(net, prefix_len, max_bits, dir_bits);
        None
    }

    /// Removes the exact route `(net, prefix_len)` from this Tree-Bitmap trie and prunes empty nodes.
    ///
    /// # Arguments
    ///
    /// - `u128` - Canonical masked network address.
    /// - `u8` - Prefix length (`0..=max_bits`).
    /// - `u8` - Address bit width (`32` or `128`).
    /// - `u8` - Direct-table bit width (`12` or `8`).
    ///
    /// # Returns
    ///
    /// - `Option<V>` - Removed value if present, or `None`.
    pub(crate) fn remove(
        &mut self,
        net: u128,
        prefix_len: u8,
        max_bits: u8,
        dir_bits: u8,
    ) -> Option<V> {
        let mut path: [(u32, usize); 32] = [(0, 0); 32];
        let mut path_len: usize = 0;
        let mut cur: usize = 0;
        let removed: Option<V> = {
            let Self {
                nodes,
                pool,
                free_pool,
                values,
                free_values,
                free_nodes,
                dir,
                dir_l2,
                free_l2,
                len,
            } = self;
            if nodes.is_empty() {
                return None;
            }
            let mut depth: u8 = 0;
            while depth + TBM_STRIDE_BITS <= prefix_len {
                let shift: u8 = max_bits - depth - TBM_STRIDE_BITS;
                let nibble: usize = ((net >> shift) & TBM_NIBBLE_MASK) as usize;
                let next_node: u32 = unsafe { nodes[cur].child_for_nibble(pool.as_ptr(), nibble) }?;
                path[path_len] = (cur as u32, nibble);
                path_len += 1;
                cur = next_node as usize;
                depth += TBM_STRIDE_BITS;
            }
            let sub_len: u32 = u32::from(prefix_len - depth);
            let sub_val: u32 = if sub_len == 0 {
                0
            } else {
                ((net >> (max_bits - prefix_len)) & ((1u128 << sub_len) - 1)) as u32
            };
            let bit_pos: u32 = TbmNode::internal_bit_pos(sub_len, sub_val);
            let bit: u16 = 1u16 << bit_pos;
            if (nodes[cur].internal_bitmap & bit) == 0 {
                return None;
            }
            let cur_node: &mut TbmNode = &mut nodes[cur];
            let val_id: u32 = Self::pool_remove(
                pool,
                free_pool,
                &mut cur_node.internal_bitmap,
                &mut cur_node.val_slot,
                bit,
            );
            let taken: Option<V> = values[val_id as usize].take();
            free_values.push(val_id);
            *len -= 1;
            while path_len > 0 && nodes[cur].internal_bitmap == 0 && nodes[cur].child_bitmap == 0 {
                let dead_node: u32 = cur as u32;
                path_len -= 1;
                let (parent, nibble): (u32, usize) = path[path_len];
                let p_idx: usize = parent as usize;
                let p_node: &mut TbmNode = &mut nodes[p_idx];
                let _: u32 = Self::pool_remove(
                    pool,
                    free_pool,
                    &mut p_node.child_bitmap,
                    &mut p_node.child_slot,
                    1u16 << nibble,
                );
                free_nodes.push(dead_node);
                cur = p_idx;
            }
            if *len == 0 {
                nodes.clear();
                pool.clear();
                for fl in free_pool.iter_mut() {
                    fl.clear();
                }
                values.clear();
                free_values.clear();
                free_nodes.clear();
                dir.clear();
                dir_l2.clear();
                free_l2.clear();
                return taken;
            }
            taken
        };
        self.refresh_dir_for_prefix(net, prefix_len, max_bits, dir_bits);
        removed
    }

    /// Resolves the longest-prefix IPv4 route matching `raw` via adaptive DIR-24-8 (`DIR-16+8`) + 4-bit Tree-Bitmap.
    ///
    /// # Arguments
    ///
    /// - `u32` - Host-order IPv4 address.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed value of the longest matching prefix, or `None`.
    #[inline(always)]
    pub(crate) fn lookup_v4(&self, raw: u32) -> Option<&V> {
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_l2,
            ..
        } = self;
        if dir.is_empty() {
            return None;
        }
        let mut entry: u32 = unsafe { *dir.get_unchecked((raw >> TBM_V4_DIR_SHIFT) as usize) };
        let mut shift: u32 = TBM_V4_START_SHIFT;
        if (entry as i32) < 0 {
            let l2_base: usize = ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
            let octet3: usize = ((raw >> TBM_V4_L2_SHIFT) & 0xFF) as usize;
            entry = unsafe { *dir_l2.get_unchecked(l2_base + octet3) };
            shift = TBM_V4_L2_START_SHIFT;
        }
        if entry < TBM_DIR_NODE_FLAG {
            return Self::resolve_value(values, entry);
        }
        let pool_ptr: *const u32 = pool.as_ptr();
        let mut node_idx: usize = (entry & TBM_DIR_PAYLOAD_MASK) as usize;
        let first_node: &TbmNode = unsafe { nodes.get_unchecked(node_idx) };
        let mut best: u32 = first_node.dir_best;
        loop {
            let node: &TbmNode = unsafe { nodes.get_unchecked(node_idx) };
            let nibble: usize = if shift < 32 {
                ((raw >> shift) & 0xF) as usize
            } else {
                0
            };
            let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
            if hit != 0 {
                best = hit;
            }
            if shift >= 32 {
                break;
            }
            let Some(next) = (unsafe { node.child_for_nibble(pool_ptr, nibble) }) else {
                break;
            };
            node_idx = next as usize;
            shift = shift.wrapping_sub(4);
        }
        Self::resolve_value(values, best)
    }

    /// Resolves the longest-prefix IPv6 route matching `raw` via 3-level DIR-16+8+8 + 4-bit Tree-Bitmap.
    ///
    /// # Arguments
    ///
    /// - `u128` - Host-order IPv6 address.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed value of the longest matching prefix, or `None`.
    #[inline(always)]
    pub(crate) fn lookup_v6(&self, raw: u128) -> Option<&V> {
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_l2,
            ..
        } = self;
        if dir.is_empty() {
            return None;
        }
        let hi: u64 = (raw >> 64) as u64;
        let lo: u64 = raw as u64;
        let mut entry: u32 = unsafe { *dir.get_unchecked((hi >> TBM_V6_HI_DIR_SHIFT) as usize) };
        let mut shift: u32 = TBM_V6_START_SHIFT;
        if (entry as i32) < 0 {
            let l2_base: usize = ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
            let byte2: usize = ((hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize;
            entry = unsafe { *dir_l2.get_unchecked(l2_base + byte2) };
            shift = TBM_V6_L2_START_SHIFT;
            if (entry as i32) < 0 {
                let l3_base: usize = ((entry & TBM_DIR_PAYLOAD_MASK) as usize) * TBM_V6_L2_ENTRIES;
                let byte3: usize = ((hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize;
                entry = unsafe { *dir_l2.get_unchecked(l3_base + byte3) };
                shift = TBM_V6_L3_START_SHIFT;
            }
        }
        if entry < TBM_DIR_NODE_FLAG {
            return Self::resolve_value(values, entry);
        }
        let pool_ptr: *const u32 = pool.as_ptr();
        let mut node_idx: usize = (entry & TBM_DIR_PAYLOAD_MASK) as usize;
        let first_node: &TbmNode = unsafe { nodes.get_unchecked(node_idx) };
        let mut best: u32 = first_node.dir_best;
        loop {
            let node: &TbmNode = unsafe { nodes.get_unchecked(node_idx) };
            let nibble: usize = if shift >= 128 {
                0
            } else if shift >= 64 {
                ((hi >> (shift - 64)) & 0xF) as usize
            } else {
                ((lo >> shift) & 0xF) as usize
            };
            let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
            if hit != 0 {
                best = hit;
            }
            if shift >= 128 {
                break;
            }
            let Some(next) = (unsafe { node.child_for_nibble(pool_ptr, nibble) }) else {
                break;
            };
            node_idx = next as usize;
            shift = shift.wrapping_sub(4);
        }
        Self::resolve_value(values, best)
    }

    /// Resolves a packed `val_id + 1` handle into an `Option<&V>`.
    ///
    /// # Arguments
    ///
    /// - `&[Option<V>]` - Backing route value storage.
    /// - `u32` - Packed handle (`0` = no match, `val_id + 1` = matched route).
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed route payload or `None`.
    #[inline(always)]
    fn resolve_value(values: &[Option<V>], best: u32) -> Option<&V> {
        if best == 0 {
            None
        } else {
            #[cfg(not(debug_assertions))]
            {
                // SAFETY: Every live `val_id + 1` handle reachable from the trie or directory tables holds `Some(v)`.
                Some(unsafe {
                    values
                        .get_unchecked((best - 1) as usize)
                        .as_ref()
                        .unwrap_unchecked()
                })
            }
            #[cfg(debug_assertions)]
            {
                unsafe { values.get_unchecked((best - 1) as usize) }.as_ref()
            }
        }
    }

    /// Advances one IPv4 Tree-Bitmap lane by one 4-bit stride level and prefetches its next-depth node.
    ///
    /// # Arguments
    ///
    /// - `*const TbmNode` - Base pointer to the Tree-Bitmap node arena.
    /// - `*const u32` - Base pointer to the flat slab pool.
    /// - `u32` - Host-order IPv4 address for this lane.
    /// - `u32` - Current nibble shift (`12, 8, 4, 0, wrapping`).
    /// - `&mut u32` - Running best route handle (`val_id + 1`).
    /// - `&mut u32` - Current node handle (`node_idx + 1`, set to `0` when walk terminates).
    #[inline(always)]
    unsafe fn step_v4_lane<const FIRST: bool>(
        nodes_ptr: *const TbmNode,
        pool_ptr: *const u32,
        raw: u32,
        shift: u32,
        best: &mut u32,
        node_plus_one: &mut u32,
    ) {
        let node: &TbmNode = unsafe { &*nodes_ptr.add((*node_plus_one - 1) as usize) };
        if FIRST {
            *best = node.dir_best;
        }
        let nibble: usize = if shift < 32 {
            ((raw >> shift) & 0xF) as usize
        } else {
            0
        };
        let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
        if hit != 0 {
            *best = hit;
        }
        if shift >= 32 {
            *node_plus_one = 0;
            return;
        }
        if let Some(next) = unsafe { node.child_for_nibble(pool_ptr, nibble) } {
            *node_plus_one = next + 1;
            unsafe {
                IpCidrSet::prefetch_l1(nodes_ptr.add(next as usize));
            }
        } else {
            *node_plus_one = 0;
        }
    }

    /// Resolves a batch of IPv4 items into `out` using compact 32-bit DIR-24-8 tables and a 16-way MSHR-saturating interleaved Tree-Bitmap walker.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target IPv4 Tree-Bitmap trie.
    /// - `&[T]` - Input IPv4 items.
    /// - `&mut Vec<Option<&'a V>>` - Reusable output buffer cleared and populated in input order.
    /// - `F` - Conversion closure from `T` to host-order `u32`.
    #[inline(always)]
    pub(crate) fn lookup_v4_batch_core<'a, T, F>(
        &'a self,
        items: &[T],
        out: &mut Vec<Option<&'a V>>,
        to_u32: F,
    ) where
        T: Copy,
        F: Fn(T) -> u32,
    {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_l2,
            ..
        } = self;
        if dir.is_empty() {
            out.resize(len, None);
            return;
        }
        out.reserve(len);
        let dst: *mut Option<&'a V> = out.as_mut_ptr();
        let dir_ptr: *const u32 = dir.as_ptr();
        let dir_l2_ptr: *const u32 = dir_l2.as_ptr();
        let nodes_ptr: *const TbmNode = nodes.as_ptr();
        let pool_ptr: *const u32 = pool.as_ptr();
        let mut i: usize = 0;
        let has_l2: bool = !dir_l2.is_empty();
        let ring_n: usize = TBM_INTERLEAVE_WIDTH;
        let lookahead: usize = ring_n * 2;
        if len >= lookahead {
            let mut r_raw: [u32; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut r_dir: [u32; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut r_l2: [u32; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut p0: usize = 0;
            while p0 < ring_n {
                let raw: u32 = to_u32(unsafe { *items.get_unchecked(p0) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((raw >> TBM_V4_DIR_SHIFT) as usize));
                }
                p0 += 1;
            }
            let mut p1: usize = 0;
            while p1 < ring_n {
                let pf: u32 = to_u32(unsafe { *items.get_unchecked(p1 + ring_n) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf >> TBM_V4_DIR_SHIFT) as usize));
                }
                let raw: u32 = to_u32(unsafe { *items.get_unchecked(p1) });
                let e: u32 = unsafe { *dir_ptr.add((raw >> TBM_V4_DIR_SHIFT) as usize) };
                r_raw[p1] = raw;
                r_dir[p1] = e;
                let payload: usize = (e & TBM_DIR_PAYLOAD_MASK) as usize;
                let l2_off: usize =
                    payload * TBM_V6_L2_ENTRIES + (((raw >> TBM_V4_L2_SHIFT) & 0xFF) as usize);
                r_l2[p1] = if (e as i32) < 0 { l2_off as u32 } else { 0 };
                let pf_ptr: *const u8 = if (e as i32) < 0 {
                    unsafe { dir_l2_ptr.add(l2_off).cast::<u8>() }
                } else if e >= TBM_DIR_NODE_FLAG {
                    unsafe { nodes_ptr.add(payload).cast::<u8>() }
                } else {
                    nodes_ptr.cast::<u8>()
                };
                unsafe {
                    IpCidrSet::prefetch_l1(pf_ptr);
                }
                p1 += 1;
            }
            let steady_end: usize = len - lookahead;
            while i < steady_end {
                let slot: usize = i & (TBM_INTERLEAVE_WIDTH - 1);
                let cur_raw: u32 = r_raw[slot];
                let mut cur_e: u32 = r_dir[slot];
                let cur_l2: usize = r_l2[slot] as usize;
                let pf_raw: u32 = to_u32(unsafe { *items.get_unchecked(i + lookahead) });
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf_raw >> TBM_V4_DIR_SHIFT) as usize));
                }
                let st1_raw: u32 = to_u32(unsafe { *items.get_unchecked(i + ring_n) });
                let st1_e: u32 = unsafe { *dir_ptr.add((st1_raw >> TBM_V4_DIR_SHIFT) as usize) };
                r_raw[slot] = st1_raw;
                r_dir[slot] = st1_e;
                let st1_payload: usize = (st1_e & TBM_DIR_PAYLOAD_MASK) as usize;
                let st1_l2: usize = st1_payload * TBM_V6_L2_ENTRIES
                    + (((st1_raw >> TBM_V4_L2_SHIFT) & 0xFF) as usize);
                r_l2[slot] = if (st1_e as i32) < 0 { st1_l2 as u32 } else { 0 };
                let pf_ptr: *const u8 = if (st1_e as i32) < 0 {
                    unsafe { dir_l2_ptr.add(st1_l2).cast::<u8>() }
                } else if st1_e >= TBM_DIR_NODE_FLAG {
                    unsafe { nodes_ptr.add(st1_payload).cast::<u8>() }
                } else {
                    nodes_ptr.cast::<u8>()
                };
                unsafe {
                    IpCidrSet::prefetch_l1(pf_ptr);
                }
                let is_l2: bool = (cur_e as i32) < 0;
                let mut shift: u32 = if is_l2 {
                    TBM_V4_L2_START_SHIFT
                } else {
                    TBM_V4_START_SHIFT
                };
                if has_l2 {
                    let l2_val: u32 = unsafe { *dir_l2_ptr.add(cur_l2) };
                    cur_e = if is_l2 { l2_val } else { cur_e };
                }
                let res: Option<&'a V> = if cur_e < TBM_DIR_NODE_FLAG {
                    Self::resolve_value(values, cur_e)
                } else {
                    let mut best: u32 = 0;
                    let mut n: u32 = (cur_e & TBM_DIR_PAYLOAD_MASK) + 1;
                    unsafe {
                        Self::step_v4_lane::<true>(
                            nodes_ptr, pool_ptr, cur_raw, shift, &mut best, &mut n,
                        );
                    }
                    shift = shift.wrapping_sub(4);
                    while n != 0 {
                        unsafe {
                            Self::step_v4_lane::<false>(
                                nodes_ptr, pool_ptr, cur_raw, shift, &mut best, &mut n,
                            );
                        }
                        shift = shift.wrapping_sub(4);
                    }
                    Self::resolve_value(values, best)
                };
                unsafe {
                    dst.add(i).write(res);
                }
                i += 1;
            }
            let drain_end: usize = i + ring_n;
            while i < drain_end {
                let slot: usize = i & (TBM_INTERLEAVE_WIDTH - 1);
                let cur_raw: u32 = r_raw[slot];
                let mut cur_e: u32 = r_dir[slot];
                let cur_l2: usize = r_l2[slot] as usize;
                let is_l2: bool = (cur_e as i32) < 0;
                let mut shift: u32 = if is_l2 {
                    TBM_V4_L2_START_SHIFT
                } else {
                    TBM_V4_START_SHIFT
                };
                if has_l2 {
                    let l2_val: u32 = unsafe { *dir_l2_ptr.add(cur_l2) };
                    cur_e = if is_l2 { l2_val } else { cur_e };
                }
                let res: Option<&'a V> = if cur_e < TBM_DIR_NODE_FLAG {
                    Self::resolve_value(values, cur_e)
                } else {
                    let mut best: u32 = 0;
                    let mut n: u32 = (cur_e & TBM_DIR_PAYLOAD_MASK) + 1;
                    unsafe {
                        Self::step_v4_lane::<true>(
                            nodes_ptr, pool_ptr, cur_raw, shift, &mut best, &mut n,
                        );
                    }
                    shift = shift.wrapping_sub(4);
                    while n != 0 {
                        unsafe {
                            Self::step_v4_lane::<false>(
                                nodes_ptr, pool_ptr, cur_raw, shift, &mut best, &mut n,
                            );
                        }
                        shift = shift.wrapping_sub(4);
                    }
                    Self::resolve_value(values, best)
                };
                unsafe {
                    dst.add(i).write(res);
                }
                i += 1;
            }
        }
        while i < len {
            let raw: u32 = to_u32(unsafe { *items.get_unchecked(i) });
            unsafe {
                dst.add(i).write(self.lookup_v4(raw));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Advances one IPv6 Tree-Bitmap lane by one 4-bit stride level and prefetches its next-depth node.
    ///
    /// # Arguments
    ///
    /// - `*const TbmNode` - Base pointer to the Tree-Bitmap node arena.
    /// - `*const u32` - Base pointer to the flat slab pool.
    /// - `u64` - Upper 64 bits of the IPv6 address.
    /// - `u64` - Lower 64 bits of the IPv6 address.
    /// - `u32` - Current nibble shift (`108, 104, ..., 0, wrapping`).
    /// - `&mut u32` - Running best route handle (`val_id + 1`).
    /// - `&mut u32` - Current node handle (`node_idx + 1`, set to `0` when walk terminates).
    #[inline(always)]
    unsafe fn step_v6_lane<const FIRST: bool>(
        nodes_ptr: *const TbmNode,
        pool_ptr: *const u32,
        hi: u64,
        lo: u64,
        shift: u32,
        best: &mut u32,
        node_plus_one: &mut u32,
    ) {
        let node: &TbmNode = unsafe { &*nodes_ptr.add((*node_plus_one - 1) as usize) };
        if FIRST {
            *best = node.dir_best;
        }
        let nibble: usize = if shift >= 128 {
            0
        } else if shift >= 64 {
            ((hi >> (shift - 64)) & 0xF) as usize
        } else {
            ((lo >> shift) & 0xF) as usize
        };
        let hit: u32 = unsafe { node.best_internal_for_nibble(pool_ptr, nibble) };
        if hit != 0 {
            *best = hit;
        }
        if shift >= 128 {
            *node_plus_one = 0;
            return;
        }
        if let Some(next) = unsafe { node.child_for_nibble(pool_ptr, nibble) } {
            *node_plus_one = next + 1;
            unsafe {
                IpCidrSet::prefetch_l1(nodes_ptr.add(next as usize));
            }
        } else {
            *node_plus_one = 0;
        }
    }

    /// Resolves a batch of IPv6 items into `out` using compact 32-bit DIR-16+8+8 tables and a 16-way MSHR-saturating interleaved Tree-Bitmap walker.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target IPv6 Tree-Bitmap trie.
    /// - `&[T]` - Input IPv6 items.
    /// - `&mut Vec<Option<&'a V>>` - Reusable output buffer cleared and populated in input order.
    /// - `F` - Conversion closure from `T` to host-order `u128`.
    #[inline(always)]
    pub(crate) fn lookup_v6_batch_core<'a, T, F>(
        &'a self,
        items: &[T],
        out: &mut Vec<Option<&'a V>>,
        to_u128: F,
    ) where
        T: Copy,
        F: Fn(T) -> u128,
    {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        let Self {
            nodes,
            pool,
            values,
            dir,
            dir_l2,
            ..
        } = self;
        if dir.is_empty() {
            out.resize(len, None);
            return;
        }
        out.reserve(len);
        let dst: *mut Option<&'a V> = out.as_mut_ptr();
        let dir_ptr: *const u32 = dir.as_ptr();
        let dir_l2_ptr: *const u32 = dir_l2.as_ptr();
        let nodes_ptr: *const TbmNode = nodes.as_ptr();
        let pool_ptr: *const u32 = pool.as_ptr();
        let mut i: usize = 0;
        let has_l2: bool = !dir_l2.is_empty();
        let ring_n: usize = TBM_INTERLEAVE_WIDTH;
        let lookahead: usize = ring_n * 2;
        if len >= lookahead {
            let mut r_hi: [u64; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut r_dir: [u32; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut r_l2: [u32; TBM_INTERLEAVE_WIDTH] = [0; TBM_INTERLEAVE_WIDTH];
            let mut p0: usize = 0;
            while p0 < ring_n {
                let hi: u64 = (to_u128(unsafe { *items.get_unchecked(p0) }) >> 64) as u64;
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((hi >> TBM_V6_HI_DIR_SHIFT) as usize));
                }
                p0 += 1;
            }
            let mut p1: usize = 0;
            while p1 < ring_n {
                let pf_hi: u64 =
                    (to_u128(unsafe { *items.get_unchecked(p1 + ring_n) }) >> 64) as u64;
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf_hi >> TBM_V6_HI_DIR_SHIFT) as usize));
                }
                let hi: u64 = (to_u128(unsafe { *items.get_unchecked(p1) }) >> 64) as u64;
                let e: u32 = unsafe { *dir_ptr.add((hi >> TBM_V6_HI_DIR_SHIFT) as usize) };
                r_hi[p1] = hi;
                r_dir[p1] = e;
                let payload: usize = (e & TBM_DIR_PAYLOAD_MASK) as usize;
                let l2_off: usize = payload * TBM_V6_L2_ENTRIES
                    + (((hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                r_l2[p1] = if (e as i32) < 0 { l2_off as u32 } else { 0 };
                let pf_ptr: *const u8 = if (e as i32) < 0 {
                    unsafe { dir_l2_ptr.add(l2_off).cast::<u8>() }
                } else if e >= TBM_DIR_NODE_FLAG {
                    unsafe { nodes_ptr.add(payload).cast::<u8>() }
                } else {
                    nodes_ptr.cast::<u8>()
                };
                unsafe {
                    IpCidrSet::prefetch_l1(pf_ptr);
                }
                p1 += 1;
            }
            let steady_end: usize = len - lookahead;
            while i < steady_end {
                let slot: usize = i & (TBM_INTERLEAVE_WIDTH - 1);
                let cur_hi: u64 = r_hi[slot];
                let mut cur_e: u32 = r_dir[slot];
                let cur_l2: usize = r_l2[slot] as usize;
                let pf_hi: u64 =
                    (to_u128(unsafe { *items.get_unchecked(i + lookahead) }) >> 64) as u64;
                unsafe {
                    IpCidrSet::prefetch_l1(dir_ptr.add((pf_hi >> TBM_V6_HI_DIR_SHIFT) as usize));
                }
                let st1_hi: u64 =
                    (to_u128(unsafe { *items.get_unchecked(i + ring_n) }) >> 64) as u64;
                let st1_e: u32 = unsafe { *dir_ptr.add((st1_hi >> TBM_V6_HI_DIR_SHIFT) as usize) };
                r_hi[slot] = st1_hi;
                r_dir[slot] = st1_e;
                let st1_payload: usize = (st1_e & TBM_DIR_PAYLOAD_MASK) as usize;
                let st1_l2: usize = st1_payload * TBM_V6_L2_ENTRIES
                    + (((st1_hi >> TBM_V6_L2_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                r_l2[slot] = if (st1_e as i32) < 0 { st1_l2 as u32 } else { 0 };
                let pf_ptr: *const u8 = if (st1_e as i32) < 0 {
                    unsafe { dir_l2_ptr.add(st1_l2).cast::<u8>() }
                } else if st1_e >= TBM_DIR_NODE_FLAG {
                    unsafe { nodes_ptr.add(st1_payload).cast::<u8>() }
                } else {
                    nodes_ptr.cast::<u8>()
                };
                unsafe {
                    IpCidrSet::prefetch_l1(pf_ptr);
                }
                let is_l2: bool = (cur_e as i32) < 0;
                let mut shift: u32 = if is_l2 {
                    TBM_V6_L2_START_SHIFT
                } else {
                    TBM_V6_START_SHIFT
                };
                if has_l2 {
                    let l2_val: u32 = unsafe { *dir_l2_ptr.add(cur_l2) };
                    cur_e = if is_l2 { l2_val } else { cur_e };
                    if (cur_e as i32) < 0 {
                        let l3_off: usize = ((cur_e & TBM_DIR_PAYLOAD_MASK) as usize)
                            * TBM_V6_L2_ENTRIES
                            + (((cur_hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                        cur_e = unsafe { *dir_l2_ptr.add(l3_off) };
                        shift = TBM_V6_L3_START_SHIFT;
                    }
                }
                let res: Option<&'a V> = if cur_e < TBM_DIR_NODE_FLAG {
                    Self::resolve_value(values, cur_e)
                } else {
                    let mut best: u32 = 0;
                    let mut n: u32 = (cur_e & TBM_DIR_PAYLOAD_MASK) + 1;
                    unsafe {
                        Self::step_v6_lane::<true>(
                            nodes_ptr, pool_ptr, cur_hi, 0, shift, &mut best, &mut n,
                        );
                    }
                    shift = shift.wrapping_sub(4);
                    while n != 0 {
                        let lo: u64 = if shift < 64 {
                            to_u128(unsafe { *items.get_unchecked(i) }) as u64
                        } else {
                            0
                        };
                        unsafe {
                            Self::step_v6_lane::<false>(
                                nodes_ptr, pool_ptr, cur_hi, lo, shift, &mut best, &mut n,
                            );
                        }
                        shift = shift.wrapping_sub(4);
                    }
                    Self::resolve_value(values, best)
                };
                unsafe {
                    dst.add(i).write(res);
                }
                i += 1;
            }
            let drain_end: usize = i + ring_n;
            while i < drain_end {
                let slot: usize = i & (TBM_INTERLEAVE_WIDTH - 1);
                let cur_hi: u64 = r_hi[slot];
                let mut cur_e: u32 = r_dir[slot];
                let cur_l2: usize = r_l2[slot] as usize;
                let is_l2: bool = (cur_e as i32) < 0;
                let mut shift: u32 = if is_l2 {
                    TBM_V6_L2_START_SHIFT
                } else {
                    TBM_V6_START_SHIFT
                };
                if has_l2 {
                    let l2_val: u32 = unsafe { *dir_l2_ptr.add(cur_l2) };
                    cur_e = if is_l2 { l2_val } else { cur_e };
                    if (cur_e as i32) < 0 {
                        let l3_off: usize = ((cur_e & TBM_DIR_PAYLOAD_MASK) as usize)
                            * TBM_V6_L2_ENTRIES
                            + (((cur_hi >> TBM_V6_L3_SHIFT) & TBM_V6_L2_INDEX_MASK) as usize);
                        cur_e = unsafe { *dir_l2_ptr.add(l3_off) };
                        shift = TBM_V6_L3_START_SHIFT;
                    }
                }
                let res: Option<&'a V> = if cur_e < TBM_DIR_NODE_FLAG {
                    Self::resolve_value(values, cur_e)
                } else {
                    let mut best: u32 = 0;
                    let mut n: u32 = (cur_e & TBM_DIR_PAYLOAD_MASK) + 1;
                    unsafe {
                        Self::step_v6_lane::<true>(
                            nodes_ptr, pool_ptr, cur_hi, 0, shift, &mut best, &mut n,
                        );
                    }
                    shift = shift.wrapping_sub(4);
                    while n != 0 {
                        let lo: u64 = if shift < 64 {
                            to_u128(unsafe { *items.get_unchecked(i) }) as u64
                        } else {
                            0
                        };
                        unsafe {
                            Self::step_v6_lane::<false>(
                                nodes_ptr, pool_ptr, cur_hi, lo, shift, &mut best, &mut n,
                            );
                        }
                        shift = shift.wrapping_sub(4);
                    }
                    Self::resolve_value(values, best)
                };
                unsafe {
                    dst.add(i).write(res);
                }
                i += 1;
            }
        }
        while i < len {
            let raw: u128 = to_u128(unsafe { *items.get_unchecked(i) });
            unsafe {
                dst.add(i).write(self.lookup_v6(raw));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Prefetches the DIR-12 entry for an IPv4 address if the directory is populated.
    ///
    /// # Arguments
    ///
    /// - `u32` - Host-order IPv4 address.
    #[inline(always)]
    pub(crate) fn prefetch_dir_v4(&self, raw: u32) {
        let Self { dir, .. } = self;
        if !dir.is_empty() {
            unsafe {
                IpCidrSet::prefetch_l1(dir.as_ptr().add((raw >> TBM_V4_DIR_SHIFT) as usize));
            }
        }
    }

    /// Prefetches the DIR-12 entry for an IPv6 address if the directory is populated.
    ///
    /// # Arguments
    ///
    /// - `u128` - Host-order IPv6 address.
    #[inline(always)]
    pub(crate) fn prefetch_dir_v6(&self, raw: u128) {
        let Self { dir, .. } = self;
        if !dir.is_empty() {
            let hi: u64 = (raw >> 64) as u64;
            unsafe {
                IpCidrSet::prefetch_l1(dir.as_ptr().add((hi >> TBM_V6_HI_DIR_SHIFT) as usize));
            }
        }
    }

    /// Compares two Tree-Bitmap subtrees canonically by logical prefix structure and stored values.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other trie to compare against.
    /// - `usize` - Node index in `self`.
    /// - `usize` - Node index in `other`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both subtrees encode identical prefix-to-value mappings.
    fn subtree_eq(&self, other: &Self, a_idx: usize, b_idx: usize) -> bool
    where
        V: PartialEq,
    {
        let Self {
            nodes: a_nodes,
            pool: a_pool,
            values: a_values,
            ..
        } = self;
        let Self {
            nodes: b_nodes,
            pool: b_pool,
            values: b_values,
            ..
        } = other;
        let a: &TbmNode = &a_nodes[a_idx];
        let b: &TbmNode = &b_nodes[b_idx];
        if a.internal_bitmap != b.internal_bitmap || a.child_bitmap != b.child_bitmap {
            return false;
        }
        let a_ptr: *const u32 = a_pool.as_ptr();
        let b_ptr: *const u32 = b_pool.as_ptr();
        let val_cnt: usize = a.internal_bitmap.count_ones() as usize;
        let mut vi: usize = 0;
        while vi < val_cnt {
            if a_values[unsafe { a.val_at(a_ptr, vi) } as usize]
                != b_values[unsafe { b.val_at(b_ptr, vi) } as usize]
            {
                return false;
            }
            vi += 1;
        }
        let child_cnt: usize = a.child_bitmap.count_ones() as usize;
        let mut ci: usize = 0;
        while ci < child_cnt {
            if !self.subtree_eq(other, unsafe { a.child_at(a_ptr, ci) } as usize, unsafe {
                b.child_at(b_ptr, ci)
            }
                as usize)
            {
                return false;
            }
            ci += 1;
        }
        true
    }
}

/// Canonical insertion-order-independent equality for [`TbmTrie`].
impl<V> PartialEq for TbmTrie<V>
where
    V: PartialEq,
{
    /// Compares two tries by logical route sets regardless of arena allocation history.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other trie to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both tries contain identical prefixes and equal values.
    fn eq(&self, other: &Self) -> bool {
        if self.len() != other.len() {
            return false;
        }
        if self.len() == 0 {
            return true;
        }
        self.subtree_eq(other, 0, 0)
    }
}

/// Reflexive equality marker for [`TbmTrie`].
impl<V> Eq for TbmTrie<V> where V: Eq {}

/// Canonical equality for [`IpCidrMap`].
impl<V> PartialEq for IpCidrMap<V>
where
    V: PartialEq,
{
    /// Compares two routing maps by logical IPv4 and IPv6 route sets.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other routing map to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both maps contain identical IPv4 and IPv6 routes.
    fn eq(&self, other: &Self) -> bool {
        let Self { v4: a4, v6: a6 } = self;
        let Self { v4: b4, v6: b6 } = other;
        a4 == b4 && a6 == b6
    }
}

/// Reflexive equality marker for [`IpCidrMap`].
impl<V> Eq for IpCidrMap<V> where V: Eq {}

/// Default empty construction for [`IpCidrMap`].
impl<V> Default for IpCidrMap<V> {
    /// Creates an empty longest-prefix-match routing map.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty routing map.
    fn default() -> Self {
        Self::new()
    }
}

/// Longest-prefix-match IPv4/IPv6 CIDR routing table operations for [`IpCidrMap`].
impl<V> IpCidrMap<V> {
    /// Creates an empty [`IpCidrMap`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty routing map.
    pub fn new() -> Self {
        Self {
            v4: TbmTrie::new(),
            v6: TbmTrie::new(),
        }
    }

    /// Returns the total number of stored CIDR routes.
    ///
    /// # Returns
    ///
    /// - `usize` - Total route count.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self { v4, v6 } = self;
        v4.len() + v6.len()
    }

    /// Returns `true` when the map holds zero routes.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the map is empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Inserts or replaces the value associated with `cidr`, returning any previous value.
    ///
    /// # Arguments
    ///
    /// - `IpCidr` - Route prefix key.
    /// - `V` - Associated route payload.
    ///
    /// # Returns
    ///
    /// - `Option<V>` - Replaced previous value, or `None` if `cidr` was absent.
    pub fn insert(&mut self, cidr: IpCidr, value: V) -> Option<V> {
        let Self { v4, v6 } = self;
        match cidr {
            IpCidr::V4(c4) => v4.insert(
                u128::from(c4.get_network_u32()),
                c4.get_prefix_len(),
                TBM_V4_MAX_BITS,
                TBM_V4_DIR_BITS,
                value,
            ),
            IpCidr::V6(c6) => v6.insert(
                c6.get_network_u128(),
                c6.get_prefix_len(),
                TBM_V6_MAX_BITS,
                TBM_V6_DIR_BITS,
                value,
            ),
        }
    }

    /// Removes the route matching `cidr` exactly and returns its stored value.
    ///
    /// # Arguments
    ///
    /// - `IpCidr` - Exact CIDR key to remove.
    ///
    /// # Returns
    ///
    /// - `Option<V>` - Removed value, or `None` if absent.
    pub fn remove(&mut self, cidr: IpCidr) -> Option<V> {
        let Self { v4, v6 } = self;
        match cidr {
            IpCidr::V4(c4) => v4.remove(
                u128::from(c4.get_network_u32()),
                c4.get_prefix_len(),
                TBM_V4_MAX_BITS,
                TBM_V4_DIR_BITS,
            ),
            IpCidr::V6(c6) => v6.remove(
                c6.get_network_u128(),
                c6.get_prefix_len(),
                TBM_V6_MAX_BITS,
                TBM_V6_DIR_BITS,
            ),
        }
    }

    /// Resolves the most specific (longest-prefix) route matching `addr`.
    ///
    /// # Arguments
    ///
    /// - `IpAddr` - Target IPv4 or IPv6 address.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed value of the longest matching prefix, or `None`.
    #[inline(always)]
    pub fn get(&self, addr: IpAddr) -> Option<&V> {
        match addr {
            IpAddr::V4(v4) => self.get_v4(v4),
            IpAddr::V6(v6) => self.get_v6(v6),
        }
    }

    /// Resolves the longest-prefix IPv4 route matching `addr`.
    ///
    /// # Arguments
    ///
    /// - `Ipv4Addr` - Target IPv4 address.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed value of the longest matching IPv4 prefix, or `None`.
    #[inline(always)]
    pub fn get_v4(&self, addr: Ipv4Addr) -> Option<&V> {
        let Self { v4, .. } = self;
        v4.lookup_v4(u32::from(addr))
    }

    /// Resolves the longest-prefix IPv6 route matching `addr`.
    ///
    /// # Arguments
    ///
    /// - `Ipv6Addr` - Target IPv6 address.
    ///
    /// # Returns
    ///
    /// - `Option<&V>` - Borrowed value of the longest matching IPv6 prefix, or `None`.
    #[inline(always)]
    pub fn get_v6(&self, addr: Ipv6Addr) -> Option<&V> {
        let Self { v6, .. } = self;
        v6.lookup_v6(u128::from(addr))
    }

    /// Resolves a batch of host-order `u32` IPv4 addresses into `out` with 2-stage DIR-12 + TBM node prefetching.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target CIDR routing map.
    /// - `&[u32]` - Host-order IPv4 addresses to resolve.
    /// - `&mut Vec<Option<&'a V>>` - Reusable output buffer cleared and populated in input order.
    pub fn lookup_v4_u32_batch_into<'a>(&'a self, ips: &[u32], out: &mut Vec<Option<&'a V>>) {
        let Self { v4, .. } = self;
        v4.lookup_v4_batch_core(ips, out, |ip: u32| ip);
    }

    /// Resolves a batch of host-order `u32` IPv4 addresses with 2-stage DIR-12 + TBM node prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[u32]` - Host-order IPv4 addresses to resolve.
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&V>>` - Longest-prefix route matches aligned with `ips`.
    pub fn lookup_v4_u32_batch(&self, ips: &[u32]) -> Vec<Option<&V>> {
        let mut out: Vec<Option<&V>> = Vec::with_capacity(ips.len());
        self.lookup_v4_u32_batch_into(ips, &mut out);
        out
    }

    /// Resolves a batch of `Ipv4Addr` addresses into `out` with 2-stage DIR-12 + TBM node prefetching.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target CIDR routing map.
    /// - `&[Ipv4Addr]` - IPv4 addresses to resolve.
    /// - `&mut Vec<Option<&'a V>>` - Reusable output buffer cleared and populated in input order.
    pub fn lookup_v4_batch_into<'a>(&'a self, addrs: &[Ipv4Addr], out: &mut Vec<Option<&'a V>>) {
        let Self { v4, .. } = self;
        v4.lookup_v4_batch_core(addrs, out, |addr: Ipv4Addr| u32::from(addr));
    }

    /// Resolves a batch of `Ipv4Addr` addresses with 2-stage DIR-12 + TBM node prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[Ipv4Addr]` - IPv4 addresses to resolve.
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&V>>` - Longest-prefix route matches aligned with `addrs`.
    pub fn lookup_v4_batch(&self, addrs: &[Ipv4Addr]) -> Vec<Option<&V>> {
        let mut out: Vec<Option<&V>> = Vec::with_capacity(addrs.len());
        self.lookup_v4_batch_into(addrs, &mut out);
        out
    }

    /// Resolves a batch of host-order `u128` IPv6 addresses into `out` with 2-stage DIR-12 + TBM node prefetching.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target CIDR routing map.
    /// - `&[u128]` - Host-order IPv6 addresses to resolve.
    /// - `&mut Vec<Option<&'a V>>` - Reusable output buffer cleared and populated in input order.
    pub fn lookup_v6_u128_batch_into<'a>(&'a self, ips: &[u128], out: &mut Vec<Option<&'a V>>) {
        let Self { v6, .. } = self;
        v6.lookup_v6_batch_core(ips, out, |ip: u128| ip);
    }

    /// Resolves a batch of host-order `u128` IPv6 addresses with 2-stage DIR-12 + TBM node prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[u128]` - Host-order IPv6 addresses to resolve.
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&V>>` - Longest-prefix route matches aligned with `ips`.
    pub fn lookup_v6_u128_batch(&self, ips: &[u128]) -> Vec<Option<&V>> {
        let mut out: Vec<Option<&V>> = Vec::with_capacity(ips.len());
        self.lookup_v6_u128_batch_into(ips, &mut out);
        out
    }

    /// Resolves a batch of `Ipv6Addr` addresses into `out` with 2-stage DIR-12 + TBM node prefetching.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target CIDR routing map.
    /// - `&[Ipv6Addr]` - IPv6 addresses to resolve.
    /// - `&mut Vec<Option<&'a V>>` - Reusable output buffer cleared and populated in input order.
    pub fn lookup_v6_batch_into<'a>(&'a self, addrs: &[Ipv6Addr], out: &mut Vec<Option<&'a V>>) {
        let Self { v6, .. } = self;
        v6.lookup_v6_batch_core(addrs, out, |addr: Ipv6Addr| u128::from(addr));
    }

    /// Resolves a batch of `Ipv6Addr` addresses with 2-stage DIR-12 + TBM node prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[Ipv6Addr]` - IPv6 addresses to resolve.
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&V>>` - Longest-prefix route matches aligned with `addrs`.
    pub fn lookup_v6_batch(&self, addrs: &[Ipv6Addr]) -> Vec<Option<&V>> {
        let mut out: Vec<Option<&V>> = Vec::with_capacity(addrs.len());
        self.lookup_v6_batch_into(addrs, &mut out);
        out
    }

    /// Resolves a mixed batch of `IpAddr` addresses into `out` with 8-ahead DIR-12 software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Target CIDR routing map.
    /// - `&[IpAddr]` - Mixed IPv4/IPv6 addresses to resolve.
    /// - `&mut Vec<Option<&'a V>>` - Reusable output buffer cleared and populated in input order.
    pub fn lookup_batch_into<'a>(&'a self, addrs: &[IpAddr], out: &mut Vec<Option<&'a V>>) {
        out.clear();
        let len: usize = addrs.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut Option<&'a V> = out.as_mut_ptr();
        let Self { v4, v6 } = self;
        let mut i: usize = 0;
        while i < len {
            let next: usize = i + BATCH_PREFETCH_AHEAD;
            if next < len {
                match unsafe { *addrs.get_unchecked(next) } {
                    IpAddr::V4(ip4) => v4.prefetch_dir_v4(u32::from(ip4)),
                    IpAddr::V6(ip6) => v6.prefetch_dir_v6(u128::from(ip6)),
                }
            }
            let res: Option<&'a V> = self.get(unsafe { *addrs.get_unchecked(i) });
            unsafe {
                dst.add(i).write(res);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Resolves a mixed batch of `IpAddr` addresses with 8-ahead DIR-12 software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[IpAddr]` - Mixed IPv4/IPv6 addresses to resolve.
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&V>>` - Longest-prefix route matches aligned with `addrs`.
    pub fn lookup_batch(&self, addrs: &[IpAddr]) -> Vec<Option<&V>> {
        let mut out: Vec<Option<&V>> = Vec::with_capacity(addrs.len());
        self.lookup_batch_into(addrs, &mut out);
        out
    }
}
