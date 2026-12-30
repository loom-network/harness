use crate::{Account, Audit, HandoffChange, HandoffRoute, Identity, Presence, Reply, Request};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Default, Clone, Deserialize, Serialize)]
struct Ledger {
    accounts: HashMap<Uuid, Account>,
    leases: HashMap<Uuid, Presence>,
    #[serde(default)]
    handoffs: HashMap<Uuid, HandoffRoute>,
    #[serde(default)]
    waiting: crate::queue::Queue,
    audit: VecDeque<Audit>,
}

pub struct Authority {
    state: Ledger,
    relay: crate::relay::Relay,
    jobs: HashMap<String, u64>,
    path: PathBuf,
    _lock: std::fs::File,
}

impl Authority {
    pub fn open(path: &Path) -> Result<Self> {
        Self::try_open(path)?.context("Coordinator already running")
    }

    pub fn try_open(path: &Path) -> Result<Option<Self>> {
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
            Err(std::fs::TryLockError::Error(error)) => {
                return Err(error).context("Locking coordinator state");
            }
        }
        let state = match std::fs::read(path) {
            Ok(data) => serde_json::from_slice(&data)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ledger::default(),
            Err(e) => return Err(e.into()),
        };
        Ok(Some(Self {
            state,
            relay: Default::default(),
            jobs: Default::default(),
            path: path.into(),
            _lock: lock,
        }))
    }

    fn commit(&self, ledger: &Ledger) -> Result<()> {
        let contents = serde_json::to_vec(ledger)?;
        let temp = self.path.with_extension(format!("{}.tmp", Uuid::new_v4()));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        let written = file.write_all(&contents).and_then(|()| file.sync_all());
        drop(file);
        let result = written.and_then(|()| std::fs::rename(&temp, &self.path));
        if result.is_err() {
            let _ = std::fs::remove_file(temp);
        }
        result.context("Persisting coordinator state")
    }

    pub fn execute(&mut self, request: Request, now: u64) -> Result<Reply> {
        let mut state = self.state.clone();
        state.leases.retain(|_, lease| lease.expires > now);
        state.waiting.expire(now);
        let mut response = Reply::default();
        let mut inbox = None;
        match request {
            Request::Probe => return Ok(response),
            Request::JobBroadcast {
                key,
                second,
                notice,
            } => {
                ensure!(
                    self.jobs.get(&key) == Some(&second) && now.abs_diff(second) <= 3,
                    "Expired claim"
                );
                response.queued = self.relay.enqueue(
                    now,
                    Identity {
                        player: Uuid::nil(),
                        session: Uuid::nil(),
                        proxy: Uuid::nil(),
                    },
                    &state.leases,
                    notice,
                )?;
                return Ok(response);
            }
            Request::Job { key, second } => {
                ensure!(
                    key.len() <= 192 && now.abs_diff(second) <= 3,
                    "Invalid schedule claim"
                );
                self.jobs.retain(|_, time| now.saturating_sub(*time) <= 10);
                if self.jobs.len() < 4096 && self.jobs.get(&key).is_none_or(|time| *time < second) {
                    self.jobs.insert(key, second);
                    response.claimed = true;
                }
                return Ok(response);
            }
            Request::Broadcast { id, notice } => {
                ensure!(state.owns(id), "Unknown session");
                response.queued = self.relay.enqueue(now, id, &state.leases, notice)?;
                return Ok(response);
            }
            Request::Claim { id, name } => {
                let account = state.accounts.entry(id.player).or_default();
                if account.ban_until > now {
                    response.denied = Some("Network ban".into());
                    return Ok(response);
                }
                if state.leases.contains_key(&id.player) {
                    response.denied = Some("Duplicate session".into());
                    return Ok(response);
                }
                account.generation = account
                    .generation
                    .checked_add(1)
                    .context("Generation overflow")?;
                response.generation = account.generation;
                response.destination = account.last_server.clone();
                response.muted = account.mute_until > now;
                response.waiting = state.waiting.touch(id.player, now);
                state.leases.insert(
                    id.player,
                    Presence {
                        id,
                        name,
                        server: String::new(),
                        generation: account.generation,
                        expires: now + 15,
                    },
                );
            }
            Request::Heartbeat { id, server } => {
                if !state.owns(id) {
                    response.denied = Some("Session expired".into());
                    return Ok(response);
                }
                let account = &mut state.accounts.get_mut(&id.player).unwrap();
                if account.ban_until > now {
                    response.denied = Some("Network ban".into());
                    return Ok(response);
                }
                inbox = Some(id.session);
                let peer = state.leases.get_mut(&id.player).unwrap();
                peer.server = server.clone();
                peer.expires = now + 15;
                response.generation = peer.generation;
                response.muted = account.mute_until > now;
                response.waiting = state.waiting.touch(id.player, now);
                if !server.is_empty() && !state.handoffs.contains_key(&id.player) {
                    account.last_server = Some(server);
                }
            }
            Request::Release { id } => {
                if state.owns(id) {
                    state.leases.remove(&id.player);
                }
            }
            Request::Queue { id, change } => {
                ensure!(state.owns(id), "Session expired");
                response.waiting = state.waiting.apply(id.player, change, now)?;
            }
            Request::Handoff { id, change } => {
                ensure!(state.owns(id), "Session expired");
                let mut route = state.handoffs.get(&id.player).cloned().unwrap_or_default();
                if matches!(change, HandoffChange::Read) {
                    response.handoff = Some(route);
                    return Ok(response);
                }
                route.ensure_session(id.session, &change)?;
                let committed = matches!(&change, HandoffChange::Commit(_));
                route.apply(change)?;
                let owner = state.leases.get_mut(&id.player).unwrap();
                owner.expires = now + 25;
                if committed && let Some(active) = &route.active {
                    owner.server.clone_from(&active.server);
                    state.accounts.get_mut(&id.player).unwrap().last_server =
                        Some(active.server.clone());
                }
                if route.is_empty() {
                    state.handoffs.remove(&id.player);
                } else {
                    state.handoffs.insert(id.player, route.clone());
                }
                response.handoff = Some(route);
            }
            Request::Moderate {
                operator,
                player,
                command,
                argument,
                seconds,
            } => {
                state.moderate(now, operator, player, command, argument, seconds)?;
            }
            Request::List => {
                response.online = state.leases.into_values().collect();
                return Ok(response);
            }
        }
        self.commit(&state)?;
        self.state = state;
        if let Some(session) = inbox {
            response.notices = self.relay.take(now, session);
        }
        Ok(response)
    }
}

impl Ledger {
    fn owns(&self, id: Identity) -> bool {
        self.leases
            .get(&id.player)
            .is_some_and(|lease| lease.id.session == id.session && lease.id.proxy == id.proxy)
    }

    fn moderate(
        &mut self,
        now: u64,
        operator: String,
        player: Uuid,
        action: String,
        argument: String,
        seconds: u64,
    ) -> Result<()> {
        ensure!(
            !operator.trim().is_empty() && operator.len() <= 64 && argument.len() <= 128,
            "Invalid moderation request"
        );
        ensure!(seconds <= 31536000, "Invalid expiry");
        let account = self.accounts.entry(player).or_default();
        let expires = if seconds == 0 {
            u64::MAX
        } else {
            now + seconds
        };
        match action.as_str() {
            "ban" => account.ban_until = expires,
            "unban" => account.ban_until = 0,
            "mute" => account.mute_until = expires,
            "unmute" => account.mute_until = 0,
            "kick" => {
                self.leases.remove(&player);
            }
            _ => anyhow::bail!("Unknown moderation action"),
        }
        if self.audit.len() == 4096 {
            self.audit.pop_front();
        }
        self.audit.push_back(Audit {
            time: now,
            operator,
            player,
            action,
            argument,
            expires,
        });
        Ok(())
    }
}
