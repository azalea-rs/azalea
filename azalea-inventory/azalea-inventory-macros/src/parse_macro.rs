use syn::{
    Ident, LitInt, Token, braced,
    parse::{Parse, ParseStream, Result},
};

/// An identifier, colon, and number
/// `craft_result: 1`
pub struct Field {
    pub name: Ident,
    pub length: usize,
}
impl Parse for Field {
    fn parse(input: ParseStream) -> Result<Self> {
        let name = input.parse::<Ident>()?;
        let _ = input.parse::<Token![:]>()?;
        let length = input.parse::<LitInt>()?.base10_parse()?;
        Ok(Self { name, length })
    }
}

/// An identifier and a list of `Field` in curly brackets
/// ```rust,ignore
/// Player {
///     craft_result: 1,
///     ...
/// }
/// ```
pub struct ParsedMenu {
    /// The menu name, e.g. `Player`
    pub name: Ident,
    pub fields: Vec<Field>,
}

impl Parse for ParsedMenu {
    fn parse(input: ParseStream) -> Result<Self> {
        let name = input.parse::<Ident>()?;

        let content;
        braced!(content in input);
        let fields = content
            .parse_terminated(Field::parse, Token![,])?
            .into_iter()
            .collect();

        Ok(Self { name, fields })
    }
}

/// A list of `Menu`s
/// ```rust,ignore
/// Player {
///     craft_result: 1,
///     ...
/// },
/// ...
/// ```
pub struct DeclareMenus {
    pub menus: Vec<ParsedMenu>,
}
impl Parse for DeclareMenus {
    fn parse(input: ParseStream) -> Result<Self> {
        let menus = input
            .parse_terminated(ParsedMenu::parse, Token![,])?
            .into_iter()
            .collect();
        Ok(Self { menus })
    }
}
