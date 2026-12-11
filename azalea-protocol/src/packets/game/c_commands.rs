use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufVar, BufReadError, impl_azbuf_bitset};
use azalea_core::{bitset::FixedBitSet, identifier::Identifier};
use azalea_protocol_macros::ClientboundGamePacket;
use tracing::warn;

#[derive(AzBuf, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundCommands {
    pub entries: Vec<BrigadierNodeStub>,
    #[var]
    pub root_index: u32,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct BrigadierNodeStub {
    pub is_executable: bool,
    pub children: Vec<u32>,
    pub redirect_node: Option<u32>,
    pub node_type: NodeType,
    pub is_restricted: bool,
}

#[derive(Clone, Debug, Eq)]
pub struct BrigadierNumber<T> {
    pub min: Option<T>,
    pub max: Option<T>,
}
impl<T> BrigadierNumber<T> {
    pub fn new(min: Option<T>, max: Option<T>) -> BrigadierNumber<T> {
        BrigadierNumber { min, max }
    }
}
impl<T: PartialEq> PartialEq for BrigadierNumber<T> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.min, &self.max, &other.min, &other.max) {
            (Some(f_min), None, Some(s_min), None) => f_min == s_min,
            (None, Some(f_max), None, Some(s_max)) => f_max == s_max,
            (Some(f_min), Some(f_max), Some(s_min), Some(s_max)) => {
                f_min == s_min && f_max == s_max
            }
            (None, None, None, None) => true,
            _ => false,
        }
    }
}
struct BrigadierNumberFlags {
    min: bool,
    max: bool,
}
impl_azbuf_bitset! {
    BrigadierNumberFlags as FixedBitSet<2>,
    min = 0,
    max = 1,
}

impl<T: AzBuf> AzBuf for BrigadierNumber<T> {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let flags = BrigadierNumberFlags::azalea_read(ctx, buf)?;

        let min = if flags.min {
            Some(T::azalea_read(ctx, buf)?)
        } else {
            None
        };
        let max = if flags.max {
            Some(T::azalea_read(ctx, buf)?)
        } else {
            None
        };
        Ok(BrigadierNumber { min, max })
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        BrigadierNumberFlags {
            min: self.min.is_some(),
            max: self.max.is_some(),
        }
        .azalea_write(ctx, buf)?;

        if let Some(min) = &self.min {
            min.azalea_write(ctx, buf)?;
        }
        if let Some(max) = &self.max {
            max.azalea_write(ctx, buf)?;
        }
        Ok(())
    }
}

#[derive(AzBuf, Clone, Copy, Debug, Eq, PartialEq)]
pub enum BrigadierString {
    /// Reads a single word
    SingleWord = 0,
    // If it starts with a ", keeps reading until another " (allowing escaping
    // with \). Otherwise behaves the same as SINGLE_WORD
    QuotablePhrase = 1,
    // Reads the rest of the content after the cursor. Quotes will not be
    // removed.
    GreedyPhrase = 2,
}

// see ArgumentTypeInfos.java
#[derive(AzBuf, Clone, Debug, PartialEq)]
pub enum BrigadierParser {
    Bool,
    Float(BrigadierNumber<f32>),
    Double(BrigadierNumber<f64>),
    Integer(BrigadierNumber<i32>),
    Long(BrigadierNumber<i64>),
    String(BrigadierString),
    Entity(EntityParser),
    GameProfile,
    BlockPos,
    ColumnPos,
    Vec3,
    Vec2,
    BlockState,
    BlockPredicate,
    ItemStack,
    ItemPredicate,
    TeamColor,
    HexColor,
    FormattedText,
    Style,
    Message,
    NbtCompoundTag,
    NbtTag,
    NbtPath,
    Objective,
    ObjectiveCriteria,
    Operation,
    Particle,
    Angle,
    Rotation,
    ScoreboardSlot,
    ScoreHolder { allows_multiple: bool },
    Swizzle,
    Team,
    ItemSlot,
    ItemSlots,
    Identifier,
    Function,
    EntityAnchor,
    IntRange,
    FloatRange,
    Dimension,
    GameMode,
    Time { min: i32 },
    ResourceOrTag { registry_key: Identifier },
    ResourceOrTagKey { registry_key: Identifier },
    Resource { registry_key: Identifier },
    ResourceKey { registry_key: Identifier },
    ResourceSelector { registry_key: Identifier },
    TemplateMirror,
    TemplateRotation,
    Heightmap,
    LootTable,
    LootPredicate,
    LootModifier,
    Dialog,
    Uuid,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntityParser {
    pub single: bool,
    pub players_only: bool,
}
impl_azbuf_bitset! {
    EntityParser as FixedBitSet<2>,
    single = 0,
    players_only = 1,
}

struct BrigadierNodeStubFlags {
    node_type: u8,
    is_executable: bool,
    has_redirect: bool,
    has_suggestions_type: bool,
    is_restricted: bool,
    unused: u8,
}
impl_azbuf_bitset! {
    BrigadierNodeStubFlags as FixedBitSet<8>,
    node_type = 0..=1,
    is_executable = 2,
    has_redirect = 3,
    has_suggestions_type = 4,
    is_restricted = 5,
    unused = 6..=7,
}

// TODO: BrigadierNodeStub should have more stuff
impl AzBuf for BrigadierNodeStub {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let flags = BrigadierNodeStubFlags::azalea_read(ctx, buf)?;
        if flags.unused > 0 {
            warn!(
                "The flags from a Brigadier node are over 63. This is a bug, BrigadierParser probably needs updating.",
            );
        }

        let node_type = flags.node_type;
        let is_executable = flags.is_executable;
        let has_redirect = flags.has_redirect;
        let has_suggestions_type = flags.has_suggestions_type;
        let is_restricted = flags.is_restricted;

        let children = Vec::<u32>::azalea_read_var(ctx, buf)?;
        let redirect_node = if has_redirect {
            Some(u32::azalea_read_var(ctx, buf)?)
        } else {
            None
        };

        // argument node
        if node_type == 2 {
            let name = String::azalea_read(ctx, buf)?;
            let parser = BrigadierParser::azalea_read(ctx, buf)?;
            let suggestions_type = if has_suggestions_type {
                Some(Identifier::azalea_read(ctx, buf)?)
            } else {
                None
            };
            Ok(BrigadierNodeStub {
                is_executable,
                children,
                redirect_node,
                node_type: NodeType::Argument {
                    name,
                    parser,
                    suggestions_type,
                },
                is_restricted,
            })
        }
        // literal node
        else if node_type == 1 {
            let name = String::azalea_read(ctx, buf)?;
            Ok(BrigadierNodeStub {
                is_executable,
                children,
                redirect_node,
                node_type: NodeType::Literal { name },
                is_restricted,
            })
        } else {
            Ok(BrigadierNodeStub {
                is_executable,
                children,
                redirect_node,
                node_type: NodeType::Root,
                is_restricted,
            })
        }
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        let mut flags = BrigadierNodeStubFlags {
            node_type: 0,
            is_executable: self.is_executable,
            has_redirect: self.redirect_node.is_some(),
            has_suggestions_type: false,
            is_restricted: false,
            unused: 0,
        };

        match &self.node_type {
            NodeType::Root => {
                flags.azalea_write(ctx, buf)?;

                self.children.azalea_write_var(ctx, buf)?;

                if let Some(redirect) = self.redirect_node {
                    redirect.azalea_write_var(ctx, buf)?;
                }
            }
            NodeType::Literal { name } => {
                flags.node_type = 1;
                flags.azalea_write(ctx, buf)?;

                self.children.azalea_write_var(ctx, buf)?;

                if let Some(redirect) = self.redirect_node {
                    redirect.azalea_write_var(ctx, buf)?;
                }

                name.azalea_write(ctx, buf)?;
            }
            NodeType::Argument {
                name,
                parser,
                suggestions_type,
            } => {
                flags.node_type = 2;
                if suggestions_type.is_some() {
                    flags.has_suggestions_type = true;
                }
                flags.azalea_write(ctx, buf)?;

                self.children.azalea_write_var(ctx, buf)?;

                if let Some(redirect) = self.redirect_node {
                    redirect.azalea_write_var(ctx, buf)?;
                }

                name.azalea_write(ctx, buf)?;
                parser.azalea_write(ctx, buf)?;

                if let Some(suggestion) = suggestions_type {
                    suggestion.azalea_write(ctx, buf)?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum NodeType {
    #[default]
    Root,
    Literal {
        name: String,
    },
    Argument {
        name: String,
        parser: BrigadierParser,
        suggestions_type: Option<Identifier>,
    },
}

impl BrigadierNodeStub {
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match &self.node_type {
            NodeType::Root => None,
            NodeType::Literal { name } | NodeType::Argument { name, .. } => Some(name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_brigadier_node_stub_root() {
        let data = BrigadierNodeStub {
            is_executable: false,
            children: vec![1, 2],
            redirect_node: None,
            node_type: NodeType::Root,
            is_restricted: false,
        };
        let mut buf = Vec::new();
        data.azalea_write(Default::default(), &mut buf).unwrap();
        let mut data_cursor: Cursor<&[u8]> = Cursor::new(&buf);
        let read_data =
            BrigadierNodeStub::azalea_read(Default::default(), &mut data_cursor).unwrap();
        assert_eq!(data, read_data);
    }

    #[test]
    fn test_brigadier_node_stub_literal() {
        let data = BrigadierNodeStub {
            is_executable: true,
            children: vec![],
            redirect_node: None,
            node_type: NodeType::Literal {
                name: "String".to_owned(),
            },
            is_restricted: false,
        };
        let mut buf = Vec::new();
        data.azalea_write(Default::default(), &mut buf).unwrap();
        let mut data_cursor: Cursor<&[u8]> = Cursor::new(&buf);
        let read_data =
            BrigadierNodeStub::azalea_read(Default::default(), &mut data_cursor).unwrap();
        assert_eq!(data, read_data);
    }

    #[test]
    fn test_brigadier_node_stub_argument() {
        let data = BrigadierNodeStub {
            is_executable: false,
            children: vec![6, 9],
            redirect_node: Some(5),
            node_type: NodeType::Argument {
                name: "position".to_owned(),
                parser: BrigadierParser::Vec3,
                suggestions_type: Some(Identifier::new("minecraft:test_suggestion")),
            },
            is_restricted: false,
        };
        let mut buf = Vec::new();
        data.azalea_write(Default::default(), &mut buf).unwrap();
        let mut data_cursor: Cursor<&[u8]> = Cursor::new(&buf);
        let read_data =
            BrigadierNodeStub::azalea_read(Default::default(), &mut data_cursor).unwrap();
        assert_eq!(data, read_data);
    }
}
