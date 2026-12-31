import type { OperationCounters, OperationVolume, RoutingFailureCount } from "harness";

export type Totals = {
  login: OperationVolume;
  transfer: OperationVolume;
  queue: number[];
  addonTimeouts: number;
};

export type Baseline = {
  counters: OperationCounters;
  addons: { name: string; timeouts: number }[];
};

export type ServerSample = {
  id: string;
  peak: number;
  tpsTotal: number;
  msptTotal: number;
  p95: number;
  count: number;
};

export type Minute = {
  peak: number;
  boundsMs: number[];
  totals: Totals;
  failures: RoutingFailureCount[];
  servers: ServerSample[];
};

export function empty(boundsMs: number[]): Minute {
  const buckets = () => Array<number>(boundsMs.length + 1).fill(0);
  return {
    boundsMs,
    peak: 0,
    totals: {
      login: { success: 0, failure: 0, buckets: buckets() },
      transfer: { success: 0, failure: 0, buckets: buckets() },
      queue: buckets(),
      addonTimeouts: 0,
    },
    failures: [],
    servers: [],
  };
}

function countSince(value: number, previous = 0) {
  return value >= previous ? value - previous : value;
}

function addVolume(target: OperationVolume, value: OperationVolume, baseline?: OperationVolume) {
  target.success += countSince(value.success, baseline?.success);
  target.failure += countSince(value.failure, baseline?.failure);
  value.buckets.forEach((count, index) => {
    target.buckets[index] += countSince(count, baseline?.buckets[index]);
  });
}

const failureKey = (failure: RoutingFailureCount) => JSON.stringify([failure.protocol, failure.server]);

function addFailures(minute: Minute, failures: RoutingFailureCount[]) {
  const combined = new Map(minute.failures.map((failure) => [failureKey(failure), failure]));
  for (const failure of failures) {
    if (!failure.count) continue;
    const key = failureKey(failure);
    const previous = combined.get(key);
    if (previous) previous.count += failure.count;
    else combined.set(key, { ...failure });
  }
  minute.failures = [...combined.values()];
}

export function update(minute: Minute, value: Baseline, previous?: Baseline) {
  const { counters } = value;
  const baseline = counters.boot === previous?.counters.boot ? previous : undefined;
  addVolume(minute.totals.login, counters.login, baseline?.counters.login);
  addVolume(minute.totals.transfer, counters.transfer, baseline?.counters.transfer);
  counters.queue.forEach((count, index) => {
    minute.totals.queue[index] += countSince(count, baseline?.counters.queue[index]);
  });
  const previousFailures = new Map(baseline?.counters.failures.map((failure) => [failureKey(failure), failure.count]));
  addFailures(minute, counters.failures.map((failure) => ({
    ...failure,
    count: countSince(failure.count, previousFailures.get(failureKey(failure))),
  })));
  const previousAddons = new Map(baseline?.addons.map((addon) => [addon.name, addon.timeouts]));
  for (const addon of value.addons) {
    minute.totals.addonTimeouts += countSince(addon.timeouts, previousAddons.get(addon.name));
  }
}

export function recordServer(minute: Minute, sample: ServerSample) {
  const server = minute.servers.find(({ id }) => id === sample.id);
  if (server) {
    server.peak = Math.max(server.peak, sample.peak);
    server.p95 = Math.max(server.p95, sample.p95);
    server.tpsTotal += sample.tpsTotal;
    server.msptTotal += sample.msptTotal;
    server.count += sample.count;
  } else minute.servers.push({ ...sample });
}

export function merge(target: Minute, record: Minute) {
  target.peak = Math.max(target.peak, record.peak);
  addVolume(target.totals.login, record.totals.login);
  addVolume(target.totals.transfer, record.totals.transfer);
  record.totals.queue.forEach((count, index) => { target.totals.queue[index] += count; });
  target.totals.addonTimeouts += record.totals.addonTimeouts;
  addFailures(target, record.failures);
  for (const server of record.servers) recordServer(target, server);
}
