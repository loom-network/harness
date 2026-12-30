# Optional social addon

Build the [Java SDK](../../sdk/java/README.md) first. From the Harness root run

```powershell
../loom/gradlew.bat -p extensions/social check build
```

Copy `build/libs/harness-social-1.0.0.jar` from this project into the proxy's `addons/` directory. Start Harness or reload. The addon uses the [Harness store](../../sdk/STORE.md) for profiles, sessions, parties, destinations and transfers. Profiles reference parties by ID. Changes to related records commit together. Use the addon migration tool before upgrading from a single social state record.

- `/players`, `/msg NAME TEXT`, `/reply TEXT`, `/block NAME`, `/unblock NAME`, `/privacy public|hidden`. The aliases `/tell` and `/w` redirect to `/msg`. Use `/r` for `/reply`.
- `/friend add NAME`, `/friend accept NAME`, `/friend remove NAME`, `/friend list`
- `/party create`, `/party invite NAME`, `/party join LEADER`, `/party leader NAME`, `/party kick NAME`, `/party leave`, `/party disband`, `/party list`
- `/party server TARGET` prepares the same destination for all online members. Invitations expire after five minutes. Membership persists across disconnects. The leader can transfer leadership or leave to advance the next member.

Delivery receipts confirm that the proxy queued the message to the recipient's connection. Hidden players are omitted from non-friends' directory and message suggestions.

Type `/party ` with a trailing space to see the subcommands. `/party invite ` suggests available players, `/party join ` suggests leaders with active invitations and `/party server ` suggests eligible destinations. The same command tree validates execution and supplies completion data.

A transfer uses individual Loom reservations and a shared readiness decision. A refusal or missing member before commitment cancels the group. Required destination packs are offered before releasing any source. The addon records the intended destination for members who still need to arrive after commitment. It is possible to lose a connection during the final Minecraft configuration exchange. Reconnecting retries the recorded destination subject to normal admission checks.
