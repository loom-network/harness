import { Field, Id, Model, ref } from "harness";

@Model("accounts")
export class Account {
  @Id id!: string;
  @Field({ type: "integer", min: 0, max: 1_000_000_000 }) balance = 0;
}

@Model("rewards")
export class Reward {
  @Id @Field(ref(Account)) accountId!: string;
  account?: Account | null;
  @Field({ type: "integer" }) next!: number;
}

@Model("inventories")
export class Inventory {
  @Id @Field(ref(Account)) accountId!: string;
  account?: Account | null;
  @Field({ type: "array" }) owned: string[] = [];
  @Field({ type: "string" }) equipped?: string;
}

@Model("mailboxes")
export class Mailbox {
  @Id @Field(ref(Account)) accountId!: string;
  account?: Account | null;
  @Field({ type: "array", max: 10 }) letters: { sender: string; body: string }[] = [];
}

@Model("lots")
export class Lot {
  @Id id!: string;
  @Field(ref(Account, { required: true })) sellerId!: string;
  seller?: Account | null;
  @Field({ type: "string", required: true }) cosmetic!: string;
  @Field({ type: "integer" }) close!: number;
  @Field({ type: "integer", min: 1 }) price!: number;
  @Field(ref(Account)) bidderId?: string;
  bidder?: Account | null;
}
