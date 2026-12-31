use super::{ClientProtocol, Proxy, Wire};
use crate::config::server_list::Status;
use crate::protocol::packet::string;
use anyhow::{Result, ensure};

impl Proxy {
    pub(super) async fn status(&self, wire: &mut Wire, host: &str, version: usize) -> Result<()> {
        ensure!(wire.read().await? == [0], "Invalid status request");
        let network = self.runtime.snapshot();
        let protocol =
            ClientProtocol::from_handshake(version, &network.config.experimental_protocols)
                .unwrap_or(ClientProtocol::Java1211);
        let route = network.route(host);
        let online = self.active.lock().unwrap().len().min(i32::MAX as usize) as u32;
        let (capacity, ready) = network
            .config
            .servers
            .keys()
            .filter_map(|id| network.sample(id))
            .fold((0_u32, 0), |(capacity, ready), (health, _)| {
                (
                    capacity.saturating_add(health.capacity),
                    ready + usize::from(health.ready && !health.draining),
                )
            });
        let response = network.config.server_list.render(Status {
            route,
            version: protocol.name(),
            protocol: protocol.version(),
            online,
            capacity: capacity.min(i32::MAX as u32),
            ready,
        })?;
        let mut packet = vec![0];
        string(&response.to_string(), &mut packet);
        wire.send(&packet).await?;
        let ping = wire.read().await?;
        ensure!(ping.len() == 9 && ping[0] == 1, "Invalid ping");
        wire.send(&ping).await
    }
}
