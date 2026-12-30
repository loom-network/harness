package dev.harness.api;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** A validated multi-step form. The proxy renders each field on the current client. */
public final class Form {
  private final String id;
  private final Object title;
  private final List<Field> fields = new ArrayList<>();
  private int timeoutMs = 60000;
  private boolean returnToMenu;
  private boolean resumeOnSwitch;

  /** The typed values and optional reason for cancellation. */
  public record Submission(String id, Map<String, Object> values, String reason) {}

  private record Field(String name, Object label, Map<String, ?> input, Map<String, ?> when) {}

  /** Creates an empty form. */
  public Form(String id, Object title) {
    this.id = id;
    this.title = title;
  }

  /** Restores the same addon's previous menu unless the callback opens another screen. */
  public Form returnToMenu() {
    returnToMenu = true;
    return this;
  }

  /** Keeps completed fields across a server switch. */
  public Form resumeOnSwitch() {
    resumeOnSwitch = true;
    return this;
  }

  /** Sets the total form deadline. */
  public Form timeout(int milliseconds) {
    timeoutMs = milliseconds;
    return this;
  }

  /** Adds a field with a condition on an earlier field. */
  public Form field(String name, Object label, Map<String, ?> input, Map<String, ?> when) {
    fields.add(new Field(name, label, Map.copyOf(input), when == null ? null : Map.copyOf(when)));
    return this;
  }

  /** Adds a free text field with length limits. */
  public Form text(String name, Object label, int min, int max) {
    return field(name, label, Map.of("type", "text", "min", min, "max", max), null);
  }

  /** Collects the four lines submitted to the current sign editor. */
  public Form sign(String name, Object label, int max) {
    return field(name, label, Map.of("type", "sign", "max", max), null);
  }

  /** Collects text from a writable book as a single string. */
  public Form book(String name, Object label, int max) {
    return field(name, label, Map.of("type", "book", "max", max), null);
  }

  /** Uses the anvil rename field for up to 50 characters. */
  public Form anvil(String name, Object label, int min, int max) {
    return field(name, label, Map.of("type", "anvil", "min", min, "max", max), null);
  }

  /** Renders a single-select question as clickable chat components. */
  public Form clickable(String name, Object label, List<String> options) {
    return field(name, label, Map.of("type", "clickable", "options", List.copyOf(options)), null);
  }

  /** Adds a yes or no question. */
  public Form toggle(String name, Object label) {
    return field(name, label, Map.of("type", "toggle"), null);
  }

  /** Adds a single-select question. */
  public Form choice(String name, Object label, List<String> options) {
    return field(name, label, Map.of("type", "choice", "options", List.copyOf(options)), null);
  }

  /** Adds a numeric field with an inclusive range and step size. */
  public Form slider(String name, Object label, double min, double max, double step) {
    return field(name, label, Map.of("type", "slider", "min", min, "max", max, "step", step), null);
  }
}
