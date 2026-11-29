use super::*;

/// Parses a single identifier into a `Visibility` without string allocation.
///
/// # Arguments
///
/// - `&Ident` - Identifier token to interpret as visibility.
///
/// # Returns
///
/// - `Option<Visibility>` - Parsed visibility if recognized.
#[inline(always)]
fn visibility_from_ident(ident: &Ident) -> Option<Visibility> {
    if ident == PUB {
        Some(Visibility::Public)
    } else if ident == CRATE {
        Some(Visibility::PublicCrate)
    } else if ident == SUPER {
        Some(Visibility::PublicSuper)
    } else if ident == PRIVATE {
        Some(Visibility::Private)
    } else {
        None
    }
}

/// Parses the derive macro attributes to extract visibility information for the New constructor.
///
/// This function analyzes the arguments passed to the `#[new(...)]` attribute
/// to determine the desired visibility of the generated constructor function.
/// It supports various visibility modifiers like `pub`, `pub(crate)`, `pub(super)`, etc.
///
/// # Arguments
/// - `&DeriveInput` - The derive input to analyze for visibility attributes
///
/// # Returns
///
/// - `Visibility` - The parsed visibility for the constructor, defaults to Public if not specified
pub(crate) fn parse_new_visibility(input: &DeriveInput) -> Visibility {
    for attr in &input.attrs {
        if let Meta::List(meta_list) = &attr.meta
            && meta_list.path.is_ident(NEW)
        {
            let mut visibility: Visibility = Visibility::Public;
            let mut iter: IntoIter = meta_list.tokens.clone().into_iter();
            while let Some(token) = iter.next() {
                match token {
                    TokenTree::Ident(ident) => {
                        if let Some(parsed_visibility) = visibility_from_ident(&ident) {
                            match parsed_visibility {
                                Visibility::Public => {
                                    if let Some(TokenTree::Group(group)) = iter.next() {
                                        if group.delimiter() == Delimiter::Parenthesis {
                                            let mut inner: IntoIter = group.stream().into_iter();
                                            let vis_ident: Option<Ident> = match inner.next() {
                                                Some(TokenTree::Ident(id))
                                                    if inner.next().is_none() =>
                                                {
                                                    Some(id)
                                                }
                                                _ => None,
                                            };
                                            visibility = vis_ident
                                                .as_ref()
                                                .and_then(visibility_from_ident)
                                                .expect(VISIBILITY_PARSE_FAILURE);
                                        }
                                    } else {
                                        visibility = Visibility::Public;
                                    }
                                    break;
                                }
                                Visibility::Private => {
                                    visibility = Visibility::Private;
                                    break;
                                }
                                _ => {
                                    visibility = parsed_visibility;
                                    break;
                                }
                            }
                        }
                    }
                    TokenTree::Group(group) => {
                        for sub_token in group.stream().into_iter() {
                            if let TokenTree::Ident(ident) = sub_token {
                                visibility =
                                    visibility_from_ident(&ident).expect(VISIBILITY_PARSE_FAILURE);
                            }
                        }
                    }
                    _ => {}
                }
            }
            return visibility;
        }
    }
    Visibility::Public
}
