package dev.harness.api;

/** A versioned Harness addon loaded from a JAR through Java's service provider mechanism. */
public interface Addon {
  /** Returns the supported Harness API version. */
  default int version() {
    return 1;
  }

  /**
   * Supplies default language entries by locale. Resource files and operator overrides take
   * precedence.
   */
  default java.util.Map<String, java.util.Map<String, String>> languages() {
    return java.util.Map.of();
  }

  /** Declares an optional web application. The proxy operator assigns its loopback port. */
  default WebApp web() {
    return null;
  }

  /** Registers commands before the proxy accepts connections. */
  default void register(Commands commands) {}

  /** Handles lifecycle events and commands declared in the manifest. */
  default Response handle(Event event) {
    return new Response();
  }
}
