package dev.harness.api;

import java.util.List;
import java.util.Map;
import java.util.UUID;

/** A per-player snapshot of proxy presence and available destinations. */
public record Directory(
    long revision,
    String lobby,
    String locale,
    String previousServer,
    Settings settings,
    List<Player> players,
    List<Server> servers,
    Map<String, List<String>> groups,
    Map<String, String> modes,
    Map<String, String> aliases) {

  /** A player currently connected to this proxy. */
  public record Player(
      UUID id,
      String name,
      String server,
      UUID session,
      String locale,
      String previousServer,
      Skin skin,
      long region) {}

  public record Skin(UUID uuid, String name, String texture, String signature) {}

  public record Settings(
      int viewDistance,
      int chatMode,
      boolean chatColors,
      int skinParts,
      int mainHand,
      boolean textFiltering,
      boolean serverListing) {}

  /** Health and eligibility for a destination at the time of the event. */
  public record Server(
      String id,
      List<String> tags,
      int protocol,
      boolean ready,
      boolean draining,
      boolean eligible,
      int players,
      int capacity,
      int reserved,
      double tps,
      double mspt,
      double p95,
      int queue,
      int overloadedRegions,
      List<String> spawns) {}
}
