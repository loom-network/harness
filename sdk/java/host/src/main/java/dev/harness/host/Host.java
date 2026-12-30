package dev.harness.host;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonObject;
import dev.harness.api.Addon;
import dev.harness.api.Commands;
import dev.harness.api.Event;
import dev.harness.api.store.StoreSession;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Locale;
import java.util.ServiceLoader;

/** Runs one addon with a private class loader and a line-delimited event stream. */
public final class Host {
  private static final Gson JSON =
      new GsonBuilder()
          .setFieldNamingPolicy(com.google.gson.FieldNamingPolicy.LOWER_CASE_WITH_UNDERSCORES)
          .registerTypeAdapter(Event.Type.class, new EventTypeAdapter())
          .create();

  private Host() {}

  /** Loads exactly one provider and processes requests until the proxy closes its input. */
  public static void main(String[] args) throws Exception {
    PrintStream protocol = new PrintStream(System.out, true, StandardCharsets.UTF_8);
    System.setOut(System.err);
    if (args.length != 1) {
      throw new IllegalArgumentException("Expected an addon JAR");
    }
    URL url = Path.of(args[0]).toUri().toURL();
    try (var loader = new URLClassLoader(new URL[] {url}, Addon.class.getClassLoader());
        var input = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8))) {
      var services = ServiceLoader.load(Addon.class, loader).iterator();
      Addon addon = services.next();
      if (services.hasNext() || addon.version() != 1) {
        throw new IllegalArgumentException("Expected a single API version 1 provider");
      }
      JsonObject hello = new JsonObject();
      hello.addProperty("version", 1);
      try (var manifest = loader.getResourceAsStream("META-INF/harness-addon.json")) {
        if (manifest != null) {
          hello.add(
              "manifest",
              JSON.fromJson(
                  new InputStreamReader(manifest, StandardCharsets.UTF_8), JsonObject.class));
        }
      }
      if (hello.has("manifest")) {
        var web = addon.web();
        if (web != null) {
          hello.getAsJsonObject("manifest").add("web", JSON.toJsonTree(web));
        }
        Languages.load(
            Path.of(args[0]),
            hello.getAsJsonObject("manifest"),
            JSON.toJsonTree(addon.languages()).getAsJsonObject());
      }
      Commands commands = new Commands();
      addon.register(commands);
      if (!commands.declarations().isEmpty()) {
        JsonObject manifest = hello.getAsJsonObject("manifest");
        if (!manifest.has("command_tree")) {
          manifest.add("command_tree", new com.google.gson.JsonArray());
        }
        manifest.getAsJsonArray("command_tree").addAll(commands.declarations());
      }
      protocol.println(JSON.toJson(hello));
      String line;
      while ((line = input.readLine()) != null) {
        try {
          Event event = JSON.fromJson(line, Event.class);
          try (var session = StoreSession.bind(query -> readDocument(input, protocol, query))) {
            protocol.println(JSON.toJson(commands.dispatch(addon, event)));
          }
        } catch (RuntimeException exception) {
          exception.printStackTrace(System.err);
          JsonObject error = new JsonObject();
          error.addProperty("error", exception.getClass().getSimpleName());
          protocol.println(JSON.toJson(error));
        }
      }
    }
  }

  private static String readDocument(BufferedReader input, PrintStream protocol, String query) {
    var request = new JsonObject();
    request.addProperty("query", query);
    protocol.println(JSON.toJson(request));
    try {
      var response = JSON.fromJson(input.readLine(), JsonObject.class);
      if (response.has("error"))
        throw new IllegalStateException(response.get("error").getAsString());
      return response.get("data").getAsString();
    } catch (java.io.IOException failure) {
      throw new IllegalStateException("Document reader unavailable", failure);
    }
  }

  private static final class EventTypeAdapter extends com.google.gson.TypeAdapter<Event.Type> {
    @Override
    public Event.Type read(com.google.gson.stream.JsonReader reader) throws java.io.IOException {
      return Event.Type.valueOf(reader.nextString().toUpperCase(Locale.ROOT));
    }

    @Override
    public void write(com.google.gson.stream.JsonWriter writer, Event.Type event)
        throws java.io.IOException {
      writer.value(event.name().toLowerCase(Locale.ROOT));
    }
  }
}
