package dev.harness.backend.fabric;

import com.mojang.authlib.GameProfile;
import com.mojang.authlib.properties.Property;
import dev.harness.backend.Admission;
import dev.harness.backend.Control;
import dev.harness.backend.Settings;
import java.io.IOException;
import java.time.Duration;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.UUID;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.server.MinecraftServer;

public final class FabricBridge implements DedicatedServerModInitializer {
  private static final long TICKET_NANOS = Duration.ofSeconds(25).toNanos();
  private static final IdentityHashMap<GameProfile, Binding> TICKETS = new IdentityHashMap<>();
  private static volatile Control control;

  private record Binding(UUID ticket, long started) {}

  @Override
  public void onInitializeServer() {
    ServerLifecycleEvents.SERVER_STARTED.register(FabricBridge::start);
    ServerLifecycleEvents.SERVER_STOPPING.register(
        server -> {
          var current = control;
          control = null;
          synchronized (TICKETS) {
            TICKETS.clear();
          }
          if (current != null) {
            current.close();
          }
        });
    ServerPlayConnectionEvents.DISCONNECT.register(
        (handler, server) -> {
          var current = control;
          if (current != null) {
            current.departed(handler.player.getUuid());
          }
        });
  }

  private static void start(MinecraftServer server) {
    if (server.isOnlineMode() || !"127.0.0.1".equals(server.getServerIp())) {
      throw new IllegalStateException("Harness Fabric requires a loopback, offline-mode backend");
    }
    try {
      var file = FabricLoader.getInstance().getConfigDir().resolve("harness.properties");
      control =
          new Control(
              Settings.load(file),
              "fabric",
              List.of("tickets", "drain", "permissions"),
              new FabricPlatform(server));
    } catch (IOException exception) {
      throw new IllegalStateException("Cannot start the Harness Fabric backend", exception);
    }
  }

  public static GameProfile claim(UUID ticket, String name) {
    var current = control;
    var admission = current == null ? null : current.claim(ticket, null, name);
    if (admission == null) {
      return null;
    }
    var profile = new GameProfile(admission.player(), admission.name());
    for (var property : admission.properties()) {
      if (!property.name().equals(Admission.TICKET_PROPERTY)) {
        profile
            .getProperties()
            .put(
                property.name(),
                new Property(property.name(), property.value(), property.signature()));
      }
    }
    synchronized (TICKETS) {
      long now = System.nanoTime();
      TICKETS.values().removeIf(binding -> now - binding.started() >= TICKET_NANOS);
      TICKETS.put(profile, new Binding(ticket, now));
    }
    return profile;
  }

  public static boolean activate(GameProfile profile) {
    var current = control;
    Binding binding;
    synchronized (TICKETS) {
      binding = TICKETS.remove(profile);
    }
    return current != null
        && binding != null
        && current.activate(profile.getId(), binding.ticket());
  }
}
