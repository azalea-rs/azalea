use azalea_buf::AzBuf;
use azalea_chat::FormattedText;
use azalea_core::objectives::ObjectiveCriteria;
use azalea_protocol_macros::ClientboundGamePacket;

use crate::common::number_formatting::NumberFormat;

#[derive(AzBuf, ClientboundGamePacket, Clone, Debug, PartialEq)]
pub struct ClientboundSetObjective {
    pub objective_name: String,
    pub method: Method,
}
#[derive(AzBuf, Clone, Debug, PartialEq)]
pub enum Method {
    Add {
        display_name: FormattedText,
        render_type: ObjectiveCriteria,
        number_format: Option<NumberFormat>,
    },
    Remove,
    Change {
        display_name: FormattedText,
        render_type: ObjectiveCriteria,
        number_format: Option<NumberFormat>,
    },
}
