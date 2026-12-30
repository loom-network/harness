package dev.harness.social;

import static dev.harness.social.Directory.require;

import dev.harness.api.Event;
import dev.harness.api.Response;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.UUID;

final class Group {
  UUID id;
  String server;
  List<UUID> members;
  Set<UUID> ready = new HashSet<>();
  boolean committed;
  long expires;

  static Object begin(Directory directory, Event event, List<UUID> party) {
    require(party.getFirst().equals(event.player()), "party.leader");
    require(party.stream().allMatch(directory.online::containsKey), "party.offline");
    require(
        directory.groups.values().stream()
            .noneMatch(group -> group.members.stream().anyMatch(party::contains)),
        "party.busy");
    var target =
        event.targets().stream()
            .filter(
                candidate -> {
                  long needed =
                      party.stream()
                          .filter(id -> !directory.online.get(id).server.equals(candidate.server()))
                          .count();
                  return needed > 0 && needed <= candidate.slots();
                })
            .findFirst()
            .orElseThrow(() -> new IllegalArgumentException("party.full"));
    Group group = new Group();
    group.id = event.eventId();
    group.server = target.server();
    group.members = List.copyOf(party);
    group.expires = event.now() + 15;
    for (UUID member : party) {
      if (directory.online.get(member).server.equals(group.server)) {
        group.ready.add(member);
      }
    }
    directory.groups.put(group.id, group);
    return event.lang("party.preparing", java.util.Map.of("server", group.server));
  }

  Response.Transfer intent() {
    return new Response.Transfer(id, server, committed);
  }

  Response.Transfer ready(Directory directory, UUID member) {
    ready.add(member);
    if (!committed && ready.size() == members.size()) {
      committed = true;
      for (UUID player : members) {
        if (!directory.online.get(player).server.equals(server)) {
          directory.destinations.put(player, server);
        }
      }
    }
    return intent();
  }

  void cancel(Directory directory) {
    directory.groups.remove(id);
    if (!committed) {
      members.forEach(member -> directory.notice(member, "party.cancelled", ""));
    }
  }
}
