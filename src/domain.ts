export const pages = [
  "All apps",
  "Updates",
  "Needs attention",
  "Unlinked",
  "Find apps",
  "Notifications",
  "Activity",
  "Settings",
] as const;
export type Page = (typeof pages)[number];
export type Theme = "system" | "light" | "dark";
export function resolveTheme(theme: Theme, dark: boolean) {
  return theme === "system" ? (dark ? "dark" : "light") : theme;
}
export type Removal = {
  source: string;
  id: string;
  scope: string;
  version: string;
};
export type Pkg = {
  key: string;
  source: string;
  id: string;
  name: string;
  version: string;
  next: string;
  scope: string;
  path: string;
  publisher: string;
  arch: string;
  codes: string[];
  url: string;
  digest: string;
  note: string;
  stale: boolean;
  held: boolean;
  manual: boolean;
};
export type Entry = {
  app: Pkg;
  feed: Pkg | null;
  status: string;
  next: string;
  token: string;
  reason: string;
  eligible: boolean;
  ignored: boolean;
  outdated: boolean;
  attention: boolean;
};
export type Rule = { source: string; target: string; asset: string };
export type Prefs = {
  folders: string[];
  files: string[];
  links: Record<string, Rule>;
  ignored: string[];
};
export type Notice = {
  id: string;
  time: number;
  key: string;
  name: string;
  message: string;
  read: boolean;
};
export type Report = {
  source: string;
  error: string;
  count: number;
  time: number;
  ms: number;
};
export type Backup = {
  key: string;
  exe: string;
  copy: string;
  version: string;
  digest: string;
  replacement: string;
};
export type Job = {
  action: "Install" | "Update" | "Restore" | "Uninstall";
  removal?: Removal | null;
  package: Pkg;
  target: string;
  token: string;
};
export type Activity = {
  id: string;
  time: number;
  action: string;
  name: string;
  key: string;
  state: string;
  detail: string;
  request: Job | null;
};
export type Snapshot = {
  entries: Entry[];
  removals: Record<string, Removal>;
  reports: Report[];
  checked: number;
  settings: Prefs;
};
export type Dashboard = Snapshot & {
  theme: Theme;
  notices: Notice[];
  history: Activity[];
  backups: Backup[];
  root: string;
  recovery: string;
  smoke: boolean;
  smokeSearch: boolean;
};
export const empty: Dashboard = {
  theme: "system",
  removals: {},
  entries: [],
  reports: [],
  checked: 0,
  settings: { files: [], folders: [], links: {}, ignored: [] },
  notices: [],
  history: [],
  backups: [],
  root: "",
  recovery: "",
  smoke: false,
  smokeSearch: false,
};
// Keep '+' and '#' meaningful for names like Notepad++ and C#.
function normalized(value: string) {
  return value.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase();
}
function compact(value: string) {
  return value.replace(/[\s./_\\-]+/g, "");
}
const index = new WeakMap<Entry, string>();
function searchText(r: Entry) {
  const cached = index.get(r);
  if (cached !== undefined) return cached;
  const terms = [
    r.app.name,
    r.app.publisher,
    r.app.id,
    r.app.path,
    r.app.source,
    r.feed?.source,
    r.feed?.id,
    r.app.scope,
  ]
    .filter((v): v is string => !!v)
    .map(normalized);
  const text = [...terms, ...terms.map(compact)].join("\n");
  index.set(r, text);
  return text;
}
export function filterEntries(
  all: Entry[],
  page: Page,
  query: string,
  source: string,
) {
  const q = normalized(query.trim());
  const tokens = q.split(/\s+/).map((s) => compact(s) || s);
  return all.filter((r) => {
    if (
      (page === "Updates" && !r.outdated) ||
      (page === "Needs attention" && !r.attention) ||
      (page === "Unlinked" && r.feed)
    )
      return false;
    if (source && source !== r.app.source && source !== r.feed?.source)
      return false;
    if (!q) return true;
    const text = searchText(r);
    return tokens.every((word) => text.includes(word));
  });
}
export function updateSelection(entries: Entry[], keys: Set<string>) {
  return entries
    .filter((e) => e.eligible && (!keys.size || keys.has(e.app.key)))
    .map(updateJob);
}
export const updateJob = (r: Entry): Job => ({
  action: "Update",
  package: r.app,
  target: r.next,
  token: r.token,
});
export const installJob = (p: Pkg): Job => ({
  action: "Install",
  package: p,
  target: p.next,
  token: "",
});
export const restoreJob = (p: Pkg, b: Backup): Job => ({
  action: "Restore",
  package: p,
  target: b.version,
  token: b.digest,
});
export const uninstallJob = (row: Entry, removal: Removal): Job => ({
  action: "Uninstall",
  package: row.app,
  target: row.app.version,
  token: row.token,
  removal,
});
function canSelect(item: Pkg) {
  return (
    item.source === "WinGet" &&
    item.key === "catalog:" + item.id &&
    !item.version &&
    !item.manual
  );
}
export function toggleInstall(list: Pkg[], item: Pkg) {
  if (!canSelect(item)) return list;
  const other = list.filter(
    (p) =>
      p.id.toLowerCase() !== item.id.toLowerCase() || p.source !== item.source,
  );
  return other.length === list.length ? [...other, item] : other;
}
export function catalogRow(p: Pkg): Entry {
  return {
    app: p,
    feed: p,
    status: p.version ? "Installed" : p.manual ? "Review" : "Available",
    next: p.next,
    eligible: canSelect(p),
    reason: p.note,
    ignored: false,
    attention: false,
    outdated: false,
    token: "",
  };
}
export function route(r: Entry) {
  return r.feed && r.feed.source !== r.app.source
    ? r.app.source + " → " + r.feed.source
    : r.app.source;
}
export function stamp(t: number) {
  return t
    ? new Date(t).toLocaleString("en-US", {
        month: "short",
        day: "numeric",
        hour: "numeric",
        minute: "2-digit",
      })
    : "Never checked";
}
