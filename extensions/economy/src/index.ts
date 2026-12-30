import { Addon } from "harness";
import "./accounts";
import "./shop";
import "./mail";
import "./auction";
import "./transactions";

@Addon({
  capabilities: ["storage", "events", "network", "ui"],
  pages: [{ id: "transactions", title: "Transactions", permission: "harness.economy.audit" }],
  settings: { version: 1, defaults: { daily: 100 } },
})
export default class Economy {}
