# Harness showcase

Copy the `showcase` directory into `addons` alongside the other projects. It uses the shared proxy store. Run `/showcase` or `/demo` to open the gallery. Use `/showcase clear` to dismiss the previews.

| Command | Experience |
| --- | --- |
| `/showcase items` | Enchantments, custom data, models, durability, heads, glint and a persistent favorite |
| `/showcase forms` | Anvil, sign, book, chat, choices, conditional toggles, sliders and number entry |
| `/showcase dialogs` | Preview a gallery exhibit with a toggle, choice, slider and caption |
| `/showcase maps` | Original Moonlake art, a crop, a QR code and a four-tile image |
| `/showcase scene` | Look south for a guide, text, an amethyst shard and a block. Click an exhibit to remove it. |
| `/showcase hud` | A ten-second preview with a title, action bar, tab list, scoreboard, boss bar, audio and screen effect |
| `/showcase text` | MiniMessage gradients, literal placeholders, translations, keybinds and a clickable link |
| `/showcase network` | Player and server lists, a private broadcast receipt, service reply, channel, HTTP, pack and a transfer |
| `/showcase world` | Read your position, inventory, nearby entities and the block below you |

Accept the optional gallery resource pack when opening `/showcase maps` to see the artwork in the chest slots. The included ZIP is served locally on a loopback proxy. Declining leaves the standard map icons. For remote players, host the ZIP and supply its URL and SHA-1 in `src/gallery.ts`.

For the guestbook, write on the sign or right-click the temporary book. You can also reply in chat or type `cancel`. Loom restores the original block and inventory view when the form closes.

The Dialogs button opens a native confirmation screen on supported Java 1.21.6 and newer clients. Older clients pick answers in chest menus, then enter a brightness and caption in chat. Close a choice menu or type `cancel` at a prompt to exit the fallback. When opened from the gallery, submitting or cancelling returns you to the gallery.

The guestbook and favorite use `Visitor` and `Exhibit` models. The visitor stores `favoriteId` and loads the exhibit through an explicit include. The menu updates in place. The scene disappears after 30 seconds or on transfer.

The optional HTTP and pack demonstrations use `addons/config/showcase.json`. Set `endpoint` to an operator-defined GET endpoint assigned to `showcase` in the proxy config. Set `packUrl` and `packSha1` to a hosted pack and its 40-character digest. The settings default to empty strings. See the [network guide](../../sdk/NETWORK.md).

The [integration test](../../tools/integration/showcase.cjs) uses the isolated two-server fixture and exercises real client packets.
