use super::Session;
use anyhow::Result;
use harness_protocol::presentation as wire;
use harness_ui::team::Team;

impl Session {
    pub(super) async fn team(&mut self, owner: String, team: &Team) -> Result<()> {
        if self
            .ui
            .teams
            .get(&team.id)
            .is_some_and(|name| name != &owner)
            || self.ui.teams.len() >= 32 && !self.ui.teams.contains_key(&team.id)
        {
            return Ok(());
        }
        let packet = match wire::team(team) {
            Ok(packet) => packet,
            Err(error) => {
                eprintln!("Invalid team by {owner}: {error}");
                return Ok(());
            }
        };
        self.remove_team(&owner, &team.id).await?;
        self.client.send(&packet).await?;
        self.ui.teams.insert(team.id.clone(), owner);
        Ok(())
    }

    pub(super) async fn remove_team(&mut self, owner: &str, id: &str) -> Result<()> {
        if self.ui.teams.get(id).is_some_and(|name| name == owner) {
            self.client.send(&wire::remove_team(id)).await?;
            self.ui.teams.remove(id);
        }
        Ok(())
    }
}
