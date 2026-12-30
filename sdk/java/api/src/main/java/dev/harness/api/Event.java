package dev.harness.api;

import com.google.gson.JsonElement;
import java.util.List;
import java.util.UUID;

/** A detached snapshot of a player and the current routing context. */
public record Event(
    int version,
    long now,
    UUID eventId,
    Type event,
    UUID player,
    UUID session,
    String name,
    String locale,
    java.util.Map<String, String> lang,
    String server,
    String argument,
    List<String> path,
    JsonElement arguments,
    List<String> permissions,
    List<Target> targets,
    JsonElement state,
    JsonElement config,
    java.util.Map<String, StoredValue> store,
    Directory network,
    Menu.Interaction interaction) {

  /** Checks the active server grant or operator status. */
  public boolean hasPermission(String permission) {
    return permissions.contains("*") || permissions.contains(permission);
  }

  /** Resolves a language key with literal, escaped placeholders. */
  public Object lang(String key, java.util.Map<String, String> values) {
    String template = lang == null ? null : lang.get(key);
    return template == null ? key : Response.mini(template, values);
  }

  public Object lang(String key) {
    return lang(key, java.util.Map.of());
  }

  public record StoredValue(JsonElement value, Long expires) {}

  public JsonElement get(String scope, String key) {
    String prefix =
        switch (scope) {
          case "network" -> "network";
          case "player" -> "player/" + player;
          case "server" -> "server/" + server;
          default -> throw new IllegalArgumentException("Unknown storage scope");
        };
    var entry = store == null ? null : store.get(prefix + "/" + key);
    return entry == null ? null : entry.value();
  }

  /** The supported lifecycle, routing and delivery events. */
  public enum Type {
    LOGIN,
    JOINED,
    COMMAND,
    RESOLVE,
    SWITCH,
    SWITCHED,
    TICK,
    TRANSFER_READY,
    TRANSFER_CANCELLED,
    DELIVERED,
    DISCONNECT,
    MENU_CLICK,
    MENU_CLOSE,
    FORM_SUBMIT,
    FORM_CANCEL,
    PACK_STATUS,
    BROADCAST_RECEIPT,
    TIMER,
    SERVICE,
    SERVICE_REPLY,
    PERMISSIONS_CHANGED,
    DISPLAY_CLICK,
    WORLD_RESULT,
    HTTP_RESULT,
    CHAT,
    COMMAND_INPUT,
    KICK,
    TRANSFER_FAILED,
    SERVER_CHANGED,
    CHANNEL,
    PRESENCE,
    SERVER_TIMER,
    WEB_REQUEST,
    WEB_PAGE,
    WEB_RESULT,
    COMMAND_DENIED
  }

  /** A destination with its last reported unreserved capacity. */
  public record Target(String server, int slots) {}

  /** Copies the collections before passing them to the addon. */
  public Event {
    if (state != null && state.isJsonNull()) {
      state = null;
    }
    if (arguments != null && arguments.isJsonNull()) {
      arguments = null;
    }
    permissions = List.copyOf(permissions);
    path = List.copyOf(path);
    targets = List.copyOf(targets);
  }

  /** Reads a validated integer command argument. */
  public int integer(String name) {
    return arguments.getAsJsonObject().get(name).getAsInt();
  }

  /** Reads a resolved player UUID. */
  public UUID player(String name) {
    return UUID.fromString(arguments.getAsJsonObject().get(name).getAsString());
  }

  /** Reads a validated string or server argument. */
  public String string(String name) {
    return arguments.getAsJsonObject().get(name).getAsString();
  }
}
