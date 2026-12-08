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
    /// Returns the packed `(major << 32) | minor` 64-bit key.
    ///
    /// # Returns
    ///
    /// - `u64` - Packed major and minor components.
    #[inline(always)]
    pub(crate) fn get_maj_min(&self) -> u64 {
        self.maj_min
    }

    /// Returns the patch version component.
    ///
    /// # Returns
    ///
    /// - `u32` - Patch component.
    #[inline(always)]
    pub(crate) fn get_patch(&self) -> u32 {
        self.patch
    }

    /// Returns the optional pre-release suffix.
    ///
    /// # Returns
    ///
    /// - `Option<&'a str>` - Pre-release suffix slice if present.
    #[inline(always)]
    pub(crate) fn get_pre_release(&self) -> Option<&'a str> {
        self.pre_release
    }

    /// Packs `(major, minor)` into a monotonic `u64` key.
    ///
    /// # Arguments
    ///
    /// - `u32` - Major component.
    /// - `u32` - Minor component.
    ///
    /// # Returns
    ///
    /// - `u64` - Packed `(major << 32) | minor` word.
    #[inline(always)]
    const fn pack_maj_min(major: u32, minor: u32) -> u64 {
        ((major as u64) << 32) | (minor as u64)
    }

    /// Converts an internal `Copy` error tag into a `VersionError` on cold error paths.
    ///
    /// # Arguments
    ///
    /// - `u8` - Internal error tag (`ERR_TAG_MAJOR`, `ERR_TAG_MINOR`, or `ERR_TAG_PATCH`).
    ///
    /// # Returns
    ///
    /// - `VersionError` - Corresponding public error variant.
    #[cold]
    #[inline(never)]
    pub(crate) fn tag_to_error(tag: u8) -> VersionError {
        match tag {
            ERR_TAG_MAJOR => VersionError::MajorVersionError,
            ERR_TAG_MINOR => VersionError::MinorVersionError,
            _ => VersionError::PatchVersionError,
        }
    }

    /// Parses a non-negative base-10 `u32` component on the cold fallback path.
    ///
    /// # Arguments
    ///
    /// - `&str` - Component string slice.
    /// - `u8` - Error tag returned when parsing fails.
    ///
    /// # Returns
    ///
    /// - `Result<u32, u8>` - Parsed integer or error tag.
    #[inline(always)]
    fn parse_component_tag(s: &str, err_tag: u8) -> Result<u32, u8> {
        let bytes: &[u8] = s.as_bytes();
        let len: usize = bytes.len();
        if len == 0 {
            return Err(err_tag);
        }
        if len <= MAX_FAST_U32_DIGITS {
            let mut val: u32 = 0;
            let mut idx: usize = 0;
            let mut all_digits: bool = true;
            while idx < len {
                let d: u8 = bytes[idx].wrapping_sub(ASCII_ZERO);
                if d > 9 {
                    all_digits = false;
                    break;
                }
                val = val * 10 + u32::from(d);
                idx += 1;
            }
            if all_digits {
                return Ok(val);
            }
        }
        s.parse::<u32>().map_err(|_: ParseIntError| err_tag)
    }

    /// Parses a standard `major.minor.patch[-pre]` version in a single forward pass with zero drop glue.
    ///
    /// Falls back to `parse_slow` for non-standard forms (`a.b`, `a`, `a.b.c.d`, leading `+`,
    /// 10-digit components, or invalid input) preserving exact `rsplit_once('.')` semantics.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Input version string slice.
    ///
    /// # Returns
    ///
    /// - `Result<Self, u8>` - Parsed `Version` on success or compact error tag.
    #[inline(always)]
    pub(crate) fn parse_fast(version: &'a str) -> Result<Self, u8> {
        let bytes: &[u8] = version.as_bytes();
        let len: usize = bytes.len();
        if len < 5 {
            return Self::parse_slow(version);
        }
        if len == 5 {
            let b0: u8 = unsafe { *bytes.get_unchecked(0) }.wrapping_sub(ASCII_ZERO);
            let b1: u8 = unsafe { *bytes.get_unchecked(1) };
            let b2: u8 = unsafe { *bytes.get_unchecked(2) }.wrapping_sub(ASCII_ZERO);
            let b3: u8 = unsafe { *bytes.get_unchecked(3) };
            let b4: u8 = unsafe { *bytes.get_unchecked(4) }.wrapping_sub(ASCII_ZERO);
            if (b1 == DOT_SEP) & (b3 == DOT_SEP) & (b0 <= 9) & (b2 <= 9) & (b4 <= 9) {
                return Ok(Self {
                    maj_min: Self::pack_maj_min(u32::from(b0), u32::from(b2)),
                    patch: u32::from(b4),
                    pre_release: None,
                });
            }
        }
        let d0: u8 = unsafe { *bytes.get_unchecked(0) }.wrapping_sub(ASCII_ZERO);
        if d0 > 9 {
            return Self::parse_slow(version);
        }
        let mut major: u32 = u32::from(d0);
        let mut i: usize = 1;
        loop {
            if i >= len {
                return Self::parse_slow(version);
            }
            let b: u8 = unsafe { *bytes.get_unchecked(i) };
            if b == DOT_SEP {
                i += 1;
                break;
            }
            let d: u8 = b.wrapping_sub(ASCII_ZERO);
            if d > 9 || i >= MAX_FAST_U32_DIGITS {
                return Self::parse_slow(version);
            }
            major = major * 10 + u32::from(d);
            i += 1;
        }
        if i >= len {
            return Self::parse_slow(version);
        }
        let m0: u8 = unsafe { *bytes.get_unchecked(i) }.wrapping_sub(ASCII_ZERO);
        if m0 > 9 {
            return Self::parse_slow(version);
        }
        let min_start: usize = i;
        let mut minor: u32 = u32::from(m0);
        i += 1;
        loop {
            if i >= len {
                return Self::parse_slow(version);
            }
            let b: u8 = unsafe { *bytes.get_unchecked(i) };
            if b == DOT_SEP {
                i += 1;
                break;
            }
            let d: u8 = b.wrapping_sub(ASCII_ZERO);
            if d > 9 || (i - min_start) >= MAX_FAST_U32_DIGITS {
                return Self::parse_slow(version);
            }
            minor = minor * 10 + u32::from(d);
            i += 1;
        }
        if i >= len {
            return Self::parse_slow(version);
        }
        let p0: u8 = unsafe { *bytes.get_unchecked(i) }.wrapping_sub(ASCII_ZERO);
        if p0 > 9 {
            return Self::parse_slow(version);
        }
        let patch_start: usize = i;
        let mut patch: u32 = u32::from(p0);
        i += 1;
        let mut pre_release: Option<&'a str> = None;
        while i < len {
            let b: u8 = unsafe { *bytes.get_unchecked(i) };
            let d: u8 = b.wrapping_sub(ASCII_ZERO);
            if d <= 9 {
                if (i - patch_start) >= MAX_FAST_U32_DIGITS {
                    return Self::parse_slow(version);
                }
                patch = patch * 10 + u32::from(d);
                i += 1;
                continue;
            }
            if b == DASH_SEP {
                let pre_start: usize = i + 1;
                let mut last_dot: usize = 0;
                let mut scan: usize = len;
                while scan > pre_start {
                    scan -= 1;
                    if unsafe { *bytes.get_unchecked(scan) } == DOT_SEP {
                        last_dot = scan;
                        break;
                    }
                }
                if last_dot != 0 {
                    let tail_start: usize = last_dot + 1;
                    let mut dash: usize = tail_start;
                    while dash < len && unsafe { *bytes.get_unchecked(dash) } != DASH_SEP {
                        dash += 1;
                    }
                    let tail_patch: u32 = Self::parse_component_tag(
                        unsafe { version.get_unchecked(tail_start..dash) },
                        ERR_TAG_PATCH,
                    )?;
                    let tail_pre: Option<&'a str> = if dash < len {
                        Some(unsafe { version.get_unchecked(dash + 1..) })
                    } else {
                        None
                    };
                    return Ok(Self {
                        maj_min: Self::pack_maj_min(major, minor),
                        patch: tail_patch,
                        pre_release: tail_pre,
                    });
                }
                pre_release = Some(unsafe { version.get_unchecked(pre_start..) });
                break;
            }
            return Self::parse_slow(version);
        }
        Ok(Self {
            maj_min: Self::pack_maj_min(major, minor),
            patch,
            pre_release,
        })
    }

    /// Cold fallback byte scanner preserving exact `rsplit_once('.')` semantics for all edge-case inputs.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Input version string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, u8>` - Parsed `Version` or error tag.
    #[cold]
    #[inline(never)]
    fn parse_slow(version: &'a str) -> Result<Self, u8> {
        let bytes: &[u8] = version.as_bytes();
        let len: usize = bytes.len();
        let mut last_dot: usize = len;
        let mut scan: usize = len;
        while scan > 0 {
            scan -= 1;
            if bytes[scan] == DOT_SEP {
                last_dot = scan;
                break;
            }
        }
        let (maj_min, patch_start): (u64, usize) = if last_dot < len {
            let mut d1: usize = 0;
            while d1 < last_dot && bytes[d1] != DOT_SEP {
                d1 += 1;
            }
            let major: u32 = Self::parse_component_tag(&version[..d1], ERR_TAG_MAJOR)?;
            let minor: u32 = if d1 < last_dot {
                let min_start: usize = d1 + 1;
                let mut d2: usize = min_start;
                while d2 < last_dot && bytes[d2] != DOT_SEP {
                    d2 += 1;
                }
                Self::parse_component_tag(&version[min_start..d2], ERR_TAG_MINOR)?
            } else {
                0
            };
            (Self::pack_maj_min(major, minor), last_dot + 1)
        } else {
            (0, 0)
        };
        let mut dash: usize = patch_start;
        while dash < len && bytes[dash] != DASH_SEP {
            dash += 1;
        }
        let patch: u32 = Self::parse_component_tag(&version[patch_start..dash], ERR_TAG_PATCH)?;
        let pre_release: Option<&'a str> = if dash < len {
            Some(&version[dash + 1..])
        } else {
            None
        };
        Ok(Self {
            maj_min,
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
        let v1: Version<'_> = match Version::parse_fast(version1) {
            Ok(v) => v,
            Err(tag) => return Err(Version::tag_to_error(tag)),
        };
        let v2: Version<'_> = match Version::parse_fast(version2) {
            Ok(v) => v,
            Err(tag) => return Err(Version::tag_to_error(tag)),
        };
        let mm1: u64 = v1.get_maj_min();
        let mm2: u64 = v2.get_maj_min();
        if mm1 != mm2 {
            return Ok(if mm1 > mm2 {
                VersionLevel::Greater
            } else {
                VersionLevel::Less
            });
        }
        let p1: u32 = v1.get_patch();
        let p2: u32 = v2.get_patch();
        if p1 != p2 {
            return Ok(if p1 > p2 {
                VersionLevel::Greater
            } else {
                VersionLevel::Less
            });
        }
        match v1.get_pre_release().cmp(&v2.get_pre_release()) {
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
        let range_bytes: &[u8] = range.as_bytes();
        if range_bytes.is_empty() {
            return Err(VersionError::InvalidRangeFormat);
        }
        let first_byte: u8 = unsafe { *range_bytes.get_unchecked(0) };
        if first_byte != CARET_BYTE && first_byte != TILDE_BYTE {
            return Err(VersionError::InvalidRangeFormat);
        }
        let target: Version<'_> = match Version::parse_fast(version) {
            Ok(v) => v,
            Err(tag) => return Err(Version::tag_to_error(tag)),
        };
        let base: Version<'_> = match Version::parse_fast(unsafe { range.get_unchecked(1..) }) {
            Ok(v) => v,
            Err(tag) => return Err(Version::tag_to_error(tag)),
        };
        let t_mm: u64 = target.get_maj_min();
        let b_mm: u64 = base.get_maj_min();
        if first_byte == CARET_BYTE {
            if (t_mm >> 32) != (b_mm >> 32) {
                return Ok(false);
            }
            if t_mm != b_mm {
                return Ok(t_mm > b_mm);
            }
        } else if t_mm != b_mm {
            return Ok(false);
        }
        let tp: u32 = target.get_patch();
        let bp: u32 = base.get_patch();
        if tp != bp {
            return Ok(tp > bp);
        }
        Ok(target.get_pre_release() >= base.get_pre_release())
    }
}
