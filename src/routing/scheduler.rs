use super::{audience::Registry, control::Network};
use harness_extension_api::{Event, Input, VERSION};
use std::time::Duration;
use tokio::sync::watch;
use uuid::Uuid;

fn event(server: &str, job: &str, now: u64) -> Input {
    Input {
        version: VERSION,
        now,
        event_id: Uuid::new_v4(),
        event: Event::ServerTimer,
        player: Uuid::nil(),
        session: Uuid::nil(),
        name: String::new(),
        locale: None,
        lang: Default::default(),
        server: server.into(),
        argument: job.into(),
        state: None,
        config: None,
        store: Default::default(),
        arguments: Default::default(),
        path: Vec::new(),
        permissions: Vec::new(),
        targets: Vec::new(),
        network: None,
        interaction: None,
    }
}

pub async fn run(mut changes: watch::Receiver<Network>, audience: Registry) {
    let mut last = 0;
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            change=changes.changed()=>{if change.is_err(){return;}}
            _=interval.tick()=>{}
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if now <= last {
            continue;
        }
        last = now;
        let network = changes.borrow_and_update().clone();
        for (owner, job) in network.extensions.jobs() {
            if !job.due(now)
                || job
                    .server
                    .as_ref()
                    .is_some_and(|id| !network.config.servers.contains_key(id))
            {
                continue;
            }
            let server = job.server.as_deref().unwrap_or_default();
            if job.distributed
                && let Some(cluster) = &network.cluster
            {
                let key = format!("{owner}/{server}/{}", job.id);
                let reply = cluster
                    .call(harness_coordination::Request::Job { key, second: now })
                    .await;
                if !reply.is_ok_and(|answer| answer.claimed) {
                    continue;
                }
            }
            let mut input = event(server, &job.id, now);
            if network
                .config
                .web
                .apps
                .get(&owner)
                .is_some_and(|a| a.network)
                && network.extensions.has_web_api(&owner)
            {
                input.arguments = crate::operations::web::sample(&network);
            }
            let result = network.extensions.dispatch_for(input, Some(&owner)).await;
            for (name, mut request) in result.outgoing {
                if let Some(server) = &job.server {
                    request.audience.server = Some(server.clone());
                }
                if job.distributed
                    && let Some(cluster) = &network.cluster
                {
                    let notice = harness_coordination::Notice {
                        owner: name.clone(),
                        payload: serde_json::to_value(&request).unwrap_or_default(),
                        targets: request.audience.players.clone(),
                        server: request.audience.server.clone(),
                        exclude: request.audience.exclude.clone(),
                    };
                    let key = format!("{owner}/{server}/{}", job.id);
                    if let Err(error) = cluster
                        .call(harness_coordination::Request::JobBroadcast {
                            key,
                            second: now,
                            notice,
                        })
                        .await
                    {
                        eprintln!("Scheduled relay failed: {error}");
                    }
                }
                audience.publish(&network, &name, request);
            }
        }
    }
}
