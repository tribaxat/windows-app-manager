import { test } from "node:test";
import assert from "node:assert/strict";
import {
  filterEntries,
  updateSelection,
  toggleInstall,
  catalogRow,
  resolveTheme,
  uninstallJob,
} from "../src/domain.ts";
const pkg = (id) => ({
  key: "catalog:" + id,
  id,
  name: id,
  source: "WinGet",
  version: "",
  next: "2",
  manual: false,
});
const a = pkg("Alpha"),
  b = pkg("Beta");
test("system theme follows Windows and explicit preferences take priority", () => {
  for (const dark of [true, false]) {
    assert.equal(resolveTheme("system", dark), dark ? "dark" : "light");
    assert.equal(resolveTheme("dark", dark), "dark");
    assert.equal(resolveTheme("light", dark), "light");
  }
});
test("removal uses the installed version and cannot enter update selection", () => {
  const row = {
    ...catalogRow({ ...a, version: "1" }),
    token: "item-1",
    eligible: true,
  };
  const target = { source: "WinGet", id: "Alpha", scope: "User", version: "1" };
  const j = uninstallJob(row, target);
  assert.equal(j.action, "Uninstall");
  assert.equal(j.target, "1");
  assert.equal(j.token, "item-1");
  assert.deepEqual(j.removal, target);
  assert.equal(updateSelection([row], new Set())[0].action, "Update");
  assert.equal(updateSelection([row], new Set())[0].removal, undefined);
});
test("catalog choices persist across different searches", () => {
  const list = toggleInstall(toggleInstall([], a), b);
  assert.deepEqual(
    list.map((x) => x.id),
    ["Alpha", "Beta"],
  );
  assert.deepEqual(toggleInstall(list, a), [b]);
});
test("installed results cannot enter an install list", () => {
  const installed = { ...a, version: "1" };
  assert.equal(catalogRow(installed).eligible, false);
  assert.equal(toggleInstall([], installed).length, 0);
});
test("filtered updates include only eligible visible targets", () => {
  const all = [
    catalogRow(a),
    catalogRow(b),
    catalogRow({ ...b, id: "Other", key: "other", manual: true }),
  ];
  assert.equal(updateSelection(all, new Set()).length, 2);
  assert.equal(
    updateSelection(filterEntries(all, "All apps", "alpha", ""), new Set())[0]
      .package.id,
    "Alpha",
  );
  assert.equal(
    updateSelection(
      filterEntries(all, "All apps", "alpha", ""),
      new Set([b.key]),
    ).length,
    0,
  );
});
test("local search covers both source and channel", () => {
  const row = {
    ...catalogRow(a),
    app: { ...a, source: "Standalone", publisher: "Acme" },
  };
  assert.equal(filterEntries([row], "All apps", "acme", "WinGet").length, 1);
  assert.equal(
    filterEntries([row], "All apps", "alpha", "Standalone").length,
    1,
  );
  assert.equal(filterEntries([row], "Unlinked", "", "").length, 0);
});
test("review and update views exclude unrelated entries", () => {
  const rows = [
    catalogRow(a),
    { ...catalogRow(b), attention: true, outdated: true },
  ];
  for (const page of ["Needs attention", "Updates"])
    assert.equal(filterEntries(rows, page, "", "")[0].app.id, "Beta");
});
