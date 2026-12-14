use std::assert_matches;

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::{ToTokens, quote};
use syn::{
    Attribute, ConstParam, Field, FieldModifiers, GenericParam, Generics, Ident, LifetimeParam,
    Type, TypeParam, Variant, Visibility, punctuated::Punctuated, spanned::Spanned, token::Comma,
};

use crate::{
    attrs, make_try_from_impl,
    utils::{self, create_codec_attr},
};

pub fn derive_codec_for_enum(
    vis: &Visibility,
    attrs: &[Attribute],
    ident: &Ident,
    generics: &Generics,
    variants: Punctuated<Variant, Comma>,
) -> TokenStream {
    let mut codec_read_impl = quote! {};
    let mut codec_write_impl = quote! {};

    let mut separate_variant_struct_decls = quote! {};

    let mut incomplete_struct = quote! {};
    let mut codec_read_map_item_impl = quote! {};
    let mut codec_write_to_map_impl = quote! {};
    let mut get_and_reset_result_impl = quote! {};
    let mut incomplete_struct_new = quote! {};
    let mut incomplete_struct_build = quote! {};

    let enum_attrs = match attrs::parse_enum_attrs(attrs) {
        Ok(a) => a,
        Err(e) => return syn::Error::into_compile_error(e).into(),
    };
    let mut used_default_snake_case_key = false;

    let mut used_variant_key_anywhere: bool = false;

    // require all of our generics to have Codec
    let mut generics = generics.clone();
    for param in &mut generics.params {
        if let GenericParam::Type(ty) = param {
            ty.bounds.push(syn::TypeParamBound::Verbatim(
                quote! { ::azalea_codec::Codec },
            ));
        }
    }

    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    for variant in &variants {
        let variant_name = &variant.ident;
        let (variant_attrs, mut unhandled_attrs) = attrs::parse_enum_variant_attrs(&variant.attrs);

        if variant_attrs.skip {
            let panic_message = format!("writing {ident}::{variant_name} is not allowed");
            codec_write_impl.extend(quote! {
                Self::#variant_name { .. } => return Err(::azalea_codec::error::WriteError::custom(#panic_message)),
            });
            continue;
        }

        let mut used_variant_key = false;

        let mut get_variant_key_type = || {
            let mut key = variant_attrs.key.clone();
            if key.is_some() {
                used_variant_key = true;
            } else if enum_attrs.default_snake_case_key {
                key = Some(utils::to_snake_case(&variant_name.to_string()));
                used_default_snake_case_key = true;
            }

            if let Some(tag_as) = &enum_attrs.tag_as {
                key.map(|key| quote! { ::azalea_codec::types::FromLiteral<#key, #tag_as> })
            } else {
                key.map(|key| quote! { ::azalea_codec::types::StringLiteral<#key> })
            }
        };

        // unit variants are to be parsed as string literals
        if variant.fields.is_empty()
            && enum_attrs.tag.is_none()
            && !variant_attrs.unit
            && !variant_attrs.fallback
        {
            let Some(key_type) = get_variant_key_type() else {
                return syn::Error::new(
                    variant.ident.span(),
                    "Got a unit variant without a key.
You must do one of the following:
- Add #[codec(key = \"...\")] to this unit variant.
- To set default keys for all fields, add #[codec(default_snake_case_key)] to the enum declaration.
- Otherwise, if this variant was deliberately meant to match on an empty map, use #[codec(unit)].",
                )
                .to_compile_error()
                .into();
            };
            codec_read_impl.extend(quote! {
                match <#key_type>::codec_read(__codec_ops) {
                    Ok(v) => {
                        return Ok(Self::#variant_name);
                    }
                    Err(e) => {
                        __errors.push((stringify!(#variant_name), e));
                    }
                }
            });
            codec_write_impl.extend(quote! {
                Self::#variant_name => ::azalea_codec::Codec::codec_write(&<#key_type>::default()),
            });
            continue;
        }

        let first_variant_field = variant.fields.iter().next();

        // whether the fields in this variant are to be named, which would
        // require us to split it into a separate struct
        let mut is_treated_as_named_enum = false;
        let mut is_actually_named_enum = false;

        if let Some(first) = first_variant_field
            && first.ident.is_some()
        {
            is_treated_as_named_enum = true;
            is_actually_named_enum = true;
        } else if enum_attrs.tag.is_some() {
            is_treated_as_named_enum = true;
            // rust lets us pretend that a unit enum is named
            is_actually_named_enum = first_variant_field.is_none();
        }

        let field_type: syn::Type;
        let mut debug_field_name_string = variant.ident.to_string();

        fn filter_attributes_in_fields(fields: &mut Punctuated<Field, Comma>) {
            for f in fields {
                f.attrs = attrs::filter_codec_attrs(&f.attrs)
                    .into_iter()
                    .cloned()
                    .collect();
            }
        }
        let incomplete_variant_field_name = Ident::new(
            &utils::to_snake_case(&variant_name.to_string()),
            variant_name.span(),
        );

        if is_treated_as_named_enum {
            // named enum

            // to make handling named enums easier, when making the Incomplete
            // struct we move out the contents of the variant into a separate
            // struct that's marked #[derive(Codec)]
            debug_field_name_string = format!("{ident}::{variant_name}");
            // field type now becomes the name of the struct
            let field_type_ident =
                Ident::new(&format!("Codec__{ident}__{variant_name}"), ident.span());
            let ty_generics_turbofish = ty_generics.as_turbofish();
            field_type = syn::Type::Verbatim(quote! { #field_type_ident #ty_generics_turbofish });

            let mut field_names = Vec::new();
            let mut phantomdata_field_names = Vec::new();
            let mut construct_extracted_struct = quote! {};

            let mut variant_struct_contents = variant.fields.clone();
            // remove the attributes that aren't #[codec(...)]
            match &mut variant_struct_contents {
                syn::Fields::Named(f) => filter_attributes_in_fields(&mut f.named),
                syn::Fields::Unnamed(f) => filter_attributes_in_fields(&mut f.unnamed),
                _ => {}
            }
            variant_struct_contents = match variant_struct_contents {
                // if it's unnamed, convert it into a named enum
                syn::Fields::Unnamed(f) => {
                    let mut f = f.unnamed;
                    assert_eq!(f.len(), 1);
                    // #[codec(flatten)] value
                    let span = f.span();
                    f[0].ident = Some(Ident::new("value", span));
                    f[0].attrs.push(create_codec_attr(quote! { flatten }));
                    syn::Fields::Named(syn::FieldsNamed {
                        brace_token: Default::default(),
                        named: f,
                    })
                }
                // and if it's a unit struct, also make it a named enum to make
                // it easier if we want to add fields later
                syn::Fields::Unit => syn::Fields::Named(syn::FieldsNamed {
                    brace_token: Default::default(),
                    named: Default::default(),
                }),
                _ => variant_struct_contents,
            };

            // now add PhantomData fields if we have generics
            match &mut variant_struct_contents {
                syn::Fields::Named(f) => {
                    for generic in &generics.params {
                        let generic = generic.clone();
                        let (generic, generic_name) = match generic {
                            GenericParam::Lifetime(l) => (
                                GenericParam::Lifetime(LifetimeParam {
                                    lifetime: l.lifetime.clone(),
                                    attrs: Default::default(),
                                    colon_token: Default::default(),
                                    bounds: Default::default(),
                                }),
                                format!("lifetime__{}", l.lifetime.ident.to_string()),
                            ),
                            GenericParam::Type(t) => (
                                GenericParam::Type(TypeParam {
                                    ident: t.ident.clone(),
                                    attrs: Default::default(),
                                    colon_token: Default::default(),
                                    bounds: Default::default(),
                                    default: Default::default(),
                                }),
                                t.ident.to_string(),
                            ),
                            GenericParam::Const(c) => (
                                GenericParam::Const(ConstParam {
                                    ident: c.ident.clone(),
                                    attrs: Default::default(),
                                    const_token: Default::default(),
                                    colon_token: Default::default(),
                                    ty: c.ty,
                                    default: Default::default(),
                                }),
                                c.ident.to_string(),
                            ),
                        };

                        let phantomdata_field_ident = Ident::new(
                            &format!("__phantom_data_{generic_name}"),
                            Span::call_site(),
                        );

                        phantomdata_field_names.push(phantomdata_field_ident.clone());
                        f.named.push(Field {
                            attrs: vec![create_codec_attr(quote! { skip })],
                            vis: Visibility::Inherited,
                            modifiers: FieldModifiers::default(),
                            ident: Some(phantomdata_field_ident),
                            colon_token: Some(Default::default()),
                            ty: Type::Verbatim(quote! { ::std::marker::PhantomData<#generic> }),
                            default: None,
                        })
                    }
                }
                _ => unreachable!(),
            };

            let mut variant_codec_attrs = quote! {};

            let variant_struct_contents = if let Some(tag) = &enum_attrs.tag {
                // if we're using a tag, modify every variant struct to include
                // a __codec_tag string literal field

                let key_type = get_variant_key_type();
                let Some(key_type) = key_type else {
                    return syn::Error::new(
                        variant.ident.span(),
                        "when #[codec(tag = \"...\")] is set on an enum, you must either set #[codec(key = \"...\")] for all variants, or add #[codec(default_snake_case_key)] to the enum declaration"
                    ).to_compile_error().into();
                };
                used_variant_key = true;

                if !variant_attrs.fallback {
                    variant_codec_attrs.extend(quote! {
                        #[codec(virt(
                            #[codec(rename = #tag)]
                            __codec_tag: #key_type
                        ))]
                    });
                }

                let syn::Fields::Named(f) = variant_struct_contents else {
                    unreachable!();
                };
                let f = &f.named;
                for field in f {
                    field_names.push(field.ident.clone().unwrap());
                }
                quote! { { #f } }
            } else {
                for field in variant.fields.iter() {
                    let field_name = field
                        .ident
                        .as_ref()
                        .expect("cannot mix named and unnamed fields in Codec enums");
                    field_names.push(field_name.clone());
                }
                quote! { #variant_struct_contents }
            };

            for a in unhandled_attrs.drain(..) {
                variant_codec_attrs.extend(quote! {#a});
            }
            if variant_attrs.fallback {
                variant_codec_attrs.extend(quote! {
                    #[codec(allow_unknown_keys)]
                });
            }

            separate_variant_struct_decls.extend(quote! {
                #[doc(hidden)]
                #[allow(nonstandard_style)]
                #[derive(::azalea_codec::Codec)]
                #variant_codec_attrs
                #vis struct #field_type_ident #impl_generics #where_clause #variant_struct_contents
            });

            let mut comma_separated_field_names = quote! {};
            for field_name in &field_names {
                comma_separated_field_names.extend(quote! { #field_name, });
                construct_extracted_struct.extend(quote! { #field_name: #field_name.clone(), });
            }
            for phantomdata_field_name in &phantomdata_field_names {
                construct_extracted_struct
                    .extend(quote! { #phantomdata_field_name: ::std::marker::PhantomData, });
            }

            let construct_extracted_struct = quote! { #field_type { #construct_extracted_struct } };
            let construct_variant_inner = if is_actually_named_enum {
                quote! { { #comma_separated_field_names } }
            } else {
                quote! { (value) }
            };
            let construct_variant = quote! { Self::#variant_name #construct_variant_inner };

            comma_separated_field_names.extend(quote! { .. });

            codec_read_impl.extend(quote! {
                match <#field_type>::codec_read(__codec_ops) {
                    Ok(#field_type { #comma_separated_field_names }) => {
                        return Ok(#construct_variant);
                    }
                    Err(e) => {
                        __errors.push((#debug_field_name_string, e));
                    }
                }
            });

            codec_write_impl.extend(quote! {
                #construct_variant => {
                    ::azalea_codec::Codec::codec_write(&#construct_extracted_struct)
                },
            });

            codec_write_to_map_impl.extend(quote! {
                #construct_variant => ::azalea_codec::MapCodec::codec_write_to_map(
                    &#construct_extracted_struct,
                    __map
                ),
            });

            incomplete_struct_build.extend(quote! {
                if let Ok(#field_type { #comma_separated_field_names }) = self.#incomplete_variant_field_name.build() {
                    return Ok(Self::Complete::#variant_name #construct_variant_inner);
                }
            });
        } else {
            // unnamed enum
            assert_matches!(
                variant.fields.len(),
                // 0 is only possible when using #[codec(unit)]
                0 | 1,
                "unnamed enum variants must have exactly one field"
            );
            if let Some(first_variant_field) = first_variant_field {
                field_type = first_variant_field.ty.clone();
            } else {
                field_type = syn::Type::Tuple(syn::TypeTuple {
                    attrs: Default::default(),
                    paren_token: Default::default(),
                    elems: Default::default(),
                });
            }

            let construct_variant;
            let value_ident;
            let value_ref;
            if variant_attrs.unit || variant_attrs.fallback {
                value_ident = quote! { () };
                value_ref = quote! { &() };
                construct_variant = quote! { Self::#variant_name };
            } else {
                value_ident = quote! { v };
                value_ref = quote! { v };
                construct_variant = quote! { Self::#variant_name(#value_ident) };
            };

            codec_read_impl.extend(quote! {
                match <#field_type>::codec_read(__codec_ops) {
                    Ok(#value_ident) => {
                        return Ok(#construct_variant);
                    }
                    Err(e) => {
                        __errors.push((stringify!(#field_type), e));
                    }
                }
            });
            codec_write_impl.extend(quote! {
                #construct_variant => ::azalea_codec::Codec::codec_write(#value_ref),
            });

            codec_write_to_map_impl.extend(quote! {
                #construct_variant => ::azalea_codec::MapCodec::codec_write_to_map(#value_ref, __map),
            });

            incomplete_struct_build.extend(quote! {
                if let Ok(v) = self.#incomplete_variant_field_name.build() {
                    return Ok(Self::Complete::#variant_name(v));
                }
            });
        }
        incomplete_struct.extend(quote! {
            #incomplete_variant_field_name: <#field_type as ::azalea_codec::Codec>::Incomplete,
        });
        codec_read_map_item_impl.extend(quote! {
            <#field_type as ::azalea_codec::MapCodec>::codec_read_map_item(&mut incomplete.#incomplete_variant_field_name, k, v);
        });
        get_and_reset_result_impl.extend(quote! {
            if <#field_type as ::azalea_codec::MapCodec>::get_and_reset_result::<O>(&mut incomplete.#incomplete_variant_field_name).is_ok() {
                return Ok(());
            }
        });
        incomplete_struct_new.extend(quote! {
            #incomplete_variant_field_name: ::azalea_codec::Incomplete::new(#debug_field_name_string),
        });

        if variant_attrs.key.is_some() && !used_variant_key {
            panic!("unused #[codec(key = \"...\")]")
        }
        used_variant_key_anywhere |= used_variant_key;
        if let Some(attr) = unhandled_attrs.first() {
            panic!("unknown attribute {}", attr.to_token_stream())
        }
    }

    if enum_attrs.default_snake_case_key && !used_default_snake_case_key {
        panic!("unused #[codec(used_default_snake_case_key)]");
    }
    if enum_attrs.tag_as.is_some() && !used_variant_key_anywhere {
        panic!("unused #[codec(tag_as = ...)]");
    }

    let (incomplete, incomplete_ty) = if enum_attrs.is_map {
        let ident = Ident::new(&format!("__Incomplete__{ident}"), ident.span());
        (ident.to_token_stream(), quote! {#ident})
    } else {
        (
            quote! {},
            quote! { ::azalea_codec::error::ReadResult<Self> },
        )
    };

    let mut impl_generics_inner = quote! {};
    for param in &generics.params {
        if !impl_generics_inner.is_empty() {
            impl_generics_inner.extend(quote! {,});
        }
        let mut param = param.clone();
        if let GenericParam::Type(ty) = &mut param {
            ty.default = None;
        }
        impl_generics_inner.extend(quote! { #param });
    }

    let try_from_impl = make_try_from_impl(&enum_attrs.try_from);

    let mut out = quote! {
    #separate_variant_struct_decls

    #[automatically_derived]
    impl <#impl_generics_inner> ::azalea_codec::Codec for #ident #ty_generics {
        type Incomplete = #incomplete_ty;
        fn codec_read<O: ::azalea_codec::Ops>(__codec_ops: &O) -> ::azalea_codec::error::ReadResult<Self> {
            #try_from_impl

            let mut __errors = Vec::<(&'static str, ::azalea_codec::error::ReadError)>::new();

            #codec_read_impl

            Err(::azalea_codec::error::ReadError::no_variants_matched(__errors))
        }

        fn codec_write<O: ::azalea_codec::Ops>(&self) -> ::azalea_codec::error::WriteResult<O> {
            match self {
                #codec_write_impl
            }
        }
    }

    };

    if enum_attrs.is_map {
        out.extend(quote! {
            #[doc(hidden)]
            #[allow(nonstandard_style)]
            #vis struct #incomplete {
                #incomplete_struct
            }
            #[automatically_derived]
            impl ::azalea_codec::MapCodec for #ident {
                fn codec_read_map_item<O: ::azalea_codec::Ops>(
                    incomplete: &mut #incomplete_ty,
                    k: &O,
                    v: &O,
                ) {
                    #codec_read_map_item_impl
                }
                fn codec_write_to_map<O: ::azalea_codec::Ops>(&self, __map: &mut Vec<(O, O)>) -> ::azalea_codec::error::WriteResult<()> {
                    match self {
                        #codec_write_to_map_impl
                        _ => Err(azalea_codec::error::WriteError::custom(
                            "used #[codec(flatten)] on something that's not a map",
                        ))
                    }
                }
                fn get_and_reset_result<O: ::azalea_codec::Ops>(
                    incomplete: &mut #incomplete_ty,
                ) -> ::azalea_codec::error::ReadResult<()> {
                    #get_and_reset_result_impl
                    Err(::azalea_codec::error::ReadError::custom(
                        "every variant failed",
                    ))
                }
            }

            #[automatically_derived]
            impl ::azalea_codec::Incomplete for #incomplete {
                type Complete = #ident;
                fn new(_: &str) -> Self {
                    Self {
                        #incomplete_struct_new
                    }
                }
                fn build(self) -> ::azalea_codec::error::ReadResult<Self::Complete> {
                    #incomplete_struct_build
                    Err(::azalea_codec::error::ReadError::custom(
                        "couldn't build any variant",
                    ))
                }
            }

            #[automatically_derived]
            impl ::azalea_codec::NewOk for #incomplete_ty {
                fn new_ok() -> Self {
                    <Self as ::azalea_codec::Incomplete>::new_unnamed()
                }
            }

        })
    }

    out.into()
}
