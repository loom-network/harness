package dev.harness.api.store;

import java.util.function.Function;

/** Binds the host's document reader for the duration of an addon event. */
public final class StoreSession implements AutoCloseable {
  private static final ThreadLocal<Function<String, String>> READER = new ThreadLocal<>();

  private StoreSession(Function<String, String> reader) {
    if (READER.get() != null) throw new IllegalStateException("Nested store session");
    READER.set(reader);
  }

  public static StoreSession bind(Function<String, String> reader) {
    return new StoreSession(reader);
  }

  static String query(String request) {
    var reader = READER.get();
    if (reader == null) throw new IllegalStateException("No active store session");
    return reader.apply(request);
  }

  @Override
  public void close() {
    READER.remove();
  }
}
