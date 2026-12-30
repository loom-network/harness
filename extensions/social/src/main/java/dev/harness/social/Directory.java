package dev.harness.social;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;

final class Directory {
  static final class Player {
    String name;
    boolean hidden;
    UUID reply;
    transient UUID party;
    final Set<UUID> friends = new HashSet<>();
    final Set<UUID> blocked = new HashSet<>();
    final Map<UUID, Long> requests = new HashMap<>();
    final Map<UUID, Long> invitations = new HashMap<>();
  }

  static final class Online {
    UUID session;
    String server = "";
    long deadline;
    final List<Notice> notices = new ArrayList<>();
    final List<Message> messages = new ArrayList<>();
    final Map<UUID, Message> pending = new HashMap<>();
  }

  record Notice(String key, String player) {}

  record Message(UUID id, UUID sender, UUID session, String body, String author) {}

  final Map<UUID, Player> players = new HashMap<>();
  final Map<UUID, Online> online = new HashMap<>();
  final Map<UUID, List<UUID>> parties = new HashMap<>();
  final Map<UUID, String> destinations = new HashMap<>();
  final Map<UUID, Group> groups = new HashMap<>();

  static void require(boolean accepted, String reason) {
    if (!accepted) {
      throw new IllegalArgumentException(reason);
    }
  }

  Player player(UUID id) {
    return players.get(id);
  }

  String name(UUID id) {
    return player(id).name;
  }

  boolean visible(UUID viewer, UUID id) {
    Player target = player(id);
    return viewer.equals(id) || !target.hidden || target.friends.contains(viewer);
  }

  boolean allowed(UUID a, UUID b) {
    return !a.equals(b) && !player(a).blocked.contains(b) && !player(b).blocked.contains(a);
  }

  void notice(UUID receiver, String key, String player) {
    Online peer = online.get(receiver);
    if (peer != null && peer.notices.size() < 32) {
      peer.notices.add(new Notice(key, player));
    }
  }

  void remove(UUID player) {
    Online peer = online.remove(player);
    if (peer == null) {
      return;
    }
    for (Message message : peer.messages) {
      acknowledge(message, "message.failed", "");
    }
    for (Message message : peer.pending.values()) {
      acknowledge(message, "message.failed", "");
    }
    groups.values().stream()
        .filter(group -> !group.committed && group.members.contains(player))
        .toList()
        .forEach(group -> group.cancel(this));
  }

  void acknowledge(Message message, String key, String player) {
    Online sender = online.get(message.sender());
    if (sender != null && sender.session.equals(message.session())) {
      notice(message.sender(), key, player);
    }
  }

  void expire(long now) {
    online.entrySet().stream()
        .filter(entry -> entry.getValue().deadline <= now)
        .map(Map.Entry::getKey)
        .toList()
        .forEach(this::remove);
    groups.values().stream()
        .filter(
            group ->
                group.expires <= now
                    || (group.committed
                        && group.members.stream().noneMatch(destinations::containsKey)))
        .toList()
        .forEach(group -> group.cancel(this));
  }
}
