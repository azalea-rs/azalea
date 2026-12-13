// NOTE: This file is @generated automatically by codegen/packet.py.
// Don't edit it directly!

use azalea_protocol_macros::declare_state_packets;

declare_state_packets!(ConfigPacket,
    Clientbound => [
        cookie_request: super::common::c_cookie_request,
        custom_payload: super::common::c_custom_payload,
        disconnect: super::common::c_disconnect,
        finish_configuration,
        keep_alive: super::common::c_keep_alive,
        ping: super::common::c_ping,
        reset_chat,
        registry_data,
        resource_pack_pop: super::common::c_resource_pack_pop,
        resource_pack_push: super::common::c_resource_pack_push,
        post_effects: super::common::c_post_effects,
        store_cookie: super::common::c_store_cookie,
        transfer: super::common::c_transfer,
        update_enabled_features,
        update_tags: super::common::c_update_tags,
        select_known_packs,
        custom_report_details: super::common::c_custom_report_details,
        server_links: super::common::c_server_links,
        clear_dialog: super::common::c_clear_dialog,
        show_dialog: super::common::c_show_dialog,
        code_of_conduct,
        commands: super::common::c_commands,
    ],
    Serverbound => [
        client_information: super::common::s_client_information,
        cookie_response: super::common::s_cookie_response,
        custom_payload: super::common::s_custom_payload,
        finish_configuration,
        keep_alive: super::common::s_keep_alive,
        pong: super::common::s_pong,
        resource_pack: super::common::s_resource_pack,
        select_known_packs,
        custom_click_action: super::common::s_custom_click_action,
        accept_code_of_conduct,
    ]
);
