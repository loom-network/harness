# Optional shared player state

Build with `../loom/gradlew.bat -p extensions/player-state check build` from the Harness root after building Loom. Install the resulting `harness-player-state-1.0.0.jar` in the Fabric `mods/` directory on each participating backend. Use a common absolute directory on a filesystem supporting file locks and atomic renames.

Create `config/harness-state.properties` on each participating backend.

```properties
group=survival
fields=inventory,equipment,experience,position
directory=D:/Minecraft/shared-state
```

Choose only the fields to share. Equipment covers armor and offhand. Inventory includes selected hotbar slot and item components. Position is restored in a safe, loaded overworld location or falls back to world spawn. Other servers use their local saves. Each shared group requires matching field policies, mod versions and registry IDs.

The provider acquires a per-player file lease on the owning server thread. It restores the last compatible NBT checkpoint and writes a new one on join and departure. A checkpoint includes the player, schema, admission ticket, source server and sequence. The lease remains held after a failed departure write. A process crash releases the operating system lock, allowing recovery from the last completed checkpoint. Changes since that checkpoint can be lost.

Test each mod and registry combination with disposable worlds before using shared inventories. The integration fixture exercises nested item components, armor, XP, position, reconnect and backend termination.
