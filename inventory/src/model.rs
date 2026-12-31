use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const WINDOWS: &str = "Standalone";
pub const STORE: &str = "Microsoft Store";
pub const WINGET: &str = "WinGet";
pub const PORTABLE: &str = "Portable";
pub const NPM: &str = "npm";
pub const SCOOP: &str = "Scoop";
pub const CHOCO: &str = "Chocolatey";
pub const RELEASES: &str = "GitHub";
pub const WEB: &str = "Website";
pub const APPX: &str = "AppX";
pub const SOURCES: [&str; 8] = [
    WINDOWS, WINGET, STORE, NPM, SCOOP, CHOCO, PORTABLE, RELEASES,
];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Package {
    pub key: String,
    pub source: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub next: String,
    pub scope: String,
    pub path: String,
    pub publisher: String,
    pub arch: String,
    pub codes: Vec<String>,
    pub url: String,
    pub digest: String,
    pub note: String,
    pub stale: bool,
    pub held: bool,
    pub manual: bool,
}
impl Package {
    pub fn new(key: String, source: &str, id: &str, name: &str, version: &str) -> Self {
        Self {
            key,
            source: source.into(),
            id: id.into(),
            name: name.into(),
            version: version.into(),
            ..Self::default()
        }
    }
    pub fn manual(&mut self, note: &str) {
        self.manual = true;
        self.note = note.into();
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    pub source: String,
    pub target: String,
    pub asset: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folders: Vec<String>,
    pub files: Vec<String>,
    pub links: BTreeMap<String, Link>,
    pub ignored: BTreeSet<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Report {
    pub source: String,
    pub items: Vec<Package>,
    pub error: String,
    pub last_success: u64,
    pub elapsed_ms: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub reports: Vec<Report>,
    pub checked: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Notice {
    pub id: String,
    pub time: u64,
    pub key: String,
    pub name: String,
    pub message: String,
    pub read: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Backup {
    pub key: String,
    pub exe: String,
    pub copy: String,
    pub digest: String,
    pub version: String,
    pub replacement: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub time: u64,
    pub action: String,
    pub key: String,
    pub name: String,
    pub state: String,
    pub detail: String,
    pub request: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub app: Package,
    pub feed: Option<Package>,
    pub next: String,
    pub status: String,
    pub reason: String,
    pub eligible: bool,
    pub ignored: bool,
    pub outdated: bool,
    pub attention: bool,
    pub token: String,
}
pub fn valid_id(id: &str) -> bool {
    id.len() <= 200
        && id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".+-_".contains(&b))
}
pub fn valid_npm(name: &str) -> bool {
    let part = |s: &str| {
        !s.is_empty()
            && !s.starts_with(['.', '-'])
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    };
    name.len() <= 214
        && (part(name)
            || name
                .strip_prefix('@')
                .and_then(|s| s.split_once('/'))
                .is_some_and(|(s, n)| part(s) && part(n)))
}
pub fn repo(s: &str) -> bool {
    s.split_once('/')
        .is_some_and(|(owner, project)| valid_id(owner) && valid_id(project))
}
pub fn https(s: &str) -> bool {
    s.strip_prefix("https://").is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        !host.is_empty()
            && host.contains('.')
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
            && !s
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || "\"\\<>".contains(c))
    })
}
pub fn numeric(s: &str) -> Option<[u64; 4]> {
    let mut result = [0; 4];
    for (i, v) in s
        .trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .enumerate()
    {
        if i >= 4 || v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        result[i] = v.parse().ok()?;
    }
    Some(result)
}
pub fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && (a == b || numeric(a).is_some_and(|v| Some(v) == numeric(b)))
}
pub fn newer(installed: &str, offered: &str) -> bool {
    matches!((numeric(installed),numeric(offered)),(Some(i),Some(n)) if n>i)
}
fn equal(a: &str, b: &str) -> bool {
    !a.is_empty()
        && a.trim_end_matches('\\')
            .eq_ignore_ascii_case(b.trim_end_matches('\\'))
}
fn compatible(a: &Package, w: &Package) -> bool {
    (w.scope.is_empty() || equal(&a.scope, &w.scope))
        && (a.path.is_empty() || w.path.is_empty() || equal(&a.path, &w.path))
}
fn strong(a: &Package, w: &Package) -> bool {
    if a.source == STORE || a.source == APPX {
        return w.codes.iter().any(|c| equal(c, &a.id));
    }
    a.source == WINDOWS
        && compatible(a, w)
        && (w.codes.iter().any(|c| equal(&a.id, c))
            || (same(&a.version, &w.version)
                && equal(&a.path, &w.path)
                && equal(&a.name, &w.name)
                && equal(&a.publisher, &w.publisher)))
}

fn row(app: &Package, feed: Option<Package>, ignored: bool, warning: String) -> Entry {
    let item = feed.as_ref();
    let next = item.map_or(String::new(), |f| f.next.clone());
    let stale = app.stale || item.is_some_and(|f| f.stale);
    let outdated = !stale && !next.is_empty() && !same(&app.version, &next);
    let held = item.is_some_and(|f| f.held);
    let manual = item.is_some_and(|f| f.manual);
    let eligible = outdated
        && !ignored
        && !held
        && !manual
        && warning.is_empty()
        && !app.version.is_empty()
        && valid_id(&next);
    let status = if stale {
        "Last known"
    } else if ignored {
        "Ignored"
    } else if !warning.is_empty() {
        "Review"
    } else if item.is_none() {
        "Unlinked"
    } else if held {
        "Pinned"
    } else if eligible {
        "Update"
    } else if manual && outdated {
        "Manual update"
    } else if manual {
        "Manual"
    } else if app.version.is_empty() || outdated {
        "Unknown"
    } else {
        "Current"
    };
    let reason = if !warning.is_empty() {
        warning
    } else {
        item.map_or(&app.note, |f| &f.note).clone()
    };
    let attention = matches!(
        status,
        "Review" | "Last known" | "Unknown" | "Manual update" | "Pinned"
    );
    // Bind a confirmation to the exact observed copy and offer, including its digest.
    let token = serde_json::to_string(&(app, &feed)).unwrap();
    Entry {
        app: app.clone(),
        feed,
        next,
        status: status.into(),
        reason,
        eligible,
        ignored,
        outdated,
        attention,
        token,
    }
}

pub fn merge(snapshot: &Snapshot, settings: &Settings) -> Vec<Entry> {
    let all: Vec<_> = snapshot
        .reports
        .iter()
        .flat_map(|r| r.items.iter())
        .collect();
    let wg: Vec<_> = all.iter().copied().filter(|p| p.source == WINGET).collect();
    let apps: Vec<_> = all
        .iter()
        .copied()
        .filter(|p| p.source != WINGET && p.source != RELEASES)
        .collect();
    let mut claimed = BTreeSet::new();
    let mut rows = vec![];
    let mut seen = BTreeSet::new();
    for a in &apps {
        if !seen.insert(&a.key) {
            continue;
        }
        let mut warning = String::new();
        let mut feed = if matches!(a.source.as_str(), WINDOWS | APPX | PORTABLE) {
            None
        } else {
            Some((*a).clone())
        };
        let matching: Vec<_> = wg.iter().copied().filter(|w| strong(a, w)).collect();
        for w in &matching {
            claimed.insert(&w.key);
        }
        if let Some(link) = settings.links.get(&a.key) {
            match link.source.as_str() {
                WEB => {
                    let mut f = Package::new(
                        format!("web:{}", a.key),
                        WEB,
                        &link.target,
                        &a.name,
                        &a.version,
                    );
                    f.url = link.target.clone();
                    f.manual("Check the publisher's website for releases.");
                    feed = Some(f);
                }
                RELEASES => {
                    feed = all
                        .iter()
                        .find(|f| {
                            f.key == format!("release:{}", a.key)
                                && f.id.eq_ignore_ascii_case(&link.target)
                        })
                        .map(|f| (**f).clone());
                    if let Some(f) = &mut feed {
                        f.name = a.name.clone();
                        f.version = a.version.clone();
                        if !newer(&a.version, &f.next) {
                            if same(&a.version, &f.next) {
                                f.manual = false;
                                f.note.clear()
                            } else if !f.stale {
                                f.manual("Check the release version with the publisher.")
                            }
                            f.next.clear();
                        }
                        if a.source != PORTABLE && !f.next.is_empty() {
                            f.manual("Open the publisher's release page.");
                        }
                    } else {
                        warning = "Run a check to verify the linked repository.".into();
                    }
                }
                WINGET if a.source == WINDOWS => {
                    let hits: Vec<_> = wg
                        .iter()
                        .copied()
                        .filter(|w| {
                            equal(&link.target, &w.id)
                                && same(&a.version, &w.version)
                                && compatible(a, w)
                        })
                        .collect();
                    if hits.len() == 1
                        && !apps.iter().any(|x| x.key != a.key && strong(x, hits[0]))
                        && !apps.iter().any(|x| {
                            x.key != a.key
                                && x.source == WINDOWS
                                && equal(&x.name, &a.name)
                                && same(&x.version, &a.version)
                        })
                    {
                        feed = Some(hits[0].clone());
                        claimed.insert(&hits[0].key);
                    } else {
                        warning =
                            "WinGet could not identify a unique installed copy for this link."
                                .into();
                    }
                }
                _ => {
                    warning = "This link is not supported for this installation.".into();
                }
            }
        } else if matches!(a.source.as_str(), WINDOWS | APPX) {
            if matching.len() == 1 && apps.iter().filter(|x| strong(x, matching[0])).count() == 1 {
                feed = Some(matching[0].clone());
            } else if !matching.is_empty() || wg.iter().any(|p| equal(&p.name, &a.name)) {
                warning = "Possible catalog match. Review the ID and scope before linking.".into();
            }
        }
        if let Some(f) = &feed
            && f.source == WINGET
        {
            if !same(&a.version, &f.version) {
                warning = "Windows and WinGet report different versions.".into();
            }
            if wg.iter().filter(|w| equal(&w.id, &f.id)).count() != 1 {
                warning = "Multiple installations share this WinGet ID.".into();
            }
        }
        if a.source == PORTABLE
            && all.iter().any(|p| {
                matches!(p.source.as_str(), SCOOP | WINGET | CHOCO)
                    && !p.path.is_empty()
                    && a.path.to_lowercase().starts_with(&format!(
                        "{}\\",
                        p.path.trim_end_matches('\\').to_lowercase()
                    ))
            })
        {
            warning = "Another manager owns this folder. Update it through that manager.".into();
        }
        rows.push(row(a, feed, settings.ignored.contains(&a.key), warning));
    }
    for p in &wg {
        if claimed.contains(&p.key) || !seen.insert(&p.key) {
            continue;
        }
        let warning = if apps
            .iter()
            .any(|x| x.source == WINDOWS && equal(&x.name, &p.name))
        {
            "Check the matching Windows record before updating."
        } else {
            ""
        };
        rows.push(row(
            p,
            Some((*p).clone()),
            settings.ignored.contains(&p.key),
            warning.into(),
        ));
    }
    let mut counts = BTreeMap::new();
    for r in &rows {
        if let Some(f) = &r.feed
            && f.source == WINGET
        {
            *counts.entry(f.id.to_lowercase()).or_insert(0) += 1;
        }
    }
    for r in &mut rows {
        if let Some(f) = &r.feed
            && f.source == WINGET
            && counts[&f.id.to_lowercase()] > 1
        {
            *r = row(
                &r.app,
                r.feed.clone(),
                r.ignored,
                "Multiple links share the same WinGet target.".into(),
            );
        }
    }
    rows.sort_by_cached_key(|r| r.app.name.to_lowercase());
    rows
}
