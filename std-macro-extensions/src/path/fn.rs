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
                let base_trimmed: &str = base_ref.trim_end_matches(['/', '\\']);
                let sub1_trimmed: &str = sub1_ref.trim_start_matches(['/', '\\']);
                let mut joined: ::std::string::String =
                    ::std::string::String::with_capacity(base_trimmed.len() + sub1_trimmed.len() + 2);
                let push_norm: fn(&mut ::std::string::String, &str) =
                    |out: &mut ::std::string::String, seg: &str| {
                        let backslash: u8 = b'\\';
                        let mut rest: &str = seg;
                        while let ::std::option::Option::Some(pos) =
                            rest.as_bytes().iter().position(|b: &u8| *b == backslash)
                        {
                            out.push_str(&rest[..pos]);
                            out.push('/');
                            rest = &rest[pos + 1..];
                        }
                        out.push_str(rest);
                    };
                push_norm(&mut joined, base_trimmed);
                if cfg!(target_os = "windows")
                    && joined.ends_with(':')
                    && ::std::path::Path::new(&joined).is_dir()
                {
                    joined.push('/');
                }
                if !joined.is_empty() && !joined.ends_with('/') {
                    joined.push('/');
                }
                push_norm(&mut joined, sub1_trimmed);
                joined
            }
        }
    }};
    ($base:expr, $s1:expr, $s2:expr) => {{
        match (&($base), &($s1), &($s2)) {
            (base_ref, sub1_ref, sub2_ref) => {
                let base_trimmed: &str = base_ref.trim_end_matches(['/', '\\']);
                let sub1_trimmed: &str = sub1_ref.trim_start_matches(['/', '\\']);
                let sub2_trimmed: &str = sub2_ref.trim_start_matches(['/', '\\']);
                let mut joined: ::std::string::String = ::std::string::String::with_capacity(
                    base_trimmed.len() + sub1_trimmed.len() + sub2_trimmed.len() + 3,
                );
                let push_norm: fn(&mut ::std::string::String, &str) =
                    |out: &mut ::std::string::String, seg: &str| {
                        let backslash: u8 = b'\\';
                        let mut rest: &str = seg;
                        while let ::std::option::Option::Some(pos) =
                            rest.as_bytes().iter().position(|b: &u8| *b == backslash)
                        {
                            out.push_str(&rest[..pos]);
                            out.push('/');
                            rest = &rest[pos + 1..];
                        }
                        out.push_str(rest);
                    };
                push_norm(&mut joined, base_trimmed);
                if cfg!(target_os = "windows")
                    && joined.ends_with(':')
                    && ::std::path::Path::new(&joined).is_dir()
                {
                    joined.push('/');
                }
                for clean_sub_path in [sub1_trimmed, sub2_trimmed] {
                    if !joined.is_empty() && !joined.ends_with('/') {
                        joined.push('/');
                    }
                    push_norm(&mut joined, clean_sub_path);
                }
                joined
            }
        }
    }};
    ($base:expr, $s1:expr, $s2:expr, $s3:expr) => {{
        match (&($base), &($s1), &($s2), &($s3)) {
            (base_ref, sub1_ref, sub2_ref, sub3_ref) => {
                let base_trimmed: &str = base_ref.trim_end_matches(['/', '\\']);
                let sub1_trimmed: &str = sub1_ref.trim_start_matches(['/', '\\']);
                let sub2_trimmed: &str = sub2_ref.trim_start_matches(['/', '\\']);
                let sub3_trimmed: &str = sub3_ref.trim_start_matches(['/', '\\']);
                let mut joined: ::std::string::String = ::std::string::String::with_capacity(
                    base_trimmed.len()
                        + sub1_trimmed.len()
                        + sub2_trimmed.len()
                        + sub3_trimmed.len()
                        + 4,
                );
                let push_norm: fn(&mut ::std::string::String, &str) =
                    |out: &mut ::std::string::String, seg: &str| {
                        let backslash: u8 = b'\\';
                        let mut rest: &str = seg;
                        while let ::std::option::Option::Some(pos) =
                            rest.as_bytes().iter().position(|b: &u8| *b == backslash)
                        {
                            out.push_str(&rest[..pos]);
                            out.push('/');
                            rest = &rest[pos + 1..];
                        }
                        out.push_str(rest);
                    };
                push_norm(&mut joined, base_trimmed);
                if cfg!(target_os = "windows")
                    && joined.ends_with(':')
                    && ::std::path::Path::new(&joined).is_dir()
                {
                    joined.push('/');
                }
                for clean_sub_path in [sub1_trimmed, sub2_trimmed, sub3_trimmed] {
                    if !joined.is_empty() && !joined.ends_with('/') {
                        joined.push('/');
                    }
                    push_norm(&mut joined, clean_sub_path);
                }
                joined
            }
        }
    }};
    ($base:expr, $($sub_path:expr),+) => {{
        match &($base) {
            base_ref => {
                let base_trimmed: &str = base_ref.trim_end_matches(['/', '\\']);
                let seg_capacity: usize = 0usize $(+ {
                    let _: &str = ::std::stringify!($sub_path);
                    32usize
                })+;
                let mut joined: ::std::string::String =
                    ::std::string::String::with_capacity(base_trimmed.len() + seg_capacity);
                let push_norm: fn(&mut ::std::string::String, &str) =
                    |out: &mut ::std::string::String, seg: &str| {
                        let backslash: u8 = b'\\';
                        let mut rest: &str = seg;
                        while let ::std::option::Option::Some(pos) =
                            rest.as_bytes().iter().position(|b: &u8| *b == backslash)
                        {
                            out.push_str(&rest[..pos]);
                            out.push('/');
                            rest = &rest[pos + 1..];
                        }
                        out.push_str(rest);
                    };
                push_norm(&mut joined, base_trimmed);
                if cfg!(target_os = "windows")
                    && joined.ends_with(':')
                    && ::std::path::Path::new(&joined).is_dir()
                {
                    joined.push('/');
                }
                $(
                    match &($sub_path) {
                        sub_ref => {
                            let clean_sub_path: &str = sub_ref.trim_start_matches(['/', '\\']);
                            if !joined.is_empty() && !joined.ends_with('/') {
                                joined.push('/');
                            }
                            push_norm(&mut joined, clean_sub_path);
                        }
                    }
                )+
                joined
            }
        }
    }};
}
