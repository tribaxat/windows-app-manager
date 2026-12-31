import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  ArrowUp,
  ArrowUpRight,
  Check,
  ChevronRight,
  Download,
  ExternalLink,
  FileArchive,
  Globe,
  Link2,
  PackagePlus,
  RotateCcw,
  ShieldCheck,
  TriangleAlert,
  Trash2,
  X,
} from "lucide-react";
import {
  type Entry,
  type Job,
  type Dashboard,
  type Pkg,
  type Rule,
  route,
  updateJob,
  installJob,
  restoreJob,
  uninstallJob,
} from "./domain";

export function Mark({ name }: { name: string }) {
  const letters = name
    .replace(/[^a-zA-Z0-9 ]/g, "")
    .split(" ")
    .filter(Boolean);
  const text =
    letters.length > 1
      ? letters[0][0] + letters[1][0]
      : letters[0]?.slice(0, 2) || "•";
  const color = Array.from(name).reduce(
    (n, c) => (n * 31 + c.charCodeAt(0)) % 8,
    0,
  );
  return (
    <span className={"mark color" + color} aria-hidden>
      {text.toUpperCase()}
    </span>
  );
}
export function Tag({ text }: { text: string }) {
  const variant = ["Current", "Installed", "Verified"].includes(text)
    ? "ok"
    : ["Available", "Update", "Running", "Checking"].includes(text)
      ? "info"
      : ["Failed", "Interrupted"].includes(text)
        ? "bad"
        : [
              "Pinned",
              "Manual",
              "Unlinked",
              "Ignored",
              "Cancelled",
              "Skipped",
            ].includes(text)
          ? "muted"
          : "warn";
  return (
    <span className={"tag " + variant}>
      {variant === "ok" ? <Check /> : text === "Update" ? <ArrowUp /> : <i />}
      {text}
    </span>
  );
}
export function Modal({
  title,
  close,
  children,
  footer,
  wide = false,
}: {
  title: string;
  close: () => void;
  children: ReactNode;
  footer: ReactNode;
  wide?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current!;
    d.showModal();
    return () => d.close();
  }, []);
  return (
    <dialog
      aria-label={title}
      ref={ref}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
      className={wide ? "wide" : ""}
    >
      <header>
        <h2>{title}</h2>
        <button className="icon" aria-label="Close" onClick={close}>
          <X />
        </button>
      </header>
      <section>{children}</section>
      <footer>{footer}</footer>
    </dialog>
  );
}
export function Table({
  rows,
  chosen,
  onToggle,
  onAll,
  onRow,
  find,
  busy,
}: {
  rows: Entry[];
  chosen: Set<string>;
  onToggle: (r: Entry) => void;
  onAll: () => void;
  onRow: (r: Entry) => void;
  find: boolean;
  busy: boolean;
}) {
  const eligible = rows.filter((r) => r.eligible),
    all = eligible.length > 0 && eligible.every((r) => chosen.has(r.app.key));
  return (
    <div
      className={find ? "table catalog" : "table"}
      role="table"
      aria-label={find ? "WinGet results" : "Installed applications"}
    >
      <div className="tr th" role="row">
        <span role="columnheader">
          <input
            aria-label="Select eligible items shown"
            type="checkbox"
            disabled={!eligible.length || busy}
            checked={all}
            ref={(el) => {
              if (el)
                el.indeterminate =
                  !all && eligible.some((r) => chosen.has(r.app.key));
            }}
            onChange={onAll}
          />
        </span>
        <span role="columnheader">Application</span>
        <span role="columnheader">{find ? "Package ID" : "Source"}</span>
        <span role="columnheader">Installed</span>
        {!find && <span role="columnheader">Available</span>}
        <span role="columnheader">Status</span>
        <span />
      </div>
      {rows.map((r) => {
        const p = r.app,
          checked = chosen.has(p.key),
          source = find ? p.id : route(r);
        return (
          <div
            role="row"
            key={p.key}
            className={"tr data" + (checked ? " selected" : "")}
            onClick={() => {
              if (!find || !busy) onRow(r);
            }}
          >
            <span role="cell" onClick={(e) => e.stopPropagation()}>
              {r.eligible ? (
                <input
                  type="checkbox"
                  aria-label={"Select " + p.name}
                  disabled={busy}
                  checked={checked}
                  onChange={() => onToggle(r)}
                />
              ) : null}
            </span>
            <button
              role="cell"
              className="identity"
              title={p.name}
              aria-label={"View " + p.name}
            >
              <Mark name={p.name} />
              <span>
                <strong>{p.name}</strong>
                {!find && (
                  <small>
                    {p.publisher ||
                      (p.source === "npm"
                        ? "Global npm tool"
                        : p.scope || p.id)}
                  </small>
                )}
              </span>
            </button>
            <span role="cell" className="source" title={source}>
              {source || "—"}
            </span>
            <span role="cell" className="version" title={p.version}>
              {p.version || "—"}
            </span>
            {!find && (
              <span
                role="cell"
                className={"version " + (r.eligible ? "next" : "")}
                title={r.next}
              >
                {r.next || "—"}
              </span>
            )}
            <span role="cell" title={r.reason}>
              <Tag text={r.status} />
            </span>
            <ChevronRight className="chev" />
          </div>
        );
      })}
    </div>
  );
}
export function Review({
  jobs,
  close,
  submit,
  entries,
}: {
  jobs: Job[];
  close: () => void;
  submit: (j: Job[]) => void;
  entries: Entry[];
}) {
  const [skip, setSkip] = useState(new Set<string>());
  const selected = jobs.filter((j) => !skip.has(j.package.key));
  const verb = jobs[0].action;
  const [confirmed, confirm] = useState(false);
  if (verb === "Uninstall") {
    const { package: p, removal: target } = jobs[0];
    return (
      <Modal
        title="Uninstall application?"
        close={close}
        footer={
          <>
            <button onClick={close}>Cancel</button>
            <button
              className="destructive"
              disabled={!confirmed || !target || jobs.length !== 1}
              onClick={() => submit(jobs)}
            >
              <Trash2 />
              Uninstall
            </button>
          </>
        }
      >
        <div className="title-line">
          <Mark name={p.name} />
          <span>
            <h2>{p.name}</h2>
            <small>{p.publisher || p.source}</small>
          </span>
        </div>
        <dl className="uninstall-details">
          <div>
            <dt>Installed</dt>
            <dd>{p.version}</dd>
          </div>
          <div>
            <dt>Remove via</dt>
            <dd>{target?.source}</dd>
          </div>
          <div>
            <dt>Package ID</dt>
            <dd>{target?.id}</dd>
          </div>
          <div>
            <dt>Scope</dt>
            <dd>
              {target?.scope === "Machine"
                ? "Machine · all users"
                : target?.scope}
            </dd>
          </div>
          {p.path && (
            <div>
              <dt>{p.source === "npm" ? "Global prefix" : "Path"}</dt>
              <dd>{p.path}</dd>
            </div>
          )}
        </dl>
        <p className="hint uninstall-warning">
          <TriangleAlert />
          The uninstaller may remove settings and local data or run publisher
          scripts. App Manager cannot undo this action. Back up anything you
          need first.
        </p>
        <label className="ignore">
          <input
            type="checkbox"
            checked={confirmed}
            onChange={(e) => confirm(e.target.checked)}
          />
          <span>
            Remove this installation of <strong>{p.name}</strong>.
          </span>
        </label>
      </Modal>
    );
  }
  return (
    <Modal
      wide
      title={"Review " + verb.toLowerCase() + (jobs.length > 1 ? "s" : "")}
      close={close}
      footer={
        <>
          <button onClick={close}>Cancel</button>
          <button
            className="primary"
            disabled={!selected.length}
            onClick={() => submit(selected)}
          >
            <ShieldCheck />
            {verb} {selected.length} {selected.length === 1 ? "item" : "items"}
          </button>
        </>
      }
    >
      <p>
        Only the checked items will run, one at a time. The app will recheck
        each target first. Some installers may ask for administrator access or
        run publisher scripts.
      </p>
      {jobs.map((j) => {
        const p = j.package,
          f = entries.find((r) => r.app.key === p.key)?.feed;
        const source =
          j.action === "Restore"
            ? "Verified backup"
            : (f?.source || p.source) + " · " + (f?.id || p.id);
        return (
          <label className="confirm-line" key={p.key}>
            <input
              type="checkbox"
              checked={!skip.has(p.key)}
              onChange={() => {
                const next = new Set(skip);
                next.has(p.key) ? next.delete(p.key) : next.add(p.key);
                setSkip(next);
              }}
            />
            <Mark name={p.name} />
            <span>
              <strong>{p.name}</strong>
              <small>{source}</small>
              <small>
                {p.path ||
                  [p.publisher, p.scope, p.arch].filter(Boolean).join(" · ")}
              </small>
            </span>
            <b>
              {p.version || "New"} → {j.target}
            </b>
          </label>
        );
      })}
      {jobs.some((j) => j.package.source === "Portable") && (
        <p className="hint">
          <FileArchive />
          Close the portable app first. Only the EXE changes. A verified backup
          is saved before replacement.
        </p>
      )}
    </Modal>
  );
}
type DetailProps = {
  row: Entry;
  find: boolean;
  data: Dashboard;
  close: () => void;
  review: (j: Job[]) => void;
  config: (a: string, key: string, l?: Rule) => void;
  visit: (s: string) => void;
  installedApps: (name: string) => void;
  lookup: (s: string) => Promise<Pkg[]>;
  busy: boolean;
};
export function Detail({
  row: r,
  find,
  data,
  close,
  review,
  config,
  visit,
  installedApps,
  lookup,
  busy,
}: DetailProps) {
  const p = r.app,
    old = data.settings.links[p.key],
    backup = data.backups.find((b) => b.key === p.key),
    target = data.removals[p.key],
    canLink = !find && ["Standalone", "Portable", "AppX"].includes(p.source);
  const [editing, edit] = useState(false),
    [link, change] = useState<Rule>(
      old || {
        source: p.source === "Standalone" ? "WinGet" : "GitHub",
        target: "",
        asset: "",
      },
    );
  const [match, setMatch] = useState<Pkg | null>(null),
    [error, setError] = useState(""),
    [pending, setPending] = useState(false);
  const save = async () => {
    if (link.source === "WinGet" && !match) {
      try {
        setPending(true);
        setError("");
        const found = await lookup(link.target.trim());
        if (found.length !== 1) throw Error("No unique package found.");
        setMatch(found[0]);
      } catch (e) {
        setError(String(e));
      } finally {
        setPending(false);
      }
    } else
      config("link", p.key, {
        ...link,
        target: link.target.trim(),
        asset: link.asset.trim(),
      });
  };
  if (editing)
    return (
      <Modal
        title="Manage update link"
        close={() => edit(false)}
        footer={
          <>
            {old && (
              <button
                className="danger push"
                onClick={() => config("unlink", p.key)}
              >
                Remove link
              </button>
            )}
            <button onClick={() => edit(false)}>Back</button>
            <button
              className="primary"
              disabled={!link.target.trim() || pending}
              onClick={save}
            >
              {pending
                ? "Checking…"
                : link.source === "WinGet" && !match
                  ? "Check package"
                  : "Save link"}
            </button>
          </>
        }
      >
        <p>
          Connect <strong>{p.name}</strong> to a publisher you trust.
        </p>
        <label className="field">
          Update source
          <select
            value={link.source}
            disabled={pending}
            onChange={(e) => {
              change({ source: e.target.value, target: "", asset: "" });
              setMatch(null);
              setError("");
            }}
          >
            {p.source === "Standalone" && <option>WinGet</option>}
            <option>GitHub</option>
            <option>Website</option>
          </select>
        </label>
        <label className="field">
          {link.source === "GitHub"
            ? "Repository"
            : link.source === "Website"
              ? "Publisher URL"
              : "Exact package ID"}
          <input
            autoFocus
            disabled={pending}
            value={link.target}
            onChange={(e) => {
              change({ ...link, target: e.target.value });
              setMatch(null);
              setError("");
            }}
            placeholder={
              link.source === "GitHub"
                ? "owner/repository"
                : link.source === "Website"
                  ? "https://example.org"
                  : "Publisher.Application"
            }
          />
        </label>
        {link.source === "GitHub" && p.source === "Portable" && (
          <label className="field">
            Optional ZIP filename
            <input
              value={link.asset}
              placeholder="Tool-{version}-x64.zip"
              onChange={(e) => change({ ...link, asset: e.target.value })}
            />
            <small>
              Leave blank for manual updates. A ZIP needs a published SHA-256
              digest and a single matching EXE at its root.
            </small>
          </label>
        )}
        {match && (
          <div className="panel">
            <strong>{match.name}</strong>
            <p>
              {match.id} · {match.publisher}
            </p>
            Confirm the publisher and exact product. Version and scope must
            match before updates are enabled.
          </div>
        )}
        {error && <p className="error">{error}</p>}
      </Modal>
    );
  return (
    <Modal
      title={find ? "WinGet package" : "Application details"}
      close={close}
      footer={
        <>
          {canLink && (
            <button disabled={busy} className="push" onClick={() => edit(true)}>
              <Link2 />
              Manage link
            </button>
          )}
          <button onClick={close}>Close</button>
          {r.eligible && (
            <button
              className="primary"
              disabled={busy}
              onClick={() => review([find ? installJob(p) : updateJob(r)])}
            >
              {find ? <PackagePlus /> : <Download />}
              {find ? "Install" : "Update"}
            </button>
          )}
        </>
      }
    >
      <div className="title-line">
        <Mark name={p.name} />
        <span>
          <h2>{p.name}</h2>
          <small>{p.publisher || p.source}</small>
        </span>
        <Tag text={r.status} />
      </div>
      <dl>
        {[
          ["Source", p.source],
          ["Package ID", p.id],
          ["Installed", p.version || "—"],
          ["Available", r.next || "—"],
          ["Scope", p.scope],
          ["Architecture", p.arch],
          ["Path", p.path],
          ["Update channel", r.feed?.source],
          ["Linked ID", r.feed?.id !== p.id ? r.feed?.id : ""],
        ]
          .filter((x) => x[1])
          .map(([k, v]) => (
            <div key={k}>
              <dt>{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
      </dl>
      {r.reason && (
        <p className="hint">
          <TriangleAlert />
          {r.reason}
        </p>
      )}
      {(p.url || r.feed?.url) && (
        <button disabled={busy} onClick={() => visit(p.key)}>
          <Globe />
          {p.source === "Microsoft Store"
            ? "Open Store updates"
            : "Open publisher page"}
          <ExternalLink />
        </button>
      )}
      {!find && (
        <label className="ignore">
          <input
            type="checkbox"
            checked={r.ignored}
            disabled={busy}
            onChange={() => config(r.ignored ? "include" : "ignore", p.key)}
          />
          Exclude from updates and future reminders
        </label>
      )}
      {backup && (
        <div className="panel">
          <h3>Verified backup · {backup.version}</h3>
          <small>{backup.copy}</small>
          <button
            disabled={busy}
            onClick={() => review([restoreJob(p, backup)])}
          >
            <RotateCcw />
            Restore previous EXE
          </button>
        </div>
      )}
      {!find && (
        <div className="between removal">
          {target ? (
            <>
              <small>
                Remove this installation using {target.source}. You’ll review
                the details first.
              </small>
              <button
                className="danger"
                disabled={busy}
                onClick={() => review([uninstallJob(r, target)])}
              >
                <Trash2 />
                Uninstall
              </button>
            </>
          ) : p.source === "Portable" ? (
            <span>
              <strong>Portable application</strong>
              <small>
                Remove the watched file or folder in Settings to stop tracking
                it. This keeps your files.
              </small>
            </span>
          ) : ["npm", "Chocolatey", "Scoop"].includes(p.source) ? (
            <span>
              <strong>Uninstall manually</strong>
              <small>
                Check this installation in {p.source}. Its identity, scope or
                current state could not be confirmed.
              </small>
            </span>
          ) : (
            <>
              <small>
                Use Installed apps to check whether Windows allows removal of
                this copy.
              </small>
              <button disabled={busy} onClick={() => installedApps(p.name)}>
                Uninstall in Windows <ExternalLink />
              </button>
            </>
          )}
        </div>
      )}
      {find && (
        <p className="hint">
          <ArrowUpRight />
          The exact WinGet package and version will be checked again. An
          existing installation will be skipped.
        </p>
      )}
    </Modal>
  );
}
