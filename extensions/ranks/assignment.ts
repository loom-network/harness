import { Field, Id, Model, ref } from "harness";

@Model("ranks")
export class Rank {
  @Id id!: string;
  @Field({ type: "integer", min: 0, max: 15 }) color!: number;
}

export const ranks = [
  { id: "administrator", color: 12 },
  { id: "moderator", color: 6 },
  { id: "supporter", color: 10 },
];

@Model("assignments")
export class Assignment {
  @Id id!: string;
  @Field(ref(Rank, { required: true })) rankId!: string;
  rank?: Rank | null;
}
