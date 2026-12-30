package dev.harness.social;

import static dev.harness.social.Directory.require;

import dev.harness.api.Command;
import dev.harness.api.Event;
import dev.harness.api.Response;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.stream.Collectors;

final class Commands implements Command {
  private final Directory directory;
  private final Event event;
  private final UUID id;
  private final Directory.Player player;

  Commands(Directory directory, Event event) {
    this.directory = directory;
    this.event = event;
    id = event.player();
    player = directory.player(id);
  }

  @Override
  public int run(Event context, Response feedback) {
    String root = event.path().getFirst();
    String action = event.path().size() > 1 ? event.path().get(1) : "list";
    Object message =
        switch (root) {
          case "players" ->
              event.lang(
                  "people.title",
                  java.util.Map.of(
                      "players",
                      directory.online.keySet().stream()
                          .filter(other -> directory.visible(id, other))
                          .map(
                              other ->
                                  directory.name(other)
                                      + " ("
                                      + directory.online.get(other).server
                                      + ")")
                          .sorted()
                          .collect(Collectors.joining(", "))));
          case "msg" -> send(event.player("recipient"), event.string("body"));
          case "reply" -> send(player.reply, event.string("body"));
          case "privacy" -> privacy(action);
          case "block", "unblock" -> block(event.player("target"), root.equals("block"));
          case "friend" -> friend(action);
          case "party" -> party(action);
          default -> throw new IllegalArgumentException("error.invalid");
        };
    String tone =
        switch (root) {
          case "party" ->
              action.equals("server") ? "progress" : action.equals("list") ? "info" : "success";
          case "players", "msg", "reply" -> "info";
          case "friend" -> action.equals("list") ? "info" : "success";
          default -> "success";
        };
    feedback.feedback(tone, message);
    return switch (root) {
      case "players" ->
          (int)
              directory.online.keySet().stream()
                  .filter(other -> directory.visible(id, other))
                  .count();
      case "friend" -> action.equals("list") ? player.friends.size() : 1;
      case "party" -> action.equals("list") ? directory.parties.get(player.party).size() : 1;
      default -> 1;
    };
  }

  private Object send(UUID to, String text) {
    require(
        to != null
            && directory.online.containsKey(to)
            && directory.allowed(id, to)
            && directory.visible(id, to),
        "message.unavailable");
    require(!text.isBlank() && text.length() <= 512, "message.blank");
    Directory.Online peer = directory.online.get(to);
    require(peer.messages.size() + peer.pending.size() < 32, "message.busy");
    peer.messages.add(
        new Directory.Message(event.eventId(), id, event.session(), text, player.name));
    player.reply = to;
    directory.player(to).reply = id;
    return event.lang("message.queued", java.util.Map.of("player", directory.name(to)));
  }

  private Object privacy(String action) {
    require(action.equals("public") || action.equals("hidden"), "error.invalid");
    player.hidden = action.equals("hidden");
    return event.lang("people." + action);
  }

  private Object block(UUID target, boolean block) {
    require(!target.equals(id), "people.self");
    if (!block) {
      player.blocked.remove(target);
      return event.lang("people.unblocked");
    }
    player.blocked.add(target);
    Directory.Player other = directory.player(target);
    player.friends.remove(target);
    other.friends.remove(id);
    player.requests.remove(target);
    other.requests.remove(id);
    if (target.equals(player.reply)) {
      player.reply = null;
    }
    if (id.equals(other.reply)) {
      other.reply = null;
    }
    return event.lang("people.blocked");
  }

  private Object friend(String action) {
    if (action.equals("list")) {
      if (player.friends.isEmpty()) return event.lang("friends.empty");
      return event.lang(
          "friends.list",
          java.util.Map.of(
              "players",
              player.friends.stream()
                  .map(directory::name)
                  .sorted()
                  .collect(Collectors.joining(", "))));
    }
    UUID other = event.player("friend");
    require(directory.allowed(id, other), "friends.unavailable");
    Directory.Player peer = directory.player(other);
    return switch (action) {
      case "add" -> {
        require(!player.friends.contains(other), "friends.already");
        peer.requests.put(id, event.now() + 3600);
        directory.notice(other, "friends.request", player.name);
        yield event.lang("friends.sent");
      }
      case "accept" -> {
        require(player.requests.getOrDefault(other, 0L) > event.now(), "friends.none");
        player.requests.remove(other);
        peer.requests.remove(id);
        player.friends.add(other);
        peer.friends.add(id);
        yield event.lang("friends.added");
      }
      case "remove" -> {
        player.friends.remove(other);
        peer.friends.remove(id);
        yield event.lang("friends.removed");
      }
      default -> event.lang("error.invalid");
    };
  }

  private Object party(String action) {
    if (action.equals("create")) {
      require(player.party == null, "party.already");
      player.party = event.eventId();
      directory.parties.put(player.party, new ArrayList<>(List.of(id)));
      return event.lang("party.created");
    }
    if (action.equals("join")) {
      UUID leader = event.player("leader");
      UUID partyId = directory.player(leader).party;
      var party = directory.parties.get(partyId);
      require(
          player.party == null
              && party != null
              && party.getFirst().equals(leader)
              && party.size() < 32,
          "party.unavailable");
      require(player.invitations.getOrDefault(partyId, 0L) > event.now(), "party.no_invite");
      require(party.stream().allMatch(member -> directory.allowed(id, member)), "party.blocked");
      player.party = partyId;
      player.invitations.remove(partyId);
      party.add(id);
      return event.lang("party.joined");
    }
    List<UUID> members = directory.parties.get(player.party);
    require(members != null, "party.none");
    if (action.equals("list")) {
      return event.lang(
          "party.list",
          java.util.Map.of(
              "players", members.stream().map(directory::name).collect(Collectors.joining(", "))));
    }
    if (action.equals("server")) {
      return Group.begin(directory, event, members);
    }
    if (action.equals("leave")) {
      members.remove(id);
      if (members.isEmpty()) {
        directory.parties.remove(player.party);
      }
      player.party = null;
      return event.lang("party.left");
    }
    require(members.getFirst().equals(id), "party.leader");
    if (action.equals("disband")) {
      directory.parties.remove(player.party);
      members.forEach(member -> directory.player(member).party = null);
      return event.lang("party.disbanded");
    }
    UUID other = event.player("member");
    require(!id.equals(other), "people.self");
    if (action.equals("invite")) {
      require(
          directory.allowed(id, other) && directory.player(other).party == null,
          "party.invite_invalid");
      directory.player(other).invitations.put(player.party, event.now() + 300);
      directory.notice(other, "party.invite", player.name);
      return event.lang("party.sent");
    }
    require(members.contains(other), "party.missing");
    if (action.equals("leader")) {
      members.remove(other);
      members.addFirst(other);
    } else if (action.equals("kick")) {
      members.remove(other);
      directory.player(other).party = null;
    } else {
      return event.lang("error.invalid");
    }
    return event.lang("party.updated");
  }
}
