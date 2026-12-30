// Generated from minecraft-data 3.120.0. Do not edit by hand.
// Regenerate with node tools/protocol/generate-packet-tables.cjs.

use super::{Encoding, Packet};

#[rustfmt::skip]
pub(super) const CLIENTBOUND: &[Packet] = &[
    Packet { name: "cookie_request", encoding: Encoding::Same(0x00) },
    Packet { name: "custom_payload", encoding: Encoding::Same(0x01) },
    Packet { name: "disconnect", encoding: Encoding::Same(0x02) },
    Packet { name: "finish_configuration", encoding: Encoding::Same(0x03) },
    Packet { name: "keep_alive", encoding: Encoding::Same(0x04) },
    Packet { name: "ping", encoding: Encoding::Same(0x05) },
    Packet { name: "reset_chat", encoding: Encoding::Same(0x06) },
    Packet { name: "registry_data", encoding: Encoding::Same(0x07) },
    Packet { name: "remove_resource_pack", encoding: Encoding::Same(0x08) },
    Packet { name: "add_resource_pack", encoding: Encoding::Same(0x09) },
    Packet { name: "store_cookie", encoding: Encoding::Same(0x0a) },
    Packet { name: "transfer", encoding: Encoding::Same(0x0b) },
    Packet { name: "feature_flags", encoding: Encoding::Same(0x0c) },
    Packet { name: "tags", encoding: Encoding::Same(0x0d) },
    Packet { name: "select_known_packs", encoding: Encoding::Same(0x0e) },
    Packet { name: "custom_report_details", encoding: Encoding::Same(0x0f) },
    Packet { name: "server_links", encoding: Encoding::Same(0x10) },
    Packet { name: "clear_dialog", encoding: Encoding::Same(0x11) },
    Packet { name: "show_dialog", encoding: Encoding::Same(0x12) },
    Packet { name: "code_of_conduct", encoding: Encoding::Same(0x13) },
];

#[rustfmt::skip]
pub(super) const SERVERBOUND: &[Packet] = &[
    Packet { name: "settings", encoding: Encoding::Same(0x00) },
    Packet { name: "cookie_response", encoding: Encoding::Same(0x01) },
    Packet { name: "custom_payload", encoding: Encoding::Same(0x02) },
    Packet { name: "finish_configuration", encoding: Encoding::Same(0x03) },
    Packet { name: "keep_alive", encoding: Encoding::Same(0x04) },
    Packet { name: "pong", encoding: Encoding::Same(0x05) },
    Packet { name: "resource_pack_receive", encoding: Encoding::Same(0x06) },
    Packet { name: "select_known_packs", encoding: Encoding::Same(0x07) },
    Packet { name: "custom_click_action", encoding: Encoding::Same(0x08) },
    Packet { name: "accept_code_of_conduct", encoding: Encoding::Same(0x09) },
];
