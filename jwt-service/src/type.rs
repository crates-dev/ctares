use super::*;

/// Parsed flat extra-claims payload tuple: `(sub, iss, exp, iat, saw_aud, extra)`.
pub(crate) type FastExtraClaims<'a> =
    (&'a str, &'a str, usize, usize, bool, HashMap<String, Value>);

/// Zero-allocation scanned borrowed extra-claims tuple: `(sub, iss, exp, iat, saw_aud, entry_count)`.
pub(crate) type BorrowedExtraScan<'a> = (&'a str, &'a str, usize, usize, bool, usize);
