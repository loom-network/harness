package dev.harness.backend;

import java.util.Arrays;
import java.util.UUID;

public record Admission(
    UUID boot,
    UUID ticket,
    UUID session,
    long generation,
    UUID player,
    String name,
    Property[] properties) {
  public static final String TICKET_PROPERTY = "harness:ticket";

  public record Property(String name, String value, String signature) {}

  boolean valid() {
    return ticket != null
        && session != null
        && generation > 0
        && player != null
        && name != null
        && name.matches("[a-zA-Z0-9_]{1,16}")
        && properties != null
        && properties.length <= 64
        && Arrays.stream(properties)
            .allMatch(
                property ->
                    property != null && property.name() != null && property.value() != null);
  }

  public static UUID parseTicket(String token) {
    try {
      return UUID.fromString(token);
    } catch (IllegalArgumentException exception) {
      return null;
    }
  }

  boolean matches(Admission request) {
    return ticket.equals(request.ticket)
        && session.equals(request.session)
        && generation == request.generation
        && player.equals(request.player);
  }
}
