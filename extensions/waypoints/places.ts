import { Field, Id, Model, Index } from "harness";
import type { SuggestionCtx } from "harness";

export type Scope = "player" | "network";

@Model("places")
export class Place {
  @Id id!: string;
  @Index @Field({ type: "string" }) owner!: string;
  @Field({ type: "string" }) name!: string;
  @Field({ type: "string" }) server!: string;
  @Field({ type: "string" }) dimension!: string;
  @Field({ type: "array" }) position!: [number, number, number];
}

export function owner(scope: Scope, player: string) {
  return scope === "player" ? player : "network";
}

export function key(scope: Scope, player: string, name: string) {
  return owner(scope, player) + "." + name.toLowerCase();
}

export function names(scope: Scope) {
  return async (_: string, ctx: SuggestionCtx) => {
    const places = await ctx.db(Place).find({ owner: owner(scope, ctx.player) }, { limit: 256 });
    return places.map((place) => place.name);
  };
}
