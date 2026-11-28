use super::*;

/// Core lookup and construction operations for `IpCidrSet`.
impl IpCidrSet {
    /// Creates an empty `IpCidrSet`.
    #[inline(always)]
    pub fn new() -> Self {
        Self {
            v4_ranges: Vec::new(),
            v4_buckets: None,
            v4_any: false,
            v6_ranges: Vec::new(),
            v6_buckets: None,
            v6_any: false,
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
        let mut builder: IpCidrSetBuilder = IpCidrSetBuilder::new();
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
        let mut builder: IpCidrSetBuilder = IpCidrSetBuilder::new();
        for entry in iter {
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
        let mut builder: IpCidrSetBuilder = IpCidrSetBuilder::new();
        for entry in iter {
            let cidr: IpCidr = IpCidr::parse_or_host(entry.as_ref())?;
            builder.insert(cidr);
        }
        Ok(builder.build())
    }

    /// Returns the coalesced IPv4 interval slice.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
    ///
    /// # Returns
    ///
    /// - `&[(u32, u32)]` - Sorted, disjoint IPv4 intervals.
    #[inline(always)]
    pub(crate) fn get_v4_ranges(&self) -> &[(u32, u32)] {
        &self.v4_ranges
    }

    /// Returns the optional IPv4 `/8` radix bucket directory.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
    ///
    /// # Returns
    ///
    /// - `Option<&[u64; RADIX_BUCKET_COUNT]>` - Optional fixed 256-entry bucket array.
    #[inline(always)]
    pub(crate) fn get_v4_buckets(&self) -> Option<&[u64; RADIX_BUCKET_COUNT]> {
        self.v4_buckets.as_deref()
    }

    /// Returns whether all IPv4 addresses are covered.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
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
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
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
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
    ///
    /// # Returns
    ///
    /// - `Option<&[u64; RADIX_BUCKET_COUNT]>` - Optional fixed 256-entry bucket array.
    #[inline(always)]
    pub(crate) fn get_v6_buckets(&self) -> Option<&[u64; RADIX_BUCKET_COUNT]> {
        self.v6_buckets.as_deref()
    }

    /// Returns whether all IPv6 addresses are covered.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `::/0` is covered.
    #[inline(always)]
    pub(crate) fn get_v6_any(&self) -> bool {
        self.v6_any
    }

    /// Returns `true` if this set contains neither IPv4 nor IPv6 ranges.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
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
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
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
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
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
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of coalesced IPv6 ranges.
    #[inline(always)]
    pub fn v6_range_count(&self) -> usize {
        self.get_v6_ranges().len()
    }

    /// Checks whether an `IpAddr` matches any CIDR block in the set.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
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
    /// - `&Self` - The CIDR set.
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
    /// - `&Self` - The CIDR set.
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
    /// - `&Self` - The CIDR set.
    /// - `u32` - The host-order IPv4 address.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `ip` is matched.
    #[inline(always)]
    pub fn contains_v4_u32(&self, ip: u32) -> bool {
        if self.get_v4_any() {
            return true;
        }
        let Some(buckets) = self.get_v4_buckets() else {
            return false;
        };
        let bucket_idx: usize = (ip >> IPV4_FIRST_OCTET_SHIFT) as usize;
        let entry: u64 = buckets[bucket_idx];
        if entry == BUCKET_EMPTY {
            return false;
        }
        if entry == BUCKET_FULL {
            return true;
        }
        let lo: usize = (entry & BUCKET_LO_MASK) as usize;
        let hi: usize = (entry >> BUCKET_HI_SHIFT) as usize;
        Self::search_v4_slice(&self.get_v4_ranges()[lo..hi], ip)
    }

    /// Checks whether an entire `Ipv4Cidr` block is completely covered by this set.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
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
        let ranges: &[(u32, u32)] = self.get_v4_ranges();
        if ranges.is_empty() {
            return false;
        }
        let start: u32 = cidr.get_network_u32();
        let end: u32 = cidr.get_last_u32();
        let idx: usize = Self::lower_bound_v4(ranges, start);
        let (r_start, r_end): (u32, u32) = ranges[idx];
        start >= r_start && end <= r_end
    }

    /// Checks whether an `Ipv6Addr` matches any IPv6 CIDR block in the set.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
    /// - `Ipv6Addr` - The IPv6 address to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `addr` is matched.
    #[inline(always)]
    pub fn contains_v6(&self, addr: Ipv6Addr) -> bool {
        self.contains_v6_u128(u128::from(addr))
    }

    /// Checks whether a host-order `u128` IPv6 address matches any IPv6 CIDR block in the set.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
    /// - `u128` - The host-order IPv6 address.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `ip` is matched.
    #[inline(always)]
    pub fn contains_v6_u128(&self, ip: u128) -> bool {
        if self.get_v6_any() {
            return true;
        }
        let Some(buckets) = self.get_v6_buckets() else {
            return false;
        };
        let bucket_idx: usize = (ip >> IPV6_FIRST_BYTE_SHIFT) as usize;
        let entry: u64 = buckets[bucket_idx];
        if entry == BUCKET_EMPTY {
            return false;
        }
        if entry == BUCKET_FULL {
            return true;
        }
        let lo: usize = (entry & BUCKET_LO_MASK) as usize;
        let hi: usize = (entry >> BUCKET_HI_SHIFT) as usize;
        Self::search_v6_slice(&self.get_v6_ranges()[lo..hi], ip)
    }

    /// Checks whether an entire `Ipv6Cidr` block is completely covered by this set.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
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
        let ranges: &[(u128, u128)] = self.get_v6_ranges();
        if ranges.is_empty() {
            return false;
        }
        let start: u128 = cidr.get_network_u128();
        let end: u128 = cidr.get_last_u128();
        let idx: usize = Self::lower_bound_v6(ranges, start);
        let (r_start, r_end): (u128, u128) = ranges[idx];
        start >= r_start && end <= r_end
    }

    /// Checks whether an entire `IpCidr` block is completely covered by this set.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The CIDR set.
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
            if slice[mid].0 <= ip {
                base = mid;
            }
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
            if slice[mid].0 <= ip {
                base = mid;
            }
            size -= half;
        }
        base
    }

    /// Searches a sorted, disjoint IPv4 range slice for membership of `ip`.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32)]` - Disjoint sorted `[start, end]` intervals.
    /// - `u32` - Host-order IPv4 address to find.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `ip` lies inside any interval.
    #[inline(always)]
    pub(crate) fn search_v4_slice(slice: &[(u32, u32)], ip: u32) -> bool {
        let len: usize = slice.len();
        if len == 0 {
            return false;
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
        let base: usize = Self::lower_bound_v4(slice, ip);
        let (start, end): (u32, u32) = slice[base];
        ip >= start && ip <= end
    }

    /// Searches a sorted, disjoint IPv6 range slice for membership of `ip`.
    ///
    /// # Arguments
    ///
    /// - `&[(u128, u128)]` - Disjoint sorted `[start, end]` intervals.
    /// - `u128` - Host-order IPv6 address to find.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `ip` lies inside any interval.
    #[inline(always)]
    pub(crate) fn search_v6_slice(slice: &[(u128, u128)], ip: u128) -> bool {
        let len: usize = slice.len();
        if len == 0 {
            return false;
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
        let (start, end): (u128, u128) = slice[base];
        ip >= start && ip <= end
    }

    /// Sorts and coalesces overlapping or adjacent IPv4 intervals.
    ///
    /// # Arguments
    ///
    /// - `Vec<(u32, u32)>` - Raw unsorted intervals.
    ///
    /// # Returns
    ///
    /// - `Vec<(u32, u32)>` - Strictly disjoint sorted intervals.
    pub(crate) fn coalesce_v4(mut raw: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
        if raw.is_empty() {
            return raw;
        }
        raw.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::with_capacity(raw.len());
        let mut cur_start: u32 = raw[0].0;
        let mut cur_end: u32 = raw[0].1;
        for &(start, end) in &raw[1..] {
            if start <= cur_end.saturating_add(1) {
                if end > cur_end {
                    cur_end = end;
                }
            } else {
                merged.push((cur_start, cur_end));
                cur_start = start;
                cur_end = end;
            }
        }
        merged.push((cur_start, cur_end));
        merged
    }

    /// Sorts and coalesces overlapping or adjacent IPv6 intervals.
    ///
    /// # Arguments
    ///
    /// - `Vec<(u128, u128)>` - Raw unsorted intervals.
    ///
    /// # Returns
    ///
    /// - `Vec<(u128, u128)>` - Strictly disjoint sorted intervals.
    pub(crate) fn coalesce_v6(mut raw: Vec<(u128, u128)>) -> Vec<(u128, u128)> {
        if raw.is_empty() {
            return raw;
        }
        raw.sort_unstable();
        let mut merged: Vec<(u128, u128)> = Vec::with_capacity(raw.len());
        let mut cur_start: u128 = raw[0].0;
        let mut cur_end: u128 = raw[0].1;
        for &(start, end) in &raw[1..] {
            if start <= cur_end.saturating_add(1) {
                if end > cur_end {
                    cur_end = end;
                }
            } else {
                merged.push((cur_start, cur_end));
                cur_start = start;
                cur_end = end;
            }
        }
        merged.push((cur_start, cur_end));
        merged
    }

    /// Builds the 256-entry `/8` radix bucket directory for coalesced IPv4 ranges in O(N + 256).
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32)]` - Strictly disjoint sorted IPv4 ranges.
    ///
    /// # Returns
    ///
    /// - `Option<Box<[u64; RADIX_BUCKET_COUNT]>>` - 256-entry bucket array (`None` if empty).
    pub(crate) fn build_v4_buckets(
        ranges: &[(u32, u32)],
    ) -> Option<Box<[u64; RADIX_BUCKET_COUNT]>> {
        let len: usize = ranges.len();
        if len == 0 {
            return None;
        }
        let mut buckets: Box<[u64; RADIX_BUCKET_COUNT]> =
            Box::new([BUCKET_EMPTY; RADIX_BUCKET_COUNT]);
        let mut lo: usize = 0;
        let mut b: usize = 0;
        while b < RADIX_BUCKET_COUNT {
            let b_start: u32 = (b as u32) << IPV4_FIRST_OCTET_SHIFT;
            let b_end: u32 = b_start | IPV4_BUCKET_HOST_MASK;
            while lo < len && ranges[lo].1 < b_start {
                lo += 1;
            }
            let mut hi: usize = lo;
            while hi < len && ranges[hi].0 <= b_end {
                hi += 1;
            }
            if lo < hi {
                if hi == lo + 1 && ranges[lo].0 <= b_start && ranges[lo].1 >= b_end {
                    buckets[b] = BUCKET_FULL;
                } else {
                    buckets[b] = ((hi as u64) << BUCKET_HI_SHIFT) | (lo as u64);
                }
            }
            b += 1;
        }
        Some(buckets)
    }

    /// Builds the 256-entry `/8` radix bucket directory for coalesced IPv6 ranges in O(N + 256).
    ///
    /// # Arguments
    ///
    /// - `&[(u128, u128)]` - Strictly disjoint sorted IPv6 ranges.
    ///
    /// # Returns
    ///
    /// - `Option<Box<[u64; RADIX_BUCKET_COUNT]>>` - 256-entry bucket array (`None` if empty).
    pub(crate) fn build_v6_buckets(
        ranges: &[(u128, u128)],
    ) -> Option<Box<[u64; RADIX_BUCKET_COUNT]>> {
        let len: usize = ranges.len();
        if len == 0 {
            return None;
        }
        let mut buckets: Box<[u64; RADIX_BUCKET_COUNT]> =
            Box::new([BUCKET_EMPTY; RADIX_BUCKET_COUNT]);
        let mut lo: usize = 0;
        let mut b: usize = 0;
        while b < RADIX_BUCKET_COUNT {
            let b_start: u128 = (b as u128) << IPV6_FIRST_BYTE_SHIFT;
            let b_end: u128 = b_start | IPV6_BUCKET_HOST_MASK;
            while lo < len && ranges[lo].1 < b_start {
                lo += 1;
            }
            let mut hi: usize = lo;
            while hi < len && ranges[hi].0 <= b_end {
                hi += 1;
            }
            if lo < hi {
                if hi == lo + 1 && ranges[lo].0 <= b_start && ranges[lo].1 >= b_end {
                    buckets[b] = BUCKET_FULL;
                } else {
                    buckets[b] = ((hi as u64) << BUCKET_HI_SHIFT) | (lo as u64);
                }
            }
            b += 1;
        }
        Some(buckets)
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
        let mut builder: IpCidrSetBuilder = IpCidrSetBuilder::new();
        for cidr in iter {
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

    /// Returns mutable access to the collected raw IPv4 ranges.
    ///
    /// # Arguments
    ///
    /// - `&Self` - The builder instance.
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
    /// # Arguments
    ///
    /// - `&Self` - The builder instance.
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
    /// - `&Self` - The builder instance.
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
    /// - `&Self` - The builder instance.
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
    /// - `&Self` - The builder instance.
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
    /// - `&Self` - The builder instance.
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
    /// - `&Self` - The builder instance.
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
    /// # Arguments
    ///
    /// - `Self` - The builder to consume.
    ///
    /// # Returns
    ///
    /// - `IpCidrSet` - The compiled lookup set.
    pub fn build(mut self) -> IpCidrSet {
        let raw_v4: Vec<(u32, u32)> = mem::take(self.get_v4_raw_mut());
        let raw_v6: Vec<(u128, u128)> = mem::take(self.get_v6_raw_mut());
        let v4_ranges: Vec<(u32, u32)> = IpCidrSet::coalesce_v4(raw_v4);
        let v4_any: bool = v4_ranges.len() == 1 && v4_ranges[0] == (0, u32::MAX);
        let v4_buckets: Option<Box<[u64; RADIX_BUCKET_COUNT]>> = if v4_any {
            None
        } else {
            IpCidrSet::build_v4_buckets(&v4_ranges)
        };
        let v6_ranges: Vec<(u128, u128)> = IpCidrSet::coalesce_v6(raw_v6);
        let v6_any: bool = v6_ranges.len() == 1 && v6_ranges[0] == (0, u128::MAX);
        let v6_buckets: Option<Box<[u64; RADIX_BUCKET_COUNT]>> = if v6_any {
            None
        } else {
            IpCidrSet::build_v6_buckets(&v6_ranges)
        };
        IpCidrSet {
            v4_ranges,
            v4_buckets,
            v4_any,
            v6_ranges,
            v6_buckets,
            v6_any,
        }
    }
}
