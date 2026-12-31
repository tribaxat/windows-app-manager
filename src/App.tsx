import { useEffect, useMemo, useRef, useState } from "react";
import { version } from "../package.json";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AppWindow,
  ArrowUpCircle,
  AlertTriangle,
  Link2Off,
  Search,
  History,
  Settings2,
  Bell,
  RefreshCw,
  Download,
  FolderPlus,
  FilePlus2,
  X,
  CheckCircle2,
  Clock3,
  ShieldCheck,
  ArrowRight,
  PackageOpen,
  PackagePlus,
  Check,
  ChevronDown,
  OctagonPause,
  Trash2,
  Monitor,
  Sun,
  Moon,
  ExternalLink,
} from "lucide-react";
import {
  empty,
  pages,
  filterEntries,
  catalogRow,
  updateSelection,
  toggleInstall,
  installJob,
  stamp,
  type Theme,
  resolveTheme,
  type Page,
  type Entry,
  type Pkg,
  type Job,
  type Activity,
  type Dashboard,
  type Rule,
  type Snapshot,
} from "./domain";
import { Detail, Mark, Review, Table, Tag } from "./components";
import {
  createSearch,
  initialSearch,
  resolvePackage,
  prepareInstall,
} from "./catalog";
import "./style.css";

const icons = [
  AppWindow,
  ArrowUpCircle,
  AlertTriangle,
  Link2Off,
  Search,
  Bell,
  History,
  Settings2,
];
const sources = [
  "Standalone",
  "WinGet",
  "Microsoft Store",
  "AppX",
  "Portable",
  "Chocolatey",
  "Scoop",
  "npm",
  "GitHub",
  "Website",
];
const lookup = (query: string) =>
  invoke<Pkg[]>("search", { query, exact: true });
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

function App() {
  const [data, setData] = useState<Dashboard>(empty);
  const [page, setPage] = useState<Page>("All apps");
  const [q, query] = useState(""),
    [source, setSource] = useState(""),
    [selected, select] = useState(new Set<string>());
  const [basket, setBasket] = useState<Pkg[]>([]);
  const [catalog, setCatalog] = useState(initialSearch);
  const searchController = useMemo(
    () =>
      createSearch(
        (term) => invoke<Pkg[]>("search", { query: term, exact: false }),
        setCatalog,
      ),
    [],
  );
  const [resolving, setResolving] = useState("");
  const resolution = useRef(0);
  const searching = catalog.stage === "searching";
  const results = catalog.results;
  const [detail, inspect] = useState<Entry | null>(null),
    [review, setReview] = useState<Job[]>([]);
  const [busy, setBusy] = useState(""),
    [message, setMessage] = useState(""),
    [error, setError] = useState(""),
    [progress, setProgress] = useState(0);
  const [daily, setDaily] = useState<boolean | null>(null),
    [stopping, setStopping] = useState(false);
  const [loaded, ready] = useState(false),
    [activeJob, setJob] = useState<Activity | null>(null);
  const [changingTheme, setChangingTheme] = useState(false);
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const paint = () => {
      document.documentElement.dataset.theme = resolveTheme(
        data.theme,
        media.matches,
      );
    };
    paint();
    media.addEventListener("change", paint);
    return () => media.removeEventListener("change", paint);
  }, [data.theme]);
  async function changeTheme(theme: Theme) {
    if (changingTheme || theme === data.theme) return;
    setChangingTheme(true);
    try {
      await invoke("change_theme", { theme });
      setData((d) => ({ ...d, theme }));
    } catch (e) {
      setError(String(e));
    } finally {
      setChangingTheme(false);
    }
  }
  function installedApps(name: string) {
    inspect(null);
    work("Opening Windows Settings", async () => {
      await invoke("installed_apps");
      setMessage(
        "Find " +
          name +
          " in Installed apps. After uninstalling, choose Check now.",
      );
    });
  }
  const search = useRef<HTMLInputElement>(null),
    running = useRef(false),
    readCount = useRef(0),
    view = useRef<HTMLDivElement>(null);
  const isFind = page === "Find apps",
    isList = pages.indexOf(page) < 4;
  const unread = data.notices.filter((n) => !n.read).length;
  const counts = [
    data.entries.length,
    data.entries.filter((e) => e.outdated).length,
    data.entries.filter((e) => e.attention).length,
    data.entries.filter((e) => !e.feed).length,
    0,
    unread,
    0,
    0,
  ];
  const shown = useMemo(
    () =>
      isFind
        ? results.map(catalogRow)
        : filterEntries(data.entries, page, q, source),
    [data.entries, page, q, source, results, isFind],
  );
  const updateJobs = updateSelection(shown, selected);
  const chosen = isFind ? new Set(basket.map((p) => p.key)) : selected;
  const failed = data.reports.filter((s) => s.error).length;
  function cancelResolution() {
    resolution.current++;
    setResolving("");
  }
  async function openResult(row: Entry) {
    if (!isFind) {
      inspect(row);
      return;
    }
    const id = ++resolution.current;
    setError("");
    setResolving("Loading release details for " + row.app.name + "…");
    try {
      const full = await resolvePackage(row.app, lookup);
      if (id === resolution.current) inspect(catalogRow(full));
    } catch (e) {
      if (id === resolution.current) setError(String(e));
    } finally {
      if (id === resolution.current) setResolving("");
    }
  }
  async function reviewInstallations() {
    const id = ++resolution.current;
    const active = () => id === resolution.current;
    const progress = (n: number) => {
      if (active())
        setResolving("Checking selected packages · " + n + "/" + basket.length);
    };
    setError("");
    progress(0);
    try {
      const full = await prepareInstall(basket, lookup, active, progress);
      if (active()) reviewItems(full.map(installJob));
    } catch (e) {
      if (active()) setError(String(e));
    } finally {
      if (active()) cancelResolution();
    }
  }
  function changeQuery(value: string) {
    query(value);
    select(new Set());
    view.current?.scrollTo(0, 0);
    if (isFind) {
      setError("");
      cancelResolution();
      searchController.request(value);
    }
  }
  const reload = async () => {
    const snapshot = await invoke<Dashboard>("dashboard");
    setData(snapshot);
    ready(true);
    select(new Set());
    return snapshot;
  };
  function go(p: Page) {
    setPage(p);
    query("");
    setSource("");
    select(new Set());
    cancelResolution();
    searchController.reset();
    inspect(null);
    if (!running.current) {
      setMessage("");
      setError("");
    }
    view.current?.scrollTo(0, 0);
  }
  async function work(title: string, op: () => Promise<void>) {
    if (running.current) return;
    running.current = true;
    setBusy(title);
    setMessage("");
    setError("");
    setProgress(0);
    readCount.current = 0;
    try {
      await op();
    } catch (e) {
      setError(String(e));
    } finally {
      running.current = false;
      setBusy("");
      setJob(null);
    }
  }
  async function doScan() {
    await invoke("check");
    const fresh = await reload();
    setMessage(
      "Check complete · " +
        fresh.entries.filter((e) => e.eligible).length +
        " ready to update",
    );
  }
  const check = () => work("Checking sources", doScan);
  useEffect(() => {
    let active = true;
    const listeners = [
      listen<{ source: string; partial?: Snapshot }>(
        "source-read",
        ({ payload }) => {
          setProgress(++readCount.current);
          setMessage(payload.source);
          if (payload.partial) setData((d) => ({ ...d, ...payload.partial }));
        },
      ),
      listen<Activity>("job", ({ payload }) => {
        setJob(payload);
        setMessage(payload.name + " · " + payload.state);
        setData((d) => ({
          ...d,
          history: [payload, ...d.history.filter((a) => a.id !== payload.id)],
        }));
      }),
      listen("queue-active", () =>
        setError(
          "Wait for the active installer to finish. You can stop the rest of the queue.",
        ),
      ),
    ];
    async function init() {
      await Promise.all(listeners);
      if (!active) return;
      const d = await reload();
      invoke<boolean>("schedule_status")
        .then(setDaily)
        .catch(() => setDaily(null));
      if (d.smoke) {
        const summary: string[] = [];
        const typeSearch = (value: string) => {
          const input = search.current!;
          Object.getOwnPropertyDescriptor(
            HTMLInputElement.prototype,
            "value",
          )!.set!.call(input, value);
          input.dispatchEvent(new Event("input", { bubbles: true }));
        };
        const until = async (predicate: () => boolean, limit: number) => {
          const start = performance.now();
          while (!predicate() && performance.now() - start < limit)
            await sleep(25);
          return Math.round(performance.now() - start);
        };
        for (const name of pages) {
          go(name);
          await sleep(name === "All apps" ? 1250 : 360);
          if (document.querySelector("h1")?.textContent === name)
            summary.push(
              name +
                " · " +
                document.querySelectorAll(".data,.panel,.record,.empty").length,
            );
          if (name === "Updates" && d.entries.some((e) => e.eligible)) {
            document.querySelector<HTMLInputElement>(".data input")?.click();
            await sleep(120);
            if (
              document
                .querySelector(".top .primary")
                ?.textContent?.includes("selected (1)")
            ) {
              document
                .querySelector<HTMLButtonElement>(".top .primary")
                ?.click();
              await sleep(180);
              if (
                document.querySelectorAll("dialog .confirm-line").length === 1
              )
                summary.push("One selection reviewed");
              document
                .querySelector<HTMLButtonElement>("dialog header button")
                ?.click();
              await sleep(100);
            }
          }
          if (name === "All apps") {
            if (d.smokeSearch && d.entries.length) {
              typeSearch("zzzz-no-such-local-app-4567");
              await until(() => !document.querySelector(".identity"), 1000);
              typeSearch(d.entries[0].app.name);
              const ms = await until(
                () => !!document.querySelector(".identity"),
                1000,
              );
              if (
                document.querySelector(".identity strong")?.textContent ===
                d.entries[0].app.name
              )
                summary.push("Installed search · " + ms + " ms");
              typeSearch("");
              await until(
                () =>
                  document.querySelectorAll(".data").length ===
                  d.entries.length,
                1000,
              );
            }
            const targetIndex = d.entries.findIndex(
              (e) => d.removals[e.app.key],
            );
            if (targetIndex !== -1) {
              document
                .querySelectorAll<HTMLButtonElement>(".identity")
                [targetIndex]?.click();
              await sleep(320);
              document
                .querySelector<HTMLButtonElement>("dialog .removal .danger")
                ?.click();
              await sleep(340);
              const remove = document.querySelector<HTMLButtonElement>(
                "dialog .destructive",
              );
              if (remove?.disabled) {
                document
                  .querySelector<HTMLInputElement>("dialog .ignore input")
                  ?.click();
                await sleep(120);
                if (!remove.disabled)
                  summary.push("Uninstall confirmation checked and cancelled");
              }
              document
                .querySelector<HTMLButtonElement>("dialog header button")
                ?.click();
              await sleep(100);
            }
          }
          if (name === "Find apps" && d.smokeSearch) {
            typeSearch("fire");
            await sleep(80);
            typeSearch("firefox");
            const ms = await until(
              () =>
                !!document.querySelector(".catalog .data, .empty .error") ||
                document.querySelector(".empty h3")?.textContent ===
                  "WinGet search failed",
              17500,
            );
            const hits =
              document.querySelectorAll<HTMLButtonElement>(
                ".catalog .identity",
              );
            summary.push(
              "WinGet search · " + hits.length + " results in " + ms + " ms",
            );
            await sleep(420);
            hits[0]?.click();
            if (hits.length) {
              await until(
                () => !!document.querySelector("dialog dl, .alert"),
                16500,
              );
              if (
                document
                  .querySelector("dialog dl")
                  ?.textContent?.includes("Mozilla.Firefox")
              )
                summary.push("Exact Firefox details loaded");
              document
                .querySelector<HTMLButtonElement>("dialog header button")
                ?.click();
              await sleep(120);
            }
            typeSearch("");
            await sleep(100);
          }
          if (name === "Settings") {
            for (const theme of ["light", "dark", "system", d.theme] as const) {
              document
                .querySelector<HTMLButtonElement>('[data-mode="' + theme + '"]')
                ?.click();
              await sleep(390);
              const pref = await invoke<Dashboard>("dashboard");
              const expected = resolveTheme(
                theme,
                window.matchMedia("(prefers-color-scheme: dark)").matches,
              );
              if (
                pref.theme === theme &&
                getComputedStyle(document.documentElement).colorScheme ===
                  expected &&
                !summary.includes("Theme · " + theme)
              )
                summary.push("Theme · " + theme);
            }
          }
        }
        await invoke("smoke_done", { pages: summary });
      } else if (!d.checked) {
        await check();
      }
    }
    init().catch((e) => setError(String(e)));
    const key = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key === "f" && search.current) {
        e.preventDefault();
        search.current.focus();
      }
    };
    window.addEventListener("keydown", key);
    return () => {
      active = false;
      searchController.reset();
      resolution.current++;
      listeners.forEach((p) => p.then((fn) => fn()));
      window.removeEventListener("keydown", key);
    };
  }, []);
  useEffect(() => {
    const refresh = async () => {
      if (
        !running.current &&
        loaded &&
        !review.length &&
        !detail &&
        !data.smoke
      ) {
        try {
          const snapshot = await invoke<Dashboard>("dashboard");
          if (snapshot.checked !== data.checked) {
            setData(snapshot);
            select(new Set());
          }
        } catch (e) {
          setError(String(e));
        }
      }
    };
    window.addEventListener("focus", refresh);
    const id = window.setInterval(refresh, 60000);
    return () => {
      window.removeEventListener("focus", refresh);
      clearInterval(id);
    };
  }, [loaded, data.checked, detail, review, data.smoke]);
  function config(action: string, key = "", link?: Rule) {
    inspect(null);
    work("Updating settings", async () => {
      const changed = await invoke<boolean>("configure", {
        action,
        key,
        link: link || null,
      });
      if (!changed) return;
      await reload();
      if (!["ignore", "include"].includes(action)) await doScan();
    });
  }
  function choose(r: Entry) {
    if (isFind) {
      setBasket(toggleInstall(basket, r.app));
      return;
    }
    const next = new Set(selected);
    next.has(r.app.key) ? next.delete(r.app.key) : next.add(r.app.key);
    select(next);
  }
  function toggleAll() {
    const eligible = shown.filter((r) => r.eligible),
      all = eligible.every((r) => chosen.has(r.app.key));
    if (isFind) {
      const keys = new Set(eligible.map((r) => r.app.key));
      setBasket(
        all
          ? basket.filter((p) => !keys.has(p.key))
          : [
              ...basket,
              ...eligible
                .filter((r) => !chosen.has(r.app.key))
                .map((r) => r.app),
            ],
      );
    } else select(all ? new Set() : new Set(eligible.map((r) => r.app.key)));
  }
  function reviewItems(list: Job[]) {
    inspect(null);
    setReview(list);
  }
  function run(jobs: Job[]) {
    setReview([]);
    setStopping(false);
    work("Processing queue", async () => {
      try {
        await invoke("change", { jobs });
        setBasket((list) =>
          list.filter((p) => !jobs.some((j) => j.package.key === p.key)),
        );
        query("");
        searchController.reset(true);
        setMessage("Queue finished · See Activity for verified outcomes");
      } finally {
        await reload();
      }
    });
  }
  const dailyChange = () =>
    work("Updating schedule", async () => {
      await invoke("set_daily", { on: !daily });
      setDaily(!daily);
      setMessage(daily ? "Daily check disabled" : "Daily check enabled");
    });
  const emptyText = isFind
    ? catalog.stage === "done"
      ? "No packages found"
      : catalog.stage === "failed"
        ? "WinGet search failed"
        : searching || catalog.stage === "waiting"
          ? "Searching WinGet…"
          : "Find software with WinGet"
    : !loaded || (!data.checked && busy)
      ? "Reading installed applications…"
      : page === "Updates"
        ? "No matches for available updates"
        : "No matching applications";
  const descriptions = [
    "Search installed software and manage updates across sources.",
    "Review new versions and choose what to update.",
    "Inspect uncertain matches, stale sources and pinned releases.",
    "Open an application to connect a trusted update source.",
    "Search WinGet by name or ID. Open a result for its publisher and release, or select several to review.",
    "One in-app reminder for each new version. No Windows notifications.",
    "Track installs, updates, uninstalls and restores.",
    "Manage appearance, checks, portable folders and local data.",
  ];
  const nav = (i: number) => {
    const Icon = icons[i];
    return (
      <button
        key={i}
        className={"nav " + (page === pages[i] ? "active" : "")}
        aria-current={page === pages[i] ? "page" : undefined}
        onClick={() => go(pages[i])}
      >
        <Icon />
        <span>{pages[i]}</span>
        {i < 4 && <b>{counts[i]}</b>}
        {pages[i] === "Notifications" && unread > 0 && (
          <b className="unread">{unread}</b>
        )}
      </button>
    );
  };
  return (
    <div className="shell">
      <aside>
        <div className="brand">
          <span className="sentinel" aria-hidden="true" />
          <div>
            App Manager<small>for Windows</small>
          </div>
        </div>
        <nav>
          <h4>Library</h4>
          {[0, 1, 2, 3].map(nav)}
          <h4>Manage</h4>
          {[4, 5, 6].map(nav)}
        </nav>
        <div className="bottom">
          {nav(7)}
          <div className="last">
            <Clock3 />
            <span>
              Last check<small>{stamp(data.checked)}</small>
            </span>
          </div>
        </div>
      </aside>
      <main>
        <header className="top">
          <div>
            <h1>{page}</h1>
          </div>
          <div className="actions">
            {(isList || page === "Settings") && (
              <button onClick={check} disabled={!!busy}>
                <RefreshCw
                  className={busy === "Checking sources" ? "spin" : ""}
                />
                Check now
              </button>
            )}
            {isList && page !== "Unlinked" && (
              <button
                className="primary"
                disabled={!!busy || !updateJobs.length}
                onClick={() => reviewItems(updateJobs)}
              >
                <Download />
                {selected.size
                  ? "Update selected"
                  : source || q || page !== "All apps"
                    ? "Update shown"
                    : "Update all"}{" "}
                ({updateJobs.length})
              </button>
            )}
            {isFind && (
              <button
                className="primary"
                disabled={!!busy || !!resolving || !basket.length}
                onClick={reviewInstallations}
              >
                <PackagePlus />
                Install all ({basket.length})
              </button>
            )}
            {page === "Notifications" && (
              <button
                disabled={!!busy || !unread}
                onClick={() =>
                  work("Marking read", async () => {
                    await invoke("mark_read");
                    await reload();
                  })
                }
              >
                <Check />
                Mark all read
              </button>
            )}
            {page === "Settings" && (
              <>
                <button disabled={!!busy} onClick={() => config("file")}>
                  <FilePlus2 />
                  Add EXE
                </button>
                <button
                  className="primary"
                  disabled={!!busy}
                  onClick={() => config("folder")}
                >
                  <FolderPlus />
                  Add folder
                </button>
              </>
            )}
          </div>
        </header>
        <p className="desc">{descriptions[pages.indexOf(page)]}</p>
        {data.recovery && <div className="alert">{data.recovery}</div>}
        {isFind && resolving && (
          <div className="progress" role="status">
            <RefreshCw className="spin" />
            <span>{resolving}</span>
            <button onClick={cancelResolution}>Cancel</button>
          </div>
        )}
        {error && (
          <div className="alert" role="alert">
            {error}
            <button className="icon" onClick={() => setError("")}>
              <X />
            </button>
          </div>
        )}
        {(busy || message) && (
          <div className="progress" role="status">
            {busy ? <RefreshCw className="spin" /> : <CheckCircle2 />}
            <span>
              {busy}
              {progress && busy === "Checking sources"
                ? " " + progress + "/8"
                : ""}
              {busy && message ? " · " : ""}
              {message}
            </span>
            {busy === "Processing queue" && (
              <button
                disabled={stopping}
                onClick={() => {
                  setStopping(true);
                  invoke("stop").catch((e) => setError(String(e)));
                }}
              >
                <OctagonPause />
                {stopping ? "Stopping…" : "Stop after current"}
              </button>
            )}
            {!busy && (
              <button
                aria-label="Dismiss"
                className="icon"
                onClick={() => setMessage("")}
              >
                <X />
              </button>
            )}
          </div>
        )}
        {page === "All apps" && (
          <section className="metrics">
            {[
              ["Installed", counts[0], AppWindow, "All apps"],
              [
                "Ready to update",
                data.entries.filter((e) => e.eligible).length,
                ArrowUpCircle,
                "Updates",
              ],
              ["Need attention", counts[2], AlertTriangle, "Needs attention"],
              ["Unlinked", counts[3], Link2Off, "Unlinked"],
            ].map(([label, n, I, p], i) => {
              const Icon = I as typeof AppWindow;
              return (
                <button key={i} onClick={() => go(p as Page)}>
                  <span className={"metric-icon tone" + i}>
                    <Icon />
                  </span>
                  <div>
                    <b>{loaded ? (n as number) : "—"}</b>
                    <small>{label as string}</small>
                  </div>
                </button>
              );
            })}
          </section>
        )}
        {(isList || isFind) && (
          <>
            <form
              className="filters"
              onSubmit={(e) => {
                e.preventDefault();
                if (
                  isFind &&
                  q.trim().length >= 2 &&
                  !searching &&
                  !resolving
                ) {
                  setError("");
                  view.current?.scrollTo(0, 0);
                  searchController.request(q, true);
                }
              }}
            >
              <label className="search">
                <Search />
                <input
                  aria-label={isFind ? "WinGet search" : "Filter applications"}
                  ref={search}
                  maxLength={isFind ? 160 : undefined}
                  placeholder={
                    isFind
                      ? "Search by package name or ID"
                      : "Search apps, publishers or IDs"
                  }
                  value={q}
                  onChange={(e) => changeQuery(e.target.value)}
                />
                {q ? (
                  <button
                    className="icon"
                    type="button"
                    aria-label="Clear search"
                    onClick={() => {
                      changeQuery("");
                      search.current?.focus();
                    }}
                  >
                    <X />
                  </button>
                ) : (
                  <kbd>Ctrl F</kbd>
                )}
              </label>
              {isList ? (
                <label className="select">
                  <select
                    aria-label="Filter by source"
                    value={source}
                    onChange={(e) => {
                      setSource(e.target.value);
                      select(new Set());
                    }}
                  >
                    <option value="">All sources</option>
                    {sources.map((s) => (
                      <option key={s}>{s}</option>
                    ))}
                  </select>
                  <ChevronDown />
                </label>
              ) : (
                <button
                  type="submit"
                  disabled={!!resolving || searching || q.trim().length < 2}
                >
                  {searching ? <RefreshCw className="spin" /> : <Search />}
                  {searching
                    ? "Searching…"
                    : catalog.stage === "failed"
                      ? "Try again"
                      : "Search WinGet"}
                </button>
              )}
              {selected.size > 0 && (
                <button type="button" onClick={() => select(new Set())}>
                  Clear ({selected.size})
                </button>
              )}
            </form>
            {isFind && basket.length > 0 && (
              <div className="basket">
                {basket.map((p) => (
                  <button
                    key={p.key}
                    disabled={!!resolving}
                    onClick={() => setBasket(toggleInstall(basket, p))}
                  >
                    {p.name}
                    <X />
                  </button>
                ))}
                <button
                  className="link"
                  disabled={!!resolving}
                  onClick={() => setBasket([])}
                >
                  Clear list
                </button>
              </div>
            )}
          </>
        )}
        <div
          ref={view}
          className={"scroll " + (isList || isFind ? "list-scroll" : "")}
        >
          {(isList || isFind) &&
            (shown.length > 0 ? (
              <Table
                rows={shown}
                find={isFind}
                chosen={chosen}
                onAll={toggleAll}
                onToggle={choose}
                onRow={openResult}
                busy={isFind ? !!resolving : !!busy}
              />
            ) : (
              <Empty
                title={emptyText}
                detail={
                  isFind
                    ? catalog.error ||
                      (catalog.stage === "done"
                        ? "Try a shorter name or an exact package ID."
                        : searching || catalog.stage === "waiting"
                          ? "Looking for “" +
                            q.trim() +
                            "”. You can keep typing."
                          : "Type at least two characters. Results appear as you type.")
                    : "Try another source or search term, or check source availability in Settings."
                }
              />
            ))}
          {page === "Notifications" &&
            (data.notices.length ? (
              data.notices.map((n) => (
                <div className="record" key={n.id}>
                  <Mark name={n.name} />
                  <span>
                    <strong>
                      {n.name} {!n.read && <i className="dot" />}
                    </strong>
                    <small>{n.message}</small>
                  </span>
                  <small>{stamp(n.time)}</small>
                  <button
                    className="icon"
                    aria-label={"Open " + n.name}
                    disabled={!data.entries.some((e) => e.app.key === n.key)}
                    onClick={() =>
                      inspect(
                        data.entries.find((e) => e.app.key === n.key) || null,
                      )
                    }
                  >
                    <ArrowRight />
                  </button>
                </div>
              ))
            ) : (
              <Empty
                title="You're all caught up"
                detail="New versions will appear here after a check."
              />
            ))}
          {page === "Activity" &&
            (data.history.length ? (
              data.history.map((a) => (
                <div className="record" key={a.id}>
                  <Mark name={a.name} />
                  <span>
                    <strong>
                      {a.action} · {a.name}
                    </strong>
                    <small>{a.detail}</small>
                    <small>{stamp(a.time)}</small>
                  </span>
                  <Tag text={a.state} />
                  {a.state === "Failed" && a.request && (
                    <button
                      disabled={!!busy}
                      onClick={() => reviewItems([a.request!])}
                    >
                      Retry
                    </button>
                  )}
                </div>
              ))
            ) : (
              <Empty
                title="No changes yet"
                detail="Confirmed jobs and verification results will appear here."
              />
            ))}
          {page === "Settings" && (
            <>
              <div className="panel between appearance">
                <div>
                  <h3>Appearance</h3>
                  <p>
                    {data.theme === "system"
                      ? "Follow the Windows theme."
                      : "Use this theme in App Manager."}
                  </p>
                </div>
                <div className="themes" role="group" aria-label="Theme">
                  {(
                    [
                      ["system", "System", Monitor],
                      ["light", "Light", Sun],
                      ["dark", "Dark", Moon],
                    ] as const
                  ).map(([value, label, Icon]) => (
                    <button
                      key={value}
                      data-mode={value}
                      aria-pressed={data.theme === value}
                      disabled={!loaded || changingTheme}
                      onClick={() => changeTheme(value)}
                    >
                      <Icon />
                      {label}
                    </button>
                  ))}
                </div>
              </div>
              <div className="panel">
                <div className="between">
                  <h3>Daily background check</h3>
                  <button
                    role="switch"
                    aria-label="Daily check"
                    aria-checked={!!daily}
                    className="switch"
                    onClick={dailyChange}
                    disabled={!!busy || daily === null}
                  >
                    <i />
                  </button>
                </div>
                <p>
                  {daily === null
                    ? "Checking Task Scheduler…"
                    : daily
                      ? "Enabled"
                      : "Disabled"}{" "}
                  · 10:00 AM local time while signed in. The checker exits after
                  saving results and never starts an installation.
                </p>
              </div>
              <div className="panel">
                <h3>Portable applications</h3>
                <p>
                  Add a folder to scan or choose a single executable. Link a
                  trusted GitHub release in the application details to enable a
                  verified single-EXE update.
                </p>
                {[...data.settings.folders, ...data.settings.files].map(
                  (path) => (
                    <div key={path} className="between line">
                      <span>{path}</span>
                      <button
                        disabled={!!busy}
                        onClick={() => config("remove", path)}
                      >
                        <Trash2 />
                        Remove
                      </button>
                    </div>
                  ),
                )}
                {Object.entries(data.settings.links)
                  .filter(([k]) => !data.entries.some((e) => e.app.key === k))
                  .map(([k, v]) => (
                    <div key={k} className="between line">
                      <span>
                        Missing installation · {k} · {v.target}
                      </span>
                      <button onClick={() => config("unlink", k)}>
                        Forget
                      </button>
                    </div>
                  ))}
              </div>
              <div className="panel">
                <h3>Source health</h3>
                <p>
                  Counts are observations before matching. An app can be
                  reported by more than one source.
                </p>
                {data.reports.map((r) => (
                  <div key={r.source} className="between line">
                    <span>
                      <strong>{r.source}</strong>
                      <small>
                        {r.error || r.count + " records"} · {stamp(r.time)} ·{" "}
                        {(r.ms / 1000).toFixed(1)} s
                      </small>
                      {r.source === "Scoop" && !r.error && (
                        <small>
                          Refresh stale buckets in Scoop. Persistent data and
                          installer scripts require manual handling.
                        </small>
                      )}
                      {r.source === "Microsoft Store" && (
                        <small>
                          Products without an exact Store update ID may require
                          a manual check.
                        </small>
                      )}
                    </span>
                    <Tag
                      text={
                        r.error
                          ? "Unavailable"
                          : r.source === "GitHub" && !r.count
                            ? "No links"
                            : "Checked"
                      }
                    />
                  </div>
                ))}
              </div>
              <div className="panel">
                <h3>Windows App Manager · {version}</h3>
                <p>Local inventory and backups</p>
                <code>{data.root}</code>
                <small>
                  Uninstalling keeps your local history and portable backups.
                </small>
                <div className="between line self-remove">
                  <span>
                    <strong>Uninstall Windows App Manager</strong>
                    <small>
                      For installed copies, use Windows Settings. Your data and
                      backups stay on this PC.
                    </small>
                  </span>
                  <button
                    disabled={!!busy}
                    onClick={() => installedApps("Windows App Manager")}
                  >
                    Installed apps <ExternalLink />
                  </button>
                </div>
              </div>
            </>
          )}
        </div>
        {(isFind || isList) && (
          <footer className="status">
            <span>
              {isFind && (searching || catalog.stage === "waiting")
                ? "Searching WinGet…"
                : isFind && shown.length === 80
                  ? "First 80 matches · Refine your search"
                  : shown.length + " " + (isFind ? "results" : "applications")}
              {chosen.size ? " · " + chosen.size + " selected" : ""}
            </span>
            {failed > 0 && (
              <button className="link" onClick={() => go("Settings")}>
                <AlertTriangle />
                {failed} sources unavailable
              </button>
            )}
            <span>
              <ShieldCheck />
              Manual approval
            </span>
          </footer>
        )}
        {activeJob && page !== "Activity" && (
          <button className="link" onClick={() => go("Activity")}>
            View activity <ArrowRight />
          </button>
        )}
      </main>
      {detail && (
        <Detail
          row={detail}
          data={data}
          find={isFind}
          close={() => inspect(null)}
          review={reviewItems}
          config={config}
          busy={!!busy}
          lookup={lookup}
          installedApps={installedApps}
          visit={(key) => {
            inspect(null);
            invoke("open_publisher", { key }).catch((e) => setError(String(e)));
          }}
        />
      )}
      {review.length > 0 && (
        <Review
          jobs={review}
          entries={data.entries}
          close={() => setReview([])}
          submit={run}
        />
      )}
    </div>
  );
}
function Empty({ title, detail }: { title: string; detail: string }) {
  return (
    <div className="empty" role="status">
      <PackageOpen />
      <h3>{title}</h3>
      <p>{detail}</p>
    </div>
  );
}
export default App;
