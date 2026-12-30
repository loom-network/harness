use crate::codec::{self, Cipher};
use crate::packet::MAX_FRAME;
use anyhow::{Result, ensure};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{
    TcpStream,
    tcp::{OwnedReadHalf, OwnedWriteHalf},
};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::timeout;

pub struct Wire {
    reader: Reader,
    writer: Writer,
}

struct Reader {
    socket: OwnedReadHalf,
    cipher: Option<Cipher>,
    compression: Option<usize>,
}

pub struct Writer {
    socket: OwnedWriteHalf,
    cipher: Option<Cipher>,
    compression: Option<usize>,
}

impl Wire {
    pub fn new(socket: TcpStream) -> Result<Self> {
        socket.set_nodelay(true)?;
        let (read, write) = socket.into_split();
        Ok(Self {
            reader: Reader {
                socket: read,
                cipher: None,
                compression: None,
            },
            writer: Writer {
                socket: write,
                cipher: None,
                compression: None,
            },
        })
    }

    pub fn encrypt(&mut self, secret: &[u8; 16]) {
        self.reader.cipher = Some(Cipher::new(secret));
        self.writer.cipher = Some(Cipher::new(secret));
    }

    pub fn encrypt_duplex(
        &mut self,
        inbound: (&[u8; 16], &[u8; 16]),
        outbound: (&[u8; 16], &[u8; 16]),
    ) {
        self.reader.cipher = Some(Cipher::with_iv(inbound.0, inbound.1));
        self.writer.cipher = Some(Cipher::with_iv(outbound.0, outbound.1));
    }

    pub fn is_encrypted(&self) -> bool {
        self.reader.cipher.is_some()
    }

    pub fn compress(&mut self, threshold: usize) {
        self.reader.compression = Some(threshold);
        self.writer.compression = Some(threshold);
    }

    pub async fn read(&mut self) -> Result<Vec<u8>> {
        self.reader.read().await
    }

    pub async fn send(&mut self, data: &[u8]) -> Result<()> {
        self.writer.send(data).await
    }

    pub fn into_link(mut self) -> Link {
        // Only the reader task owns the stream cursor. Cancelling a select branch
        // cannot discard a partially received frame.
        let (sender, receiver) = mpsc::channel(2);
        let task = tokio::spawn(async move {
            while let Ok(slot) = sender.reserve().await {
                let packet = self.reader.read().await;
                let failed = packet.is_err();
                slot.send(packet);
                if failed {
                    break;
                }
            }
        });
        Link {
            writer: self.writer,
            receiver,
            task,
        }
    }
}

impl Reader {
    async fn fill(&mut self, bytes: &mut [u8]) -> Result<()> {
        self.socket.read_exact(bytes).await?;
        if let Some(cipher) = &mut self.cipher {
            cipher.apply(bytes, true);
        }
        Ok(())
    }

    async fn read(&mut self) -> Result<Vec<u8>> {
        let mut size = 0;
        for shift in [0, 7, 14] {
            let mut byte = [0];
            self.fill(&mut byte).await?;
            size |= usize::from(byte[0] & 127) << shift;
            if byte[0] < 128 {
                ensure!((1..=MAX_FRAME).contains(&size), "invalid frame");
                let mut bytes = vec![0; size];
                self.fill(&mut bytes).await?;
                let threshold = self.compression;
                if size > 32768 {
                    return tokio::task::spawn_blocking(move || codec::decode(bytes, threshold))
                        .await?;
                }
                return codec::decode(bytes, threshold);
            }
        }
        anyhow::bail!("oversized frame")
    }
}

impl Writer {
    async fn send(&mut self, data: &[u8]) -> Result<()> {
        let mut frame = codec::encode(data, self.compression)?;
        if let Some(cipher) = &mut self.cipher {
            cipher.apply(&mut frame, false);
        }
        timeout(Duration::from_secs(5), self.socket.write_all(&frame)).await??;
        Ok(())
    }
}

pub struct Link {
    writer: Writer,
    receiver: mpsc::Receiver<Result<Vec<u8>>>,
    task: JoinHandle<()>,
}

impl Link {
    pub fn depth(&self) -> usize {
        self.receiver.len()
    }

    pub async fn read(&mut self) -> Result<Vec<u8>> {
        self.receiver
            .recv()
            .await
            .ok_or_else(|| anyhow::anyhow!("closed connection"))?
    }

    pub async fn send(&mut self, data: &[u8]) -> Result<()> {
        self.writer.send(data).await
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.task.abort();
    }
}
