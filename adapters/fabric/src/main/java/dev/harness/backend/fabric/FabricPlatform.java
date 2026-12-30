package dev.harness.backend.fabric;

import com.mojang.authlib.GameProfile;
import dev.harness.backend.Messages;
import dev.harness.backend.Platform;
import dev.harness.backend.fabric.mixin.OperatorEntry;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.Future;
import java.util.function.Supplier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.network.ServerPlayerEntity;
import net.minecraft.text.Text;

final class FabricPlatform implements Platform {
  private final MinecraftServer server;

  FabricPlatform(MinecraftServer server) {
    this.server = server;
  }

  @Override
  public Status status() {
    var manager = server.getPlayerManager();
    var online = manager.getPlayerList().stream().map(ServerPlayerEntity::getUuid).toList();
    var operators =
        manager.getOpList().values().stream()
            .map(entry -> (GameProfile) ((OperatorEntry<?>) entry).harness$profile())
            .map(GameProfile::getId)
            .toList();
    double mspt = server.getAverageTickTime();
    return new Status(
        online,
        operators,
        manager.getMaxPlayerCount(),
        1000.0 / Math.max(50.0, mspt),
        mspt,
        server.getTickTimes());
  }

  @Override
  public Access access(UUID id) {
    var manager = server.getPlayerManager();
    var player = manager.getPlayer(id);
    return new Access(player != null && manager.isOperator(player.getGameProfile()), Set.of());
  }

  @Override
  public void disconnect(UUID id) {
    var player = server.getPlayerManager().getPlayer(id);
    if (player != null) {
      player.networkHandler.disconnect(Text.literal(Messages.text("session.switch")));
    }
  }

  @Override
  public Future<Object> onMain(Supplier<Object> operation) {
    return server.submit(operation);
  }
}
