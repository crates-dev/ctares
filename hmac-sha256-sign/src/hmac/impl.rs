use super::*;

/// Key preparation, signing, and constant-time verification for [`HmacSha256Key`].
impl HmacSha256Key {
    /// Precomputes the inner and outer SHA-256 midstates for `key`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes of arbitrary length.
    ///
    /// # Returns
    ///
    /// - `Self` - Reusable precomputed HMAC-SHA256 key.
    pub fn new(key: &[u8]) -> Self {
        let mut block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        if key.len() > SHA256_BLOCK_LEN {
            let digest: [u8; SHA256_DIGEST_LEN] = sha256(key);
            block[..SHA256_DIGEST_LEN].copy_from_slice(&digest);
        } else {
            block[..key.len()].copy_from_slice(key);
        }
        let mut ipad: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        let mut opad: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        let mut i: usize = 0;
        while i < SHA256_BLOCK_LEN {
            ipad[i] = block[i] ^ HMAC_IPAD_BYTE;
            opad[i] = block[i] ^ HMAC_OPAD_BYTE;
            i += 1;
        }
        let mut inner_state: [u32; 8] = SHA256_INIT_STATE;
        sha256_compress(&mut inner_state, &ipad);
        let mut outer_state: [u32; 8] = SHA256_INIT_STATE;
        sha256_compress(&mut outer_state, &opad);
        Self {
            inner_state,
            outer_state,
        }
    }

    /// Completes the outer HMAC-SHA256 block compression in a single 64-byte block.
    ///
    /// # Arguments
    ///
    /// - `&[u32; 8]` - Precomputed outer midstate vector.
    /// - `&[u8; SHA256_DIGEST_LEN]` - Inner 32-byte SHA-256 digest.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - Final 32-byte HMAC-SHA256 authentication tag.
    #[inline(always)]
    fn finish_outer(
        outer_state: &[u32; 8],
        inner_digest: &[u8; SHA256_DIGEST_LEN],
    ) -> [u8; SHA256_DIGEST_LEN] {
        let mut outer_block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        outer_block[..SHA256_DIGEST_LEN].copy_from_slice(inner_digest);
        outer_block[SHA256_DIGEST_LEN..SHA256_BLOCK_LEN].copy_from_slice(&SHA256_OUTER_PAD_TAIL);
        let mut state: [u32; 8] = *outer_state;
        sha256_compress(&mut state, &outer_block);
        sha256_state_to_bytes(&state)
    }

    /// Computes the 32-byte HMAC-SHA256 authentication tag of `message`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Message payload bytes.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - 32-byte authentication tag.
    #[inline]
    pub fn sign(&self, message: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
        let Self {
            inner_state,
            outer_state,
        } = self;
        let inner_digest: [u8; SHA256_DIGEST_LEN] =
            sha256_oneshot_from_state(*inner_state, SHA256_BLOCK_LEN as u64, message);
        Self::finish_outer(outer_state, &inner_digest)
    }

    /// Computes the 32-byte HMAC-SHA256 tag over multiple disjoint byte slices without concatenating.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Ordered slices forming the signed message.
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - 32-byte authentication tag.
    #[inline]
    pub fn sign_parts(&self, parts: &[&[u8]]) -> [u8; SHA256_DIGEST_LEN] {
        let Self {
            inner_state,
            outer_state,
        } = self;
        let mut inner: Sha256 = Sha256::from_midstate(*inner_state, SHA256_BLOCK_LEN as u64);
        for part in parts {
            inner.update(part);
        }
        let inner_digest: [u8; SHA256_DIGEST_LEN] = inner.finalize();
        Self::finish_outer(outer_state, &inner_digest)
    }

    /// Verifies `expected_tag` against `message` in constant time.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Message bytes.
    /// - `&[u8]` - Candidate tag bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff `expected_tag` matches the computed 32-byte HMAC.
    #[inline]
    pub fn verify(&self, message: &[u8], expected_tag: &[u8]) -> bool {
        let computed: [u8; SHA256_DIGEST_LEN] = self.sign(message);
        constant_time_eq(&computed, expected_tag)
    }
}
