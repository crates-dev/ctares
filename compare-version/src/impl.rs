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

    /// Attempts a single-pass branch-minimal parse of a numeric `major.minor.patch` string into `(major << 42) | (minor << 21) | patch`.
    ///
    /// Uses a direct 5-byte fast path for `"X.Y.Z"` and a tight scalar pass for longer numeric versions,
    /// returning `None` for pre-release versions, non-3-part strings, components exceeding 6 digits, or invalid syntax.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate version string slice.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Packed monotonic 64-bit semver key on fast-path hit, else `None`.
    #[inline(always)]
    pub(crate) fn try_parse_packed_u64(version: &str) -> Option<u64> {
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
                return Some(
                    (u64::from(b0) << PACKED_MAJOR_SHIFT)
                        | (u64::from(b2) << PACKED_MINOR_SHIFT)
                        | u64::from(b4),
                );
            }
            return None;
        }
        let d0: u8 = unsafe { *ptr }.wrapping_sub(ASCII_ZERO);
        if d0 > 9 {
            return None;
        }
        let mut major: u64 = u64::from(d0);
        let mut i: usize = 1;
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
        if i >= len {
            return None;
        }
        let m0: u8 = unsafe { *ptr.add(i) }.wrapping_sub(ASCII_ZERO);
        if m0 > 9 {
            return None;
        }
        let min_start: usize = i;
        let mut minor: u64 = u64::from(m0);
        i += 1;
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
        let patch_len: usize = len - i;
        if patch_len == 0 || patch_len > PACKED_MAX_DIGITS {
            return None;
        }
        let mut patch: u64 = 0;
        while i < len {
            let d: u8 = unsafe { *ptr.add(i) }.wrapping_sub(ASCII_ZERO);
            if d > 9 {
                return None;
            }
            patch = patch * 10 + u64::from(d);
            i += 1;
        }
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
        Version::try_parse_packed_u64(version).is_some() || Version::parse_fast(version).is_ok()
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
        if let (Some(p1), Some(p2)) = (
            Version::try_parse_packed_u64(version1),
            Version::try_parse_packed_u64(version2),
        ) {
            return Ok(match p1.cmp(&p2) {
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
        if let (Some(t), Some(b)) = (
            Version::try_parse_packed_u64(version),
            Version::try_parse_packed_u64(unsafe { range.get_unchecked(1..) }),
        ) {
            if first_byte == CARET_BYTE {
                return Ok((t >> PACKED_MAJOR_SHIFT) == (b >> PACKED_MAJOR_SHIFT) && t >= b);
            }
            return Ok((t >> PACKED_MINOR_SHIFT) == (b >> PACKED_MINOR_SHIFT) && t >= b);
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
        let base_parsed: Version<'_> =
            Version::parse_fast(range_body).map_err(Version::tag_to_error)?;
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
            while i < len {
                let ver: &str = unsafe { versions.get_unchecked(i) }.as_ref();
                let matched: bool = if let Some(t) = Version::try_parse_packed_u64(ver) {
                    (t >> shift) == b_prefix && t >= b
                } else {
                    let target: Version<'_> =
                        Version::parse_fast(ver).map_err(Version::tag_to_error)?;
                    Self::matches_parsed_against_base(&target, &base_parsed, is_caret)
                };
                unsafe {
                    *dst.add(i) = matched;
                }
                i += 1;
            }
        } else {
            let mut i: usize = 0;
            while i < len {
                let ver: &str = unsafe { versions.get_unchecked(i) }.as_ref();
                let target: Version<'_> =
                    Version::parse_fast(ver).map_err(Version::tag_to_error)?;
                unsafe {
                    *dst.add(i) =
                        Self::matches_parsed_against_base(&target, &base_parsed, is_caret);
                }
                i += 1;
            }
        }
        unsafe {
            out.set_len(len);
        }
        Ok(())
    }

    /// Evaluates a single comparator against a packed 64-bit numeric semver key when RHS also fits in packed form.
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed target version key `(major << 42) | (minor << 21) | patch`.
    /// - `&str` - Comparator expression (`^`, `~`, `>=`, `<=`, `>`, `<`, or `=`).
    ///
    /// # Returns
    ///
    /// - `Option<bool>` - Match result on packed fast-path hit, or `None` to fall back to general parsing.
    #[inline(always)]
    fn matches_comparator_packed(target: u64, comparator: &str) -> Option<bool> {
        let bytes: &[u8] = comparator.as_bytes();
        if bytes.is_empty() {
            return None;
        }
        match bytes[0] {
            CARET_BYTE => {
                let rhs: u64 =
                    Version::try_parse_packed_u64(unsafe { comparator.get_unchecked(1..) })?;
                Some((target >> PACKED_MAJOR_SHIFT) == (rhs >> PACKED_MAJOR_SHIFT) && target >= rhs)
            }
            TILDE_BYTE => {
                let rhs: u64 =
                    Version::try_parse_packed_u64(unsafe { comparator.get_unchecked(1..) })?;
                Some((target >> PACKED_MINOR_SHIFT) == (rhs >> PACKED_MINOR_SHIFT) && target >= rhs)
            }
            EQ_BYTE => {
                let rhs: u64 =
                    Version::try_parse_packed_u64(unsafe { comparator.get_unchecked(1..) })?;
                Some(target == rhs)
            }
            GT_BYTE => {
                if bytes.len() >= 2 && bytes[1] == EQ_BYTE {
                    let rhs: u64 =
                        Version::try_parse_packed_u64(unsafe { comparator.get_unchecked(2..) })?;
                    Some(target >= rhs)
                } else {
                    let rhs: u64 =
                        Version::try_parse_packed_u64(unsafe { comparator.get_unchecked(1..) })?;
                    Some(target > rhs)
                }
            }
            LT_BYTE => {
                if bytes.len() >= 2 && bytes[1] == EQ_BYTE {
                    let rhs: u64 =
                        Version::try_parse_packed_u64(unsafe { comparator.get_unchecked(2..) })?;
                    Some(target <= rhs)
                } else {
                    let rhs: u64 =
                        Version::try_parse_packed_u64(unsafe { comparator.get_unchecked(1..) })?;
                    Some(target < rhs)
                }
            }
            _ => None,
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
        if let Some(t_packed) = Version::try_parse_packed_u64(version)
            && let Some(matched) = Self::matches_comparator_packed(t_packed, comparator)
        {
            return Ok(matched);
        }
        let bytes: &[u8] = comparator.as_bytes();
        if bytes.is_empty() {
            return Err(VersionError::InvalidRangeFormat);
        }
        let first: u8 = bytes[0];
        if first != CARET_BYTE
            && first != TILDE_BYTE
            && first != EQ_BYTE
            && first != GT_BYTE
            && first != LT_BYTE
        {
            return Err(VersionError::InvalidRangeFormat);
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
        if let Some(t_packed) = Version::try_parse_packed_u64(version) {
            for (idx, &comparator) in comparators.iter().enumerate() {
                match Self::matches_comparator_packed(t_packed, comparator) {
                    Some(true) => {}
                    Some(false) => return Ok(false),
                    None => {
                        let target: Version<'_> =
                            Version::parse_fast(version).map_err(Version::tag_to_error)?;
                        for &rest_comp in &comparators[idx..] {
                            if !Self::matches_comparator_parsed(&target, rest_comp)? {
                                return Ok(false);
                            }
                        }
                        return Ok(true);
                    }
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

    /// Packs a `(major << 42) | (minor << 21) | patch` key and `idx` (`< 65_536`) into one sortable `u64` when all components fit in `u16`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate version string slice.
    /// - `usize` - Original slice index (`< 65_536`).
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Monotonic `(major << 48) | (minor << 32) | (patch << 16) | idx`, or `None`.
    #[inline(always)]
    fn try_pack_u48_with_idx(version: &str, idx: usize) -> Option<u64> {
        let key: u64 = Version::try_parse_packed_u64(version)?;
        let maj: u64 = key >> PACKED_MAJOR_SHIFT;
        let min: u64 = (key >> PACKED_MINOR_SHIFT) & 0x1F_FFFF;
        let pat: u64 = key & 0x1F_FFFF;
        let hi: u64 = (maj | pat) | min;
        if (hi >> 16) != 0 {
            return None;
        }
        Some((maj << 48) | (min << 32) | (pat << 16) | (idx as u64))
    }

    /// Performs adaptive 8-bit LSD radix sort over packed `(key48 << 16) | idx` entries, skipping unchanged byte lanes.
    ///
    /// # Arguments
    ///
    /// - `&mut [u64]` - Source packed keys buffer of length `>= 1`.
    /// - `&mut [u64]` - Equal-length ping-pong scratch buffer.
    /// - `u64` - Bitwise XOR of OR-mask and AND-mask over all packed keys (`or_keys ^ and_keys`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the final sorted keys reside in `scratch`, `false` when they reside in `packed`.
    #[inline]
    fn radix_sort_u64_keys(packed: &mut [u64], scratch: &mut [u64], diff_keys: u64) -> bool {
        let len: usize = packed.len();
        let mut in_scratch: bool = false;
        let shifts: [u32; 6] = [16, 24, 32, 40, 48, 56];
        let mut s_idx: usize = 0;
        while s_idx < 6 {
            let shift: u32 = shifts[s_idx];
            if ((diff_keys >> shift) & 0xFF) != 0 {
                let (src, dst): (&[u64], &mut [u64]) = if in_scratch {
                    (&*scratch, &mut *packed)
                } else {
                    (&*packed, &mut *scratch)
                };
                let mut counts: [u32; 256] = [0u32; 256];
                let mut i: usize = 0;
                while i < len {
                    let b: usize = ((unsafe { *src.get_unchecked(i) } >> shift) & 0xFF) as usize;
                    unsafe {
                        *counts.get_unchecked_mut(b) += 1;
                    }
                    i += 1;
                }
                let mut sum: u32 = 0;
                let mut c_idx: usize = 0;
                while c_idx < 256 {
                    let c: u32 = unsafe { *counts.get_unchecked(c_idx) };
                    unsafe {
                        *counts.get_unchecked_mut(c_idx) = sum;
                    }
                    sum += c;
                    c_idx += 1;
                }
                let mut j: usize = 0;
                while j < len {
                    let v: u64 = unsafe { *src.get_unchecked(j) };
                    let b: usize = ((v >> shift) & 0xFF) as usize;
                    let pos: usize = unsafe {
                        let slot: &mut u32 = counts.get_unchecked_mut(b);
                        let p: usize = *slot as usize;
                        *slot = (p + 1) as u32;
                        p
                    };
                    unsafe {
                        *dst.get_unchecked_mut(pos) = v;
                    }
                    j += 1;
                }
                in_scratch = !in_scratch;
            }
            s_idx += 1;
        }
        in_scratch
    }

    /// Applies the permutation stored in the low 16 bits of sorted `packed` keys to `versions` in place.
    ///
    /// # Arguments
    ///
    /// - `&mut [T]` - Target slice reordered in place.
    /// - `&mut [u64]` - Sorted packed `(key48 << 16) | original_index` slice of length `versions.len()`.
    #[inline]
    fn permute_from_packed_u64<T>(versions: &mut [T], packed: &mut [u64]) {
        let len: usize = versions.len();
        let mut i: usize = 0;
        while i < len {
            let mut target: usize = (unsafe { *packed.get_unchecked(i) } & 0xFFFF) as usize;
            while target < i {
                target = (unsafe { *packed.get_unchecked(target) } & 0xFFFF) as usize;
            }
            unsafe {
                *packed.get_unchecked_mut(i) = target as u64;
            }
            if i != target {
                versions.swap(i, target);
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
    /// 128 numeric 3-part semver items (`major/minor/patch <= 65_535`), and an adaptive 8-bit LSD radix
    /// sort over packed `u64` keys for `129..=65_535` items.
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
        if len <= 128 {
            let mut stack: [MaybeUninit<u64>; 128] = [MaybeUninit::uninit(); 128];
            let mut all_packed: bool = true;
            let mut idx: usize = 0;
            while idx < len {
                if let Some(word) = Self::try_pack_u48_with_idx(
                    unsafe { versions.get_unchecked(idx) }.as_ref(),
                    idx,
                ) {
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
                let slice: &mut [u64] =
                    unsafe { from_raw_parts_mut(stack.as_mut_ptr().cast::<u64>(), len) };
                Self::sort_and_permute_u64(versions, slice);
                return Ok(());
            }
        } else if len <= 65_535 {
            let mut packed: Vec<u64> = Vec::with_capacity(len);
            let mut all_packed: bool = true;
            let mut or_keys: u64 = 0;
            let mut and_keys: u64 = u64::MAX;
            let mut idx: usize = 0;
            while idx < len {
                if let Some(word) = Self::try_pack_u48_with_idx(
                    unsafe { versions.get_unchecked(idx) }.as_ref(),
                    idx,
                ) {
                    or_keys |= word;
                    and_keys &= word;
                    packed.push(word);
                    idx += 1;
                } else {
                    all_packed = false;
                    break;
                }
            }
            if all_packed {
                let diff_keys: u64 = or_keys ^ and_keys;
                let mut scratch: Vec<u64> = vec![0u64; len];
                if Self::radix_sort_u64_keys(&mut packed, &mut scratch, diff_keys) {
                    Self::permute_from_packed_u64(versions, &mut scratch);
                } else {
                    Self::permute_from_packed_u64(versions, &mut packed);
                }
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
        let mut perm: Vec<usize> = indexed
            .into_iter()
            .map(|entry: (Version<'_>, usize)| entry.1)
            .collect();
        for i in 0..len {
            let mut target: usize = perm[i];
            while target < i {
                target = perm[target];
            }
            perm[i] = target;
            versions.swap(i, target);
        }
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
