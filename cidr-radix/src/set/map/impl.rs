use super::*;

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
