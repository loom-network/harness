// Generated from minecraft-data 3.120.0. Do not edit by hand.
// Regenerate with node tools/protocol/generate-packet-tables.cjs.

use super::{Encoding, Packet};

#[rustfmt::skip]
pub(super) const CLIENTBOUND: &[Packet] = &[
    Packet { name: "disconnect", encoding: Encoding::Same(0x00) },
    Packet { name: "encryption_begin", encoding: Encoding::Same(0x01) },
    Packet { name: "success", encoding: Encoding::Rewrite(0x02) },
    Packet { name: "compress", encoding: Encoding::Same(0x03) },
    Packet { name: "login_plugin_request", encoding: Encoding::Same(0x04) },
    Packet { name: "cookie_request", encoding: Encoding::Same(0x05) },
];

#[rustfmt::skip]
pub(super) const SERVERBOUND: &[Packet] = &[
    Packet { name: "login_start", encoding: Encoding::Same(0x00) },
    Packet { name: "encryption_begin", encoding: Encoding::Same(0x01) },
    Packet { name: "login_plugin_response", encoding: Encoding::Same(0x02) },
    Packet { name: "login_acknowledged", encoding: Encoding::Same(0x03) },
    Packet { name: "cookie_response", encoding: Encoding::Same(0x04) },
];
