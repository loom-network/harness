use anyhow::{Context, Result, ensure};
use data_encoding::BASE32HEX_NOPAD;
use ring::{agreement, hkdf, hmac, rand::SystemRandom};

const X25519_SPKI: [u8; 12] = [48, 42, 48, 5, 6, 3, 43, 101, 110, 3, 33, 0];
const SESSION_SALT: [u64; 3] = [
    3195254534265565831,
    8302438179253405948,
    6794457759077931664,
];
const SERVER_NAME: &str = "server";

pub(super) struct Exchange {
    private: agreement::EphemeralPrivateKey,
    encoded: Vec<u8>,
    nonce: [u8; 8],
    protocol: u32,
}

pub(super) struct Session {
    pub(super) inbound: [u8; 16],
    pub(super) outbound: [u8; 16],
    pub(super) inbound_iv: [u8; 16],
    pub(super) outbound_iv: [u8; 16],
    pub(super) profile_digest: String,
}

impl Exchange {
    pub(super) fn new(protocol: u32, nonce: [u8; 8]) -> Result<Self> {
        let private =
            agreement::EphemeralPrivateKey::generate(&agreement::X25519, &SystemRandom::new())
                .map_err(|_| anyhow::anyhow!("Could not generate session key"))?;
        let public = private
            .compute_public_key()
            .map_err(|_| anyhow::anyhow!("Could not encode session key"))?;
        let mut encoded = X25519_SPKI.to_vec();
        encoded.extend_from_slice(public.as_ref());
        Ok(Self {
            private,
            encoded,
            nonce,
            protocol,
        })
    }

    pub(super) fn request(&self) -> Vec<u8> {
        use crate::protocol::packet::{string, varint};
        let mut output = vec![1];
        output.extend_from_slice(&self.nonce);
        string(SERVER_NAME, &mut output);
        varint(self.encoded.len(), &mut output);
        output.extend_from_slice(&self.encoded);
        output.push(1); // The session service must authenticate the player.
        output
    }

    pub(super) fn complete(self, name: &str, encoded_peer: &[u8], proof: &[u8]) -> Result<Session> {
        let peer = encoded_peer
            .strip_prefix(&X25519_SPKI)
            .context("Invalid X25519 public key")?;
        ensure!(
            peer.len() == 32 && proof.len() == 32,
            "Invalid login proof size"
        );
        let peer = agreement::UnparsedPublicKey::new(&agreement::X25519, peer);
        agreement::agree_ephemeral(self.private, &peer, |secret| {
            session(
                secret,
                name,
                self.protocol,
                self.nonce,
                &self.encoded,
                encoded_peer,
                proof,
            )
        })
        .map_err(|_| anyhow::anyhow!("Invalid session key"))?
    }
}

fn session(
    secret: &[u8],
    name: &str,
    protocol: u32,
    nonce: [u8; 8],
    server: &[u8],
    client: &[u8],
    proof: &[u8],
) -> Result<Session> {
    let mut salt = nonce.to_vec();
    for word in SESSION_SALT {
        salt.extend(word.to_be_bytes());
    }
    let key = hkdf::Salt::new(hkdf::HKDF_SHA256, &salt).extract(secret);
    let peers = format!("a={SERVER_NAME};b={name}");
    let connection = format!("{peers};protocol={protocol}");
    let verification = expand::<32>(&key, &format!("verify;{peers}"))?;
    let integrity = [
        protocol.to_be_bytes().as_slice(),
        nonce.as_slice(),
        &[1],
        SERVER_NAME.as_bytes(),
        server,
        name.as_bytes(),
        client,
    ]
    .join(&b'+');
    let verification = hmac::Key::new(hmac::HMAC_SHA256, &verification);
    hmac::verify(&verification, &integrity, proof)
        .map_err(|_| anyhow::anyhow!("Invalid login proof"))?;

    let auth = expand::<32>(&key, &format!("authenticate;{peers}"))?;
    let auth = hmac::Key::new(hmac::HMAC_SHA256, &auth);
    let auth = hmac::sign(&auth, &[server, client].join(&b'+'));
    let profile_digest = BASE32HEX_NOPAD.encode(&auth.as_ref()[..25]);
    let [outbound_iv, inbound_iv] = initialization_vectors(proof);
    Ok(Session {
        inbound: expand(&key, &format!("b_to_a;{connection}"))?,
        outbound: expand(&key, &format!("a_to_b;{connection}"))?,
        inbound_iv,
        outbound_iv,
        profile_digest,
    })
}

struct Length(usize);

impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

fn expand<const SIZE: usize>(key: &hkdf::Prk, label: &str) -> Result<[u8; SIZE]> {
    let binding = [label.as_bytes()];
    let key = key
        .expand(&binding, Length(SIZE))
        .map_err(|_| anyhow::anyhow!("Invalid session key label"))?;
    let mut result = [0; SIZE];
    key.fill(&mut result)
        .map_err(|_| anyhow::anyhow!("Invalid session key size"))?;
    Ok(result)
}

fn initialization_vectors(proof: &[u8]) -> [[u8; 16]; 2] {
    // Implement Java's byte-array hash and byte order for the negotiated IVs.
    let seed = proof.iter().fold(1_i32, |hash, &byte| {
        hash.wrapping_mul(31).wrapping_add(i32::from(byte as i8))
    });
    const MULTIPLIER: u64 = 0x5deece66d;
    const MASK: u64 = (1 << 48) - 1;
    let mut seed = ((seed as u64) ^ MULTIPLIER) & MASK;
    let mut vectors = [[0; 16]; 2];
    for vector in &mut vectors {
        for word in vector.as_chunks_mut::<4>().0 {
            seed = (seed.wrapping_mul(MULTIPLIER) + 11) & MASK;
            word.copy_from_slice(&((seed >> 16) as u32).to_le_bytes());
        }
    }
    vectors
}

#[test]
fn matches_a_vanilla_session_and_rejects_an_invalid_proof() -> Result<()> {
    use data_encoding::HEXLOWER;

    // A deterministic test vector generated with the vanilla 26.4.1 key exchange.
    let secret =
        HEXLOWER.decode(b"6ce7cbccd17b1dfa7e2bf72cf1f20fe8984200f9d77655663e1b0e26cc94215a")?;
    let server = HEXLOWER.decode(
        b"302a300506032b656e032100fa82b82e278afe0179eed8714f530e0e8da41aa9a963c1de742aea4b2f8a0e18",
    )?;
    let client = HEXLOWER.decode(
        b"302a300506032b656e032100de152eeca9feb9034b648ee0d93bf02c3ef1ad81cffd010161d0b87b2dbab551",
    )?;
    let mut proof =
        HEXLOWER.decode(b"5f87b5c3697ce6cb707ff11f4fafee9f1c1e89519aae4da8e43a8fcbd9bfe19a")?;
    let nonce = 0x1020304050607080_u64.to_be_bytes();
    let keys = session(&secret, "BridgeTest", 779, nonce, &server, &client, &proof)?;
    assert_eq!(
        HEXLOWER.encode(&keys.outbound),
        "a599f2909bdac97aff49795edde579d9"
    );
    assert_eq!(
        HEXLOWER.encode(&keys.inbound),
        "855f3e47f1ba40fd839f43ba0771066b"
    );
    assert_eq!(
        HEXLOWER.encode(&keys.outbound_iv),
        "de9e1e70609d2a005b1c7c8c72d27402"
    );
    assert_eq!(
        HEXLOWER.encode(&keys.inbound_iv),
        "581da2db7d9fc9a86c197584ae785c4e"
    );
    assert_eq!(
        keys.profile_digest,
        "B6OT8P96JKV3Q71NITI8V5RJC17EPDDF4234EMBJ"
    );
    proof[0] ^= 1;
    assert!(session(&secret, "BridgeTest", 779, nonce, &server, &client, &proof).is_err());
    Ok(())
}
