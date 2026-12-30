package dev.harness.backend.paper;

import dev.harness.backend.Messages;
import dev.harness.backend.Platform;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.Future;
import java.util.function.Supplier;
import java.util.stream.Collectors;
import net.kyori.adventure.text.Component;
import org.bukkit.Bukkit;
import org.bukkit.OfflinePlayer;
import org.bukkit.permissions.PermissionAttachmentInfo;
import org.bukkit.plugin.Plugin;

final class PaperPlatform implements Platform {
  private final Plugin plugin;

  PaperPlatform(Plugin plugin) {
    this.plugin = plugin;
  }

  @Override
  public Status status() {
    return new Status(
        Bukkit.getOnlinePlayers().stream().map(OfflinePlayer::getUniqueId).toList(),
        Bukkit.getOperators().stream().map(OfflinePlayer::getUniqueId).toList(),
        Bukkit.getMaxPlayers(),
        Bukkit.getTPS()[0],
        Bukkit.getAverageTickTime(),
        Bukkit.getTickTimes());
  }

  @Override
  public Access access(UUID id) {
    var player = Bukkit.getPlayer(id);
    if (player == null) {
      return new Access(false, Set.of());
    }
    var grants =
        player.getEffectivePermissions().stream()
            .filter(PermissionAttachmentInfo::getValue)
            .map(PermissionAttachmentInfo::getPermission)
            .collect(Collectors.toUnmodifiableSet());
    return new Access(player.isOp(), grants);
  }

  @Override
  public void disconnect(UUID id) {
    var player = Bukkit.getPlayer(id);
    if (player != null) {
      player.kick(Component.text(Messages.text("session.switch")));
    }
  }

  @Override
  public Future<Object> onMain(Supplier<Object> operation) {
    return Bukkit.getScheduler().callSyncMethod(plugin, operation::get);
  }
}
