use super::*;

/// Implements the `ResponseTrait` for binary UDP responses.
impl ResponseTrait for Vec<u8> {
    type OutputText = String;
    type OutputBinary = Vec<u8>;

    /// Creates a binary response from a byte slice.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - The byte slice containing the response data.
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

    /// Returns the binary representation of the response.
    ///
    /// # Returns
    ///
    /// - `Self::OutputBinary` - The binary data of the response.
    #[inline(always)]
    fn binary(&self) -> Self::OutputBinary {
        self.clone()
    }

    /// Converts the binary response to a text representation.
    ///
    /// # Returns
    ///
    /// - `String` - The text representation of the response, with invalid UTF-8 sequences replaced.
    #[inline(always)]
    fn text(&self) -> String {
        String::from_utf8_lossy(self).into_owned()
    }
}
