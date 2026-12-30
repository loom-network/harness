use super::control::{Health, Network};
use anyhow::{Result, ensure};

impl Network {
    pub async fn admin(&self, id: &str, action: &str) -> Result<()> {
        print_health(&self.operate(id, action).await?)
    }

    pub async fn operate(&self, id: &str, action: &str) -> Result<Health> {
        let health = self.health(id).await?;
        if action == "status" {
            self.record(health.clone());
            return Ok(health);
        }
        self.set_draining(health, action).await
    }

    pub(super) async fn set_draining(&self, health: Health, action: &str) -> Result<Health> {
        ensure!(matches!(action, "drain" | "reopen"), "Unknown operation");
        let expected = action == "drain";
        if health.draining == expected {
            self.record(health.clone());
            return Ok(health);
        }
        let request = self
            .post::<String>(
                &health.id,
                &format!("/{action}"),
                &serde_json::json!({"boot":health.boot}),
            )
            .await;
        // Read the server's state even if the reply to the mutation was lost.
        let current = self.health(&health.id).await?;
        self.record(current.clone());
        ensure!(
            current.boot == health.boot,
            "Server restarted during {action}"
        );
        if current.draining != expected {
            let reply = request?;
            ensure!(reply == "ok", "{reply}");
            anyhow::bail!("Could not confirm {action} on {}", health.id);
        }
        Ok(current)
    }
}

pub fn print_health(health: &Health) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&health)?);
    if health.draining {
        println!(
            "Ready to stop: {}",
            health.players == 0 && health.reserved == 0
        );
    }
    Ok(())
}
