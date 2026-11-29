use super::*;

/// Implements the `Display` trait for `VersionError` to provide user-friendly error messages.
impl fmt::Display for VersionError {
    /// Formats the `VersionError` into a human-readable string.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter` - Formatter to write the output to.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Result of the formatting operation.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            VersionError::ParseError(msg) => write!(f, "Parse error: {msg}"),
            VersionError::InvalidRangeFormat => f.write_str(INVALID_RANGE_MSG),
            VersionError::MajorVersionError => f.write_str(MAJOR_VERSION_ERR_MSG),
            VersionError::MinorVersionError => f.write_str(MINOR_VERSION_ERR_MSG),
            VersionError::PatchVersionError => f.write_str(PATCH_VERSION_ERR_MSG),
        }
    }
}

impl<'a> Version<'a> {
    /// Parses a non-negative base-10 `u32` from a string slice using an overflow-free fast path.
    ///
    /// # Arguments
    ///
    /// - `&str` - The numeric component slice to parse.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - Parsed integer on success, or `None` on invalid input.
    #[inline(always)]
    fn parse_u32_fast(s: &str) -> Option<u32> {
        let bytes: &[u8] = s.as_bytes();
        let len: usize = bytes.len();
        if len == 0 {
            return None;
        }
        if len <= MAX_FAST_U32_DIGITS {
            let mut value: u32 = 0;
            for &byte in bytes {
                let digit: u8 = byte.wrapping_sub(ASCII_ZERO);
                if digit > 9 {
                    return s.parse::<u32>().ok();
                }
                value = value * 10 + digit as u32;
            }
            return Some(value);
        }
        s.parse::<u32>().ok()
    }

    /// Parses a version from a string without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - A string slice that holds the version in the format 'x.y.z'.
    ///
    /// # Returns
    ///
    /// - `Result<Self, VersionError>` - A `Result` indicating the parsed `Version` struct on success, or a `VersionError` on failure.
    #[inline(always)]
    pub(crate) fn parse(version: &'a str) -> Result<Self, VersionError> {
        let (major, minor, patch_with_prerelease): (u32, u32, &'a str) =
            if let Some((prefix, last)) = version.rsplit_once(DOT_SEP) {
                let (major_str, minor_str): (&'a str, Option<&'a str>) =
                    match prefix.split_once(DOT_SEP) {
                        Some((first, rest)) => {
                            let second: &'a str = match rest.split_once(DOT_SEP) {
                                Some((sec, _)) => sec,
                                None => rest,
                            };
                            (first, Some(second))
                        }
                        None => (prefix, None),
                    };
                let major: u32 =
                    Self::parse_u32_fast(major_str).ok_or(VersionError::MajorVersionError)?;
                let minor: u32 = match minor_str {
                    Some(minor_part) => {
                        Self::parse_u32_fast(minor_part).ok_or(VersionError::MinorVersionError)?
                    }
                    None => 0,
                };
                (major, minor, last)
            } else {
                (0, 0, version)
            };
        let (patch_part, pre_release): (&'a str, Option<&'a str>) =
            match patch_with_prerelease.split_once(DASH_SEP) {
                Some((patch_str, pre_str)) => (patch_str, Some(pre_str)),
                None => (patch_with_prerelease, None),
            };
        let patch: u32 = Self::parse_u32_fast(patch_part).ok_or(VersionError::PatchVersionError)?;
        Ok(Self {
            major,
            minor,
            patch,
            pre_release,
        })
    }
}

impl CompareVersion {
    /// Compares two version strings and returns a `VersionLevel` enum.
    ///
    /// # Arguments
    ///
    /// - `&str` - The first version string to compare.
    /// - `&str` - The second version string to compare.
    ///
    /// # Returns
    ///
    /// - `Result<VersionLevel, VersionError>` - A `Result` indicating the comparison result on success, or a `VersionError` on failure.
    #[inline(always)]
    pub fn compare_version(version1: &str, version2: &str) -> Result<VersionLevel, VersionError> {
        let v1: Version<'_> = Version::parse(version1)?;
        let v2: Version<'_> = Version::parse(version2)?;
        match v1.cmp(&v2) {
            Ordering::Greater => Ok(VersionLevel::Greater),
            Ordering::Less => Ok(VersionLevel::Less),
            Ordering::Equal => Ok(VersionLevel::Equal),
        }
    }

    /// Checks whether a version matches a specified range, supporting `^` and `~` ranges.
    ///
    /// # Arguments
    ///
    /// - `&str` - The version string to check.
    /// - `&str` - The version range string to match against.
    ///
    /// # Returns
    ///
    /// - `Result<bool, VersionError>` - A `Result` indicating whether the version matches the range on success, or a `VersionError` on failure.
    #[inline(always)]
    pub fn matches_version_range(version: &str, range: &str) -> Result<bool, VersionError> {
        let target_version: Version<'_> = Version::parse(version)?;
        if let Some(stripped_range) = range.strip_prefix(CARET_PREFIX) {
            let base_version: Version<'_> = Version::parse(stripped_range)?;
            Ok(target_version.major == base_version.major
                && (target_version.minor > base_version.minor
                    || (target_version.minor == base_version.minor
                        && target_version >= base_version)))
        } else if let Some(stripped_range) = range.strip_prefix(TILDE_PREFIX) {
            let base_version: Version<'_> = Version::parse(stripped_range)?;
            Ok(target_version.major == base_version.major
                && target_version.minor == base_version.minor
                && target_version >= base_version)
        } else {
            Err(VersionError::InvalidRangeFormat)
        }
    }
}
