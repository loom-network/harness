# Minecraft Java compatibility

The native bridge targets every Java release from 1.21.1 through 26.4.1,
protocols 767–779. Releases that share a protocol use the same translation
path. 1.21.6 is the first end-to-end qualification target for a newer
client on a 1.21.1 Loom backend.

Compose smaller protocol transitions for newer clients. Each transition
can remap packet and registry IDs and convert fields whose wire layout or
meaning changed. Keep version-specific fields at that boundary so commands,
addons and backend routing can use the same internal API.

A client and backend pairing qualifies after login, world entry, chat,
commands and completion, inventory, switching, reconnect and UI checks
pass. Clients with native dialogs also need exactly one submit or cancel
callback. Generated packet IDs and registry maps are inputs to those
checks.

Protocol 767 is enabled by default. A local fixture can opt into
`experimental_protocols = [768, 769, 770, 771, 772, 773, 774, 775, 776, 777, 778, 779]`
for 1.21.2 through 26.4.1.

Vanilla 1.21.3, 1.21.4, and 1.21.5 rendered both Loom worlds and completed
`/server survival`. Their packet probes used the fallback form and clicked
a Harness menu with the destination item registry ID. Versions 1.21.2 and
1.21.3 share protocol 768.

Protocol 772 shares the 771 packet layouts and remaps shifted item and sound
IDs. Protocol 773 adds its own packet IDs, packed velocity, spawn dimensions,
and typed item data. Protocol 774 adds the environment and timeline registries
and remaps item component IDs. Protocol 775 adds world clocks, expanded mob
variants, and nested item templates. The 26.1.2 protocol fixture passes world
entry, switches, command trees, menu clicks, and both native dialog callbacks.
Vanilla 26.1.2 rendered both Loom worlds, completed `/server`, and delivered
one submit and one cancel callback after the chunk fluid counts were added.
Protocol 776 adds the session ID, gameplay login flag, scoreboard team fields,
and updated registries. A 26.2 packet probe decoded both Loom worlds and their
command trees, switched servers, clicked a menu, and submitted and cancelled
the native dialog once each. The probe extends the 26.1.2 schema with the
26.2 fields exercised by the fixture.

Protocol 777 updates entity motion, world lighting masks, advancement displays,
and enchantment registries. Vanilla 26.3 rendered two Loom worlds, completed
`/server survival`, and delivered one native dialog submit and one cancel.
Protocols 778 and 779 add the new login options, command argument updates,
block behavior registries, and block-resolution biomes. Vanilla 26.4.1
rendered both Loom worlds, completed `/server survival`, and delivered one
native dialog submit and one cancel. A reference test compares the login keys
and encryption setup against a vanilla 26.4.1 session vector. Live online
authentication still needs an end-to-end check.

Run `node tools/integration/protocol-qualification.cjs` with a local
Harness build and the Loom stress dependencies installed to run both packet
suites and print a pass or fail summary. The `protocol-bridge.cjs` suite tests
these client protocols against two Loom backends, including world entry, command tree
delivery, switching, native dialog submission and cancellation, virtual menu
clicks, and the 1.21.1 form menu. A vanilla 1.21.6 client also rendered both
worlds, completed `/server`, delivered one submit and one cancel callback,
and clicked a Harness menu button.
The same suite opens the Showcase dialog from its gallery button and from
`/showcase dialogs`. It submits the toggle, exhibit choice, brightness and
caption through the native screen and through the fallback menus and chat.
It checks cancellation and the return to the gallery.
Vanilla 26.4.1 also submitted the Showcase dialog and returned to the gallery
after submitting or pressing Escape. The 26.4 item tooltip codec includes
the line-wrapping flag before the visibility flag.

Run `node tools/integration/protocol-inventory.cjs` to test backend inventory
and chat. Clients from 1.21.1, 1.21.3–1.21.6, 1.21.11, and 26.1.2 moved a
stack, crafted a recipe, kept both stacks through a switch, and exchanged
unsigned chat in each Loom world. The same clients shift-clicked an item out
of a real backend chest and returned it. Translated clicks request a full
inventory snapshot after Loom resolves the action.

Creative slot checks cover named legacy-compatible stacks, clearing slots,
the backend's survival-mode check, and inventory correction for unsupported
components. Packet tests cover creative slot layouts and preservation of
signed chat fields through 26.4.1. Direct latest-client inventory checks and
live Mojang-authenticated signed chat remain open.

Starting with 26.3, decorated-pot components sent in inventory stacks and
advancement icons use optional item templates for each side. The bridge
preserves the original side order and remaps each pottery item. Vanilla
26.4.1 loaded the Adventure advancement tree and rendered a decorated pot
in its inventory after the conversion was added.

For manual vanilla checks, run `node tools/integration/protocol-vanilla.cjs 777 778 779`
and connect to `127.0.0.1:25630`. The fixture creates two disposable Loom worlds
and installs the Showcase and dialog test addons. Set `LOOM_STRESS_JAVA` to the Java 21 or
newer executable if your `PATH` points to an older runtime. `HARNESS_TEST_LOOM_JAR` and
`HARNESS_TEST_LOOM_RUNTIME` can point to a matching mod and patched runtime
when testing a specific Loom build.

Add `--online` to the vanilla fixture command to exercise Mojang login from
a signed-in client. Check public chat and a backend command with a signed
message argument before and after a switch. The regular packet fixture uses
offline identities for repeatability. Use `--port=25730` to run the vanilla
fixture alongside the packet fixtures.

Run `node tools/protocol/report-release-coverage.cjs` from the repository
root to compare adjacent packet schemas and registries. The current schema
dataset covers through 26.1.2 and reports missing inputs for 26.2 through
26.4.1. The release catalog tracks protocol IDs independently of the schema
dataset. Add an edge and qualify the route for each new wire protocol.

For releases beyond the packet schema dataset, `node tools/protocol/via-registries.cjs DIR VERSION`
reads the reference registry order from ViaVersion's `identifier-table.nbt`
and `identifiers-VERSION.nbt`. The importer has been checked through 26.4.
These files describe numeric registry IDs. Packet codecs still need separate
implementation and verification.
The adjacent registry tables can be regenerated with
`node tools/protocol/generate-via-registry-tables.cjs DIR 26.1 26.2`
using the `mappings-26.1to26.2.nbt` data from the same ViaVersion release.

[Mojang Java releases](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-4-1)
· [ViaVersion protocol catalog](https://github.com/ViaVersion/ViaVersion/blob/5.13.2/api/src/main/java/com/viaversion/viaversion/api/protocol/version/ProtocolVersion.java)
