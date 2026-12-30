package dev.harness.social;

import com.google.gson.Gson;
import dev.harness.api.Response;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.UUID;

final class PartyPage {
  private PartyPage() {}

  static Response show(Directory directory, Response response) {
    var rows =
        directory.parties.entrySet().stream()
            .filter(entry -> !entry.getValue().isEmpty())
            .sorted(Map.Entry.comparingByKey())
            .limit(100)
            .map(
                entry -> {
                  var members = entry.getValue();
                  var names = members.stream().map(id -> name(directory, id)).toList();
                  long online = members.stream().filter(directory.online::containsKey).count();
                  return List.of(
                      names.getFirst(), members.size(), online, String.join(", ", names));
                })
            .toList();
    return response.reply(
        new Gson()
            .toJsonTree(
                Map.of("columns", List.of("Leader", "Members", "Online", "Roster"), "rows", rows)));
  }

  private static String name(Directory directory, UUID id) {
    var player = directory.players.get(id);
    return player == null ? id.toString() : Objects.toString(player.name, id.toString());
  }
}
