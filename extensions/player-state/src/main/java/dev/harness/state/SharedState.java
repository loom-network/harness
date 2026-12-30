package dev.harness.state;

import dev.loom.fabric.HarnessPlayerState;
import java.io.IOException;
import java.nio.channels.FileChannel;
import java.util.HashMap;
import java.util.Map;
import java.util.UUID;
import net.minecraft.nbt.NbtCompound;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.network.ServerPlayerEntity;
import net.minecraft.text.Text;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** Optional Fabric addon for a shared, single-owner player save group. */
public final class SharedState implements HarnessPlayerState {
  private static final Logger LOGGER = LoggerFactory.getLogger("HarnessState");
  private final Map<UUID, Lease> leases = new HashMap<>();
  private Policy policy;
  private String serverId;

  private static final class Lease {
    final Journal journal;
    final FileChannel channel;
    final UUID ticket;
    final NbtCompound previous;
    long sequence;

    Lease(Journal journal, FileChannel channel, UUID ticket, NbtCompound previous) {
      this.journal = journal;
      this.channel = channel;
      this.ticket = ticket;
      this.previous = previous;
      sequence = previous == null ? 0 : previous.getLong("sequence");
    }
  }

  /** Creates the Fabric entrypoint. */
  public SharedState() {}

  @Override
  public void start(MinecraftServer server, String serverId) {
    this.serverId = serverId;
    policy = Policy.read(server);
  }

  @Override
  public String profile() {
    return policy.profile();
  }

  @Override
  public boolean compatible(UUID player) {
    try {
      new Journal(policy, player).read();
      return true;
    } catch (IOException | RuntimeException failure) {
      LOGGER.warn("Rejected incompatible snapshot for {}", player, failure);
      return false;
    }
  }

  @Override
  public boolean acquire(UUID player, UUID ticket) {
    if (leases.containsKey(player)) {
      return false;
    }
    Journal journal = new Journal(policy, player);
    FileChannel channel = null;
    try {
      channel = journal.acquire();
      if (channel == null) {
        return false;
      }
      leases.put(player, new Lease(journal, channel, ticket, journal.read()));
      return true;
    } catch (IOException | RuntimeException failure) {
      close(channel);
      LOGGER.warn("Cannot claim shared save for {}", player, failure);
      return false;
    }
  }

  @Override
  public void joined(ServerPlayerEntity player) {
    Lease lease = leases.get(player.getUuid());
    if (lease == null) {
      player.networkHandler.disconnect(Text.literal("Missing shared state lease"));
      return;
    }
    try {
      if (lease.previous != null) {
        Snapshot.apply(player, policy.fields(), lease.previous.getCompound("data"));
      }
      save(player, lease);
    } catch (IOException | RuntimeException failure) {
      LOGGER.error("Cannot restore shared save for {}", player.getUuid(), failure);
      leases.remove(player.getUuid());
      close(lease.channel);
      player.networkHandler.disconnect(Text.literal("Shared player data could not be restored"));
    }
  }

  private void save(ServerPlayerEntity player, Lease lease) throws IOException {
    long next = Math.addExact(lease.sequence, 1);
    lease.journal.write(Snapshot.capture(player, policy.fields()), lease.ticket, next, serverId);
    lease.sequence = next;
  }

  @Override
  public boolean supportsCheckpoints() {
    return true;
  }

  @Override
  public boolean checkpoint(ServerPlayerEntity player) {
    Lease lease = leases.get(player.getUuid());
    if (lease == null) {
      return false;
    }
    try {
      save(player, lease);
      return true;
    } catch (IOException | RuntimeException failure) {
      LOGGER.error("Holding shared save after failed checkpoint for {}", player.getUuid(), failure);
      return false;
    }
  }

  @Override
  public void leaving(ServerPlayerEntity player) {
    Lease lease = leases.get(player.getUuid());
    if (lease == null) {
      return;
    }
    if (checkpoint(player)) {
      leases.remove(player.getUuid());
      close(lease.channel);
    }
  }

  private static void close(FileChannel channel) {
    if (channel != null) {
      try {
        channel.close();
      } catch (IOException failure) {
        LOGGER.error("Could not close player save", failure);
      }
    }
  }

  @Override
  public void close() {
    leases.values().forEach(lease -> close(lease.channel));
    leases.clear();
  }
}
