package dev.harness.backend;

import java.util.List;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.Future;
import java.util.function.Supplier;

public interface Platform {
  record Status(
      List<UUID> online,
      List<UUID> operators,
      int capacity,
      double tps,
      double mspt,
      long[] tickNanos) {}

  record Access(boolean operator, Set<String> grants) {
    static Access denied() {
      return new Access(false, Set.of());
    }
  }

  Status status();

  Access access(UUID player);

  void disconnect(UUID player);

  Future<Object> onMain(Supplier<Object> operation);
}
