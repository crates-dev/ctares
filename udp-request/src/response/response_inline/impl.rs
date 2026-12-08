use super::*;

/// Byte accessor helpers for [`InlineResponse`].
impl InlineResponse {
    /// Borrows the response payload bytes regardless of inline or heap storage.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Borrowed response byte slice.
    #[inline(always)]
    fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Inline { len, buf } => &buf[..(*len as usize)],
            Self::Heap(data) => data.as_slice(),
        }
    }
}

/// Implements the `ResponseTrait` for [`InlineResponse`].
impl ResponseTrait for InlineResponse {
    type OutputText = String;
    type OutputBinary = Vec<u8>;

    /// Creates a compact inline-or-heap response from a byte slice.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - The byte slice containing the response data.
    ///
    /// # Returns
    ///
    /// - `Self` - Inline response when `<= INLINE_RESPONSE_CAP` bytes, otherwise heap-allocated.
    #[inline(always)]
    fn from(response: &[u8]) -> Self
    where
        Self: Sized,
    {
        let len: usize = response.len();
        if len <= INLINE_RESPONSE_CAP {
            let mut buf: [u8; INLINE_RESPONSE_CAP] = [0u8; INLINE_RESPONSE_CAP];
            buf[..len].copy_from_slice(response);
            return Self::Inline {
                len: len as u8,
                buf,
            };
        }
        Self::Heap(response.to_vec())
    }

    /// Returns the binary representation of the response.
    ///
    /// # Returns
    ///
    /// - `Self::OutputBinary` - The binary data of the response.
    #[inline(always)]
    fn binary(&self) -> Self::OutputBinary {
        self.as_bytes().to_vec()
    }

    /// Converts the binary response to a text representation.
    ///
    /// # Returns
    ///
    /// - `String` - The text representation of the response, with invalid UTF-8 sequences replaced.
    #[inline(always)]
    fn text(&self) -> String {
        String::from_utf8_lossy(self.as_bytes()).into_owned()
    }
}
