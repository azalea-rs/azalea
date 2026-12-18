macro_rules! data_registry {
    (
        $(#[$enum_attrs:meta])*
        enum $enum_name:ident => $registry_name:literal {
            $(
                $(#[$variant_attrs:meta])*
                $variant:ident => $variant_name:expr
            ),* $(,)?
        }
    ) => {
        $(#[$enum_attrs])*
        #[derive(Clone, Debug, Eq, Ord, PartialOrd, Hash, PartialEq)]
        #[repr(u32)]
        pub enum $enum_name {
            $(
                $(#[$variant_attrs])*
                $variant
            ),*,
            // boxed to reduce the size of the enum in the common case
            Other(Box<Identifier>)
        }
        impl $enum_name {
            /// A static slice containing all known variants of this registry
            /// key (except, of course, the `Other` variant).
            pub const ALL: &'static [Self] = &[
                $(
                    Self::$variant
                ),*
            ];

            /// Convert this registry into an identifier.
            pub fn into_ident(&self) -> Identifier {
                self.clone().into()
            }

            /// Returns the variant index for this registry instance.
            ///
            /// This is used interally when representing untyped registries.
            /// These numbers are meaningless outside of that context, and
            /// particularly they do not mean anything in terms of the Minecraft
            /// protocol.
            fn as_internal_variant_id(&self) -> u32 {
                // https://doc.rust-lang.org/std/mem/fn.discriminant.html#accessing-the-numeric-value-of-the-discriminant
                unsafe { *(self as *const Self as *const u32) }
            }
            fn from_internal_variant_id(id: u32) -> Option<Self> {
                if id as usize >= Self::ALL.len() {
                    return None;
                }
                // SAFETY: we can't transmute because the enum is more than
                // 32 bits, but since it's marked as #[repr(u32)], we know that
                // the discriminant must be at the start of its representation.
                // also, we just checked above that the ID is in bounds.
                let mut new = std::mem::MaybeUninit::<Self>::uninit();
                unsafe { new.as_mut_ptr().cast::<u32>().write(id) };
                Some(unsafe { new.assume_init() })
            }
        }
        #[doc(hidden)]
        #[deprecated = "renamed; remove the Key"]
        pub type ${ concat($enum_name, Key) } = $enum_name;


        impl crate::Registry for $enum_name {
            const NAME: Identifier = Identifier::const_new($registry_name);
            fn from_id(ctx: azalea_buf::Ctx, id: u32) -> Result<Self, azalea_buf::BufReadError> {
                crate::data::resolving::protocol_id_to_registry(ctx, id)
            }
            fn to_id(&self, ctx: azalea_buf::Ctx) -> std::io::Result<u32> {
                crate::data::resolving::registry_to_protocol_id(self, ctx)
            }

            fn into_untyped_registry_enum(self) -> UntypedRegistryEnum {
                // this could also be implemented as `self.to_untyped_registry_ref().to_owned()`
                // i think, but this implementation doesn't have to clone
                // anything so it's more performant :)
                match self {
                    $enum_name::Other(ident) => UntypedRegistryEnum::Other(ident),
                    _ => UntypedRegistryEnum::Id(self.as_internal_variant_id())
                }
            }
            fn to_untyped_registry_ref(&self) -> UntypedRegistryEnumRef<'_> {
                match self {
                    $enum_name::Other(ident) => UntypedRegistryEnumRef::Other(ident),
                    _ => UntypedRegistryEnumRef::Id(self.as_internal_variant_id())
                }
            }
            fn try_from_untyped_registry_enum(r: UntypedRegistryEnum) -> Option<Self> {
                match r {
                    // it's possible for this to return an incorrect result (if
                    // the untyped registry does not correspond to the right
                    // registry), but since from_internal_variant_id is checked,
                    // this will never UB.
                    UntypedRegistryEnum::Id(id) => Self::from_internal_variant_id(id),
                    UntypedRegistryEnum::Other(ident) => Some(Self::Other(ident)),
                }
            }
        }
        impl AzBuf for $enum_name {
            fn azalea_read(
                ctx: azalea_buf::Ctx,
                buf: &mut std::io::Cursor<&[u8]>,
            ) -> Result<Self, azalea_buf::BufReadError> {
                let id = u32::azalea_read_var(ctx, buf)?;
                crate::Registry::from_id(ctx, id)
            }

            fn azalea_write(
                &self,
                ctx: azalea_buf::Ctx,
                buf: &mut impl std::io::prelude::Write,
            ) -> std::io::Result<()> {
                let id = crate::Registry::to_id(self, ctx)?;
                id.azalea_write_var(ctx, buf)
            }
        }

        impl From<Identifier> for $enum_name {
            fn from(ident: Identifier) -> Self {
                if ident.namespace() != "minecraft" {
                    return Self::Other(Box::new(ident));
                }
                match ident.path() {
                    $(
                        $variant_name => Self::$variant
                    ),*,
                    _ => Self::Other(Box::new(ident))
                }
            }
        }
        impl From<$enum_name> for Identifier {
            fn from(registry: $enum_name) -> Self {
                match registry {
                    $(
                        // TODO: would be nicer to use Identifier::const_new for this
                        $enum_name::$variant => Identifier::const_new($variant_name)
                    ),*,
                    $enum_name::Other(ident) => *ident
                }
            }
        }

        impl azalea_codec::Codec for $enum_name {
            fn codec_read<O: azalea_codec::Ops>(ops: &O) -> azalea_codec::error::ReadResult<Self> {
                Identifier::codec_read(ops).map(Self::from)
            }
            fn codec_write<O: azalea_codec::Ops>(&self) -> azalea_codec::error::WriteResult<O> {
                Identifier::from(self.clone()).codec_write()
            }
        }
    };
}

pub(crate) use data_registry;
