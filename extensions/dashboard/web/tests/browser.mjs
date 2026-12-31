import assert from "node:assert/strict";
import test, { before, after } from "node:test";
import { chromium } from "playwright-core";
import { network } from "./fixture.mjs";

let browser;
before(async () => {
  const executablePath = process.env.HARNESS_TEST_BROWSER;
  browser = await chromium.launch(executablePath ? { executablePath } : { channel: "chrome" });
});
after(async () => {
  await browser?.close();
});

async function harness(t) {
  const setup = network();
  const calls = [],
    errors = [];
  const p = await browser.newPage({ viewport: { width: 1366, height: 880 } });
  t.after(async () => {
    await p.close();
    assert.deepEqual(errors, []);
  });
  p.on("pageerror", (e) => errors.push(e.message));
  p.setDefaultTimeout(12000);
  await p.route("**/*", async (route) => {
    const request = route.request(),
      path = new URL(request.url()).pathname;
    if (path.startsWith("/api/")) {
      const key = decodeURIComponent(path.slice(5)),
        body = request.postDataJSON();
      calls.push(key);
      const answer = await setup.routes[key]?.(body);
      if (answer === undefined) {
        errors.push("Unhandled " + key);
        return route.abort();
      }
      if (answer?.status)
        return route.fulfill({
          status: answer.status,
          json: { message: answer.message, field: answer.field },
        });
      return route.fulfill({ json: answer });
    }
    return route.fulfill({ path: "dist" + (path.includes(".") ? path : "/index.html") });
  });
  const go = (path = "/") => p.goto("http://dashboard.test" + path);
  const button = (name) => p.getByRole("button", { name, exact: true });
  const link = (name) => p.getByRole("link", { name, exact: true });
  const see = (text) => p.getByText(text, { exact: true }).first().waitFor();
  const never = async (text) => assert.equal(await p.getByText(text, { exact: true }).count(), 0);
  return { ...setup, calls, p, go, button, link, see, never };
}

test("public status, temporary permission failure and genuine expiry", async (t) => {
  const { p, manager, routes, base, go, button, link, see, never, calls } = await harness(t);

  await go();
  await see("Network capacity");
  await p.getByRole("button", { name: /Account menu/ }).click();
  await p.getByText("Public status", { exact: true }).click();
  await see("Network status");
  routes.session = () => ({ status: 503, message: "Checking permissions" });
  await link("Back to Harness").click();
  await see("Checking permissions");
  await never("Network capacity");
  routes.session = () => manager;
  await button("Try again").click();
  await see("Network capacity");
  routes.snapshot = () => ({ status: 503, message: "Telemetry delayed" });
  await button("Refresh data").click();
  await see("Telemetry delayed");
  await never("Network capacity");
  routes.snapshot = () => base;
  await see("Network capacity");
  routes.snapshot = () => ({ status: 403, message: "Restricted" });
  await button("Refresh data").click();
  await see("Restricted");
  await never("Network capacity");
  routes.snapshot = () => base;
  await button("Try again").click();
  await see("Network capacity");
  assert.equal(
    calls.some((v) => v === "device"),
    false,
  );
  routes.session = () => null;
  routes.snapshot = () => ({ status: 401, message: "No longer active" });
  await button("Refresh data").click();
  await see("Link this browser");
  await see("TEST-CODE");
  assert.equal(calls.filter((v) => v === "device").length, 1);
  routes.poll = () => ({ status: 503, message: "Retrying" });
  await see("Rechecking approval…");
  assert.equal(calls.filter((key) => key === "device").length, 1);
  routes.poll = () => manager;
  routes.session = () => manager;
  routes.snapshot = () => base;
  await see("Network capacity");
});

test("a real permission denial can be signed out without forced relinking", async (t) => {
  const { routes, go, button, see, never, calls } = await harness(t);
  routes.session = () => ({ status: 403, message: "Access revoked" });
  routes.logout = () => null;
  await go();
  await see("Access revoked");
  await never("Network capacity");
  assert.deepEqual(calls, ["session"]);
  await button("Sign out of this browser").click();
  await see("Link this browser");
});

test("operator workflows, narrow layouts and read-only access", async (t) => {
  const { p, manager, manifest, sessions, go, button, link, see, never } = await harness(t);

  const dialog = () => p.getByRole("dialog");
  const act = async (name) => dialog().getByRole("button", { name, exact: true }).click();
  const wait = () => p.evaluate(() => document.fonts.ready);
  const mobile = async (name) => {
    await p.setViewportSize({ width: 390, height: 844 });
    await wait();

    const overflow = await p.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    assert.equal(overflow, 0, "Mobile overflow on " + name);
    await p.setViewportSize({ width: 1366, height: 880 });
  };
  await go();
  await see("1 active incident");

  await mobile("overview");
  await link("Players").click();
  await p.getByRole("searchbox").fill("Northstar");
  await button("Northstar").click();
  await see("Missing permission.");
  await see("network.kick");
  await see("Succeeded");

  await mobile("inspector");
  await link("Servers").click();
  await button("hub").click();
  await button("Drain server").click();
  await act("Drain hub");
  await act("Done");
  await p.getByLabel("Destination").selectOption("prisons");

  await mobile("maintenance");
  await button("Review batch").click();
  await act("Queue transfers");
  await see("Queued 4 for prisons. 1 remaining.");
  await button("Review batch").click();
  await act("Queue transfers");
  await see("Drained");
  await button("Restart managed Loom").click();
  await act("Restart Loom");
  await see("Loom restarted and is accepting players.");
  await link("Explore regions").click();
  await see("Chunk activity");
  await wait();

  await button("Worker load").click();
  await p.locator("svg g.cursor-pointer").first().locator("rect").first().click();
  await p.locator("table tbody button").first().click();
  await see("minecraft:sheep");
  await mobile("map");
  await link("prisons").click();
  await see("This server hasn’t reported active regions yet.");
  await link("Addons").click();
  await button("social").click();
  await see("social.invite, social.admin");

  await mobile("manager");
  await p.getByLabel("maxPlayers").fill("12");
  await button("Preview changes").click();
  await see("Must be at most 10.");
  await p.getByLabel("maxPlayers").fill("6");
  await button("Preview changes").click();
  await dialog().waitFor();
  assert.equal(manifest.settings.maxPlayers, 4);

  await act("Apply changes");
  await see("Settings applied.");
  assert.equal(manifest.settings.maxPlayers, 6);
  await button("Roll back").click();
  await act("Restore settings");
  await see("Previous settings restored.");
  assert.equal(manifest.settings.maxPlayers, 4);
  await link("Parties").click();
  await see("Social parties");
  await see("Northstar");

  await link("Incidents").click();
  await button("Active (1)").click();
  await button("Low TPS").click();
  await see("TPS fell to 12.3 on hub.");

  await mobile("incidents");
  await link("Audit").click();
  await see("dashboard.manage");
  await link("Browser sessions").click();
  await see("This browser");

  await p.getByRole("button", { name: /Revoke Farrow/ }).click();
  await act("Revoke session");
  await p.getByRole("row", { name: /Farrow/ }).waitFor({ state: "hidden" });
  assert.equal(sessions.length, 1);
  manager.manage = false;
  await go("/audit");
  await see("Manager access is required to view the audit log and browser sessions.");
  await never("Browser sessions");
  await go("/servers");
  await button("hub").click();
  await never("Reopen server");
  await go("/addons");
  await button("social").click();
  await never("Preview changes");
});

test("operator pages remain reachable from the phone navigation", async (t) => {
  const { p, go, see, button } = await harness(t);
  await p.setViewportSize({ width: 320, height: 700 });
  await go();
  await button("More").click();
  await p.getByRole("menuitem", { name: "Incidents" }).click();
  await see("Low TPS");
  assert.equal(await p.evaluate(() => document.documentElement.scrollWidth - window.innerWidth), 0);
});

test("Economy mounts its React transaction view and filters the ledger", async (t) => {
  const { p, go, link, see, never, routes } = await harness(t);
  await go("/addons");
  await link("Transactions").click();
  await see("Largest transaction");
  await see("250 coins");
  await p.getByLabel("Transaction action").selectOption("Daily reward");
  await see("100 coins");
  await see("Northstar");
  await never("Farrow");
  routes.views = () => [];
  await go("/addons?addon=economy&page=transactions");
  await see("This addon page is no longer available.");
});

test("operator saves two-column lines, hover text and advertised counts", async (t) => {
  const { p, go, see, button, routes } = await harness(t);
  await go("/servers");
  await button("Edit server list").click();
  assert.equal(await p.getByLabel("MOTD line 1 left").evaluate((element) => element.tagName), "TEXTAREA");
  assert.ok((await p.getByRole("dialog").boundingBox()).width > 1000);
  await p.getByLabel("MOTD line 1 left").fill("<gold>Harness</gold>");
  await p.getByLabel("MOTD line 1 right").fill("{online}/{max}");
  await p.getByLabel("MOTD line 2 center").fill("{route}");
  await p.getByLabel("Displayed online").fill("17");
  await p.getByLabel("Displayed max").fill("50");
  await button("Add hover line").click();
  await p.getByLabel("Hover line 1 center").fill("<aqua>{total_players}</aqua>");
  const preview = p.getByRole("region", { name: "Minecraft server list preview" });
  await preview.getByRole("img", { name: /^Harness\s+17\/50$/ }).waitFor();
  await preview.getByRole("button", { name: "Player count preview, 17 of 50" }).click();
  await preview.getByRole("img", { name: "7", exact: true }).waitFor();
  assert.deepEqual(routes["server-list"]().settings.motd, []);
  await p.setViewportSize({ width: 390, height: 760 });
  const mobileDialog = await p.getByRole("dialog").boundingBox();
  assert.ok(mobileDialog.width < 390 && mobileDialog.y >= 0 && mobileDialog.y + mobileDialog.height <= 760);
  await button("Save server list").click();
  await see("Server list updated.");
  const { settings } = routes["server-list"]();
  assert.equal(settings.motd.length, 2);
  assert.equal(settings.motd[0].right, "{online}/{max}");
  assert.equal(settings.playerList[0].center, "<aqua>{total_players}</aqua>");
  assert.equal(settings.online, 17);
  assert.equal(settings.max, 50);
});

test("routing drilldown and persisted statistics periods", async (t) => {
  const { p, go, see, link, button } = await harness(t);
  await go("/routing");
  await see("Routing diagnostics");
  await link("1769648a").click();
  await see("Candidate servers");
  await see("At capacity · Tier 1");
  await button("Show recent traces").click();
  await p.getByLabel("Routing reference").fill("invalid");
  await button("Open trace").click();
  await see("Enter a valid routing reference.");
  await link("Statistics").click();
  await see("Proxy statistics");
  await see("Highest sampled p95");
  await Promise.all([
    p.waitForResponse((response) => response.url().endsWith("/api/statistics/24h")),
    link("Last 24 hours").click(),
  ]);
  await see("0 completed local waits");
  assert.match(p.url(), /range=24h/);
});
