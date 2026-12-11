use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufVar, BufReadError, BufReadErrorRepr};
use tracing::debug;

/// A Minecraft gamemode, like survival or creative.
///
/// When this is used as a component, it is only present for local players. For
/// non-local players, their gamemode must be looked up in the tab list.
#[cfg_attr(feature = "bevy_ecs", derive(bevy_ecs::component::Component))]
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum GameMode {
    #[default]
    Survival,
    Creative,
    Adventure,
    Spectator,
}

impl GameMode {
    pub fn to_id(&self) -> u8 {
        match self {
            GameMode::Survival => 0,
            GameMode::Creative => 1,
            GameMode::Adventure => 2,
            GameMode::Spectator => 3,
        }
    }

    /// Get the ID of the game mode, but return -1 if the game type is invalid.
    pub fn to_optional_id<T: Into<Option<GameMode>>>(game_type: T) -> i8 {
        match game_type.into() {
            Some(game_type) => game_type.to_id() as i8,
            None => -1,
        }
    }

    pub fn try_from_id(id: i32) -> Option<GameMode> {
        Some(match id {
            0 => GameMode::Survival,
            1 => GameMode::Creative,
            2 => GameMode::Adventure,
            3 => GameMode::Spectator,
            _ => return None,
        })
    }
    pub fn from_id(id: i32) -> GameMode {
        // uses enumCodec which defaults to id 0
        Self::try_from_id(id).unwrap_or(GameMode::Survival)
    }

    pub fn from_optional_id(id: i32) -> Option<OptionalGameType> {
        Some(
            match id {
                -1 => None,
                id => Some(GameMode::from_id(id)),
            }
            .into(),
        )
    }

    /// The translation key for the short display name for the gamemode, like
    /// "Survival".
    ///
    /// ```
    /// # use azalea_core::game_type::GameMode;
    /// # use azalea_chat::component::translatable::TranslatableComponent;
    /// assert_eq!(
    ///     TranslatableComponent::new(GameMode::Survival.short_name_key(), vec![]).to_string(),
    ///     "Survival"
    /// );
    /// ```
    pub fn short_name_key(&self) -> String {
        format!("selectWorld.gameMode.{}", self.name())
    }

    /// The translation key for the long display name for the gamemode, like
    /// "Survival Mode".
    /// ```
    /// # use azalea_core::game_type::GameMode;
    /// # use azalea_chat::component::translatable::TranslatableComponent;
    /// assert_eq!(
    ///     TranslatableComponent::new(GameMode::Survival.long_name_key(), vec![]).to_string(),
    ///     "Survival Mode"
    /// );
    /// ```
    pub fn long_name_key(&self) -> String {
        format!("gameMode.{}", self.name())
    }

    pub fn from_name(name: &str) -> GameMode {
        match name {
            "survival" => GameMode::Survival,
            "creative" => GameMode::Creative,
            "adventure" => GameMode::Adventure,
            "spectator" => GameMode::Spectator,
            _ => panic!("Unknown game type name: {name}"),
        }
    }

    /// The internal name for the game mode, like "survival".
    pub fn name(&self) -> &'static str {
        match self {
            GameMode::Survival => "survival",
            GameMode::Creative => "creative",
            GameMode::Adventure => "adventure",
            GameMode::Spectator => "spectator",
        }
    }
}

impl GameMode {
    /// Whether the player can't interact with blocks while in this game mode.
    ///
    /// Returns true if you're in adventure or spectator.
    pub fn is_block_placing_restricted(&self) -> bool {
        matches!(self, GameMode::Adventure | GameMode::Spectator)
    }
}

impl AzBuf for GameMode {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let id = u32::azalea_read_var(ctx, buf)?;
        let id = id.try_into().unwrap_or_else(|_| {
            debug!("Unknown game mode id {id}, defaulting to survival");
            0
        });
        Ok(GameMode::from_id(id))
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        u8::azalea_write(&self.to_id(), ctx, buf)
    }
}

/// Rust doesn't let us `impl AzBuf for Option<GameType>` so we have to
/// make a new type :(
#[derive(Clone, Copy, Debug, Hash, PartialEq)]
pub struct OptionalGameType(pub Option<GameMode>);

impl From<Option<GameMode>> for OptionalGameType {
    fn from(game_type: Option<GameMode>) -> Self {
        OptionalGameType(game_type)
    }
}

impl From<OptionalGameType> for Option<GameMode> {
    fn from(optional_game_type: OptionalGameType) -> Self {
        optional_game_type.0
    }
}

impl AzBuf for OptionalGameType {
    fn azalea_read(ctx: azalea_buf::Ctx, buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let id = i32::azalea_read_var(ctx, buf)?;
        GameMode::from_optional_id(id)
            .ok_or(BufReadErrorRepr::UnexpectedEnumVariant { id: id as i32 }.into())
    }
    fn azalea_write(&self, ctx: azalea_buf::Ctx, buf: &mut impl Write) -> io::Result<()> {
        GameMode::to_optional_id(*self).azalea_write(ctx, buf)
    }
}
