// NOTE: This file is @generated automatically by codegen/packet.py.
// Don't edit it directly!

use azalea_protocol_macros::declare_state_packets;

declare_state_packets!(LoginPacket,
    Clientbound => [
        login_disconnect,
        key,
        login_finished,
        setup_compression,
        custom_query,
        cookie_request: super::common::c_cookie_request,
        apply_options,
    ],
    Serverbound => [
        hello,
        key,
        custom_query_answer,
        login_acknowledged,
        cookie_response: super::common::s_cookie_response,
        options_applied,
    ]
);
