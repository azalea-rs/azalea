#![doc = include_str!("../README.md")]

mod attrs;
mod derive_enum;
mod derive_struct;
mod utils;

use proc_macro::TokenStream;
use quote::quote;
use syn::{Attribute, DeriveInput, Field, Generics, Ident, Type, parse_macro_input};

use crate::attrs::{parse_field_attrs, parse_struct_attrs};

/// Automatically implement the [`Codec`](../azalea_codec/trait.Codec.html)
/// trait for arbitrary structs or enums.
///
/// ## Structs
///
/// Maps are represented with structs.
/// ```
/// # use azalea_codec::Codec;
/// # use serde_json::json;
/// #[derive(Codec, Debug, PartialEq)]
/// struct Thing {
///     meow: String,
///     woof: i32,
/// }
/// assert_eq!(
///     Thing::codec_read(&json!({"meow": "!!!", "woof": 100})).unwrap(),
///     Thing { meow: "!!!".into(), woof: 100 }
/// );
/// ```
///
/// ### Field attributes
///
/// Individual fields can be renamed with `#[codec(rename = "...")]`.
///
/// ```
/// # use azalea_codec::Codec;
/// # use serde_json::json;
/// #[derive(Codec, Debug, PartialEq)]
/// struct Thing {
///     #[codec(rename = "Meowing")]
///     meow: String,
/// }
/// assert_eq!(
///     Thing::codec_read(&json!({"Meowing": ":3"})).unwrap(),
///     Thing { meow: ":3".into() }
/// );
/// ```
///
/// Fields can be marked as optional with `#[codec(optional)]`. To make it
/// optional *and* allow invalid values for the type, you can use
/// `#[codec(lenient)]` instead.
///
/// If `#[codec(skip)]` is set on a field, then it is always treated as default,
/// and is never read or written.
///
/// If `#[codec(optional_always_present)]` is set on a field, then it's treated
/// as optional when reading, but is always included when writing.
///
/// When using any three of these attributes, you can also choose to set a
/// `#[codec(default = ...)]`. Otherwise the `Default` implementation is used,
/// although the type must implement
/// [`Defaultable`](../azalea_codec/trait.Defaultable.html).
///
/// ```
/// # use azalea_codec::Codec;
/// # use serde_json::json;
/// #[derive(Codec, Debug, PartialEq)]
/// struct Thing {
///     #[codec(optional)]
///     maybe: i32,
///     #[codec(lenient)]
///     perhaps: i32,
///     #[codec(optional, default = 100)]
///     possibly: i32,
/// }
/// assert_eq!(
///     Thing::codec_read(&json!({"perhaps": "not a number"})).unwrap(),
///     Thing { maybe: 0, perhaps: 0, possibly: 100 }
/// );
/// ```
///
/// If a struct needs to extend another map type, this can be accomplished with
/// `#[codec(flatten)]`.
///
/// ```
/// # use azalea_codec::Codec;
/// # use serde_json::json;
/// #[derive(Codec, Debug, PartialEq)]
/// struct Thing {
///     meow: String,
///     #[codec(flatten)]
///     base: Base
/// }
/// #[derive(Codec, Debug, PartialEq)]
/// struct Base {
///     awawa: String,
/// }
/// assert_eq!(
///     Thing::codec_read(&json!({"meow": "!!!", "awawa": "asdf"})).unwrap(),
///     Thing { meow: "!!!".into(), base: Base { awawa: "asdf".into() } }
/// );
/// ```
///
/// If you want a certain field to be serialized differently, without changing
/// its type, you can use `#[codec(with = OtherType)]`. Your type must be
/// `From<OtherType> + Into<OtherType>`, or
/// [`Interchangeable`](../azalea_codec/trait.Interchangeable.html).
///
/// Also see
/// [`CompactListCodec`](../azalea_codec/types/struct.CompactListCodec.html).
///
/// ### Struct attributes
///
/// If your struct only has one item, and you want it to act as a wrapper, add
/// `#[codec(transparent)]`. Alternatively, define it as a newtype.
/// ```
/// # use azalea_codec::Codec;
/// #[derive(Codec)]
/// #[codec(transparent)]
/// struct Thing {
///     thing: String,
/// }
/// #[derive(Codec)]
/// struct SameThing(String);
/// ```
///
/// By default, extra fields are not allowed. To allow extra fields, you can
/// annotate your struct with `#[allow_unknown_keys]`.
///
/// ```
/// # use azalea_codec::Codec;
/// # use serde_json::json;
/// #[derive(Codec, Debug, PartialEq)]
/// #[codec(allow_unknown_keys)]
/// struct Thing {
///     meow: String,
/// }
/// assert_eq!(
///     Thing::codec_read(&json!({"meow": "mrrp", "woof": 100})).unwrap(),
///     Thing { meow: "mrrp".into() }
/// );
/// ```
///
/// Alternatively, you can also use `#[codec(flatten)]` with a map type to
/// preserve unknown fields.
///
/// ```
/// # use std::collections::HashMap;
/// # use azalea_codec::Codec;
/// # use serde_json::json;
/// #[derive(Codec, Debug, PartialEq)]
/// struct Thing {
///     meow: String,
///     #[codec(flatten)]
///     extra: HashMap<String, serde_json::Value>,
/// }
/// assert_eq!(
///     Thing::codec_read(&json!({"meow": "mrrp", "woof": 100})).unwrap(),
///     Thing {
///         meow: "mrrp".into(),
///         extra: HashMap::from_iter([("woof".into(), 100.into())])
///     }
/// );
/// ```
///
/// If you have an extra field that you don't want to include in the struct
/// itself, but still want to be treated as if it were there, you can use
/// `#[codec(virt(name: Type)]`. This is especially useful in combination with
/// [`StringLiteral`](../azalea_codec/types/struct.StringLiteral.html).
///
/// ```
/// # use azalea_codec::types::StringLiteral;
/// # use azalea_codec::Codec;
/// # use serde_json::json;
/// #[derive(Codec, Debug, PartialEq)]
/// #[codec(virt(id: StringLiteral<"meowing">))]
/// struct Thing {
///     meow: String,
/// }
/// assert_eq!(
///     Thing::codec_read(&json!({"id": "meowing", "meow": ":3"})).unwrap(),
///     Thing { meow: ":3".into() }
/// );
/// ```
///
/// If your type can optionally be read with a different type that's
/// `Codec + Into<YourType>`, use `#[codec(try_from = OtherType)]`. This also
/// works for enums.
///
/// ## Enums
///
/// When `Codec` is derived on an enum, reading will attempt each variant
/// sequentially until one matches.
/// ```
/// # use azalea_codec::Codec;
/// #[derive(Codec)]
/// enum Thing {
///     A(i32),
///     B(String),
/// }
/// ```
///
/// Variant types are not required to be a single-item tuple; they can also be
/// named In this case, all struct and field attributes are additionally
/// allowed.
///
/// ### Enum attributes
///
/// If all of your variants are maps, you can have there be an extra field which
/// explicitly indicates which variant is in use, through
/// `#[codec(tag ="...")]`.
///
/// You must either set the individual keys for variants with `#[codec(key =
/// "...")]`, or do them all at once by marking the enum with
/// `#[codec(default_snake_case_key)]`. These two can be mixed, if you wish.
///
/// ```
/// # use azalea_codec::Codec;
/// #[derive(Codec, Debug, PartialEq)]
/// #[codec(tag = "type")]
/// #[codec(default_snake_case_key)]
/// enum Thing {
///     // implicitly #[codec(key = "a")]
///     A {
///         value: i32,
///     },
///     #[codec(key = "bee")]
///     B {
///         value: String,
///     },
/// }
/// ```
///
/// Enums where every variant is a unit are not allowed, unless the variants
/// have a key (and not a tag), in which case they will be treated as strings.
///
/// ```
/// # use azalea_codec::Codec;
/// #[derive(Codec, Debug, PartialEq)]
/// #[codec(default_snake_case_key)]
/// enum Thing {
///     A,
///     B,
/// }
/// ```
///
/// If the key should be read as a different static `Codec`, you may use
/// `#[codec(tag_as = OtherType)]`. The other type must implement
/// `ConstFromStr`, and it will be validated with it at build-time.
///
/// ```
/// #![feature(const_trait_impl, const_cmp)]
/// # use azalea_codec::Codec;
/// # use serde_json::json;
/// # use std::fmt::{self, Display};
/// #[derive(Codec, Debug, PartialEq)]
/// #[codec(tag = "type", tag_as = Key)]
/// #[codec(default_snake_case_key)]
/// enum Thing {
///     A { value: i32 },
///     B { value: String },
/// }
/// #[derive(Codec, PartialEq)]
/// #[codec(default_snake_case_key)]
/// enum Key {
///     First,
///     Second,
/// }
/// const impl azalea_codec::types::ConstFromStr for Key {
///     fn const_from_str(s: &str) -> Option<Self> {
///         if s == "a" { Some(Self::First) }
///         else if s == "b" { Some(Self::Second) }
///         else { None }
///     }
/// }
/// assert_eq!(
///     Thing::codec_read(&json!({"type": "first", "value": 1})).unwrap(),
///     Thing::A { value: 1 }
/// );
/// assert_eq!(
///     Thing::codec_read(&json!({"type": "second", "value": ""})).unwrap(),
///     Thing::B { value: "".to_string() }
/// );
/// ```
///
/// If every variant in your enum is a map, and you have another type elsewhere
/// that tries to flatten this enum, then it will not compile unless you also
/// mark the enum with `#[codec(is_map)]`.
///
/// ```
/// # use azalea_codec::Codec;
/// #[derive(Codec, Debug, PartialEq)]
/// struct Other {
///     #[codec(flatten)]
///     thing: Thing,
/// }
/// #[derive(Codec, Debug, PartialEq)]
/// #[codec(is_map)]
/// enum Thing {
///     A { a: i32 },
///     B(B),
/// }
/// #[derive(Codec, Debug, PartialEq)]
/// struct B {
///     b: String,
/// }
/// ```
///
/// ### Enum variants
///
/// If you have a unit variant, and you want it to be treated as an empty map,
/// you can use `#[codec(unit)]`.
///
/// ```
/// # use azalea_codec::Codec;
/// #[derive(Codec, Debug, PartialEq)]
/// enum Item {
///     Some {
///         id: String,
///     },
///     #[codec(unit)]
///     None,
/// }
/// ```
///
/// If there is an enum variant should *always* match, regardless of fields,
/// then there is `#[codec(fallback)]`. You should make sure that it's the last
/// variant.
///
/// ```
/// # use azalea_codec::Codec;
/// #[derive(Codec, Debug, PartialEq)]
/// enum Types {
///     Int(i32),
///     String(String),
///     #[codec(fallback)]
///     Unknown,
/// }
/// ```
///
/// If you have a variant which must be in the enum but that shouldn't be used
/// by `azalea-codec`, then you may use `#[codec(skip)]`. Attempting to write
/// this variant will result in an error.
///
/// ```
/// # use azalea_codec::Codec;
/// #[derive(Debug, PartialEq)]
/// struct NotCodec;
///
/// #[derive(Codec, Debug, PartialEq)]
/// enum Thing {
///     A(String),
///     B(Vec<u8>),
///     #[codec(skip)]
///     InternalType(NotCodec),
/// }
/// ```
#[proc_macro_derive(Codec, attributes(codec))]
pub fn derive_codec(input: TokenStream) -> TokenStream {
    let DeriveInput {
        ident,
        data,
        vis,
        attrs,
        generics,
    } = parse_macro_input!(input);

    let res = match data {
        syn::Data::Struct(syn::DataStruct { fields, .. }) => match fields {
            syn::Fields::Named(fields) => derive_struct::derive_codec_for_named_fields_struct(
                &vis, &attrs, &ident, &generics, fields,
            ),
            syn::Fields::Unnamed(fields) => {
                assert_eq!(
                    fields.unnamed.len(),
                    1,
                    "#[derive(Codec)] cannot be used on structs with more than one unnamed field."
                );
                derive_transparent_impl(&attrs, &ident, &fields.unnamed[0], &[], &generics)
            }
            syn::Fields::Unit => derive_unit_struct_impl(&ident),
        },
        syn::Data::Enum(syn::DataEnum { variants, .. }) => {
            derive_enum::derive_codec_for_enum(&vis, &attrs, &ident, &generics, variants)
        }
        _ => {
            panic!("#[derive(Codec)] can only be used on structs and enums")
        }
    };

    match res {
        Ok(r) => r,
        Err(e) => e.into_compile_error().into(),
    }
}

fn derive_transparent_impl(
    attrs: &[Attribute],
    ident: &Ident,
    field: &Field,
    skip_fields: &[&Field],
    generics: &Generics,
) -> syn::Result<TokenStream> {
    let struct_attrs = parse_struct_attrs(attrs)?;
    let field_attrs = parse_field_attrs(&field.attrs)?;

    let base_read_expr = if let Some(with) = &field_attrs.with {
        quote! { #with::codec_read(ops).map(|c| c.0) }
    } else {
        quote! { <_>::codec_read(ops) }
    };

    if !struct_attrs.virt.is_empty() {
        return Err(syn::Error::new(
            struct_attrs.virt[0].1.span(),
            "`#[codec(virt(...))]` does not make sense for transparent structs",
        ));
    }

    let mut skip_defaults = quote! {};
    for skipped in skip_fields {
        let field_attrs = parse_field_attrs(&skipped.attrs)?;
        let skip_ident = skipped
            .ident
            .as_ref()
            .expect("skip fields in unnamed structs are not supported");
        let default = field_attrs
            .default
            .unwrap_or_else(|| quote! { Default::default() });
        skip_defaults.extend(quote! { #skip_ident: #default, });
    }

    let read_expr;
    let write_expr;
    if let Some(field_ident) = &field.ident {
        read_expr = quote! {
            #base_read_expr.map(|#field_ident| Self { #field_ident, #skip_defaults })
        };
        write_expr = quote! { self.#field_ident };
    } else {
        read_expr = quote! { #base_read_expr.map(Self) };
        write_expr = quote! { self.0 };
    };

    let write_expr = if let Some(with) = &field_attrs.with {
        quote! { #with(#write_expr.clone()) }
    } else {
        write_expr
    };

    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    Ok(quote! {
    impl #impl_generics ::azalea_codec::Codec for #ident #ty_generics #where_clause {
        fn codec_read<O: ::azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
            #read_expr
        }
        fn codec_write<O: ::azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
            ::azalea_codec::Codec::codec_write(&#write_expr)
        }
    }
    }
    .into())
}

fn derive_unit_struct_impl(ident: &Ident) -> syn::Result<TokenStream> {
    Ok(quote! {
        impl ::azalea_codec::Codec for #ident {
            fn codec_read<O: ::azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
                <()>::codec_read(ops)?;
                Ok(Self)
            }
            fn codec_write<O: ::azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
                ::azalea_codec::Codec::codec_write(&())
            }
        }
    }
    .into())
}

pub(crate) fn make_try_from_impl(try_from: &[Type]) -> proc_macro2::TokenStream {
    let mut out = quote! {};
    for ty in try_from {
        out.extend(quote! {
            if let Ok(other) = <#ty>::codec_read(__codec_ops) {
                return Ok(other.into());
            }
        })
    }
    out
}
