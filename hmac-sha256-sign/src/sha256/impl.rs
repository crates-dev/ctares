use super::*;

/// Default construction for [`Sha256`].
impl Default for Sha256 {
    /// Creates a freshly initialized [`Sha256`] state.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized SHA-256 hasher.
    fn default() -> Self {
        Self::new()
    }
}

/// Streaming update and finalization methods for [`Sha256`].
impl Sha256 {
    /// Creates a new [`Sha256`] hasher initialized to standard FIPS 180-4 IVs.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready SHA-256 hasher.
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            state: SHA256_INIT_STATE,
            buffer: [0u8; SHA256_BLOCK_LEN],
            buffer_len: 0,
            total_bytes: 0,
        }
    }

    /// Absorbs `data` into the running SHA-256 state.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice.
    pub fn update(&mut self, data: &[u8]) {
        let Self {
            state,
            buffer,
            buffer_len,
            total_bytes,
        } = self;
        *total_bytes = total_bytes.wrapping_add(data.len() as u64);
        let mut offset: usize = 0;
        if *buffer_len > 0 {
            let need: usize = SHA256_BLOCK_LEN - *buffer_len;
            if data.len() < need {
                buffer[*buffer_len..*buffer_len + data.len()].copy_from_slice(data);
                *buffer_len += data.len();
                return;
            }
            buffer[*buffer_len..SHA256_BLOCK_LEN].copy_from_slice(&data[..need]);
            sha256_compress(state, buffer);
            *buffer_len = 0;
            offset = need;
        }
        while offset + SHA256_BLOCK_LEN <= data.len() {
            let mut block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            block.copy_from_slice(&data[offset..offset + SHA256_BLOCK_LEN]);
            sha256_compress(state, &block);
            offset += SHA256_BLOCK_LEN;
        }
        let rem: usize = data.len() - offset;
        if rem > 0 {
            buffer[..rem].copy_from_slice(&data[offset..]);
            *buffer_len = rem;
        }
    }

    /// Consumes the hasher, applies Merkle-Damgard padding, and emits the 32-byte digest.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - Final 32-byte SHA-256 digest.
    pub fn finalize(mut self) -> [u8; SHA256_DIGEST_LEN] {
        let Self {
            ref mut state,
            ref mut buffer,
            ref mut buffer_len,
            total_bytes,
        } = self;
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        buffer[*buffer_len] = 0x80;
        *buffer_len += 1;
        if *buffer_len > 56 {
            buffer[*buffer_len..SHA256_BLOCK_LEN].fill(0);
            sha256_compress(state, buffer);
            *buffer_len = 0;
        }
        buffer[*buffer_len..56].fill(0);
        buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        sha256_compress(state, buffer);
        let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
        for (i, &word) in state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}
