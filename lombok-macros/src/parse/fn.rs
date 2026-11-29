use super::*;

/// Extracts a single identifier from a parenthesized token stream without allocating strings.
///
/// # Arguments
///
/// - `&proc_macro2::TokenStream` - Group inner token stream.
///
/// # Returns
///
/// - `Option<Ident>` - The sole identifier if the group contains exactly one identifier.
#[inline(always)]
fn single_group_ident(tokens: &proc_macro2::TokenStream) -> Option<Ident> {
    let mut iter: IntoIter = tokens.clone().into_iter();
    if let Some(TokenTree::Ident(ident)) = iter.next()
        && iter.next().is_none()
    {
        return Some(ident);
    }
    None
}

/// Checks whether a token stream contains a `skip` identifier without allocating strings.
///
/// # Arguments
///
/// - `&proc_macro2::TokenStream` - Token stream inside `#[debug(...)]` or `#[new(...)]`.
///
/// # Returns
///
/// - `bool` - `true` if a `skip` token is present.
#[inline(always)]
pub(crate) fn tokens_contain_skip(tokens: &proc_macro2::TokenStream) -> bool {
    for token in tokens.clone().into_iter() {
        match token {
            TokenTree::Ident(ident) if ident == SKIP => return true,
            TokenTree::Group(group) if tokens_contain_skip(&group.stream()) => return true,
            _ => {}
        }
    }
    false
}

/// Parses attribute argument tokens into `config` given an already-matched `FuncType`.
///
/// # Arguments
///
/// - `proc_macro2::TokenStream` - Inner tokens of `#[get(...)]`, `#[get_mut(...)]`, or `#[set(...)]`.
/// - `&mut Config` - Configuration struct populated in place.
pub(crate) fn parse_attr_args(tokens: proc_macro2::TokenStream, config: &mut Config) {
    let mut tokens_iter: Peekable<IntoIter> = tokens.into_iter().peekable();
    while let Some(token) = tokens_iter.next() {
        match token {
            TokenTree::Ident(ident) => {
                if ident == SKIP {
                    match config.func_type {
                        FuncType::Unknown => config.skip_flags.insert_all(),
                        other => config.skip_flags.insert(other),
                    }
                } else if ident == PUB {
                    let next_is_vis_group: bool = matches!(
                        tokens_iter.peek(),
                        Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis
                    );
                    if next_is_vis_group {
                        if let Some(TokenTree::Group(group)) = tokens_iter.next()
                            && let Some(inner_ident) = single_group_ident(&group.stream())
                        {
                            if inner_ident == CRATE {
                                config.visibility = Visibility::PublicCrate;
                            } else if inner_ident == SUPER {
                                config.visibility = Visibility::PublicSuper;
                            }
                        }
                    } else {
                        config.visibility = Visibility::Public;
                    }
                } else if ident == PRIVATE {
                    config.visibility = Visibility::Private;
                } else if ident == CUSTOM_TYPE
                    && let Some(TokenTree::Group(group)) = tokens_iter.peek()
                    && group.delimiter() == Delimiter::Parenthesis
                    && let Some(TokenTree::Group(group)) = tokens_iter.next()
                {
                    let inner: proc_macro2::TokenStream = group.stream();
                    if config.func_type.is_get() {
                        config.return_type = ReturnType::from_token_stream(&inner);
                    } else if config.func_type.is_set() {
                        config.param_type_override = Some(inner);
                    }
                }
            }
            TokenTree::Group(group) => {
                parse_attr_args(group.stream(), config);
            }
            _ => {}
        }
    }
}

/// Analyzes the inner token stream of a known attribute and returns its parsed configuration.
///
/// # Arguments
///
/// - `FuncType` - The matched attribute kind (`Get`, `GetMut`, or `Set`).
/// - `proc_macro2::TokenStream` - Inner tokens of the attribute list.
///
/// # Returns
///
/// - `Config` - Parsed configuration for this attribute.
#[inline(always)]
pub(crate) fn analyze_known_attr(func_type: FuncType, tokens: proc_macro2::TokenStream) -> Config {
    let mut config: Config = Config {
        func_type,
        ..Config::default()
    };
    parse_attr_args(tokens, &mut config);
    config
}
