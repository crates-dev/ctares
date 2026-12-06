/// Combines multiple paths into a single valid path, handling overlapping slashes.
///
/// - Removes trailing slashes from the base path.
/// - Removes leading slashes from subsequent paths to avoid duplication.
/// - Supports multiple path segments for flexible usage.
///
/// # Parameters
/// - `base` - The base path as a string slice. It serves as the starting point for the combined path.
/// - `sub_path` - One or more subsequent paths as string slices. These are appended to the base path in order.
///
/// # Returns
/// - `String` - The resulting combined path as a `String`, with platform-specific separators and cleaned of redundant slashes.
#[macro_export]
macro_rules! join_paths {
    ($base:expr, $s1:expr) => {{
        match (&($base), &($s1)) {
            (base_ref, sub1_ref) => {
                let base_str: &str = ::std::convert::AsRef::<str>::as_ref(base_ref);
                let base_bytes: &[u8] = base_str.as_bytes();
                let mut base_end: usize = base_bytes.len();
                while base_end > 0
                    && (base_bytes[base_end - 1] == b'/' || base_bytes[base_end - 1] == b'\\')
                {
                    base_end -= 1;
                }
                let b0: &[u8] = &base_bytes[..base_end];
                let s1_str: &str = ::std::convert::AsRef::<str>::as_ref(sub1_ref);
                let s1_bytes: &[u8] = s1_str.as_bytes();
                let mut s1_start: usize = 0usize;
                while s1_start < s1_bytes.len()
                    && (s1_bytes[s1_start] == b'/' || s1_bytes[s1_start] == b'\\')
                {
                    s1_start += 1;
                }
                let b1: &[u8] = &s1_bytes[s1_start..];
                let max_len: usize = b0.len() + b1.len() + 2;
                if max_len <= 128 {
                    let mut stack: [u8; 128] = [0u8; 128];
                    let mut n: usize = 0usize;
                    for (dst, &src) in stack[..b0.len()].iter_mut().zip(b0.iter()) {
                        *dst = if src == b'\\' { b'/' } else { src };
                    }
                    n += b0.len();
                    #[cfg(target_os = "windows")]
                    if n > 0
                        && stack[n - 1] == b':'
                        && let ::std::result::Result::Ok(drive) = ::std::str::from_utf8(&stack[..n])
                        && ::std::path::Path::new(drive).is_dir()
                    {
                        stack[n] = b'/';
                        n += 1;
                    }
                    if n > 0 && stack[n - 1] != b'/' {
                        stack[n] = b'/';
                        n += 1;
                    }
                    for (dst, &src) in stack[n..(n + b1.len())].iter_mut().zip(b1.iter()) {
                        *dst = if src == b'\\' { b'/' } else { src };
                    }
                    n += b1.len();
                    ::std::str::from_utf8(&stack[..n])
                        .unwrap_or_default()
                        .to_owned()
                } else {
                    let mut joined: ::std::string::String =
                        ::std::string::String::with_capacity(max_len);
                    let mut rest: &str = &base_str[..base_end];
                    while let ::std::option::Option::Some(pos) = rest.find('\\') {
                        joined.push_str(&rest[..pos]);
                        joined.push('/');
                        rest = &rest[pos + 1..];
                    }
                    joined.push_str(rest);
                    #[cfg(target_os = "windows")]
                    if joined.as_bytes().last().copied() == ::std::option::Option::Some(b':')
                        && ::std::path::Path::new(&joined).is_dir()
                    {
                        joined.push('/');
                    }
                    if !joined.is_empty() && joined.as_bytes()[joined.len() - 1] != b'/' {
                        joined.push('/');
                    }
                    let mut rest1: &str = &s1_str[s1_start..];
                    while let ::std::option::Option::Some(pos) = rest1.find('\\') {
                        joined.push_str(&rest1[..pos]);
                        joined.push('/');
                        rest1 = &rest1[pos + 1..];
                    }
                    joined.push_str(rest1);
                    joined
                }
            }
        }
    }};
    ($base:expr, $s1:expr, $s2:expr) => {{
        match (&($base), &($s1), &($s2)) {
            (base_ref, sub1_ref, sub2_ref) => {
                let base_str: &str = ::std::convert::AsRef::<str>::as_ref(base_ref);
                let base_bytes: &[u8] = base_str.as_bytes();
                let mut base_end: usize = base_bytes.len();
                while base_end > 0
                    && (base_bytes[base_end - 1] == b'/' || base_bytes[base_end - 1] == b'\\')
                {
                    base_end -= 1;
                }
                let b0: &[u8] = &base_bytes[..base_end];
                let s1_str: &str = ::std::convert::AsRef::<str>::as_ref(sub1_ref);
                let s1_bytes: &[u8] = s1_str.as_bytes();
                let mut s1_start: usize = 0usize;
                while s1_start < s1_bytes.len()
                    && (s1_bytes[s1_start] == b'/' || s1_bytes[s1_start] == b'\\')
                {
                    s1_start += 1;
                }
                let b1: &[u8] = &s1_bytes[s1_start..];
                let s2_str: &str = ::std::convert::AsRef::<str>::as_ref(sub2_ref);
                let s2_bytes: &[u8] = s2_str.as_bytes();
                let mut s2_start: usize = 0usize;
                while s2_start < s2_bytes.len()
                    && (s2_bytes[s2_start] == b'/' || s2_bytes[s2_start] == b'\\')
                {
                    s2_start += 1;
                }
                let b2: &[u8] = &s2_bytes[s2_start..];
                let max_len: usize = b0.len() + b1.len() + b2.len() + 3;
                if max_len <= 128 {
                    let mut stack: [u8; 128] = [0u8; 128];
                    let mut n: usize = 0usize;
                    for (dst, &src) in stack[..b0.len()].iter_mut().zip(b0.iter()) {
                        *dst = if src == b'\\' { b'/' } else { src };
                    }
                    n += b0.len();
                    #[cfg(target_os = "windows")]
                    if n > 0
                        && stack[n - 1] == b':'
                        && let ::std::result::Result::Ok(drive) = ::std::str::from_utf8(&stack[..n])
                        && ::std::path::Path::new(drive).is_dir()
                    {
                        stack[n] = b'/';
                        n += 1;
                    }
                    for seg in [b1, b2] {
                        if n > 0 && stack[n - 1] != b'/' {
                            stack[n] = b'/';
                            n += 1;
                        }
                        for (dst, &src) in stack[n..(n + seg.len())].iter_mut().zip(seg.iter()) {
                            *dst = if src == b'\\' { b'/' } else { src };
                        }
                        n += seg.len();
                    }
                    ::std::str::from_utf8(&stack[..n])
                        .unwrap_or_default()
                        .to_owned()
                } else {
                    let mut joined: ::std::string::String =
                        ::std::string::String::with_capacity(max_len);
                    let mut rest: &str = &base_str[..base_end];
                    while let ::std::option::Option::Some(pos) = rest.find('\\') {
                        joined.push_str(&rest[..pos]);
                        joined.push('/');
                        rest = &rest[pos + 1..];
                    }
                    joined.push_str(rest);
                    #[cfg(target_os = "windows")]
                    if joined.as_bytes().last().copied() == ::std::option::Option::Some(b':')
                        && ::std::path::Path::new(&joined).is_dir()
                    {
                        joined.push('/');
                    }
                    for clean_sub_path in [&s1_str[s1_start..], &s2_str[s2_start..]] {
                        if !joined.is_empty() && joined.as_bytes()[joined.len() - 1] != b'/' {
                            joined.push('/');
                        }
                        let mut seg_rest: &str = clean_sub_path;
                        while let ::std::option::Option::Some(pos) = seg_rest.find('\\') {
                            joined.push_str(&seg_rest[..pos]);
                            joined.push('/');
                            seg_rest = &seg_rest[pos + 1..];
                        }
                        joined.push_str(seg_rest);
                    }
                    joined
                }
            }
        }
    }};
    ($base:expr, $s1:expr, $s2:expr, $s3:expr) => {{
        match (&($base), &($s1), &($s2), &($s3)) {
            (base_ref, sub1_ref, sub2_ref, sub3_ref) => {
                let base_str: &str = ::std::convert::AsRef::<str>::as_ref(base_ref);
                let base_bytes: &[u8] = base_str.as_bytes();
                let mut base_end: usize = base_bytes.len();
                while base_end > 0
                    && (base_bytes[base_end - 1] == b'/' || base_bytes[base_end - 1] == b'\\')
                {
                    base_end -= 1;
                }
                let b0: &[u8] = &base_bytes[..base_end];
                let s1_str: &str = ::std::convert::AsRef::<str>::as_ref(sub1_ref);
                let s1_bytes: &[u8] = s1_str.as_bytes();
                let mut s1_start: usize = 0usize;
                while s1_start < s1_bytes.len()
                    && (s1_bytes[s1_start] == b'/' || s1_bytes[s1_start] == b'\\')
                {
                    s1_start += 1;
                }
                let b1: &[u8] = &s1_bytes[s1_start..];
                let s2_str: &str = ::std::convert::AsRef::<str>::as_ref(sub2_ref);
                let s2_bytes: &[u8] = s2_str.as_bytes();
                let mut s2_start: usize = 0usize;
                while s2_start < s2_bytes.len()
                    && (s2_bytes[s2_start] == b'/' || s2_bytes[s2_start] == b'\\')
                {
                    s2_start += 1;
                }
                let b2: &[u8] = &s2_bytes[s2_start..];
                let s3_str: &str = ::std::convert::AsRef::<str>::as_ref(sub3_ref);
                let s3_bytes: &[u8] = s3_str.as_bytes();
                let mut s3_start: usize = 0usize;
                while s3_start < s3_bytes.len()
                    && (s3_bytes[s3_start] == b'/' || s3_bytes[s3_start] == b'\\')
                {
                    s3_start += 1;
                }
                let b3: &[u8] = &s3_bytes[s3_start..];
                let max_len: usize = b0.len() + b1.len() + b2.len() + b3.len() + 4;
                if max_len <= 128 {
                    let mut stack: [u8; 128] = [0u8; 128];
                    let mut n: usize = 0usize;
                    for (dst, &src) in stack[..b0.len()].iter_mut().zip(b0.iter()) {
                        *dst = if src == b'\\' { b'/' } else { src };
                    }
                    n += b0.len();
                    #[cfg(target_os = "windows")]
                    if n > 0
                        && stack[n - 1] == b':'
                        && let ::std::result::Result::Ok(drive) = ::std::str::from_utf8(&stack[..n])
                        && ::std::path::Path::new(drive).is_dir()
                    {
                        stack[n] = b'/';
                        n += 1;
                    }
                    for seg in [b1, b2, b3] {
                        if n > 0 && stack[n - 1] != b'/' {
                            stack[n] = b'/';
                            n += 1;
                        }
                        for (dst, &src) in stack[n..(n + seg.len())].iter_mut().zip(seg.iter()) {
                            *dst = if src == b'\\' { b'/' } else { src };
                        }
                        n += seg.len();
                    }
                    ::std::str::from_utf8(&stack[..n])
                        .unwrap_or_default()
                        .to_owned()
                } else {
                    let mut joined: ::std::string::String =
                        ::std::string::String::with_capacity(max_len);
                    let mut rest: &str = &base_str[..base_end];
                    while let ::std::option::Option::Some(pos) = rest.find('\\') {
                        joined.push_str(&rest[..pos]);
                        joined.push('/');
                        rest = &rest[pos + 1..];
                    }
                    joined.push_str(rest);
                    #[cfg(target_os = "windows")]
                    if joined.as_bytes().last().copied() == ::std::option::Option::Some(b':')
                        && ::std::path::Path::new(&joined).is_dir()
                    {
                        joined.push('/');
                    }
                    for clean_sub_path in
                        [&s1_str[s1_start..], &s2_str[s2_start..], &s3_str[s3_start..]]
                    {
                        if !joined.is_empty() && joined.as_bytes()[joined.len() - 1] != b'/' {
                            joined.push('/');
                        }
                        let mut seg_rest: &str = clean_sub_path;
                        while let ::std::option::Option::Some(pos) = seg_rest.find('\\') {
                            joined.push_str(&seg_rest[..pos]);
                            joined.push('/');
                            seg_rest = &seg_rest[pos + 1..];
                        }
                        joined.push_str(seg_rest);
                    }
                    joined
                }
            }
        }
    }};
    ($base:expr, $($sub_path:expr),+) => {{
        match &($base) {
            base_ref => {
                let base_str: &str = ::std::convert::AsRef::<str>::as_ref(base_ref);
                let base_bytes: &[u8] = base_str.as_bytes();
                let mut base_end: usize = base_bytes.len();
                while base_end > 0
                    && (base_bytes[base_end - 1] == b'/' || base_bytes[base_end - 1] == b'\\')
                {
                    base_end -= 1;
                }
                let base_trimmed: &str = &base_str[..base_end];
                let raw_subs: [&str; _] = [$(::std::convert::AsRef::<str>::as_ref(&($sub_path))),+];
                let mut total_cap: usize = base_trimmed.len() + raw_subs.len() + 1;
                for raw_sub in raw_subs {
                    total_cap += raw_sub.len();
                }
                let mut joined: ::std::string::String =
                    ::std::string::String::with_capacity(total_cap);
                let mut rest: &str = base_trimmed;
                while let ::std::option::Option::Some(pos) = rest.find('\\') {
                    joined.push_str(&rest[..pos]);
                    joined.push('/');
                    rest = &rest[pos + 1..];
                }
                joined.push_str(rest);
                #[cfg(target_os = "windows")]
                if joined.as_bytes().last().copied() == ::std::option::Option::Some(b':')
                    && ::std::path::Path::new(&joined).is_dir()
                {
                    joined.push('/');
                }
                for raw_sub in raw_subs {
                    let sub_bytes: &[u8] = raw_sub.as_bytes();
                    let mut sub_start: usize = 0usize;
                    while sub_start < sub_bytes.len()
                        && (sub_bytes[sub_start] == b'/' || sub_bytes[sub_start] == b'\\')
                    {
                        sub_start += 1;
                    }
                    let clean_sub_path: &str = &raw_sub[sub_start..];
                    if !joined.is_empty() && joined.as_bytes()[joined.len() - 1] != b'/' {
                        joined.push('/');
                    }
                    let mut seg_rest: &str = clean_sub_path;
                    while let ::std::option::Option::Some(pos) = seg_rest.find('\\') {
                        joined.push_str(&seg_rest[..pos]);
                        joined.push('/');
                        seg_rest = &seg_rest[pos + 1..];
                    }
                    joined.push_str(seg_rest);
                }
                joined
            }
        }
    }};
}
