package dev.harness.backend;

import java.util.Arrays;
import java.util.List;
import java.util.UUID;

record Health(
    String id,
    String adapter,
    UUID boot,
    int protocol,
    List<String> capabilities,
    boolean ready,
    boolean draining,
    int players,
    int capacity,
    int reserved,
    List<UUID> online,
    List<UUID> operators,
    double tps,
    double mspt,
    double p95,
    int workers,
    int peak,
    int queue,
    int workerCpuNanos,
    int configuredWorkers,
    int overloadedRegions,
    List<Object> spawns) {
  static Health sample(
      String id,
      String adapter,
      UUID boot,
      List<String> capabilities,
      Platform.Status status,
      Admissions admissions) {
    long[] durations =
        Arrays.stream(status.tickNanos()).filter(time -> time > 0).sorted().toArray();
    double p95 =
        durations.length == 0
            ? 0.0
            : durations[(int) Math.ceil(durations.length * 0.95) - 1] / 1_000_000.0;
    return new Health(
        id,
        adapter,
        boot,
        767,
        capabilities,
        true,
        admissions.draining(),
        status.online().size(),
        status.capacity(),
        admissions.pending(),
        status.online(),
        status.operators(),
        status.tps(),
        status.mspt(),
        p95,
        1,
        1,
        0,
        0,
        1,
        0,
        List.of());
  }
}
