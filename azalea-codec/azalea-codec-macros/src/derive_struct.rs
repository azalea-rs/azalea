use std::collections::HashSet;

use proc_macro::TokenStream;
use quote::quote;
use syn::{
    Attribute, Field, FieldsNamed, GenericParam, Generics, Ident, Visibility, ext::IdentExt,
};

use crate::{
    attrs::{self},
    derive_transparent_impl, make_try_from_impl,
};

pub fn derive_codec_for_named_fields_struct(
    vis: &Visibility,
    attrs_slice: &[Attribute],
    ident: &Ident,
    generics: &Generics,
    fields: FieldsNamed,
) -> syn::Result<TokenStream> {
    let attrs = attrs::parse_struct_attrs(attrs_slice)?;
    if attrs.transparent {
        let mut skip_fields = Vec::new();
        let mut non_skip_fields = Vec::new();
        for field in &fields.named {
            let field_attrs = attrs::parse_field_attrs(&field.attrs)?;
            if field_attrs.skip {
                skip_fields.push(field);
            } else {
                non_skip_fields.push(field)
            }
        }
        assert_eq!(
            non_skip_fields.len(),
            1,
            "cannot mark structs with more than one field as transparent"
        );
        return derive_transparent_impl(
            attrs_slice,
            ident,
            non_skip_fields[0],
            &skip_fields,
            generics,
        );
    }

    let incomplete = Ident::new(&format!("__Incomplete__{ident}"), ident.span());

    let mut incomplete_struct = quote! {};
    let mut incomplete_struct_new = quote! {};
    let mut incomplete_struct_build = quote! {};
    let mut incomplete_struct_build_extra = quote! {};

    let mut codec_read_map_item_impl = quote! {};
    let mut codec_read_map_item_remaining_impl = quote! {};
    let mut codec_write_to_map_impl = quote! {};

    incomplete_struct.extend(quote! {
        // used for error tracking in individual variants
        __result: ::azalea_codec::error::ReadResult<()>,
    });
    incomplete_struct_new.extend(quote! {
        __result: Ok(()),
    });

    // put the virtual fields before the actual ones so they get matched
    // earlier
    let mut new_fields = collect_virtual_fields(&attrs);
    let virtual_field_idents = new_fields
        .iter()
        .map(|f| f.ident.clone().unwrap())
        .collect::<HashSet<_>>();
    new_fields.extend(fields.named.clone());
    let fields = new_fields;

    for field in &fields {
        let field_name = field.ident.as_ref().expect("fields must be named");
        let field_type = &field.ty;
        let field_is_virtual = virtual_field_idents.contains(field_name);

        let attrs = attrs::parse_field_attrs(&field.attrs)?;

        let field_name_string = attrs
            .rename
            .unwrap_or_else(|| field_name.unraw().to_string());

        if attrs.flatten {
            incomplete_struct.extend(quote! {
                #field_name: <#field_type as ::azalea_codec::Codec>::Incomplete,
            });

            // cool and normal
            incomplete_struct_new.extend(quote! {
                #field_name: <<#field_type as ::azalea_codec::Codec>::Incomplete as ::azalea_codec::NewOk>::new_ok(),
            });
        } else {
            incomplete_struct.extend(quote! {
                #field_name: ::azalea_codec::error::ReadResult<#field_type>,
            });

            if attrs.optional || attrs.lenient || attrs.skip || attrs.optional_always_present {
                if let Some(default) = &attrs.default {
                    incomplete_struct_new.extend(quote! {
                        #field_name: Ok(#default),
                    });
                } else {
                    incomplete_struct_new.extend(quote! {
                        #field_name: Ok(Default::default()),
                    });
                }
            } else {
                incomplete_struct_new.extend(quote! {
                    #field_name: ::azalea_codec::Incomplete::new(#field_name_string),
                });
            }
        }

        // after making the struct, switch the field type to the one in
        // attrs.with if necessary
        let field_type = if let Some(with) = &attrs.with {
            quote! { #with }
        } else {
            quote! { #field_type }
        };

        if field_is_virtual {
            // let it error if it needs to but don't save it
            incomplete_struct_build_extra.extend(quote! {
                self.#field_name.build()?;
            })
        } else {
            incomplete_struct_build.extend(quote! {
                #field_name: self.#field_name.build()?.into(),
            });
        }

        let read_fn = quote! { ::codec_read(v) };
        let read_fn = if attrs.with.is_some() {
            quote! { #read_fn.map(::azalea_codec::Interchangeable::interchangeable_from) }
        } else {
            read_fn
        };
        // update the error to help with debugging
        let read_fn = quote! { #read_fn.map_err(|e| e.while_reading_key(#field_name_string)) };

        if attrs.skip {
        } else if attrs.flatten {
            // formatted like this to more easily handle multiple flattened
            // fields
            codec_read_map_item_remaining_impl.extend(quote! {
                <#field_type as ::azalea_codec::MapCodec>::codec_read_map_item(&mut incomplete.#field_name, k, v);
                // it's possibly fine for the flattened struct to error here
                // without it being fatal, if we have a second flattened map
                // that we're going to decode next. so, we reset back the error
                // status to Ok(()) (by calling get_and_reset_result), and
                // fallthrough only if it was an error.
                if <#field_type as ::azalea_codec::MapCodec>::get_and_reset_result::<O>(&mut incomplete.#field_name).is_ok() {
                    return;
                }
            });
        } else if attrs.lenient {
            codec_read_map_item_impl.extend(quote! {
                #field_name_string => {
                    if let Ok(v) = ::azalea_codec::Codec #read_fn {
                        incomplete.#field_name = Ok(v);
                    }
                }
            });
        } else {
            codec_read_map_item_impl.extend(quote! {
                #field_name_string => {
                    incomplete.#field_name = <#field_type as ::azalea_codec::Codec> #read_fn;
                    if let Err(e) = &incomplete.#field_name {
                        incomplete.__result = Err(e.clone());
                    }
                }
            });
        }

        let field_ref = if field_is_virtual {
            quote! { <#field_type>::default() }
        } else {
            quote! { self.#field_name }
        };
        let field_ref = if let Some(with) = &attrs.with {
            quote! { <_ as ::azalea_codec::Interchangeable<#with>>::interchangeable_into(#field_ref.clone()) }
        } else {
            field_ref
        };

        if attrs.skip {
        } else if attrs.flatten {
            codec_write_to_map_impl.extend(quote! {
                ::azalea_codec::MapCodec::codec_write_to_map(&#field_ref, __codec_map)?;
            });
        } else if attrs.lenient || attrs.optional {
            let is_not_default = if let Some(compare_against) = &attrs.default {
                quote! { (#field_ref != #compare_against) }
            } else {
                quote! { !::azalea_codec::Defaultable::is_default(&#field_ref) }
            };
            codec_write_to_map_impl.extend(quote! {
                if #is_not_default {
                    __codec_map.push((
                        O::create_string( #field_name_string)?,
                        ::azalea_codec::Codec::codec_write(&#field_ref)?,
                    ));
                }
            });
        } else {
            codec_write_to_map_impl.extend(quote! {
                __codec_map.push((
                    O::create_string( #field_name_string)?,
                    ::azalea_codec::Codec::codec_write(&#field_ref)?
                ));
            })
        }
    }

    if !attrs.allow_unknown_keys {
        codec_read_map_item_remaining_impl.extend(
            quote! { incomplete.__result = Err(::azalea_codec::error::ReadError::unknown_key(name)); },
        );
    }

    let (_, ty_generics, _) = generics.split_for_impl();

    let mut impl_generics = quote! {};
    for p in &generics.params {
        impl_generics.extend(quote! { #p });
        if let GenericParam::Type(p) = p {
            // append `::azalea_codec::Codec` as a bound
            if p.bounds.is_empty() {
                impl_generics.extend(quote! { : ::azalea_codec::Codec });
            } else {
                impl_generics.extend(quote! { + ::azalea_codec::Codec });
            }
        }
        impl_generics.extend(quote! { , });
    }
    let impl_generics = if impl_generics.is_empty() {
        quote! {}
    } else {
        quote! { <#impl_generics> }
    };

    let try_from_impl = make_try_from_impl(&attrs.try_from);

    Ok(quote! {
    #[doc(hidden)]
    #[allow(nonstandard_style)]
    #vis struct #incomplete #impl_generics {
        #incomplete_struct
    }
    #[automatically_derived]
    impl #impl_generics ::azalea_codec::Incomplete for #incomplete #ty_generics {
        type Complete = #ident #ty_generics;
        fn new(_: &str) -> Self {
            Self {
                #incomplete_struct_new
            }
        }
        fn build(self) -> ::azalea_codec::error::ReadResult<Self::Complete> {
            self.__result?;
            #incomplete_struct_build_extra
            Ok(#ident {
                #incomplete_struct_build
            })
        }
    }
    #[automatically_derived]
    impl #impl_generics ::azalea_codec::NewOk for #incomplete #ty_generics {
        fn new_ok() -> Self {
            <Self as ::azalea_codec::Incomplete>::new_unnamed()
        }
    }

    #[automatically_derived]
    impl #impl_generics ::azalea_codec::MapCodec for #ident #ty_generics {
        fn codec_read_map_item<O: ::azalea_codec::Ops>(
            incomplete: &mut <Self as ::azalea_codec::Codec>::Incomplete,
            k: &O,
            v: &O,
        ) {
            if incomplete.__result.is_err() {
                return;
            }

            match k.get_string().unwrap_or_default().as_str() {
                #codec_read_map_item_impl
                name => {
                    #codec_read_map_item_remaining_impl
                }
            }
        }

        fn codec_write_to_map<O: ::azalea_codec::Ops>(&self, __codec_map: &mut Vec<(O, O)>) -> ::azalea_codec::error::WriteResult<()> {
            #codec_write_to_map_impl
            Ok(())
        }

        fn get_and_reset_result<O: ::azalea_codec::Ops>(incomplete: &mut <Self as ::azalea_codec::Codec>::Incomplete) -> ::azalea_codec::error::ReadResult<()> {
            let mut result = Ok(());
            ::std::mem::swap(&mut incomplete.__result, &mut result);
            result
        }
    }

    #[automatically_derived]
    impl #impl_generics ::azalea_codec::Codec for #ident #ty_generics {
        type Incomplete = #incomplete #ty_generics;
        fn codec_read<O: ::azalea_codec::Ops>(__codec_ops: &O) -> ::azalea_codec::error::ReadResult<Self> {
            #try_from_impl

            use ::azalea_codec::{Incomplete, MapCodec, MapLike};

            let __codec_map = __codec_ops.get_map()?;
            let mut incomplete = Self::Incomplete::new_unnamed();
            __codec_map.for_each(|k, v| {
                Self::codec_read_map_item(&mut incomplete, k, v);
            });
            incomplete.build()
        }
        fn codec_write<O: ::azalea_codec::Ops>(&self) -> ::azalea_codec::error::WriteResult<O> {
            use ::azalea_codec::MapCodec;

            let mut __codec_map = Vec::new();
            Self::codec_write_to_map(&self, &mut __codec_map)?;
            O::create_map( &__codec_map)
        }
    }
    }
    .into())
}

pub fn collect_virtual_fields(attrs: &attrs::StructAttrs) -> Vec<Field> {
    let mut virtual_fields = Vec::new();

    for (virt_attrs, virt_ident, virt_ty) in attrs.virt.iter().cloned() {
        virtual_fields.push(Field {
            attrs: virt_attrs,
            vis: Visibility::Inherited,
            modifiers: Default::default(),
            ident: Some(virt_ident),
            colon_token: None,
            ty: virt_ty,
            default: None,
        });
    }

    virtual_fields
}
