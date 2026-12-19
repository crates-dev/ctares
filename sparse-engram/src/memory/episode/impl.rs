use super::*;

/// Safe optional-context accessors for [`Episode`].
impl Episode {
    /// Returns a borrowed reference to the optional contextual SDR present at encoding time.
    ///
    /// # Returns
    ///
    /// - `Option<&Sdr>` - Borrowed context SDR, or `None` when absent.
    #[inline(always)]
    #[must_use]
    pub fn get_context(&self) -> Option<&Sdr> {
        self.context.as_ref()
    }
}

/// Safe optional-context accessors for [`EpisodeDraft`].
impl EpisodeDraft {
    /// Returns a borrowed reference to the optional contextual SDR accompanying this draft.
    ///
    /// # Returns
    ///
    /// - `Option<&Sdr>` - Borrowed context SDR, or `None` when absent.
    #[inline(always)]
    #[must_use]
    pub fn get_context(&self) -> Option<&Sdr> {
        self.context.as_ref()
    }
}
