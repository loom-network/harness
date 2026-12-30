package dev.harness.social;

import dev.harness.api.store.Field;
import dev.harness.api.store.Id;
import dev.harness.api.store.Model;
import dev.harness.api.store.Ref;
import java.util.List;
import java.util.UUID;

final class SocialModels {
  private SocialModels() {}

  interface Row<T> {
    String id();

    T value();
  }

  @Model("parties")
  record Party(@Id String id, @Field List<UUID> value) implements Row<List<UUID>> {}

  @Model("players")
  record Profile(
      @Id String id, @Field Directory.Player value, @Ref(Party.class) String partyId, Party party)
      implements Row<Directory.Player> {
    static Profile from(String id, Directory.Player player) {
      return new Profile(id, player, player.party == null ? null : player.party.toString(), null);
    }
  }

  @Model("online")
  record Session(@Id String id, @Field Directory.Online value) implements Row<Directory.Online> {}

  @Model("destinations")
  record Destination(@Id String id, @Field String value) implements Row<String> {}

  @Model("groups")
  record Transfer(@Id String id, @Field Group value) implements Row<Group> {}
}
