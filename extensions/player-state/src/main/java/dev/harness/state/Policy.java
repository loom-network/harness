package dev.harness.state;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.Properties;
import java.util.Set;
import java.util.TreeSet;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.registry.Registries;
import net.minecraft.server.MinecraftServer;

record Policy(Path directory, Set<String> fields, String profile) {
  static Policy read(MinecraftServer server) {
    var settings = new Properties();
    Path file = FabricLoader.getInstance().getConfigDir().resolve("harness-state.properties");
    try (var reader = Files.newBufferedReader(file)) {
      settings.load(reader);
      String group = settings.getProperty("group", "");
      var fields = new TreeSet<>(Arrays.asList(settings.getProperty("fields", "").split(",")));
      if (!group.matches("[a-z0-9_-]{1,32}")
          || !Set.of("inventory", "equipment", "experience", "position").containsAll(fields)) {
        throw new IllegalArgumentException("Invalid shared state policy");
      }
      Path root = Path.of(settings.getProperty("directory", ""));
      if (!root.isAbsolute()) {
        throw new IllegalArgumentException("Use an absolute shared directory");
      }
      Path directory = Files.createDirectories(root.resolve(group)).toRealPath();
      String profile = group + ":" + fingerprint(server, fields);
      return new Policy(directory, Set.copyOf(fields), profile);
    } catch (IOException exception) {
      throw new UncheckedIOException(exception);
    }
  }

  private static String fingerprint(MinecraftServer server, Set<String> fields) {
    try {
      var digest = MessageDigest.getInstance("SHA-256");
      var keys = new TreeSet<String>();
      keys.add("schema=1");
      fields.forEach(field -> keys.add("field=" + field));
      FabricLoader.getInstance()
          .getAllMods()
          .forEach(
              mod -> {
                var info = mod.getMetadata();
                keys.add(info.getId() + "@" + info.getVersion().getFriendlyString());
              });
      Registries.ITEM.getIds().forEach(id -> keys.add("item=" + id));
      server
          .getRegistryManager()
          .streamAllRegistries()
          .forEach(
              entry ->
                  entry
                      .value()
                      .getIds()
                      .forEach(id -> keys.add(entry.key().getValue() + "=" + id)));
      for (String key : keys) {
        digest.update((key + "\n").getBytes(StandardCharsets.UTF_8));
      }
      return HexFormat.of().formatHex(digest.digest());
    } catch (NoSuchAlgorithmException exception) {
      throw new IllegalStateException(exception);
    }
  }
}
