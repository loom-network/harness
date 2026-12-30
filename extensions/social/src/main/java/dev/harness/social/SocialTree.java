package dev.harness.social;

import dev.harness.api.Event;
import dev.harness.api.Response;
import java.util.HashMap;
import java.util.List;
import java.util.UUID;

/** The declaration sent to Harness and the player names visible to the requesting session. */
final class SocialTree {
  private SocialTree() {}

  static void register(dev.harness.api.Commands commands) {
    commands.literal("players").runs();
    commands.literal("social").runs();
    commands.literal("msg").argument("recipient", "player").argument("body", "greedy").runs();
    commands.literal("reply").argument("body", "greedy").runs();
    commands.literal("tell").redirect("msg");
    commands.literal("w").redirect("msg");
    commands.literal("r").redirect("reply");
    commands.literal("block").argument("target", "player").runs();
    commands.literal("unblock").argument("target", "player").runs();

    var privacy = commands.literal("privacy");
    privacy.literal("public").runs();
    privacy.literal("hidden").runs();

    var friend = commands.literal("friend").runs();
    friend.literal("list").runs();
    for (String action : List.of("add", "accept", "remove")) {
      friend.literal(action).argument("friend", "player").runs();
    }

    var party = commands.literal("party").runs();
    for (String action : List.of("create", "list", "leave", "disband")) {
      party.literal(action).runs();
    }
    party.literal("join").argument("leader", "player").runs();
    for (String action : List.of("invite", "kick", "leader")) {
      party.literal(action).argument("member", "player").runs();
    }
    party.literal("server").argument("server", "server").runs();
  }

  static void resolve(Directory directory, Event event, Response response) {
    UUID id = event.player();
    Directory.Player viewer = directory.player(id);
    var visible = new HashMap<String, UUID>();
    for (UUID other : directory.online.keySet()) {
      if (directory.visible(id, other)) {
        visible.put(directory.name(other), other);
      }
    }
    response.players(visible);
    var others = visible.entrySet().stream().filter(entry -> !entry.getValue().equals(id)).toList();
    var names = others.stream().map(java.util.Map.Entry::getKey).toList();
    response
        .suggestions("recipient", names)
        .suggestions("target", names)
        .suggestions("friend", names);
    response.suggestions(
        "leader",
        others.stream()
            .filter(
                entry ->
                    viewer.invitations.getOrDefault(directory.player(entry.getValue()).party, 0L)
                        > event.now())
            .map(java.util.Map.Entry::getKey)
            .toList());
    String[] words = event.argument().trim().split("\\s+", 3);
    boolean invite = words.length > 1 && words[1].equals("invite");
    var members = directory.parties.getOrDefault(viewer.party, List.of());
    response.suggestions(
        "member",
        others.stream()
            .filter(
                entry ->
                    invite
                        ? directory.player(entry.getValue()).party == null
                        : members.contains(entry.getValue()))
            .map(java.util.Map.Entry::getKey)
            .toList());
  }
}
