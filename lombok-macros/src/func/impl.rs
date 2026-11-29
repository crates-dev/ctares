use super::*;

impl FuncType {
    /// Returns the single-bit mask associated with this `FuncType`.
    ///
    /// # Returns
    ///
    /// - `u8` - Bitmask with one bit set for this variant.
    #[inline(always)]
    pub(crate) fn bit(self) -> u8 {
        1u8 << (self as u8)
    }

    /// Resolves a `FuncType` directly from a token `Ident` without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&Ident` - Attribute path identifier to match.
    ///
    /// # Returns
    ///
    /// - `Self` - Matched `FuncType`, or `FuncType::Unknown`.
    #[inline(always)]
    pub(crate) fn from_ident(ident: &Ident) -> Self {
        if ident == GET {
            FuncType::Get
        } else if ident == GET_MUT {
            FuncType::GetMut
        } else if ident == SET {
            FuncType::Set
        } else if ident == DEBUG {
            FuncType::Debug
        } else if ident == NEW {
            FuncType::New
        } else {
            FuncType::Unknown
        }
    }

    /// Checks if the `FuncType` is `Get`.
    ///
    /// # Returns
    ///
    /// - `bool` - if the `FuncType` is `Get`; otherwise, `false`.
    #[inline(always)]
    pub(crate) fn is_get(&self) -> bool {
        *self == FuncType::Get
    }

    /// Checks if the `FuncType` is `Set`.
    ///
    /// # Returns
    ///
    /// - `bool` - if the `FuncType` is `Set`; otherwise, `false`.
    #[inline(always)]
    pub(crate) fn is_set(&self) -> bool {
        *self == FuncType::Set
    }
}

impl ReturnType {
    /// Parses a `ReturnType` directly from a `proc_macro2::TokenStream` without allocating strings.
    ///
    /// # Arguments
    ///
    /// - `&proc_macro2::TokenStream` - Inner tokens of `type(...)`.
    ///
    /// # Returns
    ///
    /// - `Self` - Parsed return type, defaulting to `ReturnType::Reference`.
    #[inline(always)]
    pub(crate) fn from_token_stream(tokens: &proc_macro2::TokenStream) -> Self {
        let mut iter: IntoIter = tokens.clone().into_iter();
        if let Some(TokenTree::Ident(ident)) = iter.next()
            && iter.next().is_none()
        {
            if ident == COPY {
                return ReturnType::Copy;
            }
            if ident == CLONE {
                return ReturnType::Clone;
            }
            if ident == DEREF {
                return ReturnType::Deref;
            }
        }
        ReturnType::Reference
    }
}

impl ParameterType {
    /// Classifies a setter `type(...)` override directly from its token stream without string allocation.
    ///
    /// # Arguments
    ///
    /// - `&proc_macro2::TokenStream` - The raw override token stream.
    ///
    /// # Returns
    ///
    /// - `Self` - The classified parameter strategy.
    #[inline(always)]
    pub(crate) fn from_token_stream(tokens: &proc_macro2::TokenStream) -> Self {
        let mut first_ident: Option<Ident> = None;
        let mut second_is_lt: bool = false;
        let mut has_lt: bool = false;
        let mut has_gt: bool = false;
        let mut last_is_gt: bool = false;
        for (idx, tree) in tokens.clone().into_iter().enumerate() {
            last_is_gt = false;
            match tree {
                TokenTree::Ident(ident) => {
                    if idx == 0 {
                        first_ident = Some(ident);
                    }
                }
                TokenTree::Punct(punct) => {
                    let ch: char = punct.as_char();
                    if ch == OPEN_BRACKET {
                        has_lt = true;
                        if idx == 1 {
                            second_is_lt = true;
                        }
                    } else if ch == CLOSE_BRACKET {
                        has_gt = true;
                        last_is_gt = true;
                    }
                }
                _ => {}
            }
        }
        if second_is_lt
            && last_is_gt
            && let Some(ref ident) = first_ident
        {
            if ident == AS_REF_IDENT {
                return ParameterType::AsRef;
            }
            if ident == INTO_IDENT {
                return ParameterType::Into;
            }
            if ident == AS_MUT_IDENT {
                return ParameterType::AsMut;
            }
            if ident == DEREF_IDENT {
                return ParameterType::Deref;
            }
            if ident == IMPL_IDENT {
                return ParameterType::Direct;
            }
            return ParameterType::Custom;
        }
        if has_lt && has_gt {
            if let Some(ref ident) = first_ident
                && ident == IMPL_IDENT
            {
                return ParameterType::Direct;
            }
            return ParameterType::Custom;
        }
        ParameterType::Direct
    }
}
