package dev.harness.backend;

import java.util.ResourceBundle;

public final class Messages {
  private static final ResourceBundle MESSAGES = ResourceBundle.getBundle("harness_backend");

  private Messages() {}

  public static String text(String key) {
    return MESSAGES.getString(key);
  }
}
