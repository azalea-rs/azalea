use azalea_buf::{AzBuf, impl_azbuf_bitset};
use azalea_core::bitset::FixedBitSet;
use azalea_entity::HumanoidArm;

/// Some of the "settings" for this client that are sent to the server,
/// including render distance.
///
/// This should only be present on local players.
#[cfg_attr(feature = "bevy_ecs", derive(bevy_ecs::component::Component))]
#[derive(AzBuf, Clone, Debug, Eq, PartialEq)]
pub struct ClientInformation {
    /// The locale of the client, formatted like "en_us".
    pub language: String,
    /// The view distance of the client in chunks, same as the render distance
    /// in-game.
    pub view_distance: u8,
    /// The types of chat messages the client wants to receive.
    ///
    /// Note that this is enforced by the server, and many servers ignore this.
    pub chat_visibility: ChatVisibility,
    /// Whether the messages sent from the server should have colors.
    ///
    /// Note that many servers ignore this and always send colored messages.
    pub chat_colors: bool,
    pub model_customization: ModelCustomization,
    pub main_hand: HumanoidArm,
    pub text_filtering_enabled: bool,
    /// Whether the client should show up as "Anonymous Player" in the server
    /// list.
    pub allows_listing: bool,
    pub particle_status: ParticleStatus,
}

impl Default for ClientInformation {
    fn default() -> Self {
        Self {
            language: "en_us".to_owned(),
            view_distance: 8,
            chat_visibility: ChatVisibility::default(),
            chat_colors: true,
            model_customization: ModelCustomization::default(),
            main_hand: HumanoidArm::Right,
            text_filtering_enabled: false,
            allows_listing: false,
            particle_status: ParticleStatus::default(),
        }
    }
}

#[derive(AzBuf, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ChatVisibility {
    /// All chat messages should be sent to the client.
    #[default]
    Full = 0,
    /// Chat messages from other players should be not sent to the client, only
    /// messages from the server like "Player joined the game" should be sent.
    System = 1,
    /// No chat messages should be sent to the client.
    Hidden = 2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModelCustomization {
    pub cape: bool,
    pub jacket: bool,
    pub left_sleeve: bool,
    pub right_sleeve: bool,
    pub left_pants: bool,
    pub right_pants: bool,
    pub hat: bool,
}

#[derive(AzBuf, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ParticleStatus {
    #[default]
    All,
    Decreased,
    Minimal,
}

impl Default for ModelCustomization {
    fn default() -> Self {
        Self {
            cape: true,
            jacket: true,
            left_sleeve: true,
            right_sleeve: true,
            left_pants: true,
            right_pants: true,
            hat: true,
        }
    }
}
impl_azbuf_bitset! {
    ModelCustomization as FixedBitSet<7>,
    cape = 0,
    jacket = 1,
    left_sleeve = 2,
    right_sleeve = 3,
    left_pants = 4,
    right_pants = 5,
    hat = 6,
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use azalea_buf::AzBuf;

    use super::*;

    #[test]
    fn test_client_information() {
        {
            let data = ClientInformation::default();
            let mut buf = Vec::new();
            data.azalea_write(Default::default(), &mut buf).unwrap();
            let mut data_cursor: Cursor<&[u8]> = Cursor::new(&buf);

            let read_data =
                ClientInformation::azalea_read(Default::default(), &mut data_cursor).unwrap();
            assert_eq!(read_data, data);
        }

        let data = ClientInformation {
            language: "en_gb".to_owned(),
            view_distance: 24,
            chat_visibility: ChatVisibility::Hidden,
            chat_colors: false,
            model_customization: ModelCustomization {
                cape: false,
                jacket: false,
                left_sleeve: true,
                right_sleeve: false,
                left_pants: true,
                right_pants: false,
                hat: true,
            },
            main_hand: HumanoidArm::Left,
            text_filtering_enabled: true,
            allows_listing: true,
            particle_status: ParticleStatus::Decreased,
        };
        let mut buf = Vec::new();
        data.azalea_write(Default::default(), &mut buf).unwrap();
        let mut data_cursor: Cursor<&[u8]> = Cursor::new(&buf);

        let read_data =
            ClientInformation::azalea_read(Default::default(), &mut data_cursor).unwrap();
        assert_eq!(read_data, data);
    }
}
