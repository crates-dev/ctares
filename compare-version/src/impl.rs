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

    /// Parses a version string via a compact byte scanner matching exact `rsplit_once` semantics.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - A string slice that holds the version in the format 'x.y.z'.
    ///
    /// # Returns
    ///
    /// - `Result<Self, VersionError>` - A `Result` indicating the parsed `Version` struct on success, or a `VersionError` on failure.
    #[inline]
    pub(crate) fn parse(version: &'a str) -> Result<Self, VersionError> {
        let bytes: &[u8] = version.as_bytes();
        let len: usize = bytes.len();
        let mut last_dot: usize = len;
        let mut i: usize = len;
        while i > 0 {
            i -= 1;
            if bytes[i] == DOT_SEP {
                last_dot = i;
                break;
            }
        }
        let (major, minor, patch_start): (u32, u32, usize) = if last_dot < len {
            let mut idx: usize = 0;
            let mut maj: u32 = 0;
            let mut maj_ok: bool = false;
            while idx < last_dot && bytes[idx] != DOT_SEP {
                let d: u8 = bytes[idx].wrapping_sub(ASCII_ZERO);
                if d > 9 || idx >= MAX_FAST_U32_DIGITS {
                    let dot_end: usize = bytes[idx..last_dot]
                        .iter()
                        .position(|b: &u8| *b == DOT_SEP)
                        .map_or(last_dot, |p: usize| idx + p);
                    maj = Self::parse_u32_fast(&version[..dot_end])
                        .ok_or(VersionError::MajorVersionError)?;
                    maj_ok = true;
                    idx = dot_end;
                    break;
                }
                maj = maj * 10 + u32::from(d);
                maj_ok = true;
                idx += 1;
            }
            if !maj_ok {
                return Err(VersionError::MajorVersionError);
            }
            let min: u32 = if idx < last_dot {
                idx += 1;
                let min_start: usize = idx;
                let mut m: u32 = 0;
                let mut min_ok: bool = false;
                while idx < last_dot && bytes[idx] != DOT_SEP {
                    let d: u8 = bytes[idx].wrapping_sub(ASCII_ZERO);
                    if d > 9 || (idx - min_start) >= MAX_FAST_U32_DIGITS {
                        let dot_end: usize = bytes[idx..last_dot]
                            .iter()
                            .position(|b: &u8| *b == DOT_SEP)
                            .map_or(last_dot, |p: usize| idx + p);
                        m = Self::parse_u32_fast(&version[min_start..dot_end])
                            .ok_or(VersionError::MinorVersionError)?;
                        min_ok = true;
                        break;
                    }
                    m = m * 10 + u32::from(d);
                    min_ok = true;
                    idx += 1;
                }
                if !min_ok {
                    return Err(VersionError::MinorVersionError);
                }
                m
            } else {
                0
            };
            (maj, min, last_dot + 1)
        } else {
            (0, 0, 0)
        };
        let mut p_idx: usize = patch_start;
        let mut patch: u32 = 0;
        let mut patch_ok: bool = false;
        let mut pre_release: Option<&'a str> = None;
        while p_idx < len {
            let b: u8 = bytes[p_idx];
            if b == DASH_SEP {
                pre_release = Some(&version[p_idx + 1..]);
                break;
            }
            let d: u8 = b.wrapping_sub(ASCII_ZERO);
            if d > 9 || (p_idx - patch_start) >= MAX_FAST_U32_DIGITS {
                let dash_pos: usize = bytes[p_idx..len]
                    .iter()
                    .position(|byte: &u8| *byte == DASH_SEP)
                    .map_or(len, |p: usize| p_idx + p);
                patch = Self::parse_u32_fast(&version[patch_start..dash_pos])
                    .ok_or(VersionError::PatchVersionError)?;
                patch_ok = true;
                if dash_pos < len {
                    pre_release = Some(&version[dash_pos + 1..]);
                }
                break;
            }
            patch = patch * 10 + u32::from(d);
            patch_ok = true;
            p_idx += 1;
        }
        if !patch_ok {
            return Err(VersionError::PatchVersionError);
        }
        Ok(Self {
            major,
            minor,
            patch,
            pre_release,
        })
    }
}

/// Inherent implementation of [`CompareVersion`].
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
        let first_byte: u8 = match range.as_bytes().first() {
            Some(&b) => b,
            None => return Err(VersionError::InvalidRangeFormat),
        };
        if first_byte == CARET_PREFIX as u8 {
            let base_version: Version<'_> = Version::parse(&range[1..])?;
            Ok(target_version.major == base_version.major
                && (target_version.minor > base_version.minor
                    || (target_version.minor == base_version.minor
                        && (target_version.patch, target_version.pre_release)
                            >= (base_version.patch, base_version.pre_release))))
        } else if first_byte == TILDE_PREFIX as u8 {
            let base_version: Version<'_> = Version::parse(&range[1..])?;
            Ok(target_version.major == base_version.major
                && target_version.minor == base_version.minor
                && (target_version.patch, target_version.pre_release)
                    >= (base_version.patch, base_version.pre_release))
        } else {
            Err(VersionError::InvalidRangeFormat)
        }
    }
}
