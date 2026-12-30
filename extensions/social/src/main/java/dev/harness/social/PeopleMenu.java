package dev.harness.social;

import dev.harness.api.Event;
import dev.harness.api.Item;
import dev.harness.api.Menu;
import dev.harness.api.Response;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.UUID;

final class PeopleMenu {
  private PeopleMenu() {}

  static void open(Directory directory, Event event, Response response, int page, boolean party) {
    UUID player = event.player();
    var viewer = directory.player(player);
    List<UUID> members =
        party
            ? directory.parties.getOrDefault(viewer.party, List.of())
            : new ArrayList<>(viewer.friends);
    var visible =
        members.stream()
            .filter(id -> directory.player(id) != null && directory.visible(player, id))
            .sorted(Comparator.comparing(directory::name, String.CASE_INSENSITIVE_ORDER))
            .toList();
    int last = Math.max(0, (visible.size() - 1) / 45);
    page = Math.max(0, Math.min(page, last));
    var menu =
        new Menu(
            "social",
            event.lang(
                party ? "menu.party_page" : "menu.friends_page",
                java.util.Map.of("page", String.valueOf(page + 1))),
            6);
    for (int i = page * 45; i < Math.min(visible.size(), page * 45 + 45); i++) {
      UUID id = visible.get(i);
      var online = directory.online.get(id);
      var item =
          new Item(online == null ? "skeleton_skull" : "player_head")
              .name(directory.name(id))
              .lore(online == null ? event.lang("people.offline") : online.server)
              .glint(id.equals(player));
      if (online != null) item.head(java.util.Map.of("uuid", id, "name", directory.name(id)));
      menu.button(i % 45, item, "", true, 0);
    }
    menu.button(45, new Item("book").name(event.lang("menu.friends")), "friends");
    menu.button(53, new Item("compass").name(event.lang("menu.party")), "party");
    if (page > 0)
      menu.button(
          48,
          new Item("arrow").name(event.lang("menu.previous")),
          (party ? "p" : "f") + (page - 1));
    if (page < last)
      menu.button(
          50, new Item("arrow").name(event.lang("menu.next")), (party ? "p" : "f") + (page + 1));
    response.menu(menu);
  }

  static void select(Directory directory, Event event, Response response) {
    if (!"social".equals(event.interaction().menu())) return;
    String action = event.interaction().action();
    if ("party".equals(action) || "friends".equals(action)) {
      open(directory, event, response, 0, "party".equals(action));
    } else if (action.matches("[fp][0-9]{1,5}")) {
      open(
          directory,
          event,
          response,
          Integer.parseInt(action.substring(1)),
          action.startsWith("p"));
    }
  }
}
