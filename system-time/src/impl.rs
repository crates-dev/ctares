use super::*;

/// Implementation of Display trait for Lang.
///
/// Provides a human-readable string representation for each language variant.
impl fmt::Display for Lang {
    /// Formats the language for display.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter` - The formatter to write to.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - The result of the formatting operation.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let lang_str: &str = match self {
            Lang::EnUsUtf8 => LANG_EN_US_NAME,
            Lang::ZhCnUtf8 => LANG_ZH_CN_NAME,
            Lang::FrFrUtf8 => LANG_FR_FR_NAME,
            Lang::DeDeUtf8 => LANG_DE_DE_NAME,
            Lang::EsEsUtf8 => LANG_ES_ES_NAME,
            Lang::ItItUtf8 => LANG_IT_IT_NAME,
            Lang::JaJpUtf8 => LANG_JA_JP_NAME,
            Lang::KoKrUtf8 => LANG_KO_KR_NAME,
            Lang::PtPtUtf8 => LANG_PT_PT_NAME,
            Lang::RuRuUtf8 => LANG_RU_RU_NAME,
            Lang::ArSaUtf8 => LANG_AR_SA_NAME,
            Lang::HiInUtf8 => LANG_HI_IN_NAME,
            Lang::ThThUtf8 => LANG_TH_TH_NAME,
            Lang::ViVnUtf8 => LANG_VI_VN_NAME,
            Lang::NlNlUtf8 => LANG_NL_NL_NAME,
            Lang::SvSeUtf8 => LANG_SV_SE_NAME,
            Lang::FiFiUtf8 => LANG_FI_FI_NAME,
        };
        f.write_str(lang_str)
    }
}

/// Inherent implementation of [`Lang`].
impl Lang {
    /// Returns the UTC offset in seconds for the corresponding language.
    ///
    /// Each language is associated with a specific UTC offset,
    /// indicating the difference from Coordinated Universal Time (UTC).
    ///
    /// # Returns
    ///
    /// - `u64` - The UTC offset in seconds.
    #[inline(always)]
    pub fn value(&self) -> u64 {
        LANG_OFFSETS[*self as usize]
    }

    /// Parses a POSIX UTF-8 locale byte slice into a `Lang` variant without allocation.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - The locale bytes to parse.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - The matched `Lang` variant, or `None` if unrecognized.
    #[inline(always)]
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != LOCALE_BYTE_LEN || &bytes[5..] != UTF8_LOCALE_SUFFIX {
            return None;
        }
        let prefix: &[u8; 5] = bytes[..5].try_into().ok()?;
        match prefix {
            LANG_EN_US_PREFIX => Some(Lang::EnUsUtf8),
            LANG_ZH_CN_PREFIX => Some(Lang::ZhCnUtf8),
            LANG_FR_FR_PREFIX => Some(Lang::FrFrUtf8),
            LANG_DE_DE_PREFIX => Some(Lang::DeDeUtf8),
            LANG_ES_ES_PREFIX => Some(Lang::EsEsUtf8),
            LANG_IT_IT_PREFIX => Some(Lang::ItItUtf8),
            LANG_JA_JP_PREFIX => Some(Lang::JaJpUtf8),
            LANG_KO_KR_PREFIX => Some(Lang::KoKrUtf8),
            LANG_PT_PT_PREFIX => Some(Lang::PtPtUtf8),
            LANG_RU_RU_PREFIX => Some(Lang::RuRuUtf8),
            LANG_AR_SA_PREFIX => Some(Lang::ArSaUtf8),
            LANG_HI_IN_PREFIX => Some(Lang::HiInUtf8),
            LANG_TH_TH_PREFIX => Some(Lang::ThThUtf8),
            LANG_VI_VN_PREFIX => Some(Lang::ViVnUtf8),
            LANG_NL_NL_PREFIX => Some(Lang::NlNlUtf8),
            LANG_SV_SE_PREFIX => Some(Lang::SvSeUtf8),
            LANG_FI_FI_PREFIX => Some(Lang::FiFiUtf8),
            _ => None,
        }
    }
}

/// Inherent implementation of [`TimeFormatCache`].
impl TimeFormatCache {
    /// Creates an unpopulated per-thread timestamp cache sentinel.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty timestamp format cache.
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            ymd_day: u64::MAX,
            ymd: (0, 0, 0),
            date_day: u64::MAX,
            date_buf: [0u8; 10],
            datetime_sec: u64::MAX,
            datetime_buf: [0u8; 19],
            gmt_sec: u64::MAX,
            gmt_buf: [0u8; 29],
        }
    }
}

/// Implementation of FromStr trait for Lang.
///
/// Allows parsing a string into a Lang variant.
impl FromStr for Lang {
    /// The error type for parsing operations.
    type Err = ();

    /// Parses a string into a Lang variant.
    ///
    /// # Arguments
    ///
    /// - `&str` - The string to parse.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - The parsed Lang variant or an error.
    #[inline(always)]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_bytes(s.as_bytes()).ok_or(())
    }
}
