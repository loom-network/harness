package dev.harness.backend.paper;

import dev.harness.backend.Admission;
import dev.harness.backend.Control;
import dev.harness.backend.Messages;
import dev.harness.backend.Settings;
import java.io.IOException;
import java.util.List;
import java.util.UUID;
import java.util.logging.Level;
import net.kyori.adventure.text.Component;
import org.bukkit.Bukkit;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.player.AsyncPlayerPreLoginEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.plugin.java.JavaPlugin;

public final class PaperBridge extends JavaPlugin implements Listener {
  private volatile Control control;

  @Override
  public void onEnable() {
    try {
      if (!Bukkit.getMinecraftVersion().equals("1.21.1")
          || !Bukkit.getIp().equals("127.0.0.1")
          || Bukkit.getOnlineMode()) {
        throw new IOException("Harness requires Paper 1.21.1 on loopback with Velocity forwarding");
      }
      var settings = Settings.load(getDataFolder().toPath().resolve("harness.properties"));
      control =
          new Control(
              settings,
              "paper",
              List.of("tickets", "velocity_forwarding", "drain", "permissions"),
              new PaperPlatform(this));
      Bukkit.getPluginManager().registerEvents(this, this);
    } catch (IOException | RuntimeException exception) {
      getLogger().log(Level.SEVERE, "Cannot start the Harness backend", exception);
      Bukkit.shutdown();
    }
  }

  @EventHandler(priority = EventPriority.LOWEST)
  public void preLogin(AsyncPlayerPreLoginEvent event) {
    var current = control;
    var profile = event.getPlayerProfile();
    UUID ticket =
        profile.getProperties().stream()
            .filter(property -> property.getName().equals(Admission.TICKET_PROPERTY))
            .findFirst()
            .map(property -> Admission.parseTicket(property.getValue()))
            .orElse(null);
    if (current == null
        || ticket == null
        || current.claim(ticket, event.getUniqueId(), event.getName()) == null) {
      event.disallow(
          AsyncPlayerPreLoginEvent.Result.KICK_OTHER,
          Component.text(Messages.text("login.admission")));
      return;
    }
    profile.removeProperty(Admission.TICKET_PROPERTY);
    event.setPlayerProfile(profile);
  }

  @EventHandler(priority = EventPriority.LOWEST)
  public void joined(PlayerJoinEvent event) {
    var current = control;
    var player = event.getPlayer();
    if (current == null || !current.activate(player.getUniqueId(), null)) {
      player.kick(Component.text(Messages.text("login.expired")));
    }
  }

  @EventHandler
  public void quit(PlayerQuitEvent event) {
    var current = control;
    if (current != null) {
      current.departed(event.getPlayer().getUniqueId());
    }
  }

  @Override
  public void onDisable() {
    var current = control;
    control = null;
    if (current != null) {
      current.close();
    }
  }
}
