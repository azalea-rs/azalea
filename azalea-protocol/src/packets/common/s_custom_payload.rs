use azalea_buf::{AzBuf, UnsizedByteArray};
use azalea_core::identifier::Identifier;
use azalea_protocol_macros::{ServerboundConfigPacket, ServerboundGamePacket};
use indexmap::IndexMap;

#[derive(AzBuf, Clone, Debug, PartialEq, ServerboundConfigPacket, ServerboundGamePacket)]
pub struct ServerboundCustomPayload {
    pub identifier: Identifier,
    pub data: UnsizedByteArray,
}
impl ServerboundCustomPayload {
    /// Create a new custom payload packet given an identifier and some
    /// serializable payload.
    ///
    /// If you're using one of the vanilla payloads, you should use
    /// [`ServerboundCustomPayload::from`] on the other types defined in this
    /// module.
    pub fn new(identifier: Identifier, payload: impl AzBuf) -> Self {
        let mut data = Vec::new();
        payload.azalea_write(Default::default(), &mut data).unwrap();
        Self {
            identifier,
            data: data.into(),
        }
    }
}

#[derive(AzBuf)]
pub struct BrandPayload {
    pub value: String,
}
impl From<BrandPayload> for ServerboundCustomPayload {
    fn from(value: BrandPayload) -> Self {
        ServerboundCustomPayload::new("brand".into(), value)
    }
}

#[derive(AzBuf, Default)]
pub struct ModListPayload {
    pub value: IndexMap<Identifier, IndexMap<Identifier, String>>,
}
impl From<ModListPayload> for ServerboundCustomPayload {
    fn from(value: ModListPayload) -> Self {
        ServerboundCustomPayload::new("mod_list".into(), value)
    }
}
