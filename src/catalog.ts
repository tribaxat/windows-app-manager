import type { Pkg } from "./domain";

export type SearchState = {
  stage: "idle" | "waiting" | "searching" | "done" | "failed";
  results: Pkg[];
  error?: string;
};
export const initialSearch: SearchState = { stage: "idle", results: [] };
type FetchPackages = (query: string) => Promise<Pkg[]>;

// Text results are suggestions. Only the separate exact-ID check can prepare an install.
export function createSearch(
  fetch: FetchPackages,
  show: (state: SearchState) => void,
  delay = 350,
) {
  let revision = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const cache = new Map<string, { at: number; rows: Pkg[] }>();
  const pending = new Map<string, Promise<Pkg[]>>();
  let queued: (() => void) | undefined;
  function reset(clearCache = false) {
    clearTimeout(timer);
    queued = undefined;
    revision++;
    if (clearCache) cache.clear();
    show(initialSearch);
  }
  function request(input: string, immediate = false) {
    const term = input.trim();
    if (Array.from(term).length < 2) return reset();
    clearTimeout(timer);
    queued = undefined;
    const id = ++revision;
    const key = term.toLowerCase();
    const saved = cache.get(key);
    if (!immediate && saved && Date.now() - saved.at < 60000) {
      show({ stage: "done", results: saved.rows });
      return;
    }
    const run = async () => {
      if (id !== revision) return;
      show({ stage: "searching", results: [] });
      if (!pending.has(key) && pending.size >= 2) {
        queued = run;
        return;
      }
      try {
        const operation = pending.get(key) ?? fetch(term);
        pending.set(key, operation);
        const rows = await operation;
        if (id !== revision) return;
        if (cache.size >= 24) cache.delete(cache.keys().next().value!);
        cache.set(key, { at: Date.now(), rows });
        show({ stage: "done", results: rows });
      } catch (err) {
        if (id === revision)
          show({ stage: "failed", results: [], error: String(err) });
      } finally {
        pending.delete(key);
        const next = queued;
        queued = undefined;
        next?.();
      }
    };
    if (immediate) {
      void run();
      return;
    }
    show({ stage: "waiting", results: [] });
    timer = setTimeout(run, delay);
  }
  return { request, reset };
}

export async function resolvePackage(
  hit: Pkg,
  lookup: FetchPackages,
): Promise<Pkg> {
  const rows = await lookup(hit.id);
  const p = rows[0];
  if (
    rows.length !== 1 ||
    p.id !== hit.id ||
    p.source !== "WinGet" ||
    p.key !== hit.key ||
    p.name !== hit.name
  ) {
    throw new Error(
      "WinGet could not confirm " +
        hit.id +
        ". Refresh the search and check the package again.",
    );
  }
  if (!p.next && !p.manual)
    throw new Error("No release available for " + hit.id + ".");
  return p;
}

// Avoid starting a checker for every package at once. Preserve the user's order.
export async function prepareInstall(
  items: Pkg[],
  lookup: FetchPackages,
  active: () => boolean,
  progress: (ready: number) => void,
) {
  const resolved: Pkg[] = new Array(items.length);
  let cursor = 0,
    ready = 0,
    failed = false;
  async function fetchNext() {
    while (active() && !failed && cursor < items.length) {
      const i = cursor++;
      try {
        const p = await resolvePackage(items[i], lookup);
        if (!active()) return;
        if (p.version || p.manual || !p.next)
          throw new Error(
            p.name +
              " cannot be installed. Review it and remove it from the list.",
          );
        resolved[i] = p;
        progress(++ready);
      } catch (e) {
        failed = true;
        throw e;
      }
    }
  }
  await Promise.all(
    Array.from({ length: Math.min(3, items.length) }, fetchNext),
  );
  return active() ? resolved : [];
}
