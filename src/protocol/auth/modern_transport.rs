use anyhow::{Result, ensure};
use rand::{RngCore, rngs::OsRng};

use super::{Authenticator, Profile, modern_keys::Exchange};
use crate::protocol::{packet::Fields, wire::Wire};

const APPLY_OPTIONS: u8 = 6;
const OPTIONS_APPLIED: u8 = 5;
const ENCRYPTION: u8 = 1;
const COMPRESSION: u8 = 2;

impl Authenticator {
    pub(super) async fn login_modern(
        &self,
        wire: &mut Wire,
        name: &str,
        protocol: u32,
    ) -> Result<Profile> {
        let mut nonce = [0; 8];
        OsRng.fill_bytes(&mut nonce);
        let exchange = Exchange::new(protocol, nonce)?;
        wire.send(&exchange.request()).await?;

        let response = wire.read().await?;
        let mut fields = Fields::new(&response);
        ensure!(fields.int()? == 1, "Expected the session key packet");
        let peer = fields.blob(44)?;
        let proof = fields.blob(32)?;
        fields.finish()?;
        let keys = exchange.complete(name, peer, proof)?;

        let profile = self.verified_profile(name, &keys.profile_digest).await?;
        apply_options(wire, ENCRYPTION).await?;
        wire.encrypt_duplex(
            (&keys.inbound, &keys.inbound_iv),
            (&keys.outbound, &keys.outbound_iv),
        );
        Ok(profile)
    }
}

pub(crate) async fn apply_compression(wire: &mut Wire) -> Result<()> {
    apply_options(wire, COMPRESSION).await
}

async fn apply_options(wire: &mut Wire, flags: u8) -> Result<()> {
    wire.send(&[APPLY_OPTIONS, flags]).await?;
    ensure!(
        wire.read().await? == [OPTIONS_APPLIED],
        "Expected login options acknowledgement"
    );
    Ok(())
}
