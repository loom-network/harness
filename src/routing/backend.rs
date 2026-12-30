mod forwarding;
mod login;
pub(crate) use login::probe_paper_forwarding;

use crate::operations::telemetry::Trace;
use crate::operations::telemetry::routing::{Eligibility, Outcome};
use crate::protocol::auth::Profile;
use crate::protocol::packet::Fields;
use crate::protocol::wire::Wire;
use crate::routing::control::{Admission, Network};
use crate::routing::route::Candidate;
use anyhow::{Result, bail};
use std::collections::HashSet;
use std::time::Duration;
use tokio::time::timeout;
use uuid::Uuid;

pub struct Prepared {
    pub lang: harness_ui::lang::Catalog,
    pub id: String,
    pub admission: Admission,
    pub wire: Wire,
    pub success: Vec<u8>,
    pub capabilities: Vec<String>,
    pub required_channels: Vec<String>,
    pub required_pack: Option<crate::routing::control::Pack>,
    pub staged_pack: bool,
}

#[derive(Clone)]
pub struct Player {
    pub address: std::net::IpAddr,
    pub locale: Option<String>,
    pub settings: Option<harness_extension_api::Settings>,
    pub previous_server: Option<String>,
    pub waiting: Option<harness_coordination::QueuePosition>,
    pub muted: bool,
    pub profile: Profile,
    pub session: Uuid,
    pub generation: u64,
    pub channels: HashSet<String>,
}

impl Player {
    pub fn new(profile: Profile, address: std::net::IpAddr) -> Self {
        Self {
            address,
            locale: None,
            settings: None,
            previous_server: None,
            waiting: None,
            muted: false,
            profile,
            session: Uuid::new_v4(),
            generation: 0,
            channels: HashSet::new(),
        }
    }

    pub fn update_settings(&mut self, packet: &[u8]) -> Result<()> {
        let mut fields = Fields::new(&packet[1..]);
        let locale = fields.string(64)?.to_owned();
        let settings = harness_extension_api::Settings {
            view_distance: fields.byte()? as i8,
            chat_mode: fields.int()?.try_into()?,
            chat_colors: fields.byte()? != 0,
            skin_parts: fields.byte()?,
            main_hand: fields.int()?.try_into()?,
            text_filtering: fields.byte()? != 0,
            server_listing: fields.byte()? != 0,
        };
        self.locale = Some(locale);
        self.settings = Some(settings);
        Ok(())
    }

    fn admission(&mut self, candidate: &Candidate) -> Admission {
        self.generation += 1;
        Admission {
            boot: candidate.health.boot,
            ticket: Uuid::new_v4(),
            session: self.session,
            generation: self.generation,
            player: self.profile.player,
            name: self.profile.name.clone(),
            properties: self.profile.properties.clone(),
            spawn: candidate.spawn.as_ref().map(|a| a.name.clone()),
            region: candidate.spawn.as_ref().map_or(-1, |a| a.region),
        }
    }
}

impl Network {
    pub async fn prepare(
        &self,
        player: &mut Player,
        target: &str,
        current: Option<&str>,
        fallback: bool,
        mut client: Option<&mut Wire>,
        trace: &mut Trace,
    ) -> Result<Prepared> {
        trace.route(target);
        // A fresh login can arrive before the first scheduled health poll.
        if current.is_none()
            && self.sample(target).is_none()
            && self.config.servers.contains_key(target)
            && let Ok(health) = self.health(target).await
        {
            self.record(health);
        }
        let warming = self.can_wake(target, player.profile.player, current)
            && self
                .candidates(target, player.profile.player, current, false)
                .is_empty()
            && self.wake(target, player, current, trace).await;
        let mut candidates = std::collections::VecDeque::from(self.route_candidates(
            target,
            player.profile.player,
            current,
            fallback,
            Some(trace),
        ));
        let mut retried = HashSet::new();
        if candidates.is_empty() && warming {
            return Err(super::instances::Warming.into());
        }
        let mut reason = "No eligible server available".to_string();
        while let Some(candidate) = candidates.pop_front() {
            let id = candidate.id.clone();
            let server = &self.config.servers[&id];
            if let Some(source) =
                current.and_then(|name| self.sample_with_age(name, Duration::from_secs(15)))
                && let (Some(from), Some(to)) =
                    (&source.0.state_profile, &candidate.health.state_profile)
                && from.split_once(':').map(|s| s.0) == to.split_once(':').map(|s| s.0)
                && from != to
            {
                reason = "Incompatible shared player state".into();
                trace.exclude(&id, Eligibility::StateProfileMismatch);
                continue;
            }
            if current.is_some() && server.reconnect_only {
                reason = format!("{id} requires a fresh login");
                trace.exclude(&id, Eligibility::ReconnectRequired);
                continue;
            }
            if current.is_some()
                && let Some(channel) = server
                    .required_channels
                    .iter()
                    .find(|c| !player.channels.contains(*c))
            {
                reason = format!("{id} requires the mod channel {channel}");
                trace.exclude(&id, Eligibility::MissingChannel);
                continue;
            }
            let admission = player.admission(&candidate);
            trace.destination(
                &id,
                &format!(
                    "{} • pressure {:.1}, {}/{} occupied",
                    target,
                    self.sample(&id).map_or(0.0, |s| s.1),
                    candidate.health.players + candidate.health.reserved,
                    candidate.health.capacity
                ),
            );
            trace.stage("prepare journal");
            self.track_prepare(&id, &admission, trace.id()).await?;
            let result = timeout(Duration::from_secs(5), async {
                trace.stage("reservation");
                self.action(&id, "/reserve", &admission).await?;
                trace.stage("backend login");
                let (wire, success) =
                    login::login(server, &admission, player.address, client.as_deref_mut()).await?;
                trace.stage("commit");
                self.action(&id, "/commit", &admission).await?;
                Ok::<_, anyhow::Error>((wire, success))
            })
            .await;
            self.telemetry.admission(matches!(result, Ok(Ok(_))));
            match result {
                Ok(Ok((wire, success))) => {
                    trace.attempt(&id, Outcome::Prepared);
                    eprintln!(
                        "{} -> {id} via {target}, generation {}, trace {}",
                        player.profile.name,
                        player.generation,
                        trace.id()
                    );
                    return Ok(Prepared {
                        lang: self.config.lang.clone(),
                        id,
                        admission,
                        wire,
                        success,
                        capabilities: candidate.health.capabilities,
                        required_channels: server.required_channels.clone(),
                        required_pack: candidate.health.required_pack,
                        staged_pack: false,
                    });
                }
                Ok(Err(error)) => {
                    trace.attempt(&id, Outcome::Rejected);
                    reason = format!("{id} could not accept the transfer: {error}");
                    eprintln!("Rejected {id}: {error}");
                    if candidate.spawn.is_some()
                        && retried.insert(id.clone())
                        && let Ok(fresh) = self.health(&id).await
                    {
                        self.record(fresh);
                        if let Some(next) =
                            self.refresh_spawn(&candidate, player.profile.player, current)
                        {
                            candidates.push_front(next);
                        }
                    }
                }
                Err(_) => {
                    trace.attempt(&id, Outcome::TimedOut);
                    reason = format!("{id} admission timed out");
                    eprintln!("Timed out preparing {id}");
                }
            }
            trace.stage("cancel");
            self.cancel_prepare(&id, &admission).await?;
        }
        bail!("{reason}")
    }

    pub async fn release(&self, id: &str, admission: &Admission) -> Result<()> {
        // Wait for the owning thread to remove the old player before allowing play
        // on the destination. A lost response alone cannot establish that fact.
        let _ = self.source_action(id, "/release", admission).await;
        for _ in 0..10 {
            if let Ok(health) = self.health(id).await
                && !health.online.contains(&admission.player)
            {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        bail!("Source ownership is uncertain")
    }
}
