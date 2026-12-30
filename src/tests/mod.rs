use crate::config::Config;
use crate::protocol::packet::{Fields, MAX_PACKET, varint};
use crate::routing::control::{Health, Network, SpawnPoint};
use harness_protocol::codec::{self, Cipher};
use uuid::Uuid;

pub const FIXTURE: &str = r#"
listen = "127.0.0.1:25565"
offline_fixture = true
lobby = "hub"
[hosts]
"test.net" = "network"
[groups]
network = ["hub", "survival"]
[servers.hub]
address = "127.0.0.1:25566"
control = "127.0.0.1:25576"
secret = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
[servers.survival]
address = "127.0.0.1:25567"
control = "127.0.0.1:25577"
secret = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
fallback = ["hub"]
"#;

fn config() -> Config {
    toml::from_str(FIXTURE).unwrap()
}

#[test]
fn config_loads_bare_file_name_from_working_directory() {
    let path = format!("harness-test-{}.toml", Uuid::new_v4());
    std::fs::write(&path, FIXTURE).unwrap();
    let loaded = Config::load(&path);
    std::fs::remove_file(path).unwrap();
    let config = loaded.unwrap();
    assert_eq!(config.lobby, "hub");
    assert_eq!(config.store.base, std::path::Path::new("."));
}

#[tokio::test]
async fn reload_pins_routes_and_rejects_invalid_revisions() {
    let path = std::env::temp_dir().join(format!("harness-{}.toml", Uuid::new_v4()));
    std::fs::write(&path, FIXTURE).unwrap();
    let runtime = crate::routing::runtime::Runtime::new(
        path.to_str().unwrap(),
        Config::load(path.to_str().unwrap()).unwrap(),
    )
    .await
    .unwrap();
    let old = runtime.snapshot();
    std::fs::write(&path, FIXTURE.replace("= \"network\"", "= \"hub\"")).unwrap();
    assert_eq!(runtime.reload().await.unwrap(), 2);
    assert_eq!(runtime.snapshot().route("test.net"), "hub");
    assert_eq!(old.route("test.net"), "network");
    std::fs::write(&path, "listen = false").unwrap();
    assert!(runtime.reload().await.is_err());
    assert_eq!(runtime.snapshot().revision, 2);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn bounded_history_and_outcome_counts() {
    let telemetry = crate::operations::telemetry::Telemetry::default();
    let player = Uuid::new_v4();
    for index in 0..40 {
        let mut trace = telemetry.begin(index, "switch", "hub");
        trace.player(player);
        trace.route("survival");
        trace.stage("login");
        trace.finish(index % 2 == 0, "rejected");
    }
    let history = telemetry.history(player);
    assert_eq!(history.len(), 32);
    assert_eq!(history[0].revision, 39);
    assert_eq!(history[0].reason, "rejected");
    assert_eq!(history[0].stages.len(), 3);
    let metrics = telemetry.metrics();
    assert!(metrics.contains("harness_transfers_total{outcome=\"failure\"} 20"));
    assert!(metrics.contains("harness_transfer_duration_seconds_count 40"));
}

fn health(id: &str) -> Health {
    Health {
        adapter: crate::config::Adapter::Loom,
        id: id.into(),
        boot: Uuid::new_v4(),
        protocol: 767,
        capabilities: vec!["tickets".into()],
        ready: true,
        draining: false,
        players: 1,
        capacity: 10,
        reserved: 0,
        online: Vec::new(),
        operators: Vec::new(),
        tps: 20.0,
        mspt: 10.0,
        p95: 12.0,
        workers: 1,
        peak: 1,
        queue: 0,
        worker_cpu_nanos: 1,
        configured_workers: 4,
        overloaded_regions: 0,
        state_profile: None,
        required_pack: None,
        spawns: Vec::new(),
        observed_from: None,
    }
}

#[test]
fn default_join_route_follows_host_precedence() {
    let mut config = config();
    assert_eq!(
        Network::new(config.clone()).unwrap().route("unmapped"),
        "hub"
    );
    config.default_route = Some("entry".into());
    assert!(config.validate().is_err());
    config
        .ordered_routes
        .insert("entry".into(), vec!["hub".into(), "survival".into()]);
    config.validate().unwrap();
    let network = Network::new(config).unwrap();
    assert_eq!(network.route("unmapped"), "entry");
    assert_eq!(network.route("test.net"), "network");
    assert_eq!(network.config.lobby, "hub");
}

#[test]
fn stale_health_does_not_override_a_confirmed_drain() {
    use std::time::{Duration, Instant};

    let network = Network::new(config()).unwrap();
    let now = Instant::now();
    let mut stale = health("hub");
    stale.observed_from = Some(now - Duration::from_millis(10));
    let mut confirmed = stale.clone();
    confirmed.draining = true;
    confirmed.observed_from = Some(now);

    network.record(confirmed);
    network.record(stale);
    assert!(network.sample("hub").unwrap().0.draining);
}

#[test]
fn reject_invalid_routes_and_public_offline_mode() {
    let mut config = config();
    config.validate().unwrap();
    config
        .servers
        .get_mut("hub")
        .unwrap()
        .fallback
        .push("survival".into());
    assert!(config.validate().is_err());
    config.servers.get_mut("hub").unwrap().fallback.clear();
    config.listen = "0.0.0.0:25565".parse().unwrap();
    assert!(config.validate().is_err());
}

#[test]
fn route_uses_pressure_capacity_permissions_and_fallback() {
    let player = Uuid::new_v4();
    let mut config = config();
    config.servers.get_mut("survival").unwrap().permission = Some("join".into());
    let network = Network::new(config).unwrap();
    let mut hub = health("hub");
    let mut survival = health("survival");
    survival.operators.push(player);
    hub.p95 = 85.0;
    network.record(hub);
    network.record(survival.clone());
    let route = network.route("test.net");
    let choice = |user| network.candidates(route, user, None, true).remove(0).id;
    assert_eq!(choice(player), "survival");
    assert_eq!(choice(Uuid::new_v4()), "hub");
    survival.reserved = 9;
    network.record(survival.clone());
    assert_eq!(choice(player), "hub");
    survival.reserved = 0;
    survival.draining = true;
    network.record(survival.clone());
    assert_eq!(
        network.candidates("survival", player, None, true)[0].id,
        "hub"
    );
    survival.draining = false;
    survival.boot = Uuid::new_v4();
    network.record(survival);
    assert_eq!(choice(player), "survival");
}

#[test]
fn placement_skips_full_overloaded_and_unloaded_spawns() {
    let mut config = config();
    config.servers.get_mut("hub").unwrap().placement = true;
    let network = Network::new(config).unwrap();
    let mut hub = health("hub");
    let spawn = SpawnPoint {
        name: "east".into(),
        dimension: "minecraft:overworld".into(),
        region: 1,
        ready: true,
        capacity: 1,
        occupied: 0,
        p95: 12.0,
        overloaded: false,
    };
    hub.spawns = vec![
        SpawnPoint {
            name: "full".into(),
            occupied: 1,
            p95: 1.0,
            ..spawn.clone()
        },
        SpawnPoint {
            name: "hot".into(),
            overloaded: true,
            p95: 2.0,
            ..spawn.clone()
        },
        SpawnPoint {
            name: "cold".into(),
            ready: false,
            p95: 3.0,
            ..spawn.clone()
        },
        spawn,
    ];
    network.record(hub);
    let choices = network.candidates("hub", Uuid::new_v4(), None, false);
    assert_eq!(choices[0].spawn.as_ref().unwrap().name, "east");
}

#[test]
fn bounded_compression_preserves_frame_contents() {
    for size in [1, 255, 256, 4096, 1024 * 1024] {
        let bytes = vec![7; size];
        let frame = codec::encode(&bytes, Some(256)).unwrap();
        let mut fields = Fields::new(&frame);
        assert_eq!(fields.int().unwrap(), fields.rest().len());
        assert_eq!(
            codec::decode(fields.rest().to_vec(), Some(256)).unwrap(),
            bytes
        );
    }
    let mut oversize = Vec::new();
    varint(MAX_PACKET + 1, &mut oversize);
    assert!(codec::decode(oversize, Some(256)).is_err());
    assert!(codec::decode(vec![0; 257], Some(256)).is_err());
    assert!(codec::decode(vec![0x80; 5], Some(256)).is_err());
}

#[test]
fn cfb8_preserves_state_across_partial_reads() {
    let key = [42; 16];
    let plain = b"two frames, different boundaries";
    let mut encrypted = plain.to_vec();
    let mut writer = Cipher::new(&key);
    writer.apply(&mut encrypted[..2], false);
    writer.apply(&mut encrypted[2..], false);
    assert_ne!(encrypted, plain);
    let mut reader = Cipher::new(&key);
    for chunk in encrypted.chunks_mut(7) {
        reader.apply(chunk, true);
    }
    assert_eq!(encrypted, plain);
}
