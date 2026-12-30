package dev.harness.backend;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;

public record Settings(String id, int port, String secret) {
  public static Settings load(Path file) throws IOException {
    var properties = new Properties();
    try (var input = Files.newBufferedReader(file)) {
      properties.load(input);
    }
    String id = properties.getProperty("id", "");
    int port = Integer.parseInt(properties.getProperty("port", "0"));
    String secret = properties.getProperty("secret", "");
    if (!id.matches("[a-z0-9_-]{1,32}")
        || port < 1
        || port > 65535
        || !secret.matches("[a-zA-Z0-9_-]{32,128}")) {
      throw new IOException("Invalid Harness backend settings in " + file);
    }
    return new Settings(id, port, secret);
  }
}
