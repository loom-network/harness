use anyhow::{Result, ensure};
use std::io::{Cursor, Read};

pub const MAX_FRAME: usize = 2_097_151;
pub const MAX_PACKET: usize = 8 * 1024 * 1024;

pub fn varint(mut value: usize, bytes: &mut Vec<u8>) {
    while value >= 128 {
        bytes.push((value as u8) | 128);
        value >>= 7;
    }
    bytes.push(value as u8);
}

pub fn string(value: &str, bytes: &mut Vec<u8>) {
    varint(value.len(), bytes);
    bytes.extend_from_slice(value.as_bytes());
}

pub fn text(id: u8, message: &str) -> Vec<u8> {
    let mut bytes = vec![id];
    string(&serde_json::json!({"text":message}).to_string(), &mut bytes);
    bytes
}

pub fn notice(message: &str) -> Vec<u8> {
    // Anonymous NBT string followed by the system-chat overlay flag.
    let mut bytes = vec![0x6c, 8];
    bytes.extend_from_slice(&(message.len() as u16).to_be_bytes());
    bytes.extend_from_slice(message.as_bytes());
    bytes.push(0);
    bytes
}

pub fn disconnect(id: u8, message: &str) -> Vec<u8> {
    let mut data = notice(message);
    data[0] = id;
    data.pop();
    data
}

pub struct Fields<'a>(Cursor<&'a [u8]>);

impl<'a> Fields<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self(Cursor::new(data))
    }

    pub fn byte(&mut self) -> Result<u8> {
        let mut byte = [0];
        self.0.read_exact(&mut byte)?;
        Ok(byte[0])
    }

    pub fn int(&mut self) -> Result<usize> {
        let mut value = 0;
        for shift in (0..35).step_by(7) {
            let byte = self.byte()?;
            value |= usize::from(byte & 127) << shift;
            if byte < 128 {
                ensure!(value <= u32::MAX as usize, "integer overflow");
                return Ok(value);
            }
        }
        anyhow::bail!("invalid VarInt")
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let start = self.0.position() as usize;
        let end = start
            .checked_add(count)
            .filter(|&end| end <= self.0.get_ref().len())
            .ok_or_else(|| anyhow::anyhow!("truncated packet"))?;
        self.0.set_position(end as u64);
        Ok(&self.0.get_ref()[start..end])
    }

    pub fn blob(&mut self, limit: usize) -> Result<&'a [u8]> {
        let size = self.int()?;
        ensure!(size <= limit, "field too large");
        self.take(size)
    }

    pub fn string(&mut self, limit: usize) -> Result<&'a str> {
        Ok(std::str::from_utf8(self.blob(limit)?)?)
    }

    pub fn rest(&self) -> &'a [u8] {
        &self.0.get_ref()[self.0.position() as usize..]
    }

    pub fn finish(&self) -> Result<()> {
        ensure!(self.rest().is_empty(), "unexpected trailing bytes");
        Ok(())
    }
}

pub fn handshake(host: &str, port: u16) -> Vec<u8> {
    let mut bytes = vec![0];
    varint(767, &mut bytes);
    string(host, &mut bytes);
    bytes.extend_from_slice(&port.to_be_bytes());
    bytes.push(2);
    bytes
}

pub fn command(data: &[u8]) -> Result<Option<&str>> {
    if !matches!(data.first(), Some(4 | 5)) {
        return Ok(None);
    }
    let mut fields = Fields::new(&data[1..]);
    Ok(Some(fields.string(1024)?))
}
