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

    /// Reconstructs a numeric [`Version`] without pre-release from a packed 64-bit `(major << 42) | (minor << 21) | patch` key.
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed monotonic 64-bit numeric semver key.
    ///
    /// # Returns
    ///
    /// - `Self` - Reconstructed `Version` with `pre_release: None`.
    #[inline(always)]
    pub(crate) const fn from_packed_u64(packed: u64) -> Self {
        let major: u32 = (packed >> PACKED_MAJOR_SHIFT) as u32;
        let minor: u32 = ((packed >> PACKED_MINOR_SHIFT) & 0x1F_FFFF) as u32;
        let patch: u32 = (packed & 0x1F_FFFF) as u32;
        Self {
            maj_min: Self::pack_maj_min(major, minor),
            patch,
            pre_release: None,
        }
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

    /// Attempts a single-pass unrolled scalar parse of a numeric `major.minor.patch` string into `(major, minor, patch)`.
    ///
    /// Unrolls 1–3 digit `major`, `minor`, and `patch` components directly in scalar registers with zero
    /// SIMD domain crossings, returning `None` for pre-release, non-3-part, >6-digit, or invalid inputs.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate version string slice.
    ///
    /// # Returns
    ///
    /// - `Option<(u64, u64, u64)>` - Parsed `(major, minor, patch)` triple on fast-path hit, else `None`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn try_parse_u64_parts(version: &str) -> Option<(u64, u64, u64)> {
        let bytes: &[u8] = version.as_bytes();
        let len: usize = bytes.len();
        if !(5..=20).contains(&len) {
            return None;
        }
        let ptr: *const u8 = bytes.as_ptr();
        if len == 5 {
            let b0: u8 = unsafe { *ptr }.wrapping_sub(ASCII_ZERO);
            let b1: u8 = unsafe { *ptr.add(1) };
            let b2: u8 = unsafe { *ptr.add(2) }.wrapping_sub(ASCII_ZERO);
            let b3: u8 = unsafe { *ptr.add(3) };
            let b4: u8 = unsafe { *ptr.add(4) }.wrapping_sub(ASCII_ZERO);
            if (b1 == DOT_SEP) & (b3 == DOT_SEP) & (b0 <= 9) & (b2 <= 9) & (b4 <= 9) {
                return Some((u64::from(b0), u64::from(b2), u64::from(b4)));
            }
            return None;
        }
        if unsafe { *ptr.add(len - 1) }.wrapping_sub(ASCII_ZERO) > 9 {
            return None;
        }
        let d0: u8 = unsafe { *ptr }.wrapping_sub(ASCII_ZERO);
        if d0 > 9 {
            return None;
        }
        let mut major: u64 = u64::from(d0);
        let mut i: usize;
        let b1: u8 = unsafe { *ptr.add(1) };
        if b1 == DOT_SEP {
            i = 2;
        } else {
            let d1: u8 = b1.wrapping_sub(ASCII_ZERO);
            if d1 > 9 {
                return None;
            }
            major = major * 10 + u64::from(d1);
            let b2: u8 = unsafe { *ptr.add(2) };
            if b2 == DOT_SEP {
                i = 3;
            } else {
                let d2: u8 = b2.wrapping_sub(ASCII_ZERO);
                if d2 > 9 {
                    return None;
                }
                major = major * 10 + u64::from(d2);
                i = 3;
                loop {
                    if i >= len {
                        return None;
                    }
                    let b: u8 = unsafe { *ptr.add(i) };
                    if b == DOT_SEP {
                        i += 1;
                        break;
                    }
                    let d: u8 = b.wrapping_sub(ASCII_ZERO);
                    if d > 9 || i >= PACKED_MAX_DIGITS {
                        return None;
                    }
                    major = major * 10 + u64::from(d);
                    i += 1;
                }
            }
        }
        if i + 2 >= len {
            return None;
        }
        let m0: u8 = unsafe { *ptr.add(i) }.wrapping_sub(ASCII_ZERO);
        if m0 > 9 {
            return None;
        }
        let min_start: usize = i;
        let mut minor: u64 = u64::from(m0);
        let mb1: u8 = unsafe { *ptr.add(i + 1) };
        if mb1 == DOT_SEP {
            i += 2;
        } else {
            let md1: u8 = mb1.wrapping_sub(ASCII_ZERO);
            if md1 > 9 {
                return None;
            }
            minor = minor * 10 + u64::from(md1);
            let mb2: u8 = unsafe { *ptr.add(i + 2) };
            if mb2 == DOT_SEP {
                i += 3;
            } else {
                let md2: u8 = mb2.wrapping_sub(ASCII_ZERO);
                if md2 > 9 {
                    return None;
                }
                minor = minor * 10 + u64::from(md2);
                i += 3;
                loop {
                    if i >= len {
                        return None;
                    }
                    let b: u8 = unsafe { *ptr.add(i) };
                    if b == DOT_SEP {
                        i += 1;
                        break;
                    }
                    let d: u8 = b.wrapping_sub(ASCII_ZERO);
                    if d > 9 || (i - min_start) >= PACKED_MAX_DIGITS {
                        return None;
                    }
                    minor = minor * 10 + u64::from(d);
                    i += 1;
                }
            }
        }
        let patch_len: usize = len - i;
        let patch: u64 = match patch_len {
            1 => u64::from(unsafe { *ptr.add(i) }.wrapping_sub(ASCII_ZERO)),
            2 => {
                let p0: u8 = unsafe { *ptr.add(i) }.wrapping_sub(ASCII_ZERO);
                if p0 > 9 {
                    return None;
                }
                let p1: u8 = unsafe { *ptr.add(i + 1) }.wrapping_sub(ASCII_ZERO);
                u64::from(p0) * 10 + u64::from(p1)
            }
            3 => {
                let p0: u8 = unsafe { *ptr.add(i) }.wrapping_sub(ASCII_ZERO);
                let p1: u8 = unsafe { *ptr.add(i + 1) }.wrapping_sub(ASCII_ZERO);
                if (p0 > 9) | (p1 > 9) {
                    return None;
                }
                let p2: u8 = unsafe { *ptr.add(i + 2) }.wrapping_sub(ASCII_ZERO);
                u64::from(p0) * 100 + u64::from(p1) * 10 + u64::from(p2)
            }
            4..=PACKED_MAX_DIGITS => {
                let mut acc: u64 = 0;
                while i < len {
                    let d: u8 = unsafe { *ptr.add(i) }.wrapping_sub(ASCII_ZERO);
                    if d > 9 {
                        return None;
                    }
                    acc = acc * 10 + u64::from(d);
                    i += 1;
                }
                acc
            }
            _ => return None,
        };
        Some((major, minor, patch))
    }

    /// Attempts a single-pass unrolled scalar parse of a numeric `major.minor.patch` string into `(major << 42) | (minor << 21) | patch`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate version string slice.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Packed monotonic 64-bit semver key on fast-path hit, else `None`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn try_parse_packed_u64(version: &str) -> Option<u64> {
        let (major, minor, patch): (u64, u64, u64) = Self::try_parse_u64_parts(version)?;
        Some((major << PACKED_MAJOR_SHIFT) | (minor << PACKED_MINOR_SHIFT) | patch)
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
        let ptr: *const u8 = bytes.as_ptr();
        let d0: u8 = unsafe { *ptr }.wrapping_sub(ASCII_ZERO);
        if d0 > 9 {
            return Self::parse_slow(version);
        }
        let mut major: u32 = u32::from(d0);
        let mut i: usize;
        let b1: u8 = unsafe { *ptr.add(1) };
        if b1 == DOT_SEP {
            i = 2;
        } else {
            let d1: u8 = b1.wrapping_sub(ASCII_ZERO);
            if d1 > 9 {
                return Self::parse_slow(version);
            }
            major = major * 10 + u32::from(d1);
            let b2: u8 = unsafe { *ptr.add(2) };
            if b2 == DOT_SEP {
                i = 3;
            } else {
                let d2: u8 = b2.wrapping_sub(ASCII_ZERO);
                if d2 > 9 {
                    return Self::parse_slow(version);
                }
                major = major * 10 + u32::from(d2);
                i = 3;
                loop {
                    if i >= len {
                        return Self::parse_slow(version);
                    }
                    let b: u8 = unsafe { *ptr.add(i) };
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
            }
        }
        if i >= len {
            return Self::parse_slow(version);
        }
        let m0: u8 = unsafe { *ptr.add(i) }.wrapping_sub(ASCII_ZERO);
        if m0 > 9 {
            return Self::parse_slow(version);
        }
        let min_start: usize = i;
        let mut minor: u32 = u32::from(m0);
        if i + 2 < len {
            let mb1: u8 = unsafe { *ptr.add(i + 1) };
            if mb1 == DOT_SEP {
                i += 2;
            } else {
                let md1: u8 = mb1.wrapping_sub(ASCII_ZERO);
                if md1 > 9 {
                    return Self::parse_slow(version);
                }
                minor = minor * 10 + u32::from(md1);
                let mb2: u8 = unsafe { *ptr.add(i + 2) };
                if mb2 == DOT_SEP {
                    i += 3;
                } else {
                    let md2: u8 = mb2.wrapping_sub(ASCII_ZERO);
                    if md2 > 9 {
                        return Self::parse_slow(version);
                    }
                    minor = minor * 10 + u32::from(md2);
                    i += 3;
                    loop {
                        if i >= len {
                            return Self::parse_slow(version);
                        }
                        let b: u8 = unsafe { *ptr.add(i) };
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
                }
            }
        } else {
            return Self::parse_slow(version);
        }
        if i >= len {
            return Self::parse_slow(version);
        }
        let p0: u8 = unsafe { *ptr.add(i) }.wrapping_sub(ASCII_ZERO);
        if p0 > 9 {
            return Self::parse_slow(version);
        }
        let patch_start: usize = i;
        let mut patch: u32 = u32::from(p0);
        i += 1;
        let mut pre_release: Option<&'a str> = None;
        while i < len {
            let b: u8 = unsafe { *ptr.add(i) };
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
                    if unsafe { *ptr.add(scan) } == DOT_SEP {
                        last_dot = scan;
                        break;
                    }
                }
                if last_dot != 0 {
                    let tail_start: usize = last_dot + 1;
                    let mut dash: usize = tail_start;
                    while dash < len && unsafe { *ptr.add(dash) } != DASH_SEP {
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
    /// Compares two already-parsed [`Version`] values.
    ///
    /// # Arguments
    ///
    /// - `&Version<'_>` - First parsed version.
    /// - `&Version<'_>` - Second parsed version.
    ///
    /// # Returns
    ///
    /// - `Ordering` - Ordering between the two versions.
    #[inline(always)]
    fn cmp_parsed(v1: &Version<'_>, v2: &Version<'_>) -> Ordering {
        let mm1: u64 = v1.get_maj_min();
        let mm2: u64 = v2.get_maj_min();
        if mm1 != mm2 {
            return mm1.cmp(&mm2);
        }
        let p1: u32 = v1.get_patch();
        let p2: u32 = v2.get_patch();
        if p1 != p2 {
            return p1.cmp(&p2);
        }
        v1.get_pre_release().cmp(&v2.get_pre_release())
    }

    /// Returns whether `version` parses as a valid version string.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate version string.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `version` is syntactically valid.
    #[inline(always)]
    pub fn is_valid(version: &str) -> bool {
        Version::parse_fast(version).is_ok()
    }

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
        if let Some(p1) = Version::try_parse_packed_u64(version1) {
            if let Some(p2) = Version::try_parse_packed_u64(version2) {
                return Ok(match p1.cmp(&p2) {
                    Ordering::Greater => VersionLevel::Greater,
                    Ordering::Less => VersionLevel::Less,
                    Ordering::Equal => VersionLevel::Equal,
                });
            }
            let v1: Version<'_> = Version::from_packed_u64(p1);
            let v2: Version<'_> = match Version::parse_fast(version2) {
                Ok(v) => v,
                Err(tag) => return Err(Version::tag_to_error(tag)),
            };
            return Ok(match Self::cmp_parsed(&v1, &v2) {
                Ordering::Greater => VersionLevel::Greater,
                Ordering::Less => VersionLevel::Less,
                Ordering::Equal => VersionLevel::Equal,
            });
        }
        let v1: Version<'_> = match Version::parse_fast(version1) {
            Ok(v) => v,
            Err(tag) => return Err(Version::tag_to_error(tag)),
        };
        let v2: Version<'_> = match Version::parse_fast(version2) {
            Ok(v) => v,
            Err(tag) => return Err(Version::tag_to_error(tag)),
        };
        match Self::cmp_parsed(&v1, &v2) {
            Ordering::Greater => Ok(VersionLevel::Greater),
            Ordering::Less => Ok(VersionLevel::Less),
            Ordering::Equal => Ok(VersionLevel::Equal),
        }
    }

    /// Compares a pre-parsed `target` version against a pre-parsed `base` range bound.
    ///
    /// # Arguments
    ///
    /// - `&Version<'_>` - Pre-parsed candidate version.
    /// - `&Version<'_>` - Pre-parsed range base version.
    /// - `bool` - `true` for caret (`^`) semantics, `false` for tilde (`~`) semantics.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `target` satisfies the range bound.
    #[inline(always)]
    fn matches_parsed_against_base(
        target: &Version<'_>,
        base: &Version<'_>,
        is_caret: bool,
    ) -> bool {
        let t_mm: u64 = target.get_maj_min();
        let b_mm: u64 = base.get_maj_min();
        if is_caret {
            if (t_mm >> 32) != (b_mm >> 32) {
                return false;
            }
            if t_mm != b_mm {
                return t_mm > b_mm;
            }
        } else if t_mm != b_mm {
            return false;
        }
        let tp: u32 = target.get_patch();
        let bp: u32 = base.get_patch();
        if tp != bp {
            return tp > bp;
        }
        target.get_pre_release() >= base.get_pre_release()
    }

    /// Checks whether a pre-parsed `Version` satisfies a `^` or `~` range expression.
    ///
    /// # Arguments
    ///
    /// - `&Version<'_>` - Pre-parsed target version.
    /// - `&str` - The version range string starting with `^` or `~`.
    ///
    /// # Returns
    ///
    /// - `Result<bool, VersionError>` - Match result or parse/range error.
    #[inline(always)]
    fn matches_version_range_parsed(
        target: &Version<'_>,
        range: &str,
    ) -> Result<bool, VersionError> {
        let range_bytes: &[u8] = range.as_bytes();
        let first_byte: u8 = unsafe { *range_bytes.get_unchecked(0) };
        let base: Version<'_> = match Version::parse_fast(unsafe { range.get_unchecked(1..) }) {
            Ok(v) => v,
            Err(tag) => return Err(Version::tag_to_error(tag)),
        };
        Ok(Self::matches_parsed_against_base(
            target,
            &base,
            first_byte == CARET_BYTE,
        ))
    }

    /// Checks whether a pre-parsed `Version` satisfies a single comparator expression.
    ///
    /// # Arguments
    ///
    /// - `&Version<'_>` - Pre-parsed target version.
    /// - `&str` - Comparator expression (`^`, `~`, `>=`, `<=`, `>`, `<`, or `=`).
    ///
    /// # Returns
    ///
    /// - `Result<bool, VersionError>` - Match result or parse/range error.
    #[inline(always)]
    fn matches_comparator_parsed(
        target: &Version<'_>,
        comparator: &str,
    ) -> Result<bool, VersionError> {
        let bytes: &[u8] = comparator.as_bytes();
        if bytes.is_empty() {
            return Err(VersionError::InvalidRangeFormat);
        }
        match bytes[0] {
            CARET_BYTE | TILDE_BYTE => Self::matches_version_range_parsed(target, comparator),
            EQ_BYTE => {
                let rhs: Version<'_> =
                    Version::parse_fast(&comparator[1..]).map_err(Version::tag_to_error)?;
                Ok(Self::cmp_parsed(target, &rhs) == Ordering::Equal)
            }
            GT_BYTE => {
                if bytes.len() >= 2 && bytes[1] == EQ_BYTE {
                    let rhs: Version<'_> =
                        Version::parse_fast(&comparator[2..]).map_err(Version::tag_to_error)?;
                    Ok(Self::cmp_parsed(target, &rhs) != Ordering::Less)
                } else {
                    let rhs: Version<'_> =
                        Version::parse_fast(&comparator[1..]).map_err(Version::tag_to_error)?;
                    Ok(Self::cmp_parsed(target, &rhs) == Ordering::Greater)
                }
            }
            LT_BYTE => {
                if bytes.len() >= 2 && bytes[1] == EQ_BYTE {
                    let rhs: Version<'_> =
                        Version::parse_fast(&comparator[2..]).map_err(Version::tag_to_error)?;
                    Ok(Self::cmp_parsed(target, &rhs) != Ordering::Greater)
                } else {
                    let rhs: Version<'_> =
                        Version::parse_fast(&comparator[1..]).map_err(Version::tag_to_error)?;
                    Ok(Self::cmp_parsed(target, &rhs) == Ordering::Less)
                }
            }
            _ => Err(VersionError::InvalidRangeFormat),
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
        if let Some(t) = Version::try_parse_packed_u64(version) {
            if let Some(b) = Version::try_parse_packed_u64(unsafe { range.get_unchecked(1..) }) {
                if first_byte == CARET_BYTE {
                    return Ok((t >> PACKED_MAJOR_SHIFT) == (b >> PACKED_MAJOR_SHIFT) && t >= b);
                }
                return Ok((t >> PACKED_MINOR_SHIFT) == (b >> PACKED_MINOR_SHIFT) && t >= b);
            }
            let target: Version<'_> = Version::from_packed_u64(t);
            return Self::matches_version_range_parsed(&target, range);
        }
        let target: Version<'_> = match Version::parse_fast(version) {
            Ok(v) => v,
            Err(tag) => return Err(Version::tag_to_error(tag)),
        };
        Self::matches_version_range_parsed(&target, range)
    }

    /// Evaluates a slice of version strings against a `^` or `~` range into reusable `out`, parsing `range` once.
    ///
    /// Uses a single-word packed 64-bit numeric fast path for standard 3-part versions and falls back
    /// seamlessly to full `Version` parsing for pre-release or non-standard versions.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Candidate version strings to evaluate.
    /// - `&str` - Version range expression starting with `^` or `~`.
    /// - `&mut Vec<bool>` - Reusable destination vector cleared and populated in input order.
    ///
    /// # Returns
    ///
    /// - `Result<(), VersionError>` - `Ok(())` when `range` and all candidate versions are valid.
    #[inline]
    pub fn matches_range_batch_into<S>(
        versions: &[S],
        range: &str,
        out: &mut Vec<bool>,
    ) -> Result<(), VersionError>
    where
        S: AsRef<str>,
    {
        out.clear();
        let range_bytes: &[u8] = range.as_bytes();
        if range_bytes.is_empty() {
            return Err(VersionError::InvalidRangeFormat);
        }
        let first_byte: u8 = unsafe { *range_bytes.get_unchecked(0) };
        if first_byte != CARET_BYTE && first_byte != TILDE_BYTE {
            return Err(VersionError::InvalidRangeFormat);
        }
        let is_caret: bool = first_byte == CARET_BYTE;
        let range_body: &str = unsafe { range.get_unchecked(1..) };
        let base_packed: Option<u64> = Version::try_parse_packed_u64(range_body);
        let mut base_parsed: Option<Version<'_>> = if base_packed.is_none() {
            Some(Version::parse_fast(range_body).map_err(Version::tag_to_error)?)
        } else {
            None
        };
        let len: usize = versions.len();
        if len == 0 {
            return Ok(());
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        if let Some(b) = base_packed {
            let shift: u32 = if is_caret {
                PACKED_MAJOR_SHIFT
            } else {
                PACKED_MINOR_SHIFT
            };
            let b_prefix: u64 = b >> shift;
            let mut i: usize = 0;
            while i + 4 <= len {
                let s0: &str = unsafe { versions.get_unchecked(i) }.as_ref();
                let s1: &str = unsafe { versions.get_unchecked(i + 1) }.as_ref();
                let s2: &str = unsafe { versions.get_unchecked(i + 2) }.as_ref();
                let s3: &str = unsafe { versions.get_unchecked(i + 3) }.as_ref();
                if let (Some(t0), Some(t1), Some(t2), Some(t3)) = (
                    Version::try_parse_packed_u64(s0),
                    Version::try_parse_packed_u64(s1),
                    Version::try_parse_packed_u64(s2),
                    Version::try_parse_packed_u64(s3),
                ) {
                    unsafe {
                        *dst.add(i) = ((t0 >> shift) == b_prefix) & (t0 >= b);
                        *dst.add(i + 1) = ((t1 >> shift) == b_prefix) & (t1 >= b);
                        *dst.add(i + 2) = ((t2 >> shift) == b_prefix) & (t2 >= b);
                        *dst.add(i + 3) = ((t3 >> shift) == b_prefix) & (t3 >= b);
                    }
                    i += 4;
                    continue;
                }
                let base_ref: &Version<'_> = match base_parsed {
                    Some(ref v) => v,
                    None => {
                        let parsed: Version<'_> =
                            Version::parse_fast(range_body).map_err(Version::tag_to_error)?;
                        base_parsed.insert(parsed)
                    }
                };
                let mut lane: usize = 0;
                while lane < 4 {
                    let ver: &str = unsafe { versions.get_unchecked(i + lane) }.as_ref();
                    let matched: bool = if let Some(t) = Version::try_parse_packed_u64(ver) {
                        ((t >> shift) == b_prefix) & (t >= b)
                    } else {
                        let target: Version<'_> =
                            Version::parse_fast(ver).map_err(Version::tag_to_error)?;
                        Self::matches_parsed_against_base(&target, base_ref, is_caret)
                    };
                    unsafe {
                        *dst.add(i + lane) = matched;
                    }
                    lane += 1;
                }
                i += 4;
            }
            while i < len {
                let ver: &str = unsafe { versions.get_unchecked(i) }.as_ref();
                let matched: bool = if let Some(t) = Version::try_parse_packed_u64(ver) {
                    ((t >> shift) == b_prefix) & (t >= b)
                } else {
                    let base_ref: &Version<'_> = match base_parsed {
                        Some(ref v) => v,
                        None => {
                            let parsed: Version<'_> =
                                Version::parse_fast(range_body).map_err(Version::tag_to_error)?;
                            base_parsed.insert(parsed)
                        }
                    };
                    let target: Version<'_> =
                        Version::parse_fast(ver).map_err(Version::tag_to_error)?;
                    Self::matches_parsed_against_base(&target, base_ref, is_caret)
                };
                unsafe {
                    *dst.add(i) = matched;
                }
                i += 1;
            }
        } else {
            let base_ref: &Version<'_> = unsafe { base_parsed.as_ref().unwrap_unchecked() };
            let mut i: usize = 0;
            while i < len {
                let ver: &str = unsafe { versions.get_unchecked(i) }.as_ref();
                let target: Version<'_> =
                    Version::parse_fast(ver).map_err(Version::tag_to_error)?;
                unsafe {
                    *dst.add(i) = Self::matches_parsed_against_base(&target, base_ref, is_caret);
                }
                i += 1;
            }
        }
        unsafe {
            out.set_len(len);
        }
        Ok(())
    }

    /// Evaluates a single comparator against a packed 64-bit numeric target version when the RHS also packs.
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed `(major << 42) | (minor << 21) | patch` target version key.
    /// - `&str` - Comparator expression (`^`, `~`, `>=`, `<=`, `>`, `<`, or `=`).
    ///
    /// # Returns
    ///
    /// - `Option<bool>` - Match result on fast-path hit, or `None` to delegate to full `Version` parsing.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn matches_comparator_packed_u64(t: u64, comparator: &str) -> Option<bool> {
        let bytes: &[u8] = comparator.as_bytes();
        if bytes.len() < 6 {
            return None;
        }
        let b0: u8 = unsafe { *bytes.get_unchecked(0) };
        let (op, skip): (u8, usize) = match b0 {
            CARET_BYTE => (0, 1),
            TILDE_BYTE => (1, 1),
            EQ_BYTE => (2, 1),
            GT_BYTE => {
                if unsafe { *bytes.get_unchecked(1) } == EQ_BYTE {
                    (3, 2)
                } else {
                    (4, 1)
                }
            }
            LT_BYTE => {
                if unsafe { *bytes.get_unchecked(1) } == EQ_BYTE {
                    (5, 2)
                } else {
                    (6, 1)
                }
            }
            _ => return None,
        };
        let b: u64 = Version::try_parse_packed_u64(unsafe { comparator.get_unchecked(skip..) })?;
        match op {
            0 => Some((t >> PACKED_MAJOR_SHIFT) == (b >> PACKED_MAJOR_SHIFT) && t >= b),
            1 => Some((t >> PACKED_MINOR_SHIFT) == (b >> PACKED_MINOR_SHIFT) && t >= b),
            2 => Some(t == b),
            3 => Some(t >= b),
            4 => Some(t > b),
            5 => Some(t <= b),
            _ => Some(t < b),
        }
    }

    /// Checks whether a version satisfies a comparator (`^`, `~`, `>=`, `<=`, `>`, `<`, or `=`).
    ///
    /// # Arguments
    ///
    /// - `&str` - Version string to test.
    /// - `&str` - Comparator expression.
    ///
    /// # Returns
    ///
    /// - `Result<bool, VersionError>` - Match result or parse/range error.
    #[inline]
    pub fn matches_comparator(version: &str, comparator: &str) -> Result<bool, VersionError> {
        let bytes: &[u8] = comparator.as_bytes();
        if bytes.is_empty() {
            return Err(VersionError::InvalidRangeFormat);
        }
        let b0: u8 = unsafe { *bytes.get_unchecked(0) };
        let (op, skip): (u8, usize) = match b0 {
            CARET_BYTE => (0, 1),
            TILDE_BYTE => (1, 1),
            EQ_BYTE => (2, 1),
            GT_BYTE => {
                if bytes.len() >= 2 && unsafe { *bytes.get_unchecked(1) } == EQ_BYTE {
                    (3, 2)
                } else {
                    (4, 1)
                }
            }
            LT_BYTE => {
                if bytes.len() >= 2 && unsafe { *bytes.get_unchecked(1) } == EQ_BYTE {
                    (5, 2)
                } else {
                    (6, 1)
                }
            }
            _ => return Err(VersionError::InvalidRangeFormat),
        };
        if let Some(t) = Version::try_parse_packed_u64(version) {
            if let Some(b) =
                Version::try_parse_packed_u64(unsafe { comparator.get_unchecked(skip..) })
            {
                let matched: bool = match op {
                    0 => (t >> PACKED_MAJOR_SHIFT) == (b >> PACKED_MAJOR_SHIFT) && t >= b,
                    1 => (t >> PACKED_MINOR_SHIFT) == (b >> PACKED_MINOR_SHIFT) && t >= b,
                    2 => t == b,
                    3 => t >= b,
                    4 => t > b,
                    5 => t <= b,
                    _ => t < b,
                };
                return Ok(matched);
            }
            let target: Version<'_> = Version::from_packed_u64(t);
            return Self::matches_comparator_parsed(&target, comparator);
        }
        let target: Version<'_> = Version::parse_fast(version).map_err(Version::tag_to_error)?;
        Self::matches_comparator_parsed(&target, comparator)
    }

    /// Checks whether `version` satisfies every comparator in `comparators`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Version string to test.
    /// - `&[&str]` - Slice of comparator expressions (`^`, `~`, `>=`, `<=`, `>`, `<`, `=`).
    ///
    /// # Returns
    ///
    /// - `Result<bool, VersionError>` - `Ok(true)` when all comparators match, or the first error.
    #[inline]
    pub fn satisfies_all(version: &str, comparators: &[&str]) -> Result<bool, VersionError> {
        if comparators.is_empty() {
            return Ok(true);
        }
        if let Some(t) = Version::try_parse_packed_u64(version) {
            for &comparator in comparators {
                if let Some(matched) = Self::matches_comparator_packed_u64(t, comparator) {
                    if !matched {
                        return Ok(false);
                    }
                    continue;
                }
                let target: Version<'_> = Version::from_packed_u64(t);
                if !Self::matches_comparator_parsed(&target, comparator)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        let target: Version<'_> = Version::parse_fast(version).map_err(Version::tag_to_error)?;
        for &comparator in comparators {
            if !Self::matches_comparator_parsed(&target, comparator)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Packs `(major, minor, patch)` directly with `idx` (`< 65_536`) into one sortable `u64` when all components fit in `u16`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate version string slice.
    /// - `usize` - Original slice index (`< 65_536`).
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Monotonic `(major << 48) | (minor << 32) | (patch << 16) | idx`, or `None`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn try_pack_u48_with_idx(version: &str, idx: usize) -> Option<u64> {
        let (maj, min, pat): (u64, u64, u64) = Version::try_parse_u64_parts(version)?;
        let hi: u64 = (maj | pat) | min;
        if (hi >> 16) != 0 {
            return None;
        }
        Some((maj << 48) | (min << 32) | (pat << 16) | (idx as u64))
    }

    /// Executes one branchless 8-bit LSD radix scatter pass from `src` into `dst` using `counts` up to `limit`.
    ///
    /// # Arguments
    ///
    /// - `&[u64]` - Source packed keys slice.
    /// - `&mut [u64]` - Equal-length destination slice.
    /// - `&[u16; 256]` - Exact byte-lane histogram for `shift`.
    /// - `u32` - Bit shift (`16`, `24`, `32`, `40`, `48`, or `56`) selecting the key byte.
    /// - `usize` - Exclusive upper bound on active bucket indices (`1..=256`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn lsd_scatter_pass(
        src: &[u64],
        dst: &mut [u64],
        counts: &[u16; 256],
        shift: u32,
        limit: usize,
    ) {
        let mut cursors: [MaybeUninit<u16>; 256] = [MaybeUninit::uninit(); 256];
        let cur_ptr: *mut u16 = cursors.as_mut_ptr().cast::<u16>();
        let mut sum: u32 = 0;
        let mut c_idx: usize = 0;
        while c_idx < limit {
            unsafe {
                *cur_ptr.add(c_idx) = sum as u16;
                sum += u32::from(*counts.get_unchecked(c_idx));
            }
            c_idx += 1;
        }
        let len: usize = src.len();
        let src_ptr: *const u64 = src.as_ptr();
        let dst_ptr: *mut u64 = dst.as_mut_ptr();
        let mut i: usize = 0;
        while i + 2 <= len {
            unsafe {
                let v0: u64 = *src_ptr.add(i);
                let v1: u64 = *src_ptr.add(i + 1);
                let b0: usize = ((v0 >> shift) & 0xFF) as usize;
                let s0: *mut u16 = cur_ptr.add(b0);
                let p0: usize = usize::from(*s0);
                *s0 = (p0 + 1) as u16;
                *dst_ptr.add(p0) = v0;
                let b1: usize = ((v1 >> shift) & 0xFF) as usize;
                let s1: *mut u16 = cur_ptr.add(b1);
                let p1: usize = usize::from(*s1);
                *s1 = (p1 + 1) as u16;
                *dst_ptr.add(p1) = v1;
            }
            i += 2;
        }
        if i < len {
            unsafe {
                let v: u64 = *src_ptr.add(i);
                let b: usize = ((v >> shift) & 0xFF) as usize;
                let s: *mut u16 = cur_ptr.add(b);
                let p: usize = usize::from(*s);
                *s = (p + 1) as u16;
                *dst_ptr.add(p) = v;
            }
        }
    }

    /// Sorts packed `(key48 << 16) | idx` entries via branchless 8-bit LSD radix passes over varying key bytes.
    ///
    /// Uses precomputed low-byte histograms `(c_pat, c_min, c_maj)` collected during parsing to avoid extra
    /// histogram read passes for common `< 256` semver components, bounds prefix sums by `or_keys`, and skips
    /// any byte lane whose bits do not vary.
    ///
    /// # Arguments
    ///
    /// - `&mut [u64]` - Primary packed buffer (`len <= 65_535`).
    /// - `&mut [u64]` - Equal-length ping-pong scratch buffer.
    /// - `(u64, u64)` - `(diff_keys, or_keys)` bitmasks over all packed keys.
    /// - `(&[u16; 256], &[u16; 256], &[u16; 256])` - Precomputed `(c_pat, c_min, c_maj)` histograms.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if final sorted keys reside in `dst`, `false` if they reside in `src`.
    #[inline]
    fn lsd_radix_sort_u64(
        src: &mut [u64],
        dst: &mut [u64],
        masks: (u64, u64),
        pre_counts: (&[u16; 256], &[u16; 256], &[u16; 256]),
    ) -> bool {
        let (diff_keys, or_keys): (u64, u64) = masks;
        let (c_pat, c_min, c_maj): (&[u16; 256], &[u16; 256], &[u16; 256]) = pre_counts;
        let len: usize = src.len();
        let mut in_dst: bool = false;
        let mut pass_idx: usize = 0;
        while pass_idx < 6 {
            let shift: u32 = 16 + (pass_idx as u32) * 8;
            if ((diff_keys >> shift) & 0xFF) != 0 {
                let limit: usize = (((or_keys >> shift) & 0xFF) as usize) + 1;
                let mut local_counts: [u16; 256] = [0u16; 256];
                let counts: &[u16; 256] = match pass_idx {
                    0 => c_pat,
                    2 => c_min,
                    4 => c_maj,
                    _ => {
                        let cur_in: &[u64] = if in_dst { dst } else { src };
                        let mut i: usize = 0;
                        while i < len {
                            let b: usize =
                                ((unsafe { *cur_in.get_unchecked(i) } >> shift) & 0xFF) as usize;
                            unsafe {
                                *local_counts.get_unchecked_mut(b) += 1;
                            }
                            i += 1;
                        }
                        &local_counts
                    }
                };
                if in_dst {
                    Self::lsd_scatter_pass(dst, src, counts, shift, limit);
                } else {
                    Self::lsd_scatter_pass(src, dst, counts, shift, limit);
                }
                in_dst = !in_dst;
            }
            pass_idx += 1;
        }
        in_dst
    }

    /// Applies the permutation stored in the low 16 bits of sorted `packed` keys to `versions` via single-touch cycle moves.
    ///
    /// Uses `u64::MAX` as a visited sentinel (impossible for any `idx < 65_535`), touching each `versions[i]`
    /// and `packed[i]` exactly once instead of double-moving via `swap` or chasing visited chains.
    ///
    /// # Arguments
    ///
    /// - `&mut [T]` - Target slice reordered in place.
    /// - `&mut [u64]` - Sorted packed `(key48 << 16) | original_index` slice of length `versions.len()`.
    #[inline]
    fn permute_from_packed_u64<T>(versions: &mut [T], packed: &mut [u64]) {
        let len: usize = versions.len();
        let v_ptr: *mut T = versions.as_mut_ptr();
        let mut i: usize = 0;
        while i < len {
            let p: u64 = unsafe { *packed.get_unchecked(i) };
            if p == u64::MAX {
                i += 1;
                continue;
            }
            let mut src: usize = (p & 0xFFFF) as usize;
            if src == i {
                unsafe {
                    *packed.get_unchecked_mut(i) = u64::MAX;
                }
                i += 1;
                continue;
            }
            unsafe {
                let saved: T = read(v_ptr.add(i));
                let mut dst: usize = i;
                loop {
                    *packed.get_unchecked_mut(dst) = u64::MAX;
                    if src == i {
                        write(v_ptr.add(dst), saved);
                        break;
                    }
                    write(v_ptr.add(dst), read(v_ptr.add(src)));
                    dst = src;
                    src = (*packed.get_unchecked(dst) & 0xFFFF) as usize;
                }
            }
            i += 1;
        }
    }

    /// Sorts single-word `(key48 << 16) | idx` entries and applies the resulting permutation to `versions` in place.
    ///
    /// # Arguments
    ///
    /// - `&mut [T]` - Target slice reordered in place.
    /// - `&mut [u64]` - Packed `(key48 << 16) | original_index` scratch slice of length `versions.len()`.
    #[inline]
    fn sort_and_permute_u64<T>(versions: &mut [T], packed: &mut [u64]) {
        packed.sort_unstable();
        Self::permute_from_packed_u64(versions, packed);
    }

    /// Sorts a slice of version strings in ascending semantic order, parsing each version once.
    ///
    /// Uses a zero-allocation stack `[u64; 128]` single-word `(key48 << 16) | idx` fast path for up to
    /// 128 numeric 3-part semver items (`major/minor/patch <= 65_535`), and a zero-allocation TLS-backed
    /// fused-histogram 8-bit LSD radix sort over packed `u64` keys for `129..=65_535` items.
    ///
    /// # Arguments
    ///
    /// - `&mut [T]` - Mutable slice of version string items to sort in place.
    ///
    /// # Returns
    ///
    /// - `Result<(), VersionError>` - `Ok(())` when all items parsed cleanly and were sorted.
    pub fn sort_versions<T>(versions: &mut [T]) -> Result<(), VersionError>
    where
        T: AsRef<str>,
    {
        let len: usize = versions.len();
        if len <= 64 {
            let mut stack: [MaybeUninit<u64>; 64] = [MaybeUninit::uninit(); 64];
            let mut all_packed: bool = true;
            let mut already_sorted: bool = true;
            let mut prev_key: u64 = 0;
            let mut idx: usize = 0;
            while idx < len {
                if let Some(word) = Self::try_pack_u48_with_idx(
                    unsafe { versions.get_unchecked(idx) }.as_ref(),
                    idx,
                ) {
                    let key48: u64 = word >> 16;
                    already_sorted &= key48 >= prev_key;
                    prev_key = key48;
                    unsafe {
                        stack.get_unchecked_mut(idx).write(word);
                    }
                    idx += 1;
                } else {
                    all_packed = false;
                    break;
                }
            }
            if all_packed {
                if already_sorted {
                    return Ok(());
                }
                let slice: &mut [u64] =
                    unsafe { from_raw_parts_mut(stack.as_mut_ptr().cast::<u64>(), len) };
                Self::sort_and_permute_u64(versions, slice);
                return Ok(());
            }
        } else if len <= 65_535
            && Version::try_parse_u64_parts(unsafe { versions.get_unchecked(0) }.as_ref())
                .is_some_and(|(maj, min, pat): (u64, u64, u64)| (((maj | pat) | min) >> 16) == 0)
        {
            let done: bool = SORT_RADIX_SCRATCH.with(|cell: &UnsafeCell<(Vec<u64>, Vec<u64>)>| {
                let (packed, scratch): &mut (Vec<u64>, Vec<u64>) = unsafe { &mut *cell.get() };
                packed.clear();
                if packed.capacity() < len {
                    packed.reserve(len);
                }
                let mut c_pat: [u16; 256] = [0u16; 256];
                let mut c_min: [u16; 256] = [0u16; 256];
                let mut c_maj: [u16; 256] = [0u16; 256];
                let mut all_packed: bool = true;
                let mut already_sorted: bool = true;
                let mut prev_key: u64 = 0;
                let mut or_keys: u64 = 0;
                let mut and_keys: u64 = u64::MAX;
                let dst: *mut u64 = packed.as_mut_ptr();
                let mut idx: usize = 0;
                while idx < len {
                    if let Some((maj, min, pat)) = Version::try_parse_u64_parts(
                        unsafe { versions.get_unchecked(idx) }.as_ref(),
                    ) && (((maj | pat) | min) >> 16) == 0
                    {
                        let key48: u64 = (maj << 32) | (min << 16) | pat;
                        let word: u64 = (key48 << 16) | (idx as u64);
                        already_sorted &= key48 >= prev_key;
                        prev_key = key48;
                        or_keys |= word;
                        and_keys &= word;
                        unsafe {
                            *c_pat.get_unchecked_mut((pat & 0xFF) as usize) += 1;
                            *c_min.get_unchecked_mut((min & 0xFF) as usize) += 1;
                            *c_maj.get_unchecked_mut((maj & 0xFF) as usize) += 1;
                            dst.add(idx).write(word);
                        }
                        idx += 1;
                    } else {
                        all_packed = false;
                        break;
                    }
                }
                if !all_packed {
                    return false;
                }
                if already_sorted {
                    return true;
                }
                unsafe {
                    packed.set_len(len);
                }
                if scratch.capacity() < len {
                    scratch.clear();
                    scratch.reserve(len);
                }
                let scratch_slice: &mut [u64] =
                    unsafe { from_raw_parts_mut(scratch.as_mut_ptr(), len) };
                let diff_keys: u64 = (or_keys ^ and_keys) & !0xFFFF;
                let in_dst: bool = Self::lsd_radix_sort_u64(
                    packed.as_mut_slice(),
                    scratch_slice,
                    (diff_keys, or_keys),
                    (&c_pat, &c_min, &c_maj),
                );
                let sorted: &mut [u64] = if in_dst {
                    scratch_slice
                } else {
                    packed.as_mut_slice()
                };
                Self::permute_from_packed_u64(versions, sorted);
                true
            });
            if done {
                return Ok(());
            }
        }
        let mut indexed: Vec<(Version<'_>, usize)> = Vec::with_capacity(len);
        for (idx, item) in versions.iter().enumerate() {
            let parsed: Version<'_> =
                Version::parse_fast(item.as_ref()).map_err(Version::tag_to_error)?;
            indexed.push((parsed, idx));
        }
        indexed.sort_by(|a: &(Version<'_>, usize), b: &(Version<'_>, usize)| {
            Self::cmp_parsed(&a.0, &b.0)
        });
        SORT_RADIX_SCRATCH.with(|cell: &UnsafeCell<(Vec<u64>, Vec<u64>)>| {
            let (perm, _): &mut (Vec<u64>, Vec<u64>) = unsafe { &mut *cell.get() };
            perm.clear();
            perm.extend(
                indexed
                    .into_iter()
                    .map(|entry: (Version<'_>, usize)| entry.1 as u64),
            );
        });
        SORT_RADIX_SCRATCH.with(|cell: &UnsafeCell<(Vec<u64>, Vec<u64>)>| {
            let (perm, _): &mut (Vec<u64>, Vec<u64>) = unsafe { &mut *cell.get() };
            let v_ptr: *mut T = versions.as_mut_ptr();
            let mut i: usize = 0;
            while i < len {
                let p: u64 = unsafe { *perm.get_unchecked(i) };
                if p == u64::MAX {
                    i += 1;
                    continue;
                }
                let mut src: usize = p as usize;
                if src == i {
                    unsafe {
                        *perm.get_unchecked_mut(i) = u64::MAX;
                    }
                    i += 1;
                    continue;
                }
                unsafe {
                    let saved: T = read(v_ptr.add(i));
                    let mut dst: usize = i;
                    loop {
                        *perm.get_unchecked_mut(dst) = u64::MAX;
                        if src == i {
                            write(v_ptr.add(dst), saved);
                            break;
                        }
                        write(v_ptr.add(dst), read(v_ptr.add(src)));
                        dst = src;
                        src = *perm.get_unchecked(dst) as usize;
                    }
                }
                i += 1;
            }
        });
        Ok(())
    }

    /// Sorts a slice of version strings in place in ascending semantic order using packed `u64` radix sorting.
    ///
    /// # Arguments
    ///
    /// - `&mut [T]` - Mutable slice of version string items to sort in place.
    ///
    /// # Returns
    ///
    /// - `Result<(), VersionError>` - `Ok(())` when all items parsed cleanly and were sorted.
    #[inline(always)]
    pub fn sort_versions_in_place<T>(versions: &mut [T]) -> Result<(), VersionError>
    where
        T: AsRef<str>,
    {
        Self::sort_versions(versions)
    }
}
