pub(crate) const ERR_INVALID_BOOL: &str = "expected true/false/1/0/yes/no/on/off";
pub(crate) const ERR_INVALID_DURATION: &str =
    "expected duration with ms/s/m/h suffix or integer ms";
pub(crate) const BOOL_ON_U16: u16 = u16::from_le_bytes(*b"on");
pub(crate) const BOOL_NO_U16: u16 = u16::from_le_bytes(*b"no");
pub(crate) const BOOL_YES_U32: u32 = u32::from_le_bytes(*b"yes\0");
pub(crate) const BOOL_OFF_U32: u32 = u32::from_le_bytes(*b"off\0");
pub(crate) const BOOL_TRUE_U32: u32 = u32::from_le_bytes(*b"true");
pub(crate) const BOOL_FALS_U32: u32 = u32::from_le_bytes(*b"fals");
pub(crate) const INLINE_ENTRY_CAP: usize = 16;
pub(crate) const INLINE_TAG_CAP: usize = 32;
pub(crate) const INLINE_PREFIX_CAP: usize = 24;
pub(crate) const STACK_KEY_BUF_CAP: usize = 64;
