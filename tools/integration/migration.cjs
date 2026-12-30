const { DatabaseSync } = require("node:sqlite");
const { randomUUID } = require("node:crypto");
const { execFileSync } = require("node:child_process");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const { migrate } = require("../migration/odm.cjs");
const { verify } = require("../migration/verify.cjs");

const root = fs.mkdtempSync("build/odm-");
const actor = randomUUID();
const other = randomUUID();
const party = randomUUID();
const expires = Math.floor(Date.now()/1000) + 3600;
const source = root + "/source.sqlite";
const converted = root + "/converted.sqlite";
const base = fs.readFileSync("build/fixture.toml", "utf8").replace("25600","25603");
const exe = process.env.HARNESS_TEST_EXE || "target/release/harness.exe";

function config(name, settings) {
  const path = root + "/" + name + ".toml";
  fs.writeFileSync(path, base + "\n[store]\n" + settings + "\n");
  return path;
}

function cli(path, ...args) {
  return execFileSync(exe, [path, "store", ...args], {encoding:"utf8",timeout:20000});
}

function populate() {
  const db = new DatabaseSync(source);
  const revision = db.prepare("INSERT INTO harness_revisions (namespace,revision) VALUES (?,1)");
  const insert = db.prepare("INSERT INTO harness_records (namespace,record_key,payload) VALUES (?,?,?)");
  function save(owner, key, value, expires = null) {
    insert.run("harness/" + owner, key, JSON.stringify({value,expires}));
  }
  try {
    db.exec("BEGIN");
    for (const name of ["economy","social","waypoints","ranks","quests","optional"]) revision.run("harness/" + name);
    save("economy", "network/balance." + actor, 127);
    save("economy", "network/balance." + other, 45);
    save("economy", "network/lot.abc123", {seller:actor,bidder:other,price:60,cosmetic:"flame", close:expires});
    save("economy", "network/mail." + actor, [{sender:"Beta",body:"Hello"}], expires);
    save("economy", "player/" + actor + "/reward", expires, expires);
    save("economy", "player/" + actor + "/owned.heart", true);
    save("economy", "player/" + actor + "/equipped", "heart");
    save("ranks", "network/rank." + actor, "moderator");
    save("quests", "player/" + actor + "/visited", ["hub","survival"]);
    save("quests", "player/" + actor + "/explorer", true);
    const place = {server:"survival", dimension:"minecraft:overworld",position:[1.25,64,-8]};
    save("waypoints", "player/" + actor + "/waypoint.home", place);
    save("waypoints", "network/waypoint.spawn", place);
    save("social", "@state", {
      players: { [actor]: {name:"Alpha",party,hidden:true,friends:[other],requests:{},blocked:[],invitations:{}},
        [other]: {name:"Beta",party,hidden:false,friends:[actor],requests:{},blocked:[],invitations:{}} },
      parties: { [party]: [actor,other] }, online: {}, destinations:{},groups:{},
    });
    save("optional", "network/custom", {a:1});
    db.exec("COMMIT");
  } finally { db.close(); }
}

async function run() {
  const initial = config("source",'path="source.sqlite"');
  cli(initial,"status");
  populate();
  await migrate(source,converted);
  verify(source,converted);
  const again = root + "/again.sqlite";
  await migrate(converted,again);
  verify(converted,again);
  await assert.rejects(migrate(source,converted));
  if (process.env.HARNESS_TEST_MONGO) {
    const src = config("converted",'path="converted.sqlite"');
    const remote = config("mongo", 'provider="mongodb"\nurl_env="HARNESS_TEST_MONGO"\nnamespace="test_' + randomUUID().replaceAll("-","") + '"');
    const output = config("restored",'path="restored.sqlite"');
    cli(src,"migrate",remote);
    cli(remote,"migrate",output);
    verify(converted,root + "/restored.sqlite");
    console.log("MongoDB round trip preserved every document and index");
  }
}
run().catch(error => { console.error(error.message); process.exitCode = 1; });
