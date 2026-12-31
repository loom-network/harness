use super::control::Network;
use crate::config::server_list::Status;
use crate::protocol::client::ClientProtocol;

impl Network {
    pub(crate) fn listing_status(
        &self,
        host: &str,
        protocol: ClientProtocol,
        online: usize,
    ) -> Status<'_> {
        let (capacity, ready) = self
            .config
            .servers
            .keys()
            .filter_map(|id| self.sample(id))
            .fold((0_u32, 0), |(capacity, ready), (health, _)| {
                (
                    capacity.saturating_add(health.capacity),
                    ready + usize::from(health.ready && !health.draining),
                )
            });
        Status {
            route: self.route(host),
            version: protocol.name(),
            protocol: protocol.version(),
            online: online.min(i32::MAX as usize) as u32,
            capacity: capacity.min(i32::MAX as u32),
            ready,
        }
    }
}
