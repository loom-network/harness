package dev.harness.api;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** A per-player virtual chest. Its slots are display items with server-side actions. */
public final class Menu {
  private final String id;
  private final Object title;
  private final int rows;
  private final List<Button> buttons = new ArrayList<>();
  private Map<String, ?> filler;
  private Map<String, ?> border;
  private String back;

  /** A click or close notification for the owning addon. */
  public record Interaction(
      String menu,
      String action,
      String click,
      Integer slot,
      int button,
      Form.Submission submission) {}

  private record Button(
      int slot, Map<String, ?> item, String action, boolean disabled, int cooldownMs) {}

  /** Creates a chest with one to six rows and a stable ID for live updates. */
  public Menu(String id, Object title, int rows) {
    this.id = id;
    this.title = title;
    this.rows = rows;
  }

  /** Adds a button with a zero-based slot index. */
  public Menu button(int slot, Item item, String action) {
    return button(slot, item, action, false, 0);
  }

  /** Adds a button with a disabled state and click cooldown. */
  public Menu button(int slot, Item item, String action, boolean disabled, int cooldownMs) {
    buttons.add(new Button(slot, item.build(), action, disabled, cooldownMs));
    return this;
  }

  /** Fills cells that have no button. */
  public Menu filler(Item item) {
    filler = item.build();
    return this;
  }

  /** Draws a border around the chest. */
  public Menu border(Item item) {
    border = item.build();
    return this;
  }

  /** Sets the action for a click outside the chest. */
  public Menu back(String action) {
    back = action;
    return this;
  }
}
