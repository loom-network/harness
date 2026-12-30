package dev.harness.backend;

import java.time.Duration;
import java.util.HashMap;
import java.util.Map;
import java.util.UUID;

final class Admissions {
  private static final long LEASE_NANOS = Duration.ofSeconds(25).toNanos();

  private static final class Slot {
    final Admission admission;
    final long started = System.nanoTime();
    boolean claimed;
    boolean committed;

    Slot(Admission admission) {
      this.admission = admission;
    }
  }

  private final Map<UUID, Slot> reserved = new HashMap<>();
  private final Map<UUID, Admission> active = new HashMap<>();
  private final Map<UUID, Long> spent = new HashMap<>();
  private boolean draining;

  synchronized boolean draining() {
    return draining;
  }

  synchronized int pending() {
    expire();
    return reserved.size();
  }

  synchronized String drain(boolean value) {
    draining = value;
    return "ok";
  }

  synchronized String reserve(Admission request, Platform.Status status) {
    expire();
    if (draining || status.online().size() + reserved.size() >= status.capacity()) {
      return "Server draining or full";
    }
    if (!request.valid()
        || spent.containsKey(request.ticket())
        || active.containsKey(request.player())
        || status.online().contains(request.player())
        || find(request.player()) != null) {
      return "Invalid or duplicate admission";
    }
    var slot = new Slot(request);
    reserved.put(request.ticket(), slot);
    spent.put(request.ticket(), slot.started);
    return "ok";
  }

  synchronized Admission claim(UUID ticket, UUID player, String name) {
    expire();
    var slot = reserved.get(ticket);
    if (slot == null
        || slot.claimed
        || !slot.admission.name().equals(name)
        || (player != null && !slot.admission.player().equals(player))) {
      return null;
    }
    slot.claimed = true;
    return slot.admission;
  }

  synchronized String commit(Admission request) {
    expire();
    var slot = reserved.get(request.ticket());
    if (draining || slot == null || !slot.claimed || !slot.admission.matches(request)) {
      return "Admission no longer valid";
    }
    slot.committed = true;
    return "ok";
  }

  synchronized String cancel(Admission request) {
    var slot = reserved.get(request.ticket());
    if (slot != null && slot.admission.matches(request)) {
      reserved.remove(request.ticket());
    }
    return "ok";
  }

  synchronized boolean activate(UUID player, UUID ticket) {
    expire();
    var slot = ticket == null ? find(player) : reserved.get(ticket);
    if (slot == null
        || !slot.committed
        || !slot.admission.player().equals(player)
        || active.containsKey(player)) {
      return false;
    }
    reserved.remove(slot.admission.ticket());
    active.put(player, slot.admission);
    return true;
  }

  synchronized void departed(UUID player) {
    active.remove(player);
  }

  synchronized boolean owns(Admission request) {
    var admission = active.get(request.player());
    return admission != null && admission.matches(request);
  }

  private Slot find(UUID player) {
    return reserved.values().stream()
        .filter(slot -> slot.admission.player().equals(player))
        .findFirst()
        .orElse(null);
  }

  private void expire() {
    long now = System.nanoTime();
    reserved.values().removeIf(slot -> now - slot.started >= LEASE_NANOS);
    spent.values().removeIf(started -> now - started >= LEASE_NANOS);
  }
}
