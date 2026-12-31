use super::{ClientProtocol, Proxy, Wire};
use crate::protocol::packet::string;
use anyhow::{Result, ensure};

impl Proxy {
    pub(super) async fn status(&self, wire: &mut Wire, host: &str, version: usize) -> Result<()> {
        ensure!(wire.read().await? == [0], "Invalid status request");
        let network = self.runtime.snapshot();
        let protocol =
            ClientProtocol::from_handshake(version, &network.config.experimental_protocols)
                .unwrap_or(ClientProtocol::Java1211);
        let online = self.active.lock().unwrap().len();
        let status = network.listing_status(host, protocol, online);
        let response = network.config.server_list.render(status)?;
        let mut packet = vec![0];
        string(&response.to_string(), &mut packet);
        wire.send(&packet).await?;
        let ping = wire.read().await?;
        ensure!(ping.len() == 9 && ping[0] == 1, "Invalid ping");
        wire.send(&ping).await
    }
}
