mod modern_keys;
mod modern_transport;

use crate::protocol::packet::{Fields, string, varint};
use crate::protocol::wire::Wire;
use crate::routing::control::Property;
use anyhow::{Result, ensure};
use rand::{RngCore, rngs::OsRng};
use rsa::{Pkcs1v15Encrypt, RsaPrivateKey, pkcs8::EncodePublicKey};
use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::sync::Arc;
use std::time::Duration;
use subtle::ConstantTimeEq;
use uuid::Uuid;

pub(crate) use modern_transport::apply_compression;

#[derive(Clone, Deserialize)]
pub struct Profile {
    #[serde(rename = "id")]
    pub player: Uuid,
    pub name: String,
    pub properties: Vec<Property>,
}

#[derive(Clone)]
pub struct Authenticator {
    key: Arc<RsaPrivateKey>,
    public: Vec<u8>,
    http: reqwest::Client,
    session_url: String,
}

fn signed_hash(mut digest: [u8; 20]) -> String {
    let negative = digest[0] & 0x80 != 0;
    if negative {
        let mut carry = true;
        for byte in digest.iter_mut().rev() {
            (*byte, carry) = (!*byte).overflowing_add(u8::from(carry));
        }
    }
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let magnitude = hex.trim_start_matches('0');
    if magnitude.is_empty() {
        return "0".into();
    }
    format!("{}{magnitude}", if negative { "-" } else { "" })
}

fn offline(name: String) -> Profile {
    let mut bytes = md5::compute(format!("OfflinePlayer:{name}")).0;
    bytes[6] = (bytes[6] & 15) | 0x30;
    bytes[8] = (bytes[8] & 63) | 0x80;
    Profile {
        player: Uuid::from_bytes(bytes),
        name,
        properties: Vec::new(),
    }
}

impl Authenticator {
    pub fn new() -> Result<Self> {
        let key = RsaPrivateKey::new(&mut OsRng, 1024)?;
        let public = key.to_public_key().to_public_key_der()?.as_bytes().to_vec();
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(6))
            .build()?;
        Ok(Self {
            key: Arc::new(key),
            public,
            http,
            session_url: "https://sessionserver.mojang.com/session/minecraft/hasJoined".into(),
        })
    }

    pub async fn login(&self, wire: &mut Wire, fixture: bool, protocol: u32) -> Result<Profile> {
        let packet = wire.read().await?;
        let mut fields = Fields::new(&packet);
        ensure!(fields.byte()? == 0, "Expected login start");
        let name = fields.string(16)?.to_owned();
        ensure!(
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "Invalid player name"
        );
        fields.take(16)?;
        fields.finish()?;
        if fixture {
            return Ok(offline(name));
        }
        if protocol >= 778 {
            return self.login_modern(wire, &name, protocol).await;
        }
        let mut token = [0; 4];
        OsRng.fill_bytes(&mut token);
        let mut request = vec![1];
        string("", &mut request);
        varint(self.public.len(), &mut request);
        request.extend_from_slice(&self.public);
        varint(token.len(), &mut request);
        request.extend_from_slice(&token);
        request.push(1);
        wire.send(&request).await?;
        let reply = wire.read().await?;
        let mut fields = Fields::new(&reply);
        ensure!(fields.byte()? == 1, "Expected encryption response");
        let secret = fields.blob(128)?.to_vec();
        let proof = fields.blob(128)?.to_vec();
        fields.finish()?;
        let key = self.key.clone();
        let secret = tokio::task::spawn_blocking(move || -> Result<[u8; 16]> {
            let secret = key.decrypt_blinded(&mut OsRng, Pkcs1v15Encrypt, &secret)?;
            let proof = key.decrypt_blinded(&mut OsRng, Pkcs1v15Encrypt, &proof)?;
            ensure!(bool::from(proof.ct_eq(&token)), "Invalid login proof");
            secret
                .try_into()
                .map_err(|_| anyhow::anyhow!("Invalid session key"))
        })
        .await??;
        wire.encrypt(&secret);
        let hash = signed_hash(
            Sha1::new()
                .chain_update(secret)
                .chain_update(&self.public)
                .finalize()
                .into(),
        );
        self.verified_profile(&name, &hash).await
    }

    async fn verified_profile(&self, name: &str, hash: &str) -> Result<Profile> {
        let response = self
            .http
            .get(&self.session_url)
            .query(&[("username", name), ("serverId", hash)])
            .send()
            .await?
            .error_for_status()?;
        ensure!(response.status() == 200, "Session not verified");
        let profile: Profile = response.json().await?;
        ensure!(
            profile.name.eq_ignore_ascii_case(name) && !profile.player.is_nil(),
            "Invalid profile"
        );
        Ok(profile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsa::{RsaPublicKey, pkcs8::DecodePublicKey};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    #[tokio::test]
    async fn encrypted_login_uses_session_profile_instead_of_client_uuid() {
        let service = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut auth = Authenticator::new().unwrap();
        auth.session_url = format!("http://{}/hasJoined", service.local_addr().unwrap());
        let identity = Uuid::new_v4();
        let response = serde_json::json!({
            "id": identity.simple().to_string(), "name": "Player",
            "properties": [{"name":"textures","value":"fixture","signature":"example"}]
        })
        .to_string();
        let service = tokio::spawn(async move {
            let (mut socket, _) = service.accept().await.unwrap();
            let mut bytes = [0; 2048];
            let size = socket.read(&mut bytes).await.unwrap();
            let request = std::str::from_utf8(&bytes[..size]).unwrap();
            assert!(request.starts_with("GET /hasJoined?username=Player&serverId="));
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                response.len()
            );
            socket.write_all(head.as_bytes()).await.unwrap();
            socket.write_all(response.as_bytes()).await.unwrap();
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut client = Wire::new(
            TcpStream::connect(listener.local_addr().unwrap())
                .await
                .unwrap(),
        )
        .unwrap();
        let mut server = Wire::new(listener.accept().await.unwrap().0).unwrap();
        let task = tokio::spawn(async move {
            let profile = auth.login(&mut server, false, 767).await.unwrap();
            server.send(&[3, 128, 2]).await.unwrap();
            profile
        });
        let mut hello = vec![0];
        string("Player", &mut hello);
        hello.extend_from_slice(Uuid::nil().as_bytes());
        client.send(&hello).await.unwrap();
        let data = client.read().await.unwrap();
        let mut fields = Fields::new(&data);
        assert_eq!(fields.byte().unwrap(), 1);
        assert_eq!(fields.string(20).unwrap(), "");
        let public = RsaPublicKey::from_public_key_der(fields.blob(512).unwrap()).unwrap();
        let token = fields.blob(16).unwrap();
        let secret = [44; 16];
        let mut answer = vec![1];
        for bytes in [&secret[..], token] {
            let ciphertext = public.encrypt(&mut OsRng, Pkcs1v15Encrypt, bytes).unwrap();
            varint(ciphertext.len(), &mut answer);
            answer.extend(ciphertext);
        }
        client.send(&answer).await.unwrap();
        client.encrypt(&secret);
        assert_eq!(client.read().await.unwrap(), [3, 128, 2]);
        let profile = task.await.unwrap();
        assert_eq!(profile.player, identity);
        assert_eq!(profile.properties[0].name, "textures");
        service.await.unwrap();
    }

    #[test]
    fn minecraft_hash_is_signed_and_unpadded() {
        for (input, expected) in [
            ("Notch", "4ed1f46bbe04bc756bcb17c0c7ce3e4632f06a48"),
            ("jeb_", "-7c9d5b0044c130109a5d7b5fb5c317c02b4e28c1"),
            ("simon", "88e16a1019277b15d58faf0541e11910eb756f6"),
        ] {
            assert_eq!(signed_hash(Sha1::digest(input).into()), expected);
        }
    }
}
