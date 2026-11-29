use super::*;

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

/// Implementation of Display trait for Visibility enum.
/// This allows Visibility variants to be formatted as strings using {:?} or {} formatting.
impl Display for Visibility {
    /// Formats the `Visibility` enum variant into its string representation.
    ///
    /// # Arguments
    /// - `&mut Formatter<'_>` - The formatter to write the string representation to.
    ///
    /// # Returns
    /// - `fmt::Result` - indicating success or failure of the formatting operation.
    #[inline(always)]
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let text: &str = match self {
            Visibility::Public => PUB,
            Visibility::PublicCrate => PUB_CRATE,
            Visibility::PublicSuper => PUB_SUPER,
            Visibility::Private => PRIVATE,
        };
        write!(f, "{text}")
    }
}

/// Implementation of FromStr trait for Visibility enum.
/// This allows parsing string representations back into Visibility variants.
impl FromStr for Visibility {
    type Err = String;

    /// Parses a string into a `Visibility` enum variant.
    ///
    /// # Arguments
    /// - `&str` - The string slice to parse into a Visibility variant.
    ///
    /// # Returns
    /// - `Result<Self, Self::Err>` - containing the parsed Visibility variant or an error message.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            PUB => Ok(Visibility::Public),
            CRATE | PUB_CRATE => Ok(Visibility::PublicCrate),
            SUPER | PUB_SUPER => Ok(Visibility::PublicSuper),
            PRIVATE => Ok(Visibility::Private),
            _ => Err(format!("Unknown visibility modifier: {s}")),
        }
    }
}
