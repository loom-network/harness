package dev.harness.api;

import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Builds an immutable item used in a virtual slot. */
public final class Item {
  private final Map<String, Object> fields = new HashMap<>();

  /** Starts a display item using a Minecraft registry name. */
  public Item(String material) {
    fields.put("material", material);
  }

  /** Sets the display label. */
  public Item name(Object label) {
    fields.put("name", label);
    return this;
  }

  /** Sets the lore lines. */
  public Item lore(Object... lines) {
    fields.put("lore", List.of(lines));
    return this;
  }

  /** Sets the displayed stack size. */
  public Item count(int count) {
    fields.put("count", count);
    return this;
  }

  /** Sets a resource pack model override. */
  public Item model(int model) {
    fields.put("model", model);
    return this;
  }

  /** Applies a glint override. */
  public Item glint(boolean glint) {
    fields.put("glint", glint);
    return this;
  }

  /** Sets the virtual map ID. */
  public Item map(int id) {
    fields.put("map_id", id);
    return this;
  }

  /** Hides the item's additional tooltip. */
  public Item hideAdditionalTooltip() {
    fields.put("hide_additional_tooltip", true);
    return this;
  }

  /** Marks the display item as unbreakable. */
  public Item unbreakable() {
    fields.put("unbreakable", true);
    return this;
  }

  /** Sets the displayed damage. */
  public Item damage(int damage) {
    fields.put("damage", damage);
    return this;
  }

  /** Adds enchantments by registry name. */
  public Item enchantments(Map<String, Integer> enchantments) {
    fields.put("enchantments", Map.copyOf(enchantments));
    return this;
  }

  /** Sets the display profile on a player head. */
  public Item head(Map<String, ?> profile) {
    fields.put("head", Map.copyOf(profile));
    return this;
  }

  /** Sets addon metadata. */
  public Item data(Map<String, String> data) {
    fields.put("data", Map.copyOf(data));
    return this;
  }

  /** Hides the item's tooltip. */
  public Item hideTooltip() {
    fields.put("hide_tooltip", true);
    return this;
  }

  /** Returns a detached item declaration. */
  public Map<String, Object> build() {
    return Map.copyOf(fields);
  }
}
