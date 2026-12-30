package dev.harness.api;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Registers command declarations and callbacks when an addon starts. */
public final class Commands {
  private final JsonArray roots = new JsonArray();
  private final Map<List<String>, Command> handlers = new HashMap<>();
  private final Map<List<String>, java.util.function.Function<Event, List<String>>> providers =
      new HashMap<>();

  /** Creates an empty registry. */
  public Commands() {}

  /** Starts a new root command. */
  public Node literal(String name) {
    return new Node(roots, List.of(), name);
  }

  /** Returns a copy of the declaration sent to the proxy. */
  public JsonArray declarations() {
    return roots.deepCopy();
  }

  /** Executes the exact path selected by the proxy, or delegates to the legacy event handler. */
  public Response dispatch(Addon addon, Event event) {
    if (event.event() == Event.Type.RESOLVE) {
      Response response = addon.handle(event);
      String root = event.argument().replaceFirst("^/", "").split("\\s+", 2)[0];
      providers.forEach(
          (path, provider) -> {
            if (path.getFirst().equals(root)) {
              response.suggestions(path.getLast(), provider.apply(event));
            }
          });
      return response;
    }
    Command command = handlers.get(event.path());
    if (event.event() != Event.Type.COMMAND || command == null) {
      return addon.handle(event);
    }
    Response feedback = new Response();
    return feedback.result(command.run(event, feedback));
  }

  /** A literal or argument in a command tree. */
  public final class Node {
    private final JsonObject declaration = new JsonObject();
    private final JsonArray children = new JsonArray();
    private final List<String> path;

    private Node(JsonArray parent, List<String> ancestors, String name) {
      declaration.addProperty("name", name);
      declaration.add("children", children);
      parent.add(declaration);
      var names = new java.util.ArrayList<>(ancestors);
      names.add(name);
      path = List.copyOf(names);
    }

    /** Adds a literal child. */
    public Node literal(String name) {
      return new Node(children, path, name);
    }

    /** Adds an argument of the supplied Harness type. */
    public Node argument(String name, String type) {
      Node node = literal(name);
      JsonObject argument = new JsonObject();
      argument.addProperty("type", type);
      node.declaration.add("argument", argument);
      return node;
    }

    /** Adds a bounded integer argument with inclusive limits. */
    public Node integer(String name, int min, int max) {
      Node node = argument(name, "integer");
      JsonObject argument = node.declaration.getAsJsonObject("argument");
      argument.addProperty("min", min);
      argument.addProperty("max", max);
      return node;
    }

    /** Requires a permission for the node and its descendants. */
    public Node requires(String permission) {
      declaration.addProperty("permission", permission);
      return this;
    }

    /** Redirects this branch to another root. */
    public Node redirect(String target) {
      declaration.addProperty("redirect", target);
      return this;
    }

    /** Redirects a players argument to a handler once per distinct player. */
    public Node fork(String target) {
      declaration.addProperty("fork", true);
      return redirect(target);
    }

    /** Supplies live completions for this argument. */
    public Node suggests(java.util.function.Function<Event, List<String>> provider) {
      providers.put(path, provider);
      declaration.addProperty("suggest", true);
      return this;
    }

    /** Sends this validated path to the addon's event handler. */
    public Node runs() {
      declaration.addProperty("executable", true);
      return this;
    }

    /** Runs a handler for this complete path. */
    public Node executes(Command command) {
      if (handlers.putIfAbsent(path, command) != null) {
        throw new IllegalArgumentException("Duplicate handler for " + path);
      }
      return runs();
    }
  }
}
