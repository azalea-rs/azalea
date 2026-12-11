use azalea_buf::{AzBuf, assert_same_variants};
use azalea_codec::Codec;

use crate::{
    HolderSet,
    builtin::{ConsumeEffectKind, MobEffect},
    holder::sound::SoundEvent,
    item::components::MobEffectInstance,
};

#[derive(AzBuf, Clone, Debug, PartialEq, Codec)]
#[codec(tag = "type", tag_as = ConsumeEffectKind)]
#[codec(default_snake_case_key)]
pub enum ConsumeEffect {
    ApplyEffects {
        #[codec(optional)]
        effects: Vec<MobEffectInstance>,
        #[codec(optional)]
        probability: f32,
    },
    RemoveEffects {
        #[codec(optional)]
        effects: HolderSet<MobEffect>,
    },
    ClearAllEffects,
    TeleportRandomly {
        #[codec(optional, default = 16.)]
        diameter: f32,
        #[codec(optional, default = true)]
        directional_particles: bool,
    },
    PlaySound {
        sound: SoundEvent,
    },
}
const _: () = assert_same_variants::<ConsumeEffect, ConsumeEffectKind>();

impl From<ConsumeEffect> for ConsumeEffectKind {
    fn from(effect: ConsumeEffect) -> Self {
        match effect {
            ConsumeEffect::ApplyEffects { .. } => ConsumeEffectKind::ApplyEffects,
            ConsumeEffect::RemoveEffects { .. } => ConsumeEffectKind::RemoveEffects,
            ConsumeEffect::ClearAllEffects => ConsumeEffectKind::ClearAllEffects,
            ConsumeEffect::TeleportRandomly { .. } => ConsumeEffectKind::TeleportRandomly,
            ConsumeEffect::PlaySound { .. } => ConsumeEffectKind::PlaySound,
        }
    }
}
