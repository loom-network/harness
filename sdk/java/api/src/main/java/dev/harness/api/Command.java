package dev.harness.api;

/** A proxy command with a numeric result and an independent feedback channel. */
@FunctionalInterface
public interface Command {
  /** Executes against validated arguments and returns the command-specific integer result. */
  int run(Event context, Response feedback);
}
