use super::*;

/// Implements [`ToTokens`] for [`Visibility`].
impl ToTokens for Visibility {
    /// Appends visibility modifier tokens directly into `tokens` without temporary allocations.
    ///
    /// # Arguments
    ///
    /// - `&mut proc_macro2::TokenStream` - Destination token stream.
    #[inline(always)]
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        match self {
            Visibility::Public => {
                tokens.append(Ident::new(PUB, Span::call_site()));
            }
            Visibility::PublicCrate => {
                let span: Span = Span::call_site();
                tokens.append(Ident::new(PUB, span));
                let mut inner: proc_macro2::TokenStream = proc_macro2::TokenStream::new();
                inner.append(Ident::new(CRATE, span));
                tokens.append(Group::new(Delimiter::Parenthesis, inner));
            }
            Visibility::PublicSuper => {
                let span: Span = Span::call_site();
                tokens.append(Ident::new(PUB, span));
                let mut inner: proc_macro2::TokenStream = proc_macro2::TokenStream::new();
                inner.append(Ident::new(SUPER, span));
                tokens.append(Group::new(Delimiter::Parenthesis, inner));
            }
            Visibility::Private => {}
        }
    }
}
