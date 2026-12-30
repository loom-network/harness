package dev.harness.social;

import static dev.harness.social.Directory.require;

import dev.harness.api.Addon;
import dev.harness.api.Event;
import dev.harness.api.Response;
import java.util.UUID;

/** Optional social features with persistent identities and session-bound deliveries. */
public final class SocialAddon implements Addon {
  /** Creates the provider loaded from the addon JAR. */
  public SocialAddon() {}

  @Override
  public void register(dev.harness.api.Commands commands) {
    SocialTree.register(commands);
  }

  @Override
  public Response handle(Event event) {
    Response response = new Response();
    DirectoryStore store = new DirectoryStore(response);
    Directory directory = store.load();
    if (event.event() == Event.Type.WEB_PAGE) return PartyPage.show(directory, response);
    directory.expire(event.now());
    try {
      dispatch(directory, event, response);
      if (event.event() != Event.Type.RESOLVE) store.save();
      return response;
    } catch (IllegalArgumentException failure) {
      return event.event() == Event.Type.LOGIN
          ? new Response()
              .deny(
                  event
                      .lang()
                      .getOrDefault(failure.getMessage(), event.lang().get("error.invalid")))
          : new Response()
              .result(0)
              .feedback(
                  "error",
                  event.lang(
                      event.lang().containsKey(failure.getMessage())
                          ? failure.getMessage()
                          : "error.invalid"));
    }
  }

  private Response dispatch(Directory directory, Event event, Response response) {
    UUID id = event.player();
    Directory.Online peer = directory.online.get(id);
    if (event.event() == Event.Type.LOGIN
        || (peer == null
            && (event.event() == Event.Type.JOINED || event.event() == Event.Type.TICK))) {
      require(peer == null || peer.session.equals(event.session()), "error.duplicate");
      require(
          directory.online.keySet().stream()
              .noneMatch(
                  other ->
                      !id.equals(other) && directory.name(other).equalsIgnoreCase(event.name())),
          "error.name");
      if (event.event() == Event.Type.LOGIN) {
        return response.route(directory.destinations.get(id));
      }
      var player = directory.players.computeIfAbsent(id, unused -> new Directory.Player());
      player.name = event.name();
      peer = new Directory.Online();
      peer.session = event.session();
      directory.online.put(id, peer);
    }
    if (peer == null || !peer.session.equals(event.session())) {
      return response;
    }
    peer.deadline = event.now() + 15;
    switch (event.event()) {
      case DISCONNECT -> directory.remove(id);
      case RESOLVE -> SocialTree.resolve(directory, event, response);
      case PRESENCE -> {
        SocialTree.resolve(directory, event, response);
        response.party(
            directory.parties.getOrDefault(directory.player(id).party, java.util.List.of()));
      }
      case COMMAND -> {
        if (event.path().equals(java.util.List.of("social"))) {
          PeopleMenu.open(directory, event, response, 0, false);
          response.result(1);
        } else {
          response.result(new Commands(directory, event).run(event, response));
        }
      }
      case MENU_CLICK -> PeopleMenu.select(directory, event, response);
      case DELIVERED -> {
        var message = peer.pending.remove(UUID.fromString(event.argument()));
        if (message != null) {
          directory.acknowledge(message, "message.delivered", directory.name(id));
        }
      }
      case JOINED, SWITCHED, TICK -> {
        peer.server = event.server();
        directory.destinations.remove(id, peer.server);
        peer.notices.forEach(
            n -> response.message(event.lang(n.key(), java.util.Map.of("player", n.player()))));
        peer.notices.clear();
        for (var message : peer.messages) {
          response.deliver(
              message.id(),
              message.author() == null
                  ? message.body()
                  : event.lang(
                      "message.incoming",
                      java.util.Map.of("player", message.author(), "body", message.body())));
          peer.pending.put(message.id(), message);
        }
        peer.messages.clear();
        directory.groups.values().stream()
            .filter(group -> group.members.contains(id) && !event.server().equals(group.server))
            .findFirst()
            .ifPresent(group -> response.transfer(group.intent()));
      }
      case TRANSFER_READY, TRANSFER_CANCELLED -> {
        Group group = directory.groups.get(UUID.fromString(event.argument()));
        if (group != null && group.members.contains(id)) {
          if (event.event() == Event.Type.TRANSFER_READY) {
            response.transfer(group.ready(directory, id));
          } else if (!group.committed) {
            group.cancel(directory);
          }
        }
      }
      default -> {}
    }
    return response;
  }
}
