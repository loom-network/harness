use crate::operations::telemetry::Record;
use crate::routing::control::Network;
use std::fmt::Write;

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
    logins: [u64; 2],
    transfers: [u64; 2],
    admissions: [u64; 2],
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
    }
    pub fn render(&self, sessions: usize, queue: usize) -> String {
        let mut out = String::new();
        self.login.write(&mut out, "harness_login_duration_seconds");
        self.transfer
            .write(&mut out, "harness_transfer_duration_seconds");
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
