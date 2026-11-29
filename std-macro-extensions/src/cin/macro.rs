/// Read a line from standard input as a `String`.
///
/// # Returns
/// - A `String` containing the input line (including trailing newline if present).
#[macro_export]
macro_rules! cin {
    () => {{
        let mut input: String = String::new();
        let _: ::std::io::Result<usize> = std::io::stdin().read_line(&mut input);
        input
    }};
}

/// Parse input string into a value or a vector of values of a specified type.
///
/// # Parameters
/// - `input` - The input `&str` to be parsed.
/// - `type` - The target type to parse into.
///
/// # Returns
/// - A single value of the specified type if used in scalar mode.
/// - A `Vec` of values if used in vector mode.
#[macro_export]
macro_rules! cin_parse {
    ($input: expr, Vec<$type: ty>) => {{
        let input_str: &str = &($input);
        let mut res: ::std::vec::Vec<$type> =
            ::std::vec::Vec::<$type>::with_capacity(input_str.len().div_ceil(2).min(256));
        if input_str.is_ascii() {
            for token in input_str.split_ascii_whitespace() {
                if let ::std::result::Result::Ok(num) = token.parse::<$type>() {
                    res.push(num);
                }
            }
        } else {
            for token in input_str.split_whitespace() {
                if let ::std::result::Result::Ok(num) = token.parse::<$type>() {
                    res.push(num);
                }
            }
        }
        res
    }};
    ($input: expr, $type: ty) => {{ ($input).parse::<$type>().unwrap_or_default() }};
}
