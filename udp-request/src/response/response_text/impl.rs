use super::*;

/// Implements the `ResponseTrait` for text UDP responses.
impl ResponseTrait for String {
    type OutputText = String;
    type OutputBinary = Vec<u8>;

    /// Creates a text response from a byte slice.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - The byte slice containing the response data.
    ///
    /// # Returns
    ///
    /// - `Self::OutputText` - The text representation of the response.
    #[inline(always)]
    fn from(response: &[u8]) -> Self::OutputText
    where
        Self: Sized,
    {
        String::from_utf8_lossy(response).into_owned()
    }

    /// Returns the text representation of the response.
    ///
    /// # Returns
    ///
    /// - `Self::OutputText` - The text data of the response.
    #[inline(always)]
    fn text(&self) -> Self::OutputText {
        self.clone()
    }

    /// Converts the text response to its binary representation.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - The binary representation of the response.
    #[inline(always)]
    fn binary(&self) -> Vec<u8> {
        self.clone().into_bytes()
    }
}
