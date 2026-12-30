package dev.harness.backend.fabric.mixin;

import net.minecraft.server.ServerConfigEntry;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Invoker;

@Mixin(ServerConfigEntry.class)
public interface OperatorEntry<T> {
  @Invoker("getKey")
  T harness$profile();
}
