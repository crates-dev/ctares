use super::*;

/// Parsed 16-byte canonical `.eng` binary snapshot header.
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, PartialEq)]
#[new(pub(crate))]
pub struct CodecHeader {
    /// Snapshot format version number.
    #[get(type(copy))]
    pub(crate) version: u16,
    /// Snapshot feature flags (must be `0` for version `1`).
    #[get(type(copy))]
    pub(crate) flags: u16,
    /// Payload length in bytes excluding the 16-byte header.
    #[get(type(copy))]
    pub(crate) payload_len: u32,
    /// IEEE 802.3 CRC32 checksum over `header[0..12] || payload`.
    #[get(type(copy))]
    pub(crate) crc32: u32,
}

/// Per-section byte-size breakdown of an encoded `.eng` snapshot.
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, PartialEq)]
pub struct CodecBreakdown {
    /// Byte size of the fixed header (`16`).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) header_bytes: u32,
    /// Byte size of the encoded `BrainConfig` section.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) config_bytes: u32,
    /// Byte size of the encoded top-level brain scalar state section.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) state_bytes: u32,
    /// Byte size of the encoded `Lexicon` section.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) lexicon_bytes: u32,
    /// Byte size of the encoded `HippocampusState` section.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) hippocampus_bytes: u32,
    /// Byte size of the encoded `NeocortexState` section.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) neocortex_bytes: u32,
    /// Byte size of the encoded `CortexState` section.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) cortex_bytes: u32,
    /// Total encoded snapshot byte length (`header + payload`).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) total_bytes: u32,
}
