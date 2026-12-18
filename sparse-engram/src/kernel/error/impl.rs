use super::*;

/// Standard error trait implementation for [`EngramError`].
impl Error for EngramError {}

/// Converts standard I/O errors into [`EngramError::Io`].
impl From<io::Error> for EngramError {
    /// Wraps an I/O error message as an [`EngramError`].
    ///
    /// # Arguments
    ///
    /// - `io::Error` - The source I/O error.
    ///
    /// # Returns
    ///
    /// - `Self` - The converted error variant.
    #[inline(always)]
    fn from(error: io::Error) -> Self {
        Self::Io(error.to_string())
    }
}
