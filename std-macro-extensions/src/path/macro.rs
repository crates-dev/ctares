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
    ($base:expr, $($sub_path:expr),+) => {{
        let base_trimmed: &str = ($base).trim_end_matches(['/', '\\']);
        let seg_capacity: usize = 0usize $(+ {
            let _: &str = ::std::stringify!($sub_path);
            16usize
        })+;
        let mut joined: ::std::string::String =
            ::std::string::String::with_capacity(base_trimmed.len() + seg_capacity);
        if base_trimmed.as_bytes().contains(&b'\\') {
            for ch in base_trimmed.chars() {
                joined.push(if ch == '\\' { '/' } else { ch });
            }
        } else {
            joined.push_str(base_trimmed);
        }
        if cfg!(target_os = "windows")
            && ::std::path::Path::new(&joined).is_dir()
            && joined.ends_with(':')
        {
            joined.push('/');
        }
        $(
            {
                let clean_sub_path: &str = ($sub_path).trim_start_matches(['/', '\\']);
                if !joined.is_empty() && !joined.ends_with('/') {
                    joined.push('/');
                }
                if clean_sub_path.as_bytes().contains(&b'\\') {
                    for ch in clean_sub_path.chars() {
                        joined.push(if ch == '\\' { '/' } else { ch });
                    }
                } else {
                    joined.push_str(clean_sub_path);
                }
            }
        )+
        joined
    }};
}
