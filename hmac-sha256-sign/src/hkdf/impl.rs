use super::*;

/// RFC 5869 HKDF-SHA256 extraction and expansion methods for [`HkdfSha256`].
impl HkdfSha256 {
    /// Performs the RFC 5869 HKDF-Extract step using HMAC-SHA256.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Optional salt (empty slice uses 32 zero bytes per RFC 5869 §2.2).
    /// - `&[u8]` - Input keying material (IKM).
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - 32-byte pseudorandom key (PRK).
    pub fn extract(salt: &[u8], ikm: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
        if salt.is_empty() {
            let zero_key: HmacSha256Key = HmacSha256Key::from_midstates(
                HKDF_ZERO_SALT_INNER_STATE,
                HKDF_ZERO_SALT_OUTER_STATE,
            );
            zero_key.sign(ikm)
        } else {
            HmacSha256Key::hmac_sha256(salt, ikm)
        }
    }

    /// Performs the RFC 5869 HKDF-Expand step into `out` (up to `255 * 32 = 8160` bytes).
    ///
    /// # Arguments
    ///
    /// - `&[u8; SHA256_DIGEST_LEN]` - Pseudorandom key (PRK) from [`HkdfSha256::extract`].
    /// - `&[u8]` - Application context `info` bytes.
    /// - `&mut [u8]` - Output keying material buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` on success, `false` if `out.len() > 255 * 32`.
    pub fn expand(prk: &[u8; SHA256_DIGEST_LEN], info: &[u8], out: &mut [u8]) -> bool {
        if out.len() > 255 * SHA256_DIGEST_LEN {
            return false;
        }
        if out.is_empty() {
            return true;
        }
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            unsafe {
                hmac_hkdf_expand_aarch64(prk, info, out);
            }
            true
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                unsafe {
                    hmac_hkdf_expand_aarch64(prk, info, out);
                }
                return true;
            }
            let key: HmacSha256Key = HmacSha256Key::new(prk);
            let mut prev: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
            let mut has_prev: bool = false;
            let mut offset: usize = 0;
            let mut counter: u8 = 1;
            while offset < out.len() {
                let ctr: [u8; 1] = [counter];
                let block: [u8; SHA256_DIGEST_LEN] = if has_prev {
                    key.sign_parts(&[&prev, info, &ctr])
                } else {
                    key.sign_parts(&[info, &ctr])
                };
                let take: usize = (out.len() - offset).min(SHA256_DIGEST_LEN);
                out[offset..offset + take].copy_from_slice(&block[..take]);
                prev = block;
                has_prev = true;
                offset += take;
                counter = counter.wrapping_add(1);
            }
            true
        }
    }

    /// One-shot RFC 5869 HKDF-SHA256 Extract + Expand derivation.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Optional salt bytes.
    /// - `&[u8]` - Input keying material.
    /// - `&[u8]` - Application info bytes.
    /// - `&mut [u8]` - Destination key buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` on success, `false` if `out.len() > 8160`.
    pub fn derive(salt: &[u8], ikm: &[u8], info: &[u8], out: &mut [u8]) -> bool {
        if out.len() > 255 * SHA256_DIGEST_LEN {
            return false;
        }
        if out.is_empty() {
            return true;
        }
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            unsafe {
                hmac_hkdf_derive_aarch64(salt, ikm, info, out);
            }
            true
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            let prk: [u8; SHA256_DIGEST_LEN] = Self::extract(salt, ikm);
            Self::expand(&prk, info, out)
        }
    }
}
