import { Addon } from "harness";
import "./accounts";
import "./shop";
import "./mail";
import "./auction";
import "./ledger";

@Addon({
  capabilities: ["storage", "events", "network", "ui", "services"],
  provides: { "economy.ledger": 1 },
  serviceConsumers: { "economy.ledger": ["dashboard"] },
  dependencies: { optional: ["dashboard"] },
  settings: { version: 1, defaults: { daily: 100 } },
})
export default class Economy {}
