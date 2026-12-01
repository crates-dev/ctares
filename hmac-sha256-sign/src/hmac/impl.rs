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
        for i in 0..SHA256_BLOCK_LEN {
            ipad[i] = block[i] ^ HMAC_IPAD_BYTE;
            opad[i] = block[i] ^ HMAC_OPAD_BYTE;
        }
        let mut inner_midstate: Sha256 = Sha256::new();
        inner_midstate.update(&ipad);
        let mut outer_midstate: Sha256 = Sha256::new();
        outer_midstate.update(&opad);
        Self {
            inner_midstate,
            outer_midstate,
        }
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
        self.sign_parts(&[message])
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
            inner_midstate,
            outer_midstate,
        } = self;
        let mut inner: Sha256 = inner_midstate.clone();
        for part in parts {
            inner.update(part);
        }
        let inner_digest: [u8; SHA256_DIGEST_LEN] = inner.finalize();
        let mut outer: Sha256 = outer_midstate.clone();
        outer.update(&inner_digest);
        outer.finalize()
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
