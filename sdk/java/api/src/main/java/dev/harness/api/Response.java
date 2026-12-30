package dev.harness.api;

import com.google.gson.JsonElement;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/** Requests evaluated by Harness against the addon's declared capabilities. */
public final class Response {
  private Object notice;
  private String tone;
  private Integer result;
  private java.util.Map<String, UUID> players;
  private final java.util.Map<String, Object> tooltips = new java.util.HashMap<>();

  public Response tooltip(String value, Object text) {
    tooltips.put(value, text);
    return this;
  }

  private List<UUID> party;

  public Response party(List<UUID> members) {
    party = List.copyOf(members);
    return this;
  }

  private final java.util.Map<String, List<String>> suggestions = new java.util.HashMap<>();
  private String route;
  private String deny;
  private JsonElement state;
  private Transfer transfer;
  private final List<Object> messages = new ArrayList<>();
  private final List<Delivery> deliveries = new ArrayList<>();
  private final List<java.util.Map<String, Object>> effects = new ArrayList<>();

  public Response sidebar(Object title, List<?> lines) {
    return effect("sidebar", java.util.Map.of("title", title, "lines", List.copyOf(lines)));
  }

  public Response clearSidebar() {
    return effect("clear_sidebar", java.util.Map.of());
  }

  public Response display(Display display) {
    return effect("display", java.util.Map.of("display", display));
  }

  public Response hideDisplay(String id) {
    return effect("hide_display", java.util.Map.of("id", id));
  }

  private final List<java.util.Map<String, ?>> mutations = new ArrayList<>();
  private final List<java.util.Map<String, ?>> documents = new ArrayList<>();

  /** Opens an event-scoped repository for an annotated model. */
  public <T> dev.harness.api.store.Repository<T> db(Class<T> model) {
    return new dev.harness.api.store.Repository<>(model, documents);
  }

  /** Commits all operations together after a successful handler. */
  public Response transaction(List<java.util.Map<String, ?>> operations) {
    mutations.addAll(operations);
    return this;
  }

  private final List<java.util.Map<String, ?>> http = new ArrayList<>();

  /** Sends a request to a named, operator-configured endpoint. */
  public Response http(String id, String endpoint, JsonElement body) {
    var request = new java.util.HashMap<String, Object>();
    request.put("id", id);
    request.put("endpoint", endpoint);
    if (body != null) request.put("body", body);
    http.add(request);
    return this;
  }

  private final List<java.util.Map<String, ?>> world = new ArrayList<>();

  /** Requests a detached snapshot or an operation on the current Loom server. */
  public Response world(String id, java.util.Map<String, ?> operation) {
    world.add(java.util.Map.of("id", id, "operation", java.util.Map.copyOf(operation)));
    return this;
  }

  private final List<Publication> publish = new ArrayList<>();

  private record Publication(String topic, JsonElement data, String recipient) {}

  public Response publish(String topic, JsonElement data, String recipient) {
    publish.add(new Publication(topic, data, recipient));
    return this;
  }

  private final List<Timer> timers = new ArrayList<>();
  private final List<Call> calls = new ArrayList<>();
  private JsonElement reply;

  private record Timer(String id, Long delayMs, Long repeatMs, JsonElement data) {}

  private record Call(UUID id, String service, int version, String method, JsonElement data) {}

  /** Replaces the named timer for this player. */
  public Response schedule(String id, long delayMs, Long repeatMs, JsonElement data) {
    timers.add(new Timer(id, delayMs, repeatMs, data));
    return this;
  }

  public Response cancelTimer(String id) {
    timers.add(new Timer(id, null, null, null));
    return this;
  }

  public Response call(UUID id, String service, int version, String method, JsonElement data) {
    calls.add(new Call(id, service, version, method, data));
    return this;
  }

  public Response reply(JsonElement data) {
    reply = data;
    return this;
  }

  private final List<Broadcast> broadcasts = new ArrayList<>();

  public record Audience(
      List<UUID> players, String server, String group, String permission, List<UUID> exclude) {}

  private record Broadcast(Audience audience, java.util.Map<String, ?> effect, UUID receipt) {}

  /** Queues a visual effect for matching online players. */
  public Response broadcast(Audience audience, java.util.Map<String, ?> effect, UUID receipt) {
    broadcasts.add(new Broadcast(audience, java.util.Map.copyOf(effect), receipt));
    return this;
  }

  /** A pending transfer and its decision. */
  public record Transfer(UUID id, String server, boolean committed) {}

  /** A message requesting a delivery receipt. */
  public record Delivery(UUID id, Object message) {}

  /** Creates a response with no requested actions. */
  public Response() {}

  /** Sends a localized player notification. */
  public Response feedback(String level, Object text) {
    tone = level;
    return notice(text);
  }

  /** Records the command result independently of chat feedback. */
  public Response result(int value) {
    result = value;
    return this;
  }

  /** Supplies the visible player directory for a command's resolution and suggestions. */
  public Response players(java.util.Map<String, UUID> visible) {
    players = java.util.Map.copyOf(visible);
    return this;
  }

  /** Supplies candidate values for a named argument. */
  public Response suggestions(String argument, List<String> values) {
    suggestions.put(argument, List.copyOf(values));
    return this;
  }

  /** Sends command feedback. */
  public Response notice(Object text) {
    notice = text;
    return this;
  }

  /** Requests a route through the standard admission checks. */
  public Response route(String target) {
    route = target;
    return this;
  }

  /** Cancels a login, switch or command with a player-facing reason. */
  public Response deny(String reason) {
    deny = reason;
    return this;
  }

  /** Replaces the addon's persistent state. */
  public Response state(JsonElement value) {
    state = value;
    return this;
  }

  /** Sends a system message to the current player. */
  public Response message(Object text) {
    messages.add(text);
    return this;
  }

  /** Sends a message and requests a delivery event with the supplied ID. */
  public Response deliver(UUID id, Object text) {
    deliveries.add(new Delivery(id, text));
    return this;
  }

  /** Requests a prepared group handoff. */
  public Response transfer(Transfer value) {
    transfer = value;
    return this;
  }

  /** Sends a validated presentation request to the current player. */
  public Response effect(String type, java.util.Map<String, ?> values) {
    var effect = new java.util.HashMap<String, Object>(values);
    effect.put("type", type);
    effects.add(effect);
    return this;
  }

  /** Opens a virtual menu. Matching menus update in place. */
  public Response menu(Menu menu) {
    return effect("menu", java.util.Map.of("menu", menu));
  }

  /** Closes this addon's menu. */
  public Response closeMenu() {
    return effect("close", java.util.Map.of());
  }

  /** Opens a series of validated fields for the current player. */
  public Response form(Form form) {
    return effect("form", java.util.Map.of("form", form));
  }

  /** Cancels the current form for this addon. */
  public Response cancelForm() {
    return effect("cancel_form", java.util.Map.of());
  }

  /** Sends an action bar message. */
  public Response actionBar(Object text) {
    return effect("action_bar", java.util.Map.of("text", text));
  }

  /** Sends a rich chat component. */
  public Response chat(Object text) {
    return effect("chat", java.util.Map.of("text", text));
  }

  /** Builds formatted text while keeping placeholders literal. */
  public static java.util.Map<String, ?> mini(
      String source, java.util.Map<String, String> placeholders) {
    return java.util.Map.of("mini", source, "placeholders", java.util.Map.copyOf(placeholders));
  }

  /** Shows a title and subtitle. */
  public Response title(Object title, Object subtitle) {
    return effect("title", java.util.Map.of("title", title, "subtitle", subtitle));
  }

  /** Updates the tab list header and footer. */
  public Response tab(Object header, Object footer) {
    return effect("tab", java.util.Map.of("header", header, "footer", footer));
  }

  /** Plays a sound at the current player's location. */
  public Response sound(String name, float volume, float pitch) {
    return effect("sound", java.util.Map.of("name", name, "volume", volume, "pitch", pitch));
  }
}
