/// Four-byte ASCII magic prefix identifying `.eng` snapshots.
pub const ENGRAM_MAGIC: [u8; 4] = *b"ENGR";

/// Current canonical `.eng` binary snapshot format version.
pub const ENGRAM_VERSION: u16 = 1;

/// Maximum permitted decoded payload length in bytes (`64 MiB`).
pub const MAX_PAYLOAD_LEN: usize = 64 * 1024 * 1024;

/// Fixed byte length of the `.eng` snapshot header.
pub const ENGRAM_HEADER_LEN: usize = 16;

/// Default header flags value for `.eng` snapshots.
pub(crate) const ENGRAM_FLAGS: u16 = 0;

/// Byte offset of the 4-byte little-endian IEEE CRC32 checksum inside the header.
pub(crate) const HEADER_CRC_OFFSET: usize = 12;
