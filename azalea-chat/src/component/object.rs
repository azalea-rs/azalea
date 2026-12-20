use azalea_codec::{Codec, types::Drain};
use azalea_core::identifier::Identifier;

use crate::{
    FormattedText,
    component::{base::BaseComponent, text::TextComponent},
};

#[derive(Clone, Debug, PartialEq, Codec)]
// #[codec(virt(#[codec(rename = "type", optional_always_present)] kind:
// StringLiteral<"object">))]
pub struct ObjectComponent {
    #[codec(flatten)]
    pub object: ObjectInfo,
    #[codec(optional)]
    pub fallback: Option<Box<FormattedText>>,

    #[codec(flatten)]
    pub base: BaseComponent,
}

#[derive(Clone, Debug, PartialEq, Codec)]
#[codec(tag = "object")]
#[codec(default_snake_case_key)]
#[codec(is_map)]
pub enum ObjectInfo {
    Atlas {
        #[codec(optional)]
        atlas: Option<Identifier>,
        sprite: Identifier,
    },
    Player {
        // TODO
        // player: Profile, (from azalea_inventory)
        player: Drain,
        #[codec(optional)]
        hat: bool,
    },
}

impl ObjectComponent {
    pub fn into_text_component(self) -> TextComponent {
        TextComponent::default().with_base(self.base)
    }
}
