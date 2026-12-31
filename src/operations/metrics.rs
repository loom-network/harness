use crate::operations::telemetry::Record;
use crate::protocol::client::ClientProtocol;
use crate::routing::control::Network;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write, sync::OnceLock};
use uuid::Uuid;

const BUCKETS: [f64; 12] = [
    0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 3.0, 5.0, 10.0, 20.0,
];

#[derive(Default)]
struct Histogram {
    sum: f64,
    count: u64,
    buckets: [u64; BUCKETS.len()],
}

impl Histogram {
    fn counts(&self) -> Vec<u64> {
        self.buckets.into_iter().chain([self.count]).collect()
    }

    fn add(&mut self, seconds: f64) {
        self.sum += seconds;
        self.count += 1;
        for (limit, count) in BUCKETS.iter().zip(&mut self.buckets) {
            if seconds <= *limit {
                *count += 1;
            }
        }
    }
    fn write(&self, out: &mut String, name: &str) {
        writeln!(out, "# TYPE {name} histogram").unwrap();
        for (limit, count) in BUCKETS.iter().zip(self.buckets) {
            writeln!(out, "{name}_bucket{{le=\"{limit}\"}} {count}").unwrap();
        }
        writeln!(out, "{name}_bucket{{le=\"+Inf\"}} {}", self.count).unwrap();
        writeln!(out, "{name}_sum {}", self.sum).unwrap();
        writeln!(out, "{name}_count {}", self.count).unwrap();
    }
}

#[derive(Default)]
pub struct Metrics {
    login: Histogram,
    transfer: Histogram,
    queue: Histogram,
    logins: [u64; 2],
    transfers: [u64; 2],
    admissions: [u64; 2],
    failures: BTreeMap<(u32, String), u64>,
}

impl Metrics {
    pub fn admission(&mut self, success: bool) {
        self.admissions[usize::from(success)] += 1;
    }
    pub fn observe(&mut self, record: &Record) {
        let (histogram, counts) = if record.kind == "login" {
            (&mut self.login, &mut self.logins)
        } else {
            (&mut self.transfer, &mut self.transfers)
        };
        histogram.add(record.elapsed_ms / 1000.0);
        counts[usize::from(record.success)] += 1;
        if !record.success {
            let protocol = record
                .protocol
                .filter(|version| {
                    *version == 767 || ClientProtocol::experimental(*version as usize).is_some()
                })
                .unwrap_or(0);
            let key = (protocol, record.metric_backend().to_owned());
            if let Some(count) = self.failures.get_mut(&key) {
                *count += 1;
            } else if self.failures.len() < 256 {
                self.failures.insert(key, 1);
            } else {
                *self.failures.entry((0, String::new())).or_default() += 1;
            }
        }
    }

    pub fn waited(&mut self, seconds: f64) {
        self.queue.add(seconds);
    }

    pub fn snapshot(&self) -> Value {
        static BOOT: OnceLock<Uuid> = OnceLock::new();
        let failures: Vec<_> = self.failures.iter().map(|((protocol, server), count)| {
            json!({ "protocol": protocol, "server": server, "count": count })
        }).collect();
        json!({
            "boot": BOOT.get_or_init(Uuid::new_v4),
            "boundsMs": BUCKETS.map(|seconds| seconds * 1000.0),
            "login": { "success": self.logins[1], "failure": self.logins[0], "buckets": self.login.counts() },
            "transfer": { "success": self.transfers[1], "failure": self.transfers[0], "buckets": self.transfer.counts() },
            "queue": self.queue.counts(),
            "failures": failures,
        })
    }
    pub fn render(&self, sessions: usize, queue: usize) -> String {
        let mut out = String::new();
        self.login.write(&mut out, "harness_login_duration_seconds");
        self.transfer
            .write(&mut out, "harness_transfer_duration_seconds");
        self.queue.write(&mut out, "harness_queue_duration_seconds");
        for (name, counts) in [
            ("logins", self.logins),
            ("transfers", self.transfers),
            ("admissions", self.admissions),
        ] {
            writeln!(out, "# TYPE harness_{name}_total counter").unwrap();
            for (result, count) in ["failure", "success"].iter().zip(counts) {
                writeln!(out, "harness_{name}_total{{outcome=\"{result}\"}} {count}").unwrap();
            }
        }
        writeln!(
            out,
            "# TYPE harness_sessions gauge\nharness_sessions {sessions}"
        )
        .unwrap();
        writeln!(
            out,
            "# TYPE harness_queue_depth gauge\nharness_queue_depth {queue}"
        )
        .unwrap();
        out
    }
}

pub fn render(network: &Network) -> String {
    let mut out = network.telemetry.metrics();
    writeln!(
        out,
        "# TYPE harness_config_revision gauge\nharness_config_revision {}",
        network.revision
    )
    .unwrap();
    for name in [
        "ready",
        "draining",
        "players",
        "reserved",
        "capacity",
        "tps",
        "mspt",
        "p95_ms",
        "queue_depth",
        "overloaded_regions",
    ] {
        writeln!(out, "# TYPE harness_backend_{name} gauge").unwrap();
    }
    for id in network.config.servers.keys() {
        let sample = network.sample(id);
        let ready = sample.as_ref().is_some_and(|(h, _)| h.ready && !h.draining);
        writeln!(
            out,
            "harness_backend_ready{{server=\"{id}\"}} {}",
            u8::from(ready)
        )
        .unwrap();
        if let Some((health, _)) = sample {
            for (name, value) in [
                ("draining", f64::from(health.draining)),
                ("players", health.players.into()),
                ("reserved", health.reserved.into()),
                ("capacity", health.capacity.into()),
                ("tps", health.tps),
                ("mspt", health.mspt),
                ("p95_ms", health.p95),
                ("queue_depth", health.queue.into()),
                ("overloaded_regions", health.overloaded_regions.into()),
            ] {
                writeln!(out, "harness_backend_{name}{{server=\"{id}\"}} {value}").unwrap();
            }
        }
    }
    out
}
