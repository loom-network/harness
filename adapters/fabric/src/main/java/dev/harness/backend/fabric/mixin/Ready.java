package dev.harness.backend.fabric.mixin;

import com.mojang.authlib.GameProfile;
import dev.harness.backend.Messages;
import dev.harness.backend.fabric.FabricBridge;
import net.minecraft.network.packet.c2s.config.ReadyC2SPacket;
import net.minecraft.server.network.ServerConfigurationNetworkHandler;
import net.minecraft.text.Text;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ServerConfigurationNetworkHandler.class)
abstract class Ready {
  @Shadow @Final private GameProfile profile;

  @Inject(
      method = "onReady",
      at =
          @At(
              value = "INVOKE",
              target =
                  "Lnet/minecraft/server/network/ServerConfigurationNetworkHandler;onTaskFinished(Lnet/minecraft/server/network/ServerPlayerConfigurationTask$Key;)V"),
      cancellable = true)
  private void harness$checkCommit(ReadyC2SPacket packet, CallbackInfo info) {
    if (!FabricBridge.activate(profile)) {
      ((ServerConfigurationNetworkHandler) (Object) this)
          .disconnect(Text.literal(Messages.text("login.expired")));
      info.cancel();
    }
  }
}
