package dev.harness.api.store;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Resolves all IDs for one association in a single bounded read. */
final class Relations {
  private final Map<String, Relation> relations = new HashMap<>();

  private record Relation(String key, Class<?> target) {}

  void add(String key, Ref ref) {
    String alias =
        ref.as().isEmpty() && key.endsWith("Id") ? key.substring(0, key.length() - 2) : ref.as();
    if (alias.isEmpty()
        || alias.equals(key)
        || relations.put(alias, new Relation(key, ref.value())) != null) {
      throw new IllegalArgumentException("Invalid reference " + key);
    }
  }

  void populate(JsonArray results, List<Map<String, ?>> changes, String[] include) {
    for (var name : include) {
      var relation = relations.get(name);
      if (relation == null) throw new IllegalArgumentException("Unknown relationship " + name);
      var target = new Repository<>(relation.target(), changes);
      var ids = new java.util.LinkedHashSet<String>();
      for (var value : results) {
        var key = value.getAsJsonObject().get(relation.key());
        if (key != null && !key.isJsonNull()) ids.add(key.getAsString());
      }
      var matches = new HashMap<String, JsonObject>();
      if (!ids.isEmpty()) {
        var query = target.request();
        var keys = new JsonArray();
        ids.forEach(keys::add);
        query.add("ids", keys);
        query.addProperty("limit", 256);
        var rows = JsonParser.parseString(StoreSession.query(query.toString())).getAsJsonArray();
        for (var row : rows) {
          var object = row.getAsJsonObject();
          matches.put(object.get(target.id()).getAsString(), object);
        }
        for (var change : changes) {
          if (!target.collection().equals(change.get("collection"))) continue;
          var key = (String) change.get("id");
          if (ids.contains(key)) matches.put(key, (JsonObject) change.get("value"));
        }
      }
      for (var value : results) {
        var row = value.getAsJsonObject();
        var key = row.get(relation.key());
        row.add(name, key == null || key.isJsonNull() ? null : matches.get(key.getAsString()));
      }
    }
  }
}
