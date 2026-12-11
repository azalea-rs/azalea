use azalea_buf::AzBuf;
use azalea_codec::Codec;
use azalea_core::identifier::Identifier;
use azalea_registry_builtin::builtin::SoundEventKind;

use crate::Holder;

#[derive(AzBuf, Clone, Debug, PartialEq, Codec)]
pub struct CustomSound {
    pub sound_id: Identifier,
    pub range: Option<f32>,
}
pub type SoundEvent = Holder<SoundEventKind, CustomSound>;
