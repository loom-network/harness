use anyhow::{Result, bail, ensure};
use ring::hmac;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const SIGNATURE: &[u8; 12] = b"\r\n\r\n\0\r\nQUIT\n";
const PROXY_V2: u8 = 0x21;
const INET_STREAM: u8 = 0x11;
const INET6_STREAM: u8 = 0x21;
const MAC_TLV: [u8; 3] = [0xe0, 0, 32];
const MAC_BYTES: usize = 32;

#[derive(Clone)]
pub(crate) struct ForwardedAddress(hmac::Key);

impl ForwardedAddress {
    pub(crate) fn new(secret: &str) -> Self {
        Self(hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes()))
    }

    pub(super) async fn send(&self, upstream: &mut TcpStream, client: &TcpStream) -> Result<()> {
        let sender = upstream.local_addr()?;
        let receiver = upstream.peer_addr()?;
        let packet = self.encode(client.peer_addr()?, client.local_addr()?, sender, receiver)?;
        upstream.write_all(&packet).await?;
        Ok(())
    }

    pub(crate) async fn read(&self, stream: &mut TcpStream) -> Result<IpAddr> {
        let sender = stream.peer_addr()?;
        ensure!(
            sender.ip().is_loopback(),
            "Gateway connections must be local"
        );
        let mut prefix = [0; 16];
        stream.read_exact(&mut prefix).await?;
        let address_bytes = Self::address_len(&prefix)?;
        let mut packet = Vec::from(prefix);
        packet.resize(16 + address_bytes + MAC_TLV.len() + MAC_BYTES, 0);
        stream.read_exact(&mut packet[16..]).await?;
        self.decode(&packet, sender, stream.local_addr()?)
    }

    fn encode(
        &self,
        client: SocketAddr,
        entry: SocketAddr,
        sender: SocketAddr,
        receiver: SocketAddr,
    ) -> Result<Vec<u8>> {
        let (family, addresses) = match (client.ip(), entry.ip()) {
            (IpAddr::V4(client), IpAddr::V4(entry)) => {
                (INET_STREAM, [client.octets(), entry.octets()].concat())
            }
            (IpAddr::V6(client), IpAddr::V6(entry)) => {
                (INET6_STREAM, [client.octets(), entry.octets()].concat())
            }
            _ => bail!("Gateway address families differ"),
        };
        let length = (addresses.len() + 4 + MAC_TLV.len() + MAC_BYTES) as u16;
        let mut packet = SIGNATURE.to_vec();
        packet.extend([PROXY_V2, family]);
        packet.extend(length.to_be_bytes());
        packet.extend(addresses);
        packet.extend(client.port().to_be_bytes());
        packet.extend(entry.port().to_be_bytes());
        packet.extend(MAC_TLV);
        let signed = Self::signed(&packet, sender, receiver);
        packet.extend_from_slice(hmac::sign(&self.0, &signed).as_ref());
        Ok(packet)
    }

    fn decode(&self, packet: &[u8], sender: SocketAddr, receiver: SocketAddr) -> Result<IpAddr> {
        let address_bytes = Self::address_len(packet)?;
        let field = 16 + address_bytes;
        let tag = field + MAC_TLV.len();
        ensure!(
            packet.len() == tag + MAC_BYTES && packet[field..tag] == MAC_TLV,
            "Invalid gateway address tag"
        );
        let signed = Self::signed(&packet[..tag], sender, receiver);
        hmac::verify(&self.0, &signed, &packet[tag..])
            .map_err(|_| anyhow::anyhow!("Invalid gateway address authentication"))?;
        Ok(if packet[13] == INET_STREAM {
            Ipv4Addr::from(<[u8; 4]>::try_from(&packet[16..20])?).into()
        } else {
            IpAddr::from(Ipv6Addr::from(<[u8; 16]>::try_from(&packet[16..32])?)).to_canonical()
        })
    }

    fn address_len(prefix: &[u8]) -> Result<usize> {
        ensure!(
            prefix.len() >= 16 && &prefix[..12] == SIGNATURE && prefix[12] == PROXY_V2,
            "Expected an authenticated gateway address"
        );
        let addresses = match prefix[13] {
            INET_STREAM => 12,
            INET6_STREAM => 36,
            _ => bail!("Unsupported gateway address family"),
        };
        let length = u16::from_be_bytes([prefix[14], prefix[15]]) as usize;
        ensure!(
            length == addresses + MAC_TLV.len() + MAC_BYTES,
            "Invalid gateway address length"
        );
        Ok(addresses)
    }

    fn signed(packet: &[u8], sender: SocketAddr, receiver: SocketAddr) -> Vec<u8> {
        let mut signed = b"Harness gateway address v1\0".to_vec();
        signed.extend_from_slice(packet);
        signed.extend(format!("\n{sender}\n{receiver}").bytes());
        signed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authenticates_both_address_families_for_one_upstream_connection() -> Result<()> {
        let header = ForwardedAddress::new("isolated fixture cluster credential");
        let sender = "127.0.0.1:23800".parse()?;
        let receiver = "127.0.0.1:25565".parse()?;
        for (client, entry) in [
            ("192.0.2.10:43001", "198.51.100.11:25565"),
            ("[2001:db8::1]:4242", "[2001:db8::2]:25565"),
        ] {
            let client: SocketAddr = client.parse()?;
            let packet = header.encode(client, entry.parse()?, sender, receiver)?;
            assert_eq!(header.decode(&packet, sender, receiver)?, client.ip());
            assert!(header.decode(&packet, receiver, sender).is_err());
        }
        Ok(())
    }
}
