use super::*;

/// ResponseTrait implementation for binary TCP responses.
impl ResponseTrait for Vec<u8> {
    type OutputText = String;
    type OutputBinary = Vec<u8>;

    /// Creates a binary response from raw bytes.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - The raw response data.
    ///
    /// # Returns
    ///
    /// - `Self` - A new binary response instance.
    #[inline(always)]
    fn from(response: &[u8]) -> Self
    where
        Self: Sized,
    {
        response.to_vec()
    }

    /// Gets the binary representation of the response.
    ///
    /// # Returns
    ///
    /// - `Self::OutputBinary` - The binary response data.
    #[inline(always)]
    fn binary(&self) -> Self::OutputBinary {
        self.clone()
    }

    /// Converts the binary response to text representation.
    ///
    /// # Returns
    ///
    /// - `String` - The text representation of the response.
    #[inline(always)]
    fn text(&self) -> String {
        String::from_utf8_lossy(self).into_owned()
    }
}
