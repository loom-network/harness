export function network() {
  const now = Date.now();
  const manager = {
    id: "ffb60cad-8bb1-4957-9a6d-5b3ca51cccf2",
    manage: true,
    name: "Oracle",
    expiresAt: now + 86400000,
  };
  const base = {
    time: now,
    revision: 17,
    lobby: "hub",
    draining: false,
    servers: [],
    players: [],
    addons: [],
    history: [],
  };
  const routes = {
    session: () => manager,
    preview: () => base,
    snapshot: () => base,
    device: () => ({ code: "TEST-CODE", expiresAt: now + 300000, secret: "T".repeat(64) }),
    poll: () => null,
  };

  const server = {
    id: "hub",
    ready: true,
    draining: false,
    players: 5,
    capacity: 150,
    reserved: 0,
    tps: 20,
    mspt: 9,
    p95: 15,
    workers: 8,
    queue: 0,
    overloaded: 0,
  };
  const samplePlayer = {
    ...manager,
    server: "hub",
    region: 1,
    queue: 0,
    lastSeen: now,
    online: true,
  };
  const offline = {
    ...samplePlayer,
    online: false,
    id: "eb33f224-9652-4439-9941-271273bb9554",
    name: "Northstar",
    server: "prisons",
    lastSeen: now - 524000,
  };
  const addon = { name: "social", calls: 5421, failed: 0, avgUs: 73, maxUs: 12000 };
  const trace = {
    traceId: "1769648a-1d89-4105-81a9-77be36e2ab01", time: now - 2000, kind: "switch",
    source: "hub", destination: "", protocol: 767, success: false, elapsedMs: 18,
  };
  routes.routing = () => [trace];
  routes["routing/" + trace.traceId] = () => ({
    ...trace, revision: base.revision, requested: "prisons", routes: ["prisons"],
    stages: [{ name: "routing", ms: 18 }], candidates: [{ server: "prisons", tier: 0, eligibility: "full" }],
    attempts: [], recoveredFrom: null, omittedEvents: 0,
  });
  for (const [range, step] of [["1h", 60000], ["24h", 300000]]) {
    const volume = { success: 3, failure: 1, buckets: [1, 4, 4] };
    routes["statistics/" + range] = () => ({
      time: now, range, step, peak: server.players, boundsMs: [10, 25],
      totals: { login: volume, transfer: volume, queue: [0, 0, 0], addonTimeouts: 1 },
      failures: [{ protocol: 767, server: "prisons", count: 1 }],
      servers: [{ id: server.id, peak: server.players, tps: 20, mspt: 9, p95: 15 }], points: [],
    });
  }
  const manifest = {
    name: "social",
    commands: ["party", "social message"],
    permissions: ["social.invite", "social.admin"],
    requires: [],
    provides: ["friends"],
    dependencies: ["economy"],
    settings: { maxPlayers: 4, inviteOnly: true, motd: "Hello", channels: ["general"] },
    editable: ["maxPlayers", "inviteOnly", "motd", "channels"],
    revision: 5,
    rollbackAvailable: false,
  };
  const incident = {
    id: "observed",
    time: now,
    kind: "tps",
    server: "hub",
    player: "Oracle",
    detail: "TPS fell below 18 for 15 seconds.",
    resolvedAt: null,
    events: [
      { time: now, detail: "TPS fell to 12.3 on hub." },
      { time: now + 12000, detail: "Players moved to prisons." },
    ],
  };
  base.servers = [server, { ...server, id: "prisons", players: 2, mspt: 18, p95: 28 }];
  base.players = [samplePlayer];
  base.addons = [addon, { ...addon, name: "economy", failed: 1 }, { ...addon, name: "quests" }];
  const sessions = [
    {
      id: "02913092-ebbb-4dd8-b156-72395acfc19f",
      name: "Oracle",
      createdAt: now - 52000,
      expiresAt: now + 300000,
      current: true,
    },
    {
      id: "02913092-ebbb-4dd8-b156-72395acfc180",
      name: "Farrow",
      createdAt: now - 252000,
      expiresAt: now + 300000,
      current: false,
    },
  ];
  const regions = Array.from({ length: 8 }, (_, i) => ({
    id: "R-" + (i + 1),
    dimension: "minecraft:overworld",
    mspt: [4.5, 9, 27, 2.2, 7, 34, 57, 14][i],
    workerMs: i * 1.6,
    workers: 8,
    entities: 90,
    players: [1, 0, 2, 0, 1, 0, 1, 0][i],
    chunkCount: 30,
    chunks: Array.from({ length: 24 }, (_, j) => ({
      x: (i % 4) * 6 + (j % 6) - 12,
      z: Math.floor(i / 4) * 4 + Math.floor(j / 6) - 4,
      entities: 20 - (j % 12),
      players: j % 2,
      types: { "minecraft:sheep": 10, "minecraft:creeper": 2 },
    })),
  }));
  routes.players = () => [samplePlayer, offline];
  routes["inspect/" + offline.id] = () => ({
    operator: false,
    permissions: ["social.invite", "economy.home"],
    online: false,
    server: offline.server,
    transfers: [
      {
        time: now - 65222,
        traceId: trace.traceId,
        kind: "transfer",
        source: "hub",
        destination: "prisons",
        success: true,
        elapsedMs: 18,
      },
    ],
    denials: [
      {
        time: now - 61000,
        command: "kick",
        reason: "Missing permission.",
        permission: "network.kick",
        server: "prisons",
      },
    ],
  });
  routes["regions/hub"] = () => ({ server: "hub", time: now, regions });
  routes["regions/prisons"] = () => ({ server: "prisons", time: now, regions: [] });
  const boot = "b8fc95a3-907a-4ab3-bc87-6810b9415d78";
  routes["maintenance/hub"] = () => ({ ...server, boot, managed: true });
  let listing = { revision: base.revision, settings: { motd: [], playerList: [], online: null, max: null } };
  routes["server-list/preview"] = (body) => {
    const online = body.settings.online ?? 7;
    const max = body.settings.max ?? 40;
    const span = (text, pixels) => ({ text, pixels, color: "gold", bold: false, italic: false,
      underlined: false, strikethrough: false, obfuscated: false });
    const runs = (line, width) => {
      let end = 0;
      return Object.values(line).flatMap((value, index) => {
        if (!value) return [];
        const text = value.replace(/<[^>]+>/g, "").replace("{online}", online).replace("{max}", max)
          .replace("{route}", "hub").replace("{total_players}", "7");
        const pixels = text.length * 6;
        const gap = Math.max(0, Math.round((width - pixels) * index / 2) - end);
        end += pixels + gap;
        return [span(" ".repeat(Math.round(gap / 4)), gap), span(text, pixels)];
      });
    };
    return { online, max, motdWidth: 271, sampleWidth: 120,
      motd: body.settings.motd.map((line) => runs(line, 271)),
      sample: body.settings.playerList.map((line) => runs(line, 120)) };
  };
  routes["server-list"] = (body) => {
    if (body) listing = { revision: listing.revision + 1, settings: body.settings };
    return listing;
  };
  routes.action = (body) => {
    if (body.type === "drain") server.draining = true;
    if (body.type === "reopen") server.draining = false;
    if (body.type === "evacuate") {
      server.players -= body.limit;
      return { queued: body.limit, remaining: server.players };
    }
    if (body.type === "restart-managed") {
      if (body.boot !== boot || !server.draining || server.players > 0) {
        return { status: 400, message: "Review server status." };
      }
      server.draining = false;
      return { boot: "2492bf6d-a71b-4306-9eb2-684012e328f9" };
    }
    return null;
  };
  routes.addons = () => [manifest];
  routes.pages = () => [
    { addon: "social", id: "parties", title: "Parties" },
    { addon: "quests", id: "completion", title: "Completion" },
  ];
  routes.views = () => [{ addon: "economy", id: "transactions", title: "Transactions", kind: "react" }];
  routes["views/economy/transactions"] = () => ({
    transactions: [
      { id: "one", time: now, sender: "Treasury", recipient: "Northstar", action: "Daily reward", amount: 100 },
      { id: "two", time: now - 1000, sender: "Oracle", recipient: "Farrow", action: "Payment", amount: 250 },
    ],
  });
  routes["pages/social/parties"] = () => ({
    title: "Social parties",
    columns: ["Party", "Leader", "Players", "Invite only"],
    rows: [
      ["First", "Northstar", 3, true],
      ["Blades", "Farrow", 2, false],
    ],
  });
  routes.settings = (body) => {
    if (body.changes.maxPlayers > 10)
      return { status: 422, message: "Must be at most 10.", field: "maxPlayers" };
    const before = { ...manifest.settings },
      after = { ...before, ...body.changes };
    if (body.apply) {
      manifest.settings = after;
      manifest.revision++;
      manifest.rollbackAvailable = true;
    }
    return { before, after, revision: manifest.revision };
  };
  routes.rollback = () => {
    manifest.settings.maxPlayers = 4;
    manifest.revision++;
    manifest.rollbackAvailable = false;
    return null;
  };
  routes.incidents = () => [
    incident,
    {
      ...incident,
      id: "history",
      kind: "transfer",
      server: "prisons",
      player: "Northstar",
      resolvedAt: now + 10000,
    },
  ];
  routes.sessions = () => sessions;
  routes.revoke = (body) => {
    sessions.splice(
      sessions.findIndex((s) => s.id === body.id),
      1,
    );
    return null;
  };
  routes.audit = () => [
    {
      time: now,
      actor: "Oracle",
      permission: "dashboard.manage",
      action: "Drain server",
      target: "hub",
      success: true,
    },
  ];

  return { base, manager, routes, manifest, sessions };
}
