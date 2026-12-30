package dev.harness.state;

import java.util.Set;
import net.minecraft.entity.player.PlayerInventory;
import net.minecraft.nbt.NbtCompound;
import net.minecraft.nbt.NbtList;
import net.minecraft.server.network.ServerPlayerEntity;
import net.minecraft.util.math.BlockPos;

final class Snapshot {
  private Snapshot() {}

  static NbtCompound capture(ServerPlayerEntity player, Set<String> fields) {
    NbtCompound data = new NbtCompound();
    if (fields.contains("inventory") || fields.contains("equipment")) {
      var list = player.getInventory().writeNbt(new NbtList());
      list.removeIf(item -> !included(fields, ((NbtCompound) item).getByte("Slot")));
      data.put("items", list);
      if (fields.contains("inventory")) {
        data.putInt("selected", player.getInventory().selectedSlot);
      }
    }
    if (fields.contains("experience")) {
      data.putInt("level", player.experienceLevel);
      data.putInt("total", player.totalExperience);
      data.putFloat("progress", player.experienceProgress);
    }
    if (fields.contains("position")) {
      data.putString("dimension", player.getWorld().getRegistryKey().getValue().toString());
      data.putDouble("x", player.getX());
      data.putDouble("y", player.getY());
      data.putDouble("z", player.getZ());
    }
    return data;
  }

  private static boolean included(Set<String> fields, int slot) {
    return slot >= 0 && slot < 36 ? fields.contains("inventory") : fields.contains("equipment");
  }

  static void apply(ServerPlayerEntity player, Set<String> fields, NbtCompound data) {
    if (fields.contains("inventory") || fields.contains("equipment")) {
      var items = data.getList("items", 10);
      var inventory = new PlayerInventory(player);
      inventory.readNbt(items);
      if (!inventory.writeNbt(new NbtList()).equals(items)) {
        throw new IllegalStateException("Item components did not round-trip");
      }
      var current = player.getInventory();
      for (int index = 0; index < current.size(); index++) {
        if (included(fields, index)) {
          current.setStack(index, inventory.getStack(index).copy());
        }
      }
      if (fields.contains("inventory")) {
        current.selectedSlot = Math.clamp(data.getInt("selected"), 0, 8);
      }
      current.markDirty();
      player.playerScreenHandler.syncState();
    }
    if (fields.contains("experience")) {
      player.experienceLevel = data.getInt("level");
      player.totalExperience = data.getInt("total");
      player.experienceProgress = data.getFloat("progress");
    }
    if (fields.contains("position")) {
      place(player, data);
    }
  }

  private static void place(ServerPlayerEntity player, NbtCompound data) {
    var world = player.getServer().getOverworld();
    double x = data.getDouble("x");
    double y = data.getDouble("y");
    double z = data.getDouble("z");
    BlockPos pos = BlockPos.ofFloored(x, y, z);
    boolean valid =
        Double.isFinite(x)
            && Double.isFinite(y)
            && Double.isFinite(z)
            && world.getRegistryKey().getValue().toString().equals(data.getString("dimension"))
            && world.getWorldBorder().contains(pos)
            && world.isChunkLoaded(pos.getX() >> 4, pos.getZ() >> 4)
            && world.getBlockState(pos.down()).isSolidBlock(world, pos.down())
            && world.getBlockState(pos).isAir()
            && world.getBlockState(pos.up()).isAir();
    if (!valid) {
      pos = world.getSpawnPos();
      x = pos.getX() + 0.5;
      y = pos.getY();
      z = pos.getZ() + 0.5;
    }
    player.teleport(world, x, y, z, player.getYaw(), player.getPitch());
  }
}
