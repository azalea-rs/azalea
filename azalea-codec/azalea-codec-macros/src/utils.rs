use proc_macro2::{Span, TokenStream};
use syn::{
    AttrStyle, Attribute, Ident, MacroDelimiter, Meta, MetaList, Path, PathSegment,
    punctuated::Punctuated,
};

pub fn to_snake_case(s: &str) -> String {
    let mut result = String::new();
    let mut prev_was_uppercase = true;
    for c in s.chars() {
        if c.is_ascii_uppercase() {
            if !prev_was_uppercase {
                result.push('_');
            }
            result.push(c.to_ascii_lowercase());
            prev_was_uppercase = true;
        } else {
            result.push(c);
            prev_was_uppercase = false;
        }
    }
    result
}

pub fn create_codec_attr(tokens: TokenStream) -> Attribute {
    Attribute {
        pound_token: Default::default(),
        style: AttrStyle::Outer,
        bracket_token: Default::default(),
        meta: Meta::List(MetaList {
            path: Path {
                leading_colon: None,
                segments: Punctuated::from_iter([PathSegment {
                    ident: Ident::new("codec", Span::call_site()),
                    arguments: Default::default(),
                }]),
            },
            delimiter: MacroDelimiter::Paren(Default::default()),
            tokens,
        }),
    }
}
