use crate::packet::{Fields, MAX_FRAME, MAX_PACKET, varint};
use aes::Aes128;
use aes::cipher::{Block, BlockEncrypt, KeyInit};
use anyhow::{Result, ensure};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::io::{Read, Write};

// Minecraft uses CFB8 with independent state for each direction.
pub struct Cipher {
    aes: Aes128,
    shift: Block<Aes128>,
}

impl Cipher {
    pub fn new(key: &[u8; 16]) -> Self {
        Self::with_iv(key, key)
    }

    pub(crate) fn with_iv(key: &[u8; 16], iv: &[u8; 16]) -> Self {
        Self {
            aes: Aes128::new(key.into()),
            shift: (*iv).into(),
        }
    }

    pub fn apply(&mut self, bytes: &mut [u8], decrypt: bool) {
        for byte in bytes {
            let mut block = self.shift;
            self.aes.encrypt_block(&mut block);
            let input = *byte;
            *byte ^= block[0];
            self.shift.copy_within(1.., 0);
            self.shift[15] = if decrypt { input } else { *byte };
        }
    }
}

pub fn encode(data: &[u8], threshold: Option<usize>) -> Result<Vec<u8>> {
    ensure!(
        !data.is_empty() && data.len() <= MAX_PACKET,
        "invalid packet length"
    );
    let mut payload = Vec::new();
    match threshold {
        Some(limit) if data.len() >= limit => {
            varint(data.len(), &mut payload);
            let mut encoder = ZlibEncoder::new(payload, Compression::fast());
            encoder.write_all(data)?;
            payload = encoder.finish()?;
        }
        Some(_) => {
            payload.push(0);
            payload.extend_from_slice(data);
        }
        None => payload.extend_from_slice(data),
    }
    ensure!(payload.len() <= MAX_FRAME, "frame too large");
    let mut frame = Vec::with_capacity(payload.len() + 3);
    varint(payload.len(), &mut frame);
    frame.extend_from_slice(&payload);
    Ok(frame)
}

pub fn decode(data: Vec<u8>, threshold: Option<usize>) -> Result<Vec<u8>> {
    let Some(limit) = threshold else {
        return Ok(data);
    };
    let mut fields = Fields::new(&data);
    let size = fields.int()?;
    if size == 0 {
        ensure!(
            !fields.rest().is_empty() && fields.rest().len() < limit,
            "invalid uncompressed packet"
        );
        return Ok(fields.rest().to_vec());
    }
    ensure!(
        (limit..=MAX_PACKET).contains(&size),
        "invalid decompressed length"
    );
    let mut decoder = ZlibDecoder::new(fields.rest());
    let mut packet = Vec::with_capacity(size.min(65536));
    decoder
        .by_ref()
        .take(size as u64 + 1)
        .read_to_end(&mut packet)?;
    ensure!(
        packet.len() == size && decoder.total_in() == fields.rest().len() as u64,
        "bad compressed packet"
    );
    Ok(packet)
}
