package dev.harness.host;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;

final class Languages {
  private Languages() {}

  static void load(java.nio.file.Path path, JsonObject manifest, JsonObject defaults)
      throws IOException {
    JsonObject languages =
        manifest.has("lang") ? manifest.getAsJsonObject("lang") : new JsonObject();
    merge(defaults, languages);
    languages = defaults;
    try (var jar = new java.util.jar.JarFile(path.toFile())) {
      var files = jar.entries();
      while (files.hasMoreElements()) {
        var file = files.nextElement();
        if (!file.getName().matches("lang/[a-z_]{2,16}\\.json")) continue;
        if (file.getSize() > 131072) throw new IOException("Language file too large");
        var locale = file.getName().substring(5, file.getName().length() - 5);
        try (var reader = new InputStreamReader(jar.getInputStream(file), StandardCharsets.UTF_8)) {
          var fileEntries = new JsonObject();
          fileEntries.add(locale, JsonParser.parseReader(reader).getAsJsonObject());
          merge(languages, fileEntries);
        }
      }
    }
    if (languages.size() > 0) manifest.add("lang", languages);
  }

  private static void merge(JsonObject into, JsonObject from) {
    for (var locale : from.entrySet()) {
      var entries = into.getAsJsonObject(locale.getKey());
      if (entries == null) {
        into.add(locale.getKey(), locale.getValue());
      } else {
        entries.asMap().putAll(locale.getValue().getAsJsonObject().asMap());
      }
    }
  }
}
