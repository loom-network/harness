package dev.harness.api;

import java.util.Map;

/** A per-player display with an optional interaction hitbox. */
public record Display(
    String id,
    double[] position,
    Map<String, ?> content,
    float[] scale,
    int billboard,
    float[] hitbox) {

  public static Display text(String id, double[] position, Object text) {
    return new Display(id, position, Map.of("type", "text", "text", text), null, 3, null);
  }

  public static Display item(String id, double[] position, Item item) {
    return new Display(id, position, Map.of("type", "item", "item", item), null, 0, null);
  }

  public static Display block(String id, double[] position, int state) {
    return new Display(id, position, Map.of("type", "block", "state", state), null, 0, null);
  }

  public Display clickable(float width, float height) {
    return new Display(id, position, content, scale, billboard, new float[] {width, height});
  }
}
