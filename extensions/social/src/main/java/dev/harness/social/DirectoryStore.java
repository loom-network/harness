package dev.harness.social;

import com.google.gson.Gson;
import com.google.gson.JsonElement;
import dev.harness.api.Response;
import dev.harness.api.store.Repository;
import dev.harness.social.SocialModels.Destination;
import dev.harness.social.SocialModels.Party;
import dev.harness.social.SocialModels.Profile;
import dev.harness.social.SocialModels.Row;
import dev.harness.social.SocialModels.Session;
import dev.harness.social.SocialModels.Transfer;
import java.util.HashMap;
import java.util.Map;
import java.util.UUID;
import java.util.function.BiFunction;

/** Tracks mutations across the social models and writes only changed records. */
final class DirectoryStore {
  private static final Gson JSON = new Gson();
  private final Directory directory = new Directory();
  private final Table<Directory.Player, Profile> players;
  private final Table<Directory.Online, Session> online;
  private final Table<java.util.List<UUID>, Party> parties;
  private final Table<String, Destination> destinations;
  private final Table<Group, Transfer> groups;

  DirectoryStore(Response response) {
    players = new Table<>(response.db(Profile.class), directory.players, Profile::from);
    online = new Table<>(response.db(Session.class), directory.online, Session::new);
    parties = new Table<>(response.db(Party.class), directory.parties, Party::new);
    destinations =
        new Table<>(response.db(Destination.class), directory.destinations, Destination::new);
    groups = new Table<>(response.db(Transfer.class), directory.groups, Transfer::new);
  }

  Directory load() {
    online.read();
    destinations.read();
    groups.read();
    for (var profile : players.read("party")) {
      var player = profile.value();
      if (profile.partyId() == null) continue;
      if (profile.party() == null) throw new IllegalStateException("Missing party");
      player.party = UUID.fromString(profile.partyId());
      players.remember(profile.id(), player);
      parties.add(profile.party());
    }
    return directory;
  }

  void save() {
    players.save();
    online.save();
    parties.save();
    destinations.save();
    groups.save();
  }

  private static final class Table<T, R extends Row<T>> {
    private final Repository<R> repository;
    private final Map<UUID, T> values;
    private final BiFunction<String, T, R> factory;
    private final Map<UUID, JsonElement> previous = new HashMap<>();

    Table(Repository<R> repository, Map<UUID, T> values, BiFunction<String, T, R> factory) {
      this.repository = repository;
      this.values = values;
      this.factory = factory;
    }

    java.util.List<R> read(String... include) {
      var result = new java.util.ArrayList<R>();
      int size = 32;
      while (true) {
        var page = repository.find(Map.of(), result.size(), size, include);
        page.forEach(this::add);
        result.addAll(page);
        if (page.size() < size) return result;
      }
    }

    void add(R row) {
      var id = UUID.fromString(row.id());
      if (values.putIfAbsent(id, row.value()) == null) {
        previous.put(id, JSON.toJsonTree(row));
      }
    }

    void remember(String id, T value) {
      previous.put(UUID.fromString(id), JSON.toJsonTree(factory.apply(id, value)));
    }

    void save() {
      for (var id : previous.keySet()) {
        if (!values.containsKey(id)) repository.delete(id.toString());
      }
      values.forEach(
          (id, value) -> {
            var row = factory.apply(id.toString(), value);
            if (!JSON.toJsonTree(row).equals(previous.get(id))) repository.save(row);
          });
    }
  }
}
