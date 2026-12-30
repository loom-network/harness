package dev.harness.backend.fabric.mixin;

import com.mojang.authlib.GameProfile;
import dev.harness.backend.Messages;
import dev.harness.backend.fabric.FabricBridge;
import net.minecraft.network.packet.c2s.login.LoginHelloC2SPacket;
import net.minecraft.server.network.ServerLoginNetworkHandler;
import net.minecraft.text.Text;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ServerLoginNetworkHandler.class)
abstract class Login {
  @Shadow
  abstract void startVerify(GameProfile profile);

  @Shadow
  public abstract void disconnect(Text reason);

  @Inject(method = "onHello", at = @At("HEAD"), cancellable = true)
  private void harness$verifyTicket(LoginHelloC2SPacket hello, CallbackInfo info) {
    info.cancel();
    var profile = FabricBridge.claim(hello.profileId(), hello.name());
    if (profile == null) {
      disconnect(Text.literal(Messages.text("login.admission")));
    } else {
      startVerify(profile);
    }
  }
}
