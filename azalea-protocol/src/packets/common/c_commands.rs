use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufVar, BufReadError, assert_same_variants, impl_azbuf_bitset};
use azalea_codec::Codec;
use azalea_core::{bitset::FixedBitSet, identifier::Identifier};
use azalea_protocol_macros::{ClientboundConfigPacket, ClientboundGamePacket};
use azalea_registry::builtin::{
    CommandArgumentKind, CommandSuggestionKind, ContextFloatProviderKind, ContextIntProviderKind,
    ContextKeySet, SlotSourceKind,
};
use tracing::warn;

use crate::common::min_max_bounds::MinMaxBounds;

#[derive(AzBuf, ClientboundGamePacket, ClientboundConfigPacket, Clone, Debug, PartialEq)]
pub struct ClientboundCommands {
    pub entries: Vec<Entry>,
    #[var]
    pub root_index: u32,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Entry {
    pub is_executable: bool,
    pub children: Vec<u32>,
    pub redirect_node: Option<u32>,
    pub node_type: NodeType,
    pub is_restricted: bool,
}
// TODO: BrigadierNodeStub should have more stuff
impl AzBuf for Entry {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let flags = BrigadierNodeStubFlags::azalea_read(ctx, buf)?;
        if flags.unused > 0 {
            warn!(
                "The flags from a Brigadier node are over 63. This is a bug; `CommandArgument` probably needs updating.",
            );
        }
        let children = Vec::<u32>::azalea_read_var(ctx, buf)?;

        let node_type = flags.node_type;
        let is_executable = flags.is_executable;
        let has_suggestions_type = flags.has_suggestions_type;
        let is_restricted = flags.is_restricted;

        let redirect_node = if flags.has_redirect {
            Some(u32::azalea_read_var(ctx, buf)?)
        } else {
            None
        };

        // argument node
        match node_type {
            3 => {
                return Err(BufReadError::custom(
                    "invalid node type while parsing brigadier node",
                ));
            }
            2 => {
                let argument_node = if has_suggestions_type {
                    let a = ArgumentNodeStubWithSuggestion::azalea_read(ctx, buf)?;
                    ArgumentNode {
                        id: a.id,
                        argument: a.argument,
                        custom_suggestion: Some(a.custom_suggestion),
                    }
                } else {
                    let a = ArgumentNodeStubWithoutSuggestion::azalea_read(ctx, buf)?;
                    ArgumentNode {
                        id: a.id,
                        argument: a.argument,
                        custom_suggestion: None,
                    }
                };

                Ok(Entry {
                    is_executable,
                    children,
                    redirect_node,
                    node_type: NodeType::Argument(argument_node),
                    is_restricted,
                })
            }
            1 => {
                // literal node
                let name = String::azalea_read(ctx, buf)?;
                Ok(Entry {
                    is_executable,
                    children,
                    redirect_node,
                    node_type: NodeType::Literal { id: name },
                    is_restricted,
                })
            }
            0 => Ok(Entry {
                is_executable,
                children,
                redirect_node,
                node_type: NodeType::Root,
                is_restricted,
            }),
            // we only had two bits
            _ => unreachable!(),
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
        let node_type = match &self.node_type {
            NodeType::Root => 0,
            NodeType::Literal { .. } => 1,
            NodeType::Argument(a) => {
                if a.custom_suggestion.is_some() {
                    flags.has_suggestions_type = true;
                }
                2
            }
        };
        flags.node_type = node_type;
        flags.azalea_write(ctx, buf)?;

        self.children.azalea_write_var(ctx, buf)?;

        if let Some(redirect) = self.redirect_node {
            redirect.azalea_write_var(ctx, buf)?;
        }

        match self.node_type.clone() {
            NodeType::Root => {
                if let Some(redirect) = self.redirect_node {
                    redirect.azalea_write_var(ctx, buf)?;
                }
            }
            NodeType::Literal { id: name } => {
                if let Some(redirect) = self.redirect_node {
                    redirect.azalea_write_var(ctx, buf)?;
                }

                name.azalea_write(ctx, buf)?;
            }
            NodeType::Argument(a) => {
                if let Some(custom_suggestion) = a.custom_suggestion {
                    ArgumentNodeStubWithSuggestion {
                        id: a.id,
                        argument: a.argument,
                        custom_suggestion,
                    }
                    .azalea_write(ctx, buf)?;
                } else {
                    ArgumentNodeStubWithoutSuggestion {
                        id: a.id,
                        argument: a.argument,
                    }
                    .azalea_write(ctx, buf)?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArgumentNode {
    pub id: String,
    pub argument: CommandArgument,
    pub custom_suggestion: Option<CommandSuggestion>,
}
#[derive(AzBuf)]
struct ArgumentNodeStubWithSuggestion {
    id: String,
    argument: CommandArgument,
    custom_suggestion: CommandSuggestion,
}
#[derive(AzBuf)]
struct ArgumentNodeStubWithoutSuggestion {
    id: String,
    argument: CommandArgument,
}

// see ArgumentTypeInfos.java
/// A [CommandArgumentKind] with data attached to it.
#[derive(AzBuf, Clone, Debug, PartialEq, Codec)]
#[codec(tag = "type", tag_as = CommandArgumentKind)]
#[codec(default_snake_case_key)]
pub enum CommandArgument {
    Angle,
    BlockPos,
    BlockPredicate,
    BlockState,
    Bool,
    ColumnPos,
    Component,
    ContextFloatProvider { context: ContextFloatProviderKind },
    ContextIntProvider { context: ContextIntProviderKind },
    Dialog,
    Dimension,
    Double(MinMaxBounds<f64>),
    Entity(EntityArgument),
    EntityAnchor,
    Feature,
    Float(MinMaxBounds<f32>),
    FloatRange,
    Function,
    GameProfile,
    Gamemode,
    GreedyString,
    Heightmap,
    HexColor,
    IntRange,
    Integer(MinMaxBounds<i32>),
    ItemPredicate,
    ItemSlot,
    ItemSlots,
    ItemStack,
    Long(MinMaxBounds<i64>),
    LootModifier { context: ContextKeySet },
    LootPredicate { context: ContextKeySet },
    // TODO: azalea should extract this one
    LootTable { context: ContextKeySet },
    Message,
    NbtCompoundTag,
    NbtPath,
    NbtTag,
    Objective,
    ObjectiveCriteria,
    Operation,
    Particle,
    Pattern,
    QuotedString,
    Resource { registry_key: Identifier },
    ResourceLocation,
    ResourceOrTag { registry_key: Identifier },
    ResourceSelector { registry_key: Identifier },
    Rotation,
    ScoreHolder { allows_multiple: bool },
    ScoreboardSlot,
    SlotSource { context: SlotSourceKind },
    Style,
    SwingAnimation,
    Swizzle,
    Team,
    TeamColor,
    TemplateMirror,
    TemplateRotation,
    Time(MinMaxBounds<i32>),
    Uuid,
    Vec2 { auto_center: bool },
    Vec3 { auto_center: bool },
    Word,
}
const _: () = assert_same_variants::<CommandArgument, CommandArgumentKind>();

#[derive(AzBuf, Clone, Debug, PartialEq, Codec)]
#[codec(tag = "type", tag_as = CommandSuggestionKind)]
#[codec(default_snake_case_key)]
pub enum CommandSuggestion {
    AskServer,
    AvailableSounds,
    SummonableEntities,
    PostEffects,
    Literal { values: Vec<String> },
}
const _: () = assert_same_variants::<CommandSuggestion, CommandSuggestionKind>();

#[derive(Clone, Debug, Eq, PartialEq, Codec)]
pub struct EntityArgument {
    pub single_result: bool,
    pub players_only: bool,
}
impl_azbuf_bitset! {
    EntityArgument as FixedBitSet<2>,
    single_result = 0,
    players_only = 1,
}

#[derive(Debug)]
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

#[derive(Clone, Debug, PartialEq, Default)]
pub enum NodeType {
    #[default]
    Root,
    Literal {
        id: String,
    },
    Argument(ArgumentNode),
}

impl Entry {
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        match &self.node_type {
            NodeType::Root => None,
            NodeType::Literal { id } | NodeType::Argument(ArgumentNode { id, .. }) => Some(id),
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn test_brigadier_node_stub_root() {
        let data = Entry {
            is_executable: false,
            children: vec![1, 2],
            redirect_node: None,
            node_type: NodeType::Root,
            is_restricted: false,
        };
        let mut buf = Vec::new();
        data.azalea_write(Default::default(), &mut buf).unwrap();
        let mut data_cursor: Cursor<&[u8]> = Cursor::new(&buf);
        let read_data = Entry::azalea_read(Default::default(), &mut data_cursor).unwrap();
        assert_eq!(data, read_data);
    }

    #[test]
    fn test_brigadier_node_stub_literal() {
        let data = Entry {
            is_executable: true,
            children: vec![],
            redirect_node: None,
            node_type: NodeType::Literal {
                id: "String".to_owned(),
            },
            is_restricted: false,
        };
        let mut buf = Vec::new();
        data.azalea_write(Default::default(), &mut buf).unwrap();
        let mut data_cursor: Cursor<&[u8]> = Cursor::new(&buf);
        let read_data = Entry::azalea_read(Default::default(), &mut data_cursor).unwrap();
        assert_eq!(data, read_data);
    }

    #[test]
    fn test_brigadier_node_stub_argument() {
        let data = Entry {
            is_executable: false,
            children: vec![6, 9],
            redirect_node: Some(5),
            node_type: NodeType::Argument(ArgumentNode {
                id: "position".into(),
                argument: CommandArgument::Vec3 { auto_center: true },
                custom_suggestion: Some(CommandSuggestion::Literal {
                    values: vec!["meow".into()],
                }),
            }),
            is_restricted: false,
        };
        let mut buf = Vec::new();
        data.azalea_write(Default::default(), &mut buf).unwrap();
        let mut data_cursor: Cursor<&[u8]> = Cursor::new(&buf);
        let read_data = Entry::azalea_read(Default::default(), &mut data_cursor).unwrap();
        assert_eq!(data, read_data);
    }
}
