import { test } from "node:test";
import assert from "node:assert/strict";
import { setTimeout as wait } from "node:timers/promises";
import {
  createSearch,
  prepareInstall,
  resolvePackage,
} from "../src/catalog.ts";
import { catalogRow, filterEntries, toggleInstall } from "../src/domain.ts";

const hit = (id) => ({
  id,
  name: id,
  key: "catalog:" + id,
  source: "WinGet",
  version: "",
  next: "",
  manual: false,
});
const exact = (name) => ({ ...hit(name), next: "12.0", publisher: "Example" });
const local = [
  {
    app: {
      ...hit("Acme.Archive"),
      name: "7-Zip",
      publisher: "İgor",
      source: "Standalone",
    },
    feed: hit("7zip.7zip"),
  },
  { app: { ...hit("example"), name: "Notepad++", source: "Portable" } },
];
test("installed search ignores separators, handles accents, and matches across fields", () => {
  for (const text of [
    "7zip",
    "7-Zip",
    "igor 7 zip",
    "AcmeArchive",
    "winget acme",
    "7ZIP.7ZIP",
  ]) {
    assert.deepEqual(filterEntries(local, "All apps", text, ""), [local[0]]);
  }
  assert.deepEqual(filterEntries(local, "All apps", "notepad++", "Portable"), [
    local[1],
  ]);
  assert.equal(filterEntries(local, "All apps", "7zip", "Portable").length, 0);
});
test("typing debounces lookups and Enter bypasses the timer and cache", async () => {
  const calls = [];
  let state;
  const engine = createSearch(
    async (q) => {
      calls.push(q);
      return [hit(q)];
    },
    (s) => (state = s),
    10,
  );
  engine.request("f");
  assert.equal(state.stage, "idle");
  engine.request("fi");
  engine.request("fire");
  engine.request("firefox");
  await wait(30);
  assert.deepEqual(calls, ["firefox"]);
  assert.equal(state.stage, "done");
  engine.request(" FIREFOX ");
  assert.equal(state.stage, "done");
  engine.request("firefox", true);
  await wait(0);
  assert.equal(calls.length, 2);
  engine.request("chrome");
  engine.reset();
  await wait(25);
  assert.equal(calls.length, 2);
  assert.equal(state.stage, "idle");
});
test("new search wins when old results or errors arrive late", async () => {
  let pending = {},
    state;
  const engine = createSearch(
    (q) => new Promise((resolve, reject) => (pending[q] = { resolve, reject })),
    (s) => (state = s),
  );
  engine.request("old", true);
  engine.request("new", true);
  engine.request("final", true);
  pending.new.resolve([]);
  await wait(0);
  pending.final.resolve([hit("final")]);
  await wait(0);
  pending.old.reject(Error("obsolete"));
  await wait(0);
  assert.equal(state.results[0].id, "final");
  engine.request("clear", true);
  engine.reset();
  pending.clear.resolve([hit("clear")]);
  await wait(0);
  assert.equal(state.stage, "idle");
});
test("errors remain retryable and are distinct from zero matches", async () => {
  let tries = 0,
    state;
  const engine = createSearch(
    async () => {
      if (!tries++) throw Error("offline");
      return [];
    },
    (s) => (state = s),
  );
  engine.request("test", true);
  await wait(0);
  assert.equal(state.stage, "failed");
  engine.request("test", true);
  await wait(0);
  assert.equal(state.stage, "done");
  assert.deepEqual(state.results, []);
});
test("index rows are selectable but review waits for exact versions in order", async () => {
  const items = Array.from({ length: 7 }, (_, i) => hit("Test" + i));
  assert.equal(catalogRow(items[0]).eligible, true);
  assert.deepEqual(toggleInstall([], items[0]), [items[0]]);
  let count = 0,
    peak = 0;
  const result = await prepareInstall(
    items,
    async (id) => {
      peak = Math.max(peak, ++count);
      await wait(id === "Test0" ? 12 : 1);
      count--;
      return [exact(id)];
    },
    () => true,
    () => {},
  );
  assert.equal(peak, 3);
  assert.deepEqual(
    result,
    items.map((p) => exact(p.id)),
  );
});
test("missing, ambiguous, redirected and already installed targets stay out of review", async () => {
  const item = hit("A.App");
  for (const hits of [
    [],
    [exact("B.App")],
    [exact(item.id), exact(item.id)],
    [item],
  ]) {
    await assert.rejects(resolvePackage(item, async () => hits));
  }
  await assert.rejects(
    prepareInstall(
      [item],
      async () => [{ ...exact(item.id), version: "1" }],
      () => true,
      () => {},
    ),
  );
  assert.deepEqual(
    await prepareInstall(
      [item],
      async () => {
        throw Error("should not run");
      },
      () => false,
      () => {},
    ),
    [],
  );
});
