use super::*;

/// Longest-prefix-match (LPM) IPv4/IPv6 CIDR routing map backed by a multi-bit Tree-Bitmap.
#[derive(Clone, Debug)]
pub struct IpCidrMap<V> {
    /// IPv4 Tree-Bitmap trie accelerated by a 16-bit flat direct root table.
    pub(crate) v4: TbmTrie<V>,
    /// IPv6 Tree-Bitmap trie accelerated by a 16-bit flat direct root table.
    pub(crate) v6: TbmTrie<V>,
}
