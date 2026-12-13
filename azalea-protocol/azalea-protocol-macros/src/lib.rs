mod utils;

use proc_macro::TokenStream;
use quote::quote;
use syn::{
    DeriveInput, Expr, Ident, Token, bracketed,
    parse::{Parse, ParseStream, Result},
    parse_macro_input,
};

use crate::utils::{to_camel_case, to_snake_case};

fn as_packet_derive(input: TokenStream, state: proc_macro2::TokenStream) -> TokenStream {
    let DeriveInput { ident, data, .. } = parse_macro_input!(input);

    // technically it would still work with enums and non-named structs but for
    // consistency in the api it's nicer if they are all just structs, which is
    // why we enforce this here
    let syn::Data::Struct(syn::DataStruct { fields, .. }) = &data else {
        panic!("#[derive(*Packet)] can only be used on structs")
    };
    let (syn::Fields::Named(_) | syn::Fields::Unit) = fields else {
        panic!("#[derive(*Packet)] can only be used on structs with named fields")
    };

    let variant_name = variant_name_from(&ident);

    let contents = quote! {
        impl crate::packets::Packet<#state> for #ident {
            fn into_variant(self) -> #state {
                #state::#variant_name(self)
            }
        }
    };

    contents.into()
}

#[proc_macro_derive(ServerboundGamePacket, attributes(var))]
pub fn derive_s_game_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(input, quote! {crate::packets::game::ServerboundGamePacket})
}
#[proc_macro_derive(ServerboundHandshakePacket, attributes(var))]
pub fn derive_s_handshake_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(
        input,
        quote! {crate::packets::handshake::ServerboundHandshakePacket},
    )
}
#[proc_macro_derive(ServerboundLoginPacket, attributes(var))]
pub fn derive_s_login_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(
        input,
        quote! {crate::packets::login::ServerboundLoginPacket},
    )
}
#[proc_macro_derive(ServerboundStatusPacket, attributes(var))]
pub fn derive_s_status_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(
        input,
        quote! {crate::packets::status::ServerboundStatusPacket},
    )
}
#[proc_macro_derive(ServerboundConfigPacket, attributes(var))]
pub fn derive_s_config_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(
        input,
        quote! {crate::packets::config::ServerboundConfigPacket},
    )
}

#[proc_macro_derive(ClientboundGamePacket, attributes(var))]
pub fn derive_c_game_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(input, quote! {crate::packets::game::ClientboundGamePacket})
}
#[proc_macro_derive(ClientboundHandshakePacket, attributes(var))]
pub fn derive_c_handshake_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(
        input,
        quote! {crate::packets::handshake::ClientboundHandshakePacket},
    )
}
#[proc_macro_derive(ClientboundLoginPacket, attributes(var))]
pub fn derive_c_login_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(
        input,
        quote! {crate::packets::login::ClientboundLoginPacket},
    )
}
#[proc_macro_derive(ClientboundStatusPacket, attributes(var))]
pub fn derive_c_status_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(
        input,
        quote! {crate::packets::status::ClientboundStatusPacket},
    )
}
#[proc_macro_derive(ClientboundConfigPacket, attributes(var))]
pub fn derive_c_config_packet(input: TokenStream) -> TokenStream {
    as_packet_derive(
        input,
        quote! {crate::packets::config::ClientboundConfigPacket},
    )
}

struct PacketList {
    packets: Vec<DeclaredPacket>,
}
struct DeclaredPacket {
    packet_name: Ident,
    location: Option<syn::Path>,
}

impl Parse for PacketList {
    fn parse(input: ParseStream) -> Result<Self> {
        let mut packets = vec![];

        // example:
        // change_difficulty,
        // keep_alive,
        while let Ok(packet_name) = input.parse::<Ident>() {
            let location = if input.parse::<Token![:]>().is_ok() {
                Some(input.parse::<syn::Path>()?)
            } else {
                None
            };

            packets.push(DeclaredPacket {
                packet_name,
                location,
            });
            if input.parse::<Token![,]>().is_err() {
                break;
            }
        }

        Ok(PacketList { packets })
    }
}

struct DeclareStatePackets {
    name: Ident,
    clientbound: PacketList,
    serverbound: PacketList,
}

impl Parse for DeclareStatePackets {
    fn parse(input: ParseStream) -> Result<Self> {
        let name = input.parse()?;
        input.parse::<Token![,]>()?;

        let clientbound_token: Ident = input.parse()?;
        if clientbound_token != "Clientbound" {
            return Err(syn::Error::new(
                clientbound_token.span(),
                "Expected `Clientbound`",
            ));
        }
        input.parse::<Token![=>]>()?;
        let content;
        bracketed!(content in input);
        let clientbound = content.parse()?;

        input.parse::<Token![,]>()?;

        let serverbound_token: Ident = input.parse()?;
        if serverbound_token != "Serverbound" {
            return Err(syn::Error::new(
                serverbound_token.span(),
                "Expected `Serverbound`",
            ));
        }
        input.parse::<Token![=>]>()?;
        let content;
        bracketed!(content in input);
        let serverbound = content.parse()?;

        Ok(DeclareStatePackets {
            name,
            serverbound,
            clientbound,
        })
    }
}
#[proc_macro]
pub fn declare_state_packets(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeclareStatePackets);

    let clientbound_state_name =
        Ident::new(&format!("Clientbound{}", input.name), input.name.span());
    let serverbound_state_name =
        Ident::new(&format!("Serverbound{}", input.name), input.name.span());

    let state_name_litstr = syn::LitStr::new(&input.name.to_string(), input.name.span());

    fn protocol_packet_impl(
        packet_name_idents: &[DeclaredPacket],
        direction: &str,
        directional_state_name: &Ident,
        state_name_litstr: &syn::LitStr,
    ) -> proc_macro2::TokenStream {
        let mut mod_and_use_statements_contents = quote! {};
        let has_serverbound_packets = !packet_name_idents.is_empty();

        let mut directional_enum_contents = quote! {};
        let mut directional_id_match_contents = quote! {};
        let mut directional_name_match_contents = quote! {};
        let mut directional_to_dyn_match_contents = quote! {};
        let mut directional_write_match_contents = quote! {};
        let mut directional_read_match_contents = quote! {};

        for (id, declared_packet) in packet_name_idents.iter().enumerate() {
            let id = id as u32;
            let packet_name = &declared_packet.packet_name;

            let struct_name = packet_name_to_struct_name(packet_name, direction);
            let module_name = packet_name_to_module_name(packet_name, direction);
            let variant_name = packet_name_to_variant_name(packet_name);
            let packet_name_litstr = syn::LitStr::new(&packet_name.to_string(), packet_name.span());

            if let Some(location) = &declared_packet.location {
                mod_and_use_statements_contents.extend(quote! {
                    pub use #location::{self, #struct_name};
                });
            } else {
                mod_and_use_statements_contents.extend(quote! {
                    pub mod #module_name;
                    pub use #module_name::#struct_name;
                });
            }

            directional_enum_contents.extend(quote! {
                #variant_name(#module_name::#struct_name),
            });
            directional_id_match_contents.extend(quote! {
                Self::#variant_name(..) => #id,
            });
            directional_name_match_contents.extend(quote! {
                Self::#variant_name(..) => #packet_name_litstr,
            });
            directional_to_dyn_match_contents.extend(quote! {
                Self::#variant_name(p) => p,
            });
            directional_write_match_contents.extend(quote! {
                Self::#variant_name(packet) => azalea_buf::AzBuf::azalea_write(packet, ctx, buf),
            });
            directional_read_match_contents.extend(quote! {
            #id => {
                // separated into a separate function to reduce stack space
                fn parse(ctx: azalea_buf::Ctx, buf: &mut std::io::Cursor<&[u8]>) -> Result<#directional_state_name, Box<crate::read::ReadPacketError>> {
                    let data = <#struct_name as azalea_buf::AzBuf>::azalea_read(ctx, buf).map_err(|e| crate::read::ReadPacketError::Parse {
                        source: e,
                        packet_id: #id,
                        packet_name: #packet_name_litstr.to_string(),
                    })?;
                    #[cfg(debug_assertions)]
                    {
                        let mut leftover = Vec::new();
                        let _ = std::io::Read::read_to_end(buf, &mut leftover);
                        if !leftover.is_empty() {
                            return Err(Box::new(crate::read::ReadPacketError::LeftoverData { packet_name: #packet_name_litstr.to_string(), data: leftover }));
                        }
                    }
                    Ok(#directional_state_name::#variant_name(data))
                };
                parse
            },
        });
        }

        if !has_serverbound_packets {
            directional_id_match_contents.extend(quote! {
                _ => unreachable!("This enum is empty and can't exist.")
            });
            directional_name_match_contents.extend(quote! {
                _ => unreachable!("This enum is empty and can't exist.")
            });
            directional_to_dyn_match_contents.extend(quote! {
                _ => unreachable!("This enum is empty and can't exist.")
            });
            directional_write_match_contents.extend(quote! {
                _ => unreachable!("This enum is empty and can't exist.")
            });
        }

        quote! {
            #mod_and_use_statements_contents

            #[derive(Clone, Debug, PartialEq)]
            pub enum #directional_state_name
            where
                Self: Sized,
            {
                #directional_enum_contents
            }

            #[allow(unreachable_code)]
            impl crate::packets::ProtocolPacket for #directional_state_name {
                fn id(&self) -> u32 {
                    match self {
                        #directional_id_match_contents
                    }
                }
                fn name(&self) -> &'static str {
                    match self {
                        #directional_name_match_contents
                    }
                }
                fn to_dyn(&self) -> &dyn crate::packets::Packet<Self> {
                    match self {
                        #directional_to_dyn_match_contents
                    }
                }


                fn write(&self, ctx: ::azalea_buf::Ctx, buf: &mut impl std::io::Write) -> std::io::Result<()> {
                    match self {
                        #directional_write_match_contents
                    }
                }

                /// Read a packet by its ID, `ConnectionProtocol`, and flow.
                fn read(
                    id: u32,
                    ctx: ::azalea_buf::Ctx,
                    buf: &mut std::io::Cursor<&[u8]>,
                ) -> Result<#directional_state_name, Box<crate::read::ReadPacketError>>
                where
                    Self: Sized,
                {
                    let parse_fn: fn(ctx: azalea_buf::Ctx, buf: &mut std::io::Cursor<&[u8]>) -> Result<#directional_state_name, Box<crate::read::ReadPacketError>> = match id {
                        #directional_read_match_contents
                        _ => return Err(Box::new(crate::read::ReadPacketError::UnknownPacketId { state_name: #state_name_litstr.to_string(), id })),
                    };
                    parse_fn(ctx, buf)
                }
            }

            impl crate::packets::Packet<#directional_state_name> for #directional_state_name {
                /// No-op, exists so you can pass a packet enum when a Packet<> is expected.
                fn into_variant(self) -> #directional_state_name {
                    self
                }
            }
        }
    }

    let mut contents = quote! {};
    contents.extend(protocol_packet_impl(
        &input.serverbound.packets,
        "serverbound",
        &serverbound_state_name,
        &state_name_litstr,
    ));
    contents.extend(protocol_packet_impl(
        &input.clientbound.packets,
        "clientbound",
        &clientbound_state_name,
        &state_name_litstr,
    ));

    contents.into()
}

fn variant_name_from(name: &syn::Ident) -> syn::Ident {
    // remove "<direction>Bound" from the start and "Packet" from the end
    let mut variant_name = name.to_string();
    if variant_name.starts_with("Clientbound") {
        variant_name = variant_name["Clientbound".len()..].to_string();
    } else if variant_name.starts_with("Serverbound") {
        variant_name = variant_name["Serverbound".len()..].to_string();
    }
    syn::Ident::new(&variant_name, name.span())
}

fn packet_name_to_struct_name(name: &syn::Ident, direction: &str) -> syn::Ident {
    let struct_name_snake = format!("{direction}_{name}");
    let struct_name = to_camel_case(&struct_name_snake);
    syn::Ident::new(&struct_name, name.span())
}
fn packet_name_to_module_name(name: &syn::Ident, direction: &str) -> syn::Ident {
    let module_name_snake = format!("{}_{name}", direction.chars().next().unwrap());
    let module_name = to_snake_case(&module_name_snake);
    syn::Ident::new(&module_name, name.span())
}
fn packet_name_to_variant_name(name: &syn::Ident) -> syn::Ident {
    let variant_name = to_camel_case(&name.to_string());
    syn::Ident::new(&variant_name, name.span())
}

struct DeclarePacketHandlers {
    packet_enum: Ident,
    packet_var: Expr,
    handler: Ident,
    packets: Box<[syn::Path]>,
}
impl Parse for DeclarePacketHandlers {
    fn parse(input: ParseStream) -> Result<Self> {
        let packet_enum = input.parse()?;
        input.parse::<Token![,]>()?;
        let packet_var = input.parse()?;
        input.parse::<Token![,]>()?;
        let handler = input.parse()?;
        input.parse::<Token![,]>()?;

        let packets_inner;
        bracketed!(packets_inner in input);
        let packets = packets_inner
            .parse_terminated(syn::Path::parse, Token![,])?
            .into_iter()
            .collect::<Box<[_]>>();

        Ok(Self {
            packet_enum,
            packet_var,
            handler,
            packets,
        })
    }
}
#[proc_macro]
pub fn declare_packet_handlers(input: TokenStream) -> TokenStream {
    let DeclarePacketHandlers {
        packet_enum,
        packet_var,
        handler,
        packets,
    } = parse_macro_input!(input as DeclarePacketHandlers);
    // needs to be a proc macro to be able to convert snake_case to camelCase

    let mut inner = quote! {};
    for packet in packets {
        let mut packet_camel = packet.clone();
        let packet_last_ident = &mut packet_camel.segments.last_mut().unwrap().ident;
        *packet_last_ident = Ident::new(
            &to_camel_case(&packet_last_ident.to_string()),
            packet_last_ident.span(),
        );

        inner.extend(quote! {
            #packet_enum::#packet_camel(p) => #handler.#packet(p),
        });
    }

    quote! {
        match #packet_var {
            #inner
        }
    }
    .into()
}
