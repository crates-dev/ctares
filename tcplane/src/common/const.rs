use super::*;

/// Default host address for the server.
pub const DEFAULT_HOST: &str = "0.0.0.0";

/// Default listening port for the server.
pub const DEFAULT_PORT: u16 = 8080;

/// Default buffer size for network operations (4KB).
pub const DEFAULT_BUFFER_SIZE: usize = 4096;

/// Default socket address.
pub const DEFAULT_SOCKET_ADDR: SocketAddr =
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), 0);

/// Request separator bytes for detecting end of request.
pub const SPLIT_REQUEST_BYTES: &[u8] = b"\r\n\r\n";

/// Colon byte used in address formatting.
pub(crate) const COLON_BYTE: u8 = b':';

/// Bracketed IPv6 loopback prefix `"[::1]:"` for direct socket address formatting.
pub(crate) const IPV6_LOOPBACK_PREFIX: &[u8; 6] = b"[::1]:";

/// Bracketed IPv6 unspecified prefix `"[::]:"` for direct socket address formatting.
pub(crate) const IPV6_UNSPEC_PREFIX: &[u8; 5] = b"[::]:";

/// Bracketed IPv4-mapped IPv6 prefix `"[::ffff:"` for direct socket address formatting.
pub(crate) const IPV6_V4MAPPED_PREFIX: &[u8; 8] = b"[::ffff:";

/// Colon with space for display formatting.
pub(crate) const COLON_SPACE: &str = ": ";

/// Context attribute key holding the error message passed to read-error handlers.
pub(crate) const CONTEXT_ERROR_KEY: &str = "error";

/// Maximum growth step when progressively reading a TCP request buffer.
pub(crate) const TCP_MAX_READ_CHUNK: usize = 65_536;

/// Error message emitted when a vectored socket write returns zero bytes before finishing.
pub(crate) const VECTORED_WRITE_ZERO_MSG: &str = "failed to write whole vectored buffer";

/// Maximum number of non-empty `IoSlice` buffers kept on the stack in `try_send_vectored`.
pub(crate) const VECTORED_STACK_CAP: usize = 16;

/// Precomputed two-digit ASCII decimal pairs for `00..=99`.
pub(crate) const DIGIT_PAIRS: &[u8; 200] = b"\
0001020304050607080910111213141516171819\
2021222324252627282930313233343536373839\
4041424344454647484950515253545556575859\
6061626364656667686970717273747576777879\
8081828384858687888990919293949596979899";

/// Precomputed two-digit ASCII decimal pairs in native `u16` layout for `00..=99`.
pub(crate) const DIGIT_PAIRS_U16: [u16; 100] = {
    let mut table: [u16; 100] = [0u16; 100];
    let mut v: usize = 0;
    while v < 100 {
        let idx: usize = v * 2;
        table[v] = u16::from_ne_bytes([DIGIT_PAIRS[idx], DIGIT_PAIRS[idx + 1]]);
        v += 1;
    }
    table
};

/// Lowercase ASCII hexadecimal digit table for IPv6 hextet formatting.
pub(crate) const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

/// Packed 256-entry decimal octet + trailing dot table (`low 32 bits = ne bytes`, `high 32 bits = len including '.'`).
pub(crate) const U8_DOT_PACKED: [u64; 256] = {
    let mut table: [u64; 256] = [0u64; 256];
    let mut v: usize = 0;
    while v < 256 {
        let (bytes, len): ([u8; 4], u64) = if v >= 100 {
            let h: u8 = (v / 100) as u8;
            let rem: usize = (v % 100) * 2;
            ([b'0' + h, DIGIT_PAIRS[rem], DIGIT_PAIRS[rem + 1], b'.'], 4)
        } else if v >= 10 {
            let idx: usize = v * 2;
            ([DIGIT_PAIRS[idx], DIGIT_PAIRS[idx + 1], b'.', 0], 3)
        } else {
            ([b'0' + (v as u8), b'.', 0, 0], 2)
        };
        let raw: u32 = u32::from_ne_bytes(bytes);
        table[v] = (raw as u64) | (len << 32);
        v += 1;
    }
    table
};

/// Precomputed two-nibble lowercase ASCII hex pairs in little-endian `u16` layout for `0x00..=0xFF`.
pub(crate) const HEX_PAIR_LE: [u16; 256] = {
    let mut table: [u16; 256] = [0u16; 256];
    let mut v: usize = 0;
    while v < 256 {
        let hi: u8 = HEX_LOWER[v >> 4];
        let lo: u8 = HEX_LOWER[v & 0x0F];
        table[v] = u16::from_le_bytes([hi, lo]);
        v += 1;
    }
    table
};

/// Longest RFC 5952 zero-hextet compression run `(best_start << 4) | best_len` for each 8-bit zero mask (`best_len == 0` when `< 2`).
pub(crate) const IPV6_ZERO_RUN: [u8; 256] = {
    let mut table: [u8; 256] = [0u8; 256];
    let mut mask: usize = 0;
    while mask < 256 {
        let mut best_start: usize = 0;
        let mut best_len: usize = 0;
        let mut cur_start: usize = 0;
        let mut cur_len: usize = 0;
        let mut idx: usize = 0;
        while idx < 8 {
            if ((mask >> idx) & 1) != 0 {
                if cur_len == 0 {
                    cur_start = idx;
                }
                cur_len += 1;
                if cur_len > best_len {
                    best_start = cur_start;
                    best_len = cur_len;
                }
            } else {
                cur_len = 0;
            }
            idx += 1;
        }
        if best_len >= 2 {
            table[mask] = ((best_start as u8) << 4) | (best_len as u8);
        }
        mask += 1;
    }
    table
};
