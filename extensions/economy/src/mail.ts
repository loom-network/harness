import { Arg, Command, Run } from "harness";
import type { CommandCtx, Player } from "harness";

import { Mailbox } from "./models";
import { ensureAccount } from "./wallet";
const week = 7 * 86400;

@Command("mail", { description: "help.mail" })
class Inbox {
  @Run
  async run(ctx: CommandCtx) {
    const db = ctx.db(Mailbox);
    const letters = (await db.findById(ctx.player))?.letters ?? [];
    if (!letters.length) {
      ctx.notify("info", "mail.empty");
      return 0;
    }
    for (const letter of letters) {
      ctx.sender.sendMessage(ctx.lang("mail.letter", letter));
    }
    db.delete(ctx.player);
    return letters.length;
  }
}

@Command("mail send", { description: "help.send" })
class SendMail {
  @Arg("target", { type: "player" })
  target!: Player;

  @Arg("message", { type: "greedy" })
  message!: string;

  @Run
  async run(ctx: CommandCtx) {
    const body = this.message.trim();
    if (!this.target.name || !body || body.length > 256) {
      ctx.notify("warning", "mail.invalid");
      return 0;
    }
    const db = ctx.db(Mailbox);
    const inbox = (await db.findById(this.target.id)) ?? db.create({ accountId: this.target.id });
    if (inbox.letters.length >= 10) {
      ctx.notify("warning", "mail.full");
      return 0;
    }
    await ensureAccount(ctx, this.target.id);
    inbox.letters.push({ sender: ctx.name, body });
    db.save(inbox, { ttl: week });
    ctx.notify("success", "mail.sent", { player: this.target.name });
    return 1;
  }
}
