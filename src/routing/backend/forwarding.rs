use crate::protocol::packet::{string, varint};
use crate::routing::control::Admission;
use anyhow::{Result, ensure};
use ring::hmac;
use std::net::IpAddr;

pub(super) const CHANNEL: &str = "velocity:player_info";
const VERSION: usize = 1;
const TICKET_PROPERTY: &str = "harness:ticket";

pub(super) fn response(
    query: usize,
    version: &[u8],
    secret: &str,
    admission: &Admission,
    address: IpAddr,
) -> Result<Vec<u8>> {
    ensure!(
        matches!(version, [] | [1..=u8::MAX]),
        "Invalid forwarding version query"
    );
    let properties = admission
        .properties
        .iter()
        .filter(|property| property.name != TICKET_PROPERTY);
    let mut payload = Vec::new();
    varint(VERSION, &mut payload);
    string(&address.to_string(), &mut payload);
    payload.extend_from_slice(admission.player.as_bytes());
    string(&admission.name, &mut payload);
    varint(properties.clone().count() + 1, &mut payload);
    for property in properties {
        string(&property.name, &mut payload);
        string(&property.value, &mut payload);
        payload.push(u8::from(property.signature.is_some()));
        if let Some(signature) = &property.signature {
            string(signature, &mut payload);
        }
    }
    string(TICKET_PROPERTY, &mut payload);
    string(&admission.ticket.to_string(), &mut payload);
    payload.push(0);

    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    let tag = hmac::sign(&key, &payload);
    let mut packet = vec![2];
    varint(query, &mut packet);
    packet.push(1);
    packet.extend_from_slice(tag.as_ref());
    packet.extend(payload);
    Ok(packet)
}
