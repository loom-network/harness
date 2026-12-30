package dev.harness.api.store;

import com.google.gson.Gson;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/** Typed document access. Updates join the response's atomic storage transaction. */
public final class Repository<T> {
  private static final Gson JSON = new Gson();
  private final Class<T> type;
  private final Relations relations = new Relations();
  private final String collection;
  private final String id;
  private final List<String> fields = new ArrayList<>();
  private final List<String> required = new ArrayList<>();
  private final List<Map<String, ?>> indexes = new ArrayList<>();
  private final List<Map<String, ?>> changes;

  public Repository(Class<T> type, List<Map<String, ?>> changes) {
    this.type = type;
    this.changes = changes;
    var model = type.getAnnotation(Model.class);
    if (model == null) throw new IllegalArgumentException("Expected @Model");
    collection = model.value();
    String key = null;
    for (var member : type.getDeclaredFields()) {
      String name = member.getName();
      if (member.isAnnotationPresent(Id.class)) {
        if (key != null || member.getType() != String.class) {
          throw new IllegalArgumentException("Expected one string @Id");
        }
        key = name;
        fields.add(name);
        continue;
      }
      var reference = member.getAnnotation(Ref.class);
      if (reference != null) {
        if (member.getType() != String.class)
          throw new IllegalArgumentException("Expected string reference");
        relations.add(name, reference);
        fields.add(name);
        continue;
      }
      var annotation = member.getAnnotation(Field.class);
      if (annotation == null) continue;
      fields.add(name);
      if (annotation.required()) required.add(name);
      if (annotation.unique() || annotation.index()) {
        indexes.add(Map.of("field", name, "unique", annotation.unique()));
      }
    }
    if (key == null) throw new IllegalArgumentException("Missing @Id");
    id = key;
  }

  String id() {
    return id;
  }

  String collection() {
    return collection;
  }

  JsonObject request() {
    var query = new JsonObject();
    query.addProperty("collection", collection);
    query.add("indexes", JSON.toJsonTree(indexes));
    return query;
  }

  private List<T> read(JsonObject query, String... include) {
    var data = JsonParser.parseString(StoreSession.query(query.toString())).getAsJsonArray();
    return hydrate(data, include);
  }

  private List<T> hydrate(com.google.gson.JsonArray data, String... include) {
    relations.populate(data, changes, include);
    var result = new ArrayList<T>();
    for (var value : data) result.add(JSON.fromJson(value, type));
    return List.copyOf(result);
  }

  public Optional<T> findById(String key, String... include) {
    for (int i = changes.size() - 1; i >= 0; i--) {
      var document = changes.get(i);
      if (!collection.equals(document.get("collection")) || !key.equals(document.get("id")))
        continue;
      var value = (JsonObject) document.get("value");
      if (value == null) return Optional.empty();
      var rows = new com.google.gson.JsonArray();
      rows.add(value.deepCopy());
      return hydrate(rows, include).stream().findFirst();
    }
    var query = request();
    query.addProperty("id", key);
    return read(query, include).stream().findFirst();
  }

  public List<T> find(Map<String, ?> filter, int offset, int limit, String... include) {
    var query = request();
    query.add("filter", JSON.toJsonTree(filter));
    query.addProperty("offset", offset);
    query.addProperty("limit", limit);
    return read(query, include);
  }

  public Optional<T> findOne(Map<String, ?> filter, String... include) {
    return find(filter, 0, 1, include).stream().findFirst();
  }

  public long count(Map<String, ?> filter) {
    var query = request();
    query.add("filter", JSON.toJsonTree(filter));
    query.addProperty("count", true);
    return Long.parseLong(StoreSession.query(query.toString()));
  }

  public void save(T model) {
    stage(model, false);
  }

  public void insert(T model) {
    stage(model, true);
  }

  private void stage(T model, boolean insert) {
    var data = JSON.toJsonTree(model).getAsJsonObject();
    var value = new JsonObject();
    for (String field : fields) {
      if (data.has(field)) value.add(field, data.get(field));
    }
    for (String field : required) {
      if (!value.has(field) || value.get(field).isJsonNull()) {
        throw new IllegalArgumentException("Missing field " + field);
      }
    }
    String key = value.get(id).getAsString();
    changes.add(
        Map.of(
            "collection",
            collection,
            "id",
            key,
            "value",
            value,
            "insert",
            insert,
            "indexes",
            indexes));
  }

  public void delete(String key) {
    changes.add(Map.of("collection", collection, "id", key, "indexes", indexes));
  }
}
