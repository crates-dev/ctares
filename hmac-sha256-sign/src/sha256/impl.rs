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

    /// Creates a [`Sha256`] hasher initialized from a precomputed block-aligned midstate.
    ///
    /// # Arguments
    ///
    /// - `[u32; 8]` - Precomputed 8-word state vector.
    /// - `u64` - Total bytes already absorbed into `state`.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready SHA-256 hasher positioned at the precomputed midstate.
    #[inline(always)]
    pub(crate) const fn from_midstate(state: [u32; 8], total_bytes: u64) -> Self {
        Self {
            state,
            buffer: [0u8; SHA256_BLOCK_LEN],
            buffer_len: 0,
            total_bytes,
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
        let mut rest: &[u8] = data;
        if *buffer_len > 0 {
            let need: usize = SHA256_BLOCK_LEN - *buffer_len;
            if rest.len() < need {
                buffer[*buffer_len..*buffer_len + rest.len()].copy_from_slice(rest);
                *buffer_len += rest.len();
                return;
            }
            buffer[*buffer_len..SHA256_BLOCK_LEN].copy_from_slice(&rest[..need]);
            sha256_compress(state, buffer);
            *buffer_len = 0;
            rest = &rest[need..];
        }
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            rest.as_chunks::<SHA256_BLOCK_LEN>();
        for block in chunks {
            sha256_compress(state, block);
        }
        if !rem.is_empty() {
            buffer[..rem.len()].copy_from_slice(rem);
            *buffer_len = rem.len();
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
        sha256_state_to_bytes(state)
    }
}
