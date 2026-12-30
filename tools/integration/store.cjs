const { spawn, execFileSync } = require("node:child_process");
const { once } = require("node:events");
const fs = require("node:fs");
const assert = require("node:assert/strict");
const { connect, waitFor, command } = require("./client.cjs");
const { records } = require("./database.cjs");

const dir = fs.mkdtempSync("build/store-");
const exe = process.env.HARNESS_TEST_EXE || "target/debug/harness.exe";
const base = fs.readFileSync("build/fixture.toml", "utf8").replace("25600", "25603");
const path = dir + "/harness.toml";

function cli(config, ...args) {
  return execFileSync(exe, [config, "store", ...args], { encoding: "utf8", timeout: 20000 });
}

function addon(name, node) {
  const root = dir + "/addons/" + name;
  fs.mkdirSync(root, { recursive: true });
  const source = `
    import {Addon, Model, Id, Field, Index, Unique, Command, Run, ref} from "harness";
    ${node ? 'import {basename} from "node:path";' : ""}
    @Model("teams")
    class Team {
      @Id id!: string;
      @Field({type:"string"}) label!: string;
      caption() { return this.label.toUpperCase(); }
    }
    @Model("profiles")
    class Profile {
      @Id id!: string;
      @Unique @Field({type:"string", required:true}) name!: string;
      @Index @Field({type:"integer", min:0}) level = 0;
      @Field({type:"string"}) title = "Élite";
      @Field(ref(Team)) teamId = "blue";
      team?: Team;
      greeting() { return this.name + " " + this.level + " " + this.title; }
    }
    @Command("${name}")
    class ProfileCommand {
      @Run async run(ctx) {
        const db = ctx.db(Profile);
        const name = ${node ? "basename(ctx.name)" : "ctx.name"};
        const existing = await db.findById(ctx.player);
        const profile = existing ?? db.create({id:ctx.player, name});
        profile.level++;
        if (!existing) ctx.db(Team).insert(ctx.db(Team).create({id:"blue",label:"sky"}));
        db.save(profile);
        ctx.ui.notice(profile.greeting());
      }
    }
    @Command("${name} search")
    class Search {
      @Run async run(ctx) {
        const db = ctx.db(Profile);
        const [exact, included] = await Promise.all([
          db.findOne({name:ctx.name}, {include:{team:true}}),
          db.findById(ctx.player, {include:{team:true}}),
        ]);
        if (exact.team.caption() !== "SKY") throw new Error("Missing relation");
        if (included.team.id !== "blue") throw new Error("Missing ID");
        db.save(exact);
        const matches = await db.find({level:{$gte:1}}, {sort:"level",descending:true,limit:5});
        const count = await db.count({level:exact.level});
        ctx.ui.notice(exact.greeting() + " " + matches.length + " " + count);
      }
    }
    @Command("${name} duplicate")
    class Duplicate {
      @Run run(ctx) {
        const db = ctx.db(Profile);
        db.insert(db.create({id:"second",name:ctx.name}));
        ctx.store("player").set("rollback",true);
        ctx.ui.notice("unexpected success");
      }
    }
    @Addon({capabilities:["storage","ui"]})
    export default class Profiles {}
  `;
  const script = name === "jsprofile";
  const code = script
    ? source.replaceAll(/!: string;/g, ";").replace("team?: Team;", "team;")
    : source;
  fs.writeFileSync(root + (script ? "/index.js" : "/index.ts"), code);
}

async function play(config, level) {
  const env = { ...process.env };
  if (env.LOOM_STRESS_JAVA) env.HARNESS_JAVA = env.LOOM_STRESS_JAVA;
  const proxy = spawn(exe, [config], { env, stdio: ["pipe", "pipe", "pipe"] });
  let client;
  try {
    const ready = new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("Proxy startup timeout")), 15000);
      proxy.stderr.on("data", (data) => {
        const line = data.toString();
        if (line.includes("Harness listening")) {
          clearTimeout(timer);
          resolve();
        } else console.error(line);
      });
      proxy.on("exit", (code) => {
        clearTimeout(timer);
        reject(new Error("Proxy exited " + code));
      });
    });
    await ready;
    client = connect("ModelUser", "hub.test", 25603);
    await waitFor(client, "Connected to hub");
    await command(client, "visit", "Visit " + level);
    for (const name of ["model", "nodeprofile", "jsprofile"]) {
      await command(client, name, "ModelUser " + level + " Élite");
      await command(client, name + " search", "ModelUser " + level + " Élite 1 1");
      await command(client, name + " duplicate", "temporarily unavailable");
    }
    client.end();
    const stopped = once(proxy, "exit", { signal: AbortSignal.timeout(15000) });
    proxy.stdin.write("stop\n");
    assert.equal((await stopped)[0], 0);
  } finally {
    client?.end();
    if (proxy.exitCode === null) proxy.kill();
    proxy.stdin.end();
  }
}

function remote(provider, env) {
  const namespace = "test_" + require("node:crypto").randomUUID().replaceAll("-", "");
  const target = dir + "/" + provider + ".toml";
  fs.writeFileSync(
    target,
    base +
      '\n[store]\nnamespace="' +
      namespace +
      '"\nprovider="' +
      provider +
      '"\nurl_env="' +
      env +
      '"\n',
  );
  return target;
}

async function run() {
  fs.writeFileSync(path, base);
  addon("model", false);
  addon("nodeprofile", true);
  addon("jsprofile", false);
  fs.copyFileSync("sdk/java/host/build/libs/example-addon.jar", dir + "/addons/example.jar");
  fs.mkdirSync(dir + "/addons/data");
  fs.writeFileSync(
    dir + "/addons/data/model.json",
    JSON.stringify({
      legacy: true,
      _harness_store: { "network/old": { value: 42, expires: null } },
    }),
  );
  assert.match(cli(path, "import"), /Imported 1/);
  assert.match(cli(path, "import"), /Imported 0/);
  await play(path, 1);
  const original = records(dir, "model");
  assert.equal(original["network/old"].value, 42);
  assert.equal(original["@state"].value.legacy, true);
  assert.ok(!Object.keys(original).some((key) => key.endsWith("/rollback")));
  assert.ok(Object.keys(original).some((key) => key.startsWith("index/profiles/name/")));
  const profile =
    original[Object.keys(original).find((key) => key.startsWith("document/profiles/"))].value;
  assert.equal(profile.teamId, "blue");
  assert.equal(profile.team, undefined);
  await play(path, 2);
  const target = dir + "/target.toml";
  fs.writeFileSync(target, base + '\n[store]\npath="other.sqlite"\n');
  assert.match(cli(path, "migrate", target), /Copied and verified/);
  assert.match(cli(path, "migrate", target), /Copied and verified/);
  await play(target, 3);
  assert.throws(() => cli(path, "migrate", target), /conflicting records/);
  if (process.env.HARNESS_TEST_MONGO && process.env.HARNESS_TEST_POSTGRES) {
    const mongo = remote("mongodb", "HARNESS_TEST_MONGO");
    const postgres = remote("postgresql", "HARNESS_TEST_POSTGRES");
    cli(target, "migrate", mongo);
    await play(mongo, 4);
    cli(mongo, "migrate", postgres);
    await play(postgres, 5);
    console.log("MongoDB to PostgreSQL switch passed without addon changes");
  }
  for (const provider of [
    "mysql",
    "mariadb",
    "tidb",
    "cockroachdb",
    "redis",
    "valkey",
    "sqlserver",
    "db2",
    "oracle",
    "odbc",
  ]) {
    const variable = "HARNESS_TEST_" + provider.toUpperCase();
    if (!process.env[variable]) continue;
    const destination = remote(provider, variable);
    cli(target, "migrate", destination);
    await play(destination, 4);
    console.log(provider + " migration and model checks passed");
  }
  console.log("Legacy import, typed models, index queries, rollback, restart and migration passed");
}
run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
