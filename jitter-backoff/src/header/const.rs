/// Precomputed 32-slot perfect hash table mapping IMF-fixdate month bytes + trailing space
/// (`[m0, m1, m2, b' ']`) to `(doy_offset << 33) | (jan_feb_flag << 32) | expected_u32_le`.
pub(crate) const MONTH_TABLE: [u64; 32] = {
    let entries: [([u8; 3], u32, u32); 12] = [
        (*b"Jan", 306, 1),
        (*b"Feb", 337, 1),
        (*b"Mar", 0, 0),
        (*b"Apr", 31, 0),
        (*b"May", 61, 0),
        (*b"Jun", 92, 0),
        (*b"Jul", 122, 0),
        (*b"Aug", 153, 0),
        (*b"Sep", 184, 0),
        (*b"Oct", 214, 0),
        (*b"Nov", 245, 0),
        (*b"Dec", 275, 0),
    ];
    let mut table: [u64; 32] = [u64::MAX; 32];
    let mut i: usize = 0;
    while i < 12 {
        let (name, doy_offset, jan_feb): ([u8; 3], u32, u32) = entries[i];
        let idx: usize = (name[1].wrapping_add(name[2]) & 31) as usize;
        let key: u32 = u32::from_le_bytes([name[0], name[1], name[2], b' ']);
        let meta: u64 = ((doy_offset as u64) << 33) | ((jan_feb as u64) << 32) | (key as u64);
        table[idx] = meta;
        i += 1;
    }
    table
};

/// Canonical HTTP-date timezone token.
pub(crate) const HTTP_DATE_TZ_GMT: &str = "GMT";

/// Three-letter English month abbreviations in calendar order (`1..=12`).
pub(crate) const MONTH_NAMES: [&[u8]; 12] = [
    b"Jan", b"Feb", b"Mar", b"Apr", b"May", b"Jun", b"Jul", b"Aug", b"Sep", b"Oct", b"Nov", b"Dec",
];

/// Powers of 10 indexed by overlapping SWAR tail digit count (`0..=8`).
pub(crate) const POW10_SWAR: [u64; 9] = [
    1,
    10,
    100,
    1_000,
    10_000,
    100_000,
    1_000_000,
    10_000_000,
    100_000_000,
];
