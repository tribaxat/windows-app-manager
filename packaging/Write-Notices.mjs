// Collect license texts only from locked dependencies installed for this build.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const read = (file) => readFileSync(file, "utf8").replace(/\r\n/g, "\n").trim();
const all = new Map();
function add(name, file) {
  const body = read(file);
  if (!body || body.includes("\u0000"))
    throw new Error("Invalid notice for " + name);
  if (!all.has(body)) all.set(body, new Set());
  all.get(body).add(name);
}
function collect(name, dir, fallback) {
  const files = readdirSync(dir, { withFileTypes: true })
    .filter(
      (e) =>
        e.isFile() &&
        /^(license|licence|copying|notice)(?:[.-].*)?$/i.test(e.name),
    )
    .map((e) => join(dir, e.name))
    .sort();
  if (!files.length && fallback)
    files.push("packaging/licenses/" + fallback + ".txt");
  if (!files.length)
    throw new Error("Review and include the license for " + name);
  for (const file of files) add(name, file);
}

const cargo = JSON.parse(
  execFileSync(
    "cargo",
    [
      "metadata",
      "--format-version",
      "1",
      "--locked",
      "--offline",
      "--filter-platform",
      "x86_64-pc-windows-msvc",
    ],
    { encoding: "utf8", maxBuffer: 48 * 1024 ** 2 },
  ),
);
const fallbacks = {
  "webview2-com": "webview2-rs",
  "webview2-com-macros": "webview2-rs",
  "webview2-com-sys": "webview2-rs",
  "alloc-stdlib": "alloc-stdlib",
  selectors: "MPL-2.0",
};
for (const p of cargo.packages.filter((p) => p.source)) {
  collect(
    p.name +
      " " +
      p.version +
      " · https://crates.io/crates/" +
      p.name +
      "/" +
      p.version,
    dirname(p.manifest_path),
    fallbacks[p.name],
  );
}
for (const [dir, p] of Object.entries(
  JSON.parse(read("package-lock.json")).packages,
)) {
  if (!dir || p.dev) continue;
  const name = dir.split("node_modules/").pop();
  collect(
    name +
      " " +
      p.version +
      " · https://www.npmjs.com/package/" +
      name +
      "/v/" +
      p.version,
    dir,
  );
}
add(
  "Microsoft Windows Package Manager · https://github.com/microsoft/winget-cli",
  "packaging/licenses/winget.txt",
);
const notices = [
  "Windows App Manager — third-party notices",
  "This list also includes build and test dependencies. Source links identify unmodified upstream releases.",
  "See WinGet-NOTICE.txt for additional notices supplied by Microsoft.",
];
for (const [body, names] of all)
  notices.push("-".repeat(72), [...names].sort().join("\n"), body);
writeFileSync(process.argv[2], notices.join("\n\n") + "\n", "utf8");
