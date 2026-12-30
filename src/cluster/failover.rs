use anyhow::{Context, Result};
use std::future::Future;
use std::io::ErrorKind;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpListener;

pub(super) async fn wait<T, F>(mut claim: impl FnMut() -> F) -> Result<Option<T>>
where
    F: Future<Output = Result<Option<T>>>,
{
    let shutdown = tokio::signal::ctrl_c();
    tokio::pin!(shutdown);
    loop {
        if let Some(owned) = claim().await? {
            return Ok(Some(owned));
        }
        tokio::select! {
            signal = &mut shutdown => {
                signal?;
                return Ok(None);
            }
            _ = tokio::time::sleep(Duration::from_millis(150)) => {}
        }
    }
}

pub(super) async fn bind(address: SocketAddr, standby: bool) -> Result<Option<TcpListener>> {
    if standby {
        eprintln!("Standby waiting for {address}");
    }
    wait(|| async {
        match TcpListener::bind(address).await {
            Ok(listener) => Ok(Some(listener)),
            Err(error) if standby && error.kind() == ErrorKind::AddrInUse => Ok(None),
            Err(error) => Err(error).with_context(|| format!("Cannot bind {address}")),
        }
    })
    .await
}
