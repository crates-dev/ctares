use super::*;

/// Parsed flat extra-claims payload tuple: `(sub, iss, exp, iat, saw_aud, extra)`.
pub(crate) type FastExtraClaims<'a> =
    (&'a str, &'a str, usize, usize, bool, HashMap<String, Value>);
