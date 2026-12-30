use super::component;
use crate::packet::{string, varint};
use anyhow::{Result, ensure};
use harness_ui::Text;

const OBJECTIVE: &str = "harness_sdk";

pub fn clear_sidebar() -> Vec<u8> {
    let mut packet = vec![0x5e];
    string(OBJECTIVE, &mut packet);
    packet.push(1);
    packet
}

pub fn sidebar(title: &Text, lines: &[Text], previous: Option<usize>) -> Result<Vec<Vec<u8>>> {
    ensure!(lines.len() <= 15, "Too many sidebar lines");
    let mut objective = vec![0x5e];
    string(OBJECTIVE, &mut objective);
    objective.push(if previous.is_some() { 2 } else { 0 });
    component(title, &mut objective)?;
    objective.extend([0, 1, 0]);
    let mut result = vec![objective];
    for index in lines.len()..previous.unwrap_or(0) {
        let mut packet = vec![0x44];
        string(&format!("harness_{index}"), &mut packet);
        packet.push(1);
        string(OBJECTIVE, &mut packet);
        result.push(packet);
    }
    for (index, line) in lines.iter().enumerate() {
        let mut packet = vec![0x61];
        string(&format!("harness_{index}"), &mut packet);
        string(OBJECTIVE, &mut packet);
        varint(15 - index, &mut packet);
        packet.push(1);
        component(line, &mut packet)?;
        packet.push(0);
        result.push(packet);
    }
    if previous.is_none() {
        let mut show = vec![0x57, 1];
        string(OBJECTIVE, &mut show);
        result.push(show);
    }
    Ok(result)
}
