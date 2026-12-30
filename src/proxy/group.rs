use super::session::Session;
use anyhow::Result;
use harness_extension_api::{Event, Tone, Transfer};
use std::time::{Duration, Instant};

impl Session {
    pub(super) async fn group(&mut self, transfer: Transfer, owner: &str) -> Result<()> {
        if transfer.server == self.backend.id {
            return Ok(());
        }
        let mut trace = self.trace("group");
        let prepared = self
            .prepare_switch(&transfer.server, false, &mut trace)
            .await;
        let mut prepared = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                self.cancel_group(owner, &transfer).await?;
                trace.finish(false, &error.to_string());
                self.transfer_failed(&transfer.server, &error.to_string())
                    .await?;
                return Ok(());
            }
        };
        trace.stage("group barrier");
        let deadline = Instant::now() + Duration::from_secs(12);
        let accepted = self.stage_pack(&mut prepared).await.unwrap_or(false);
        let mut waiting = false;
        while accepted && Instant::now() < deadline {
            let result = self
                .network
                .owned_event(
                    &self.player,
                    &self.backend.id,
                    owner,
                    Event::TransferReady,
                    &transfer.id.to_string(),
                )
                .await;
            match result.transfer {
                Some(next) if next.id == transfer.id && next.server == prepared.id => {
                    if next.committed {
                        return self.transfer(prepared, false, trace).await;
                    }
                    if !waiting {
                        self.notify(Tone::Progress, "travel.group_wait", &[])
                            .await?;
                        waiting = true;
                    }
                }
                _ => break,
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        self.cancel_group(owner, &transfer).await?;
        self.network
            .cancel_prepare(&prepared.id, &prepared.admission)
            .await?;
        if prepared.staged_pack {
            self.remove_pack(&prepared).await?;
        }
        trace.finish(false, "Group cancelled");
        Ok(())
    }

    async fn cancel_group(&mut self, owner: &str, transfer: &Transfer) -> Result<()> {
        let output = self
            .network
            .owned_event(
                &self.player,
                &self.backend.id,
                owner,
                Event::TransferCancelled,
                &transfer.id.to_string(),
            )
            .await;
        self.apply(output).await
    }
}
