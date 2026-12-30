use super::component;
use crate::packet::{string, varint};
use anyhow::{Result, ensure};
use harness_ui::team::Team;

pub fn team(request: &Team) -> Result<Vec<u8>> {
    ensure!(
        !request.id.is_empty()
            && request.id.len() <= 16
            && request
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
        "Invalid team name"
    );
    ensure!(
        request.players.len() <= 512
            && request.players.iter().all(|p| !p.is_empty()
                && p.len() <= 16
                && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')),
        "Invalid team players"
    );
    ensure!(request.color <= 15, "Invalid team color");
    let mut data = vec![0x60];
    string(&request.id, &mut data);
    data.push(0);
    component(&harness_ui::Text::Plain(request.id.clone()), &mut data)?;
    data.push(0);
    string(
        if request.hide_name { "never" } else { "always" },
        &mut data,
    );
    string("always", &mut data);
    varint(request.color.into(), &mut data);
    component(&request.prefix, &mut data)?;
    component(&request.suffix, &mut data)?;
    varint(request.players.len(), &mut data);
    for name in &request.players {
        string(name, &mut data);
    }
    Ok(data)
}

pub fn remove_team(id: &str) -> Vec<u8> {
    let mut packet = vec![0x60];
    string(id, &mut packet);
    packet.push(1);
    packet
}
