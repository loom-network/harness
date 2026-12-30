package dev.harness.state;

import java.io.IOException;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.util.UUID;
import net.minecraft.nbt.NbtCompound;
import net.minecraft.nbt.NbtIo;
import net.minecraft.nbt.NbtSizeTracker;

final class Journal {
  private final Policy policy;
  private final Path file;
  private final UUID player;

  Journal(Policy policy, UUID player) {
    this.policy = policy;
    this.player = player;
    file = policy.directory().resolve(player + ".nbt");
  }

  FileChannel acquire() throws IOException {
    FileChannel channel =
        FileChannel.open(
            policy.directory().resolve(player + ".lock"),
            StandardOpenOption.CREATE,
            StandardOpenOption.WRITE);
    try {
      if (channel.tryLock() != null) {
        return channel;
      }
    } catch (IOException | RuntimeException failure) {
      channel.close();
      throw failure;
    }
    channel.close();
    return null;
  }

  NbtCompound read() throws IOException {
    if (Files.notExists(file)) {
      return null;
    }
    NbtCompound root = NbtIo.readCompressed(file, NbtSizeTracker.of(8L * 1024 * 1024));
    if (root.getInt("schema") != 1
        || !policy.profile().equals(root.getString("profile"))
        || !player.equals(root.getUuid("player"))
        || !root.contains("data", 10)) {
      throw new IOException("Incompatible player snapshot");
    }
    return root;
  }

  void write(NbtCompound data, UUID ticket, long sequence, String server) throws IOException {
    NbtCompound root = new NbtCompound();
    root.putInt("schema", 1);
    root.putUuid("player", player);
    root.putUuid("ticket", ticket);
    root.putLong("sequence", sequence);
    root.putString("profile", policy.profile());
    root.putString("server", server);
    root.put("data", data);
    if (root.getSizeInBytes() > 8 * 1024 * 1024) {
      throw new IOException("Snapshot too large");
    }
    Path staged = Files.createTempFile(policy.directory(), player.toString(), ".stage");
    try {
      NbtIo.writeCompressed(root, staged);
      try (FileChannel channel = FileChannel.open(staged, StandardOpenOption.WRITE)) {
        channel.force(true);
      }
      Files.move(staged, file, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
    } finally {
      Files.deleteIfExists(staged);
    }
  }
}
