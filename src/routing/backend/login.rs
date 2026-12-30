use crate::protocol::packet::{Fields, handshake, string};
use crate::protocol::wire::Wire;
use crate::routing::control::Admission;
use anyhow::{Result, bail, ensure};
use tokio::net::TcpStream;

pub(super) async fn login(
    address: std::net::SocketAddr,
    admission: &Admission,
    mut client: Option<&mut Wire>,
) -> Result<(Wire, Vec<u8>)> {
    let mut wire = Wire::new(TcpStream::connect(address).await?)?;
    wire.send(&handshake("localhost", address.port())).await?;
    let mut hello = vec![0];
    string(&admission.name, &mut hello);
    hello.extend_from_slice(admission.ticket.as_bytes());
    wire.send(&hello).await?;
    loop {
        let packet = wire.read().await?;
        let mut fields = Fields::new(&packet);
        match fields.byte()? {
            0 => bail!("Backend refused login"),
            2 => {
                ensure!(
                    fields.take(16)? == admission.player.as_bytes()
                        && fields.string(16)? == admission.name,
                    "Backend profile mismatch"
                );
                return Ok((wire, packet));
            }
            3 => {
                let threshold = fields.int()?;
                fields.finish()?;
                wire.compress(threshold);
            }
            4 => {
                let Some(client) = client.as_deref_mut() else {
                    bail!("Destination requires login negotiation");
                };
                let query_id = fields.int()?;
                client.send(&packet).await?;
                let response = client.read().await?;
                let mut reply = Fields::new(&response);
                ensure!(
                    reply.byte()? == 2 && reply.int()? == query_id,
                    "Unexpected login query response"
                );
                wire.send(&response).await?;
            }
            _ => bail!("Unsupported backend login packet"),
        }
    }
}
