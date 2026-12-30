import { Field, Id, Model, ref, type EventCtx, type MenuCtx } from "harness";
import { panel, type Action } from "./navigation";

@Model("exhibits")
class Exhibit {
  @Id id!: string;
  @Field({ type: "string" }) material!: string;
}

@Model("visitors")
class Visitor {
  @Id id!: string;
  @Field({ type: "integer", min: 0 }) visits = 0;
  @Field(ref(Exhibit)) favoriteId?: string;
  favorite?: Exhibit | null;
  @Field({ type: "string" }) signature?: string;
}

export async function visitor(ctx: EventCtx) {
  const db = ctx.db(Visitor);
  return (
    (await db.findById(ctx.player, { include: { favorite: true } })) ??
    db.create({ id: ctx.player })
  );
}

export async function recordVisit(ctx: EventCtx) {
  const profile = await visitor(ctx);
  profile.visits++;
  ctx.db(Visitor).save(profile);
}

export async function sign(ctx: EventCtx, signature: string) {
  const profile = await visitor(ctx);
  profile.signature = signature;
  ctx.db(Visitor).save(profile);
}

async function choose(ctx: MenuCtx, id: string, material: string) {
  const profile = await visitor(ctx);
  ctx.db(Exhibit).save({ id, material });
  profile.favoriteId = id;
  ctx.db(Visitor).save(profile);
  ctx.notify("success", "collection.saved", { name: id });
  ctx.sender.playSound("block.note_block.pling");
}

export async function items(ctx: EventCtx, back: Action) {
  const profile = await visitor(ctx);
  const head = ctx.network?.players.find((player) => player.id === ctx.player)?.skin;
  panel(
    ctx,
    "items",
    [
      [
        "blade",
        "diamond_sword",
        (click) => choose(click, "blade", "diamond_sword"),
        {
          enchantments: { sharpness: 5, unbreaking: 3 },
          damage: 12,
          glint: true,
        },
      ],
      [
        "compass",
        "compass",
        (click) => choose(click, "compass", "compass"),
        {
          model: 31001,
          data: { exhibit: "compass" },
          glint: true,
        },
      ],
      [
        "helm",
        "golden_helmet",
        (click) => choose(click, "helm", "golden_helmet"),
        {
          unbreakable: true,
          hide_additional_tooltip: true,
          enchantments: { protection: 3 },
        },
      ],
      [
        "head",
        "player_head",
        (click) => choose(click, "head", "player_head"),
        {
          head: head ?? { name: ctx.name, uuid: ctx.player },
        },
      ],
      [
        "stack",
        "amethyst_shard",
        (click) => choose(click, "stack", "amethyst_shard"),
        {
          count: 32,
          glint: true,
        },
      ],
      [
        "profile",
        profile.favorite?.material ?? "book",
        async (click) => {
          const entry = await visitor(click);
          click.notify("info", "collection.profile", {
            count: entry.visits,
            favorite: entry.favorite?.id ?? "—",
            signature: entry.signature ?? "—",
          });
        },
      ],
    ],
    back,
  );
}
