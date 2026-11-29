use super::*;

impl Parse for ItemHeader {
    /// Parses only the item identifier, generics, and `where` clause while skipping
    /// outer attributes and the item body in O(1).
    ///
    /// # Arguments
    ///
    /// - `ParseStream<'_>` - Input token stream from the derive macro.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Error>` - Parsed header containing `ident` and `generics`.
    fn parse(input: ParseStream<'_>) -> Result<Self, Error> {
        while input.peek(Token![#]) {
            let _: Token![#] = input.parse()?;
            let _: TokenTree = input.parse()?;
        }
        if input.peek(Token![pub]) {
            let _: Token![pub] = input.parse()?;
            if input.peek(Paren) {
                let _: TokenTree = input.parse()?;
            }
        }
        let mut is_struct: bool = false;
        if input.peek(Token![struct]) {
            let _: Token![struct] = input.parse()?;
            is_struct = true;
        } else if input.peek(Token![enum]) {
            let _: Token![enum] = input.parse()?;
        } else if input.peek(Token![union]) {
            let _: Token![union] = input.parse()?;
        } else {
            return Err(input.error(EXPECTED_ITEM_KIND));
        }
        let ident: Ident = input.parse()?;
        let mut generics: Generics = input.parse()?;
        if input.peek(Token![where]) {
            generics.where_clause = Some(input.parse()?);
        } else if is_struct && input.peek(Paren) {
            let _: TokenTree = input.parse()?;
            if input.peek(Token![where]) {
                generics.where_clause = Some(input.parse()?);
            }
        }
        while !input.is_empty() {
            let _: TokenTree = input.parse()?;
        }
        Ok(Self { ident, generics })
    }
}
