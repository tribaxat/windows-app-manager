use super::{portable_swap, uninstall};
use anyhow::{Context, Result, bail, ensure};
use inventory::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Job {
    pub action: String,
    pub package: Package,
    pub target: String,
    pub token: String,
    #[serde(default)]
    pub removal: Option<uninstall::Target>,
}
impl Job {
    fn sources(&self) -> Vec<&'static str> {
        if self.action == "Uninstall" && matches!(self.package.source.as_str(), CHOCO | SCOOP) {
            return vec![
                if self.package.source == CHOCO {
                    CHOCO
                } else {
                    SCOOP
                },
                WINDOWS,
                WINGET,
            ];
        }
        match self.package.source.as_str() {
            PORTABLE => vec![PORTABLE, RELEASES, SCOOP, WINGET],
            APPX | STORE => vec![STORE, WINGET, WINDOWS],
            WINDOWS | WINGET => vec![WINDOWS, WINGET, STORE],
            CHOCO => vec![CHOCO],
            NPM => vec![NPM],
            SCOOP => vec![SCOOP],
            _ => vec![],
        }
    }
}

pub fn arguments(p: &Package, install: bool) -> Result<Vec<String>> {
    ensure!(
        valid_id(&p.next)
            && (if p.source == NPM {
                valid_npm(&p.id)
            } else {
                valid_id(&p.id)
            }),
        "Invalid identifier or version."
    );
    ensure!(
        !install || p.source == WINGET,
        "Only WinGet can install new packages."
    );
    let id = p.id.as_str();
    let version = p.next.as_str();
    let strings = |v: Vec<&str>| v.into_iter().map(str::to_owned).collect::<Vec<_>>();
    Ok(match p.source.as_str() {
        WINGET => {
            let mut args = strings(vec![
                if install { "install" } else { "upgrade" },
                "--source",
                "winget",
                "--exact",
                "--id",
                id,
                "--version",
                version,
                "--disable-interactivity",
            ]);
            if install {
                args.push("--no-upgrade".into());
            } else if matches!(p.scope.as_str(), "Machine" | "User") {
                args.extend(["--scope".into(), p.scope.to_lowercase()]);
            }
            args
        }
        STORE
            if id.len() == 12
                && id
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) =>
        {
            strings(vec!["update", id, "--apply", "true"])
        }
        NPM if std::path::Path::new(&p.path).is_absolute() && newer(&p.version, version) => {
            strings(vec![
                "install",
                "--global",
                "--prefix",
                &p.path,
                "--no-audit",
                "--no-fund",
                &format!("{id}@{version}"),
            ])
        }
        CHOCO => strings(vec![
            "upgrade",
            id,
            &format!("--version={version}"),
            "--skip-if-not-installed",
            "--yes",
            "--no-progress",
        ]),
        SCOOP if p.scope == "User" => strings(vec!["update", id]),
        SCOOP if p.scope == "Machine" => strings(vec!["update", id, "--global"]),
        _ => bail!("No verified command is available."),
    })
}

fn execute(p: &Package, install: bool) -> Result<()> {
    let status = commands::tool(&p.source)?
        .args(arguments(p, install)?)
        .status()?;
    ensure!(
        status.success(),
        "{} returned {}. Check permissions, installer requirements and source terms.",
        p.source,
        status.code().unwrap_or(-1)
    );
    Ok(())
}
pub fn matches_job(job: &Job, row: &Entry) -> bool {
    job.action == "Update"
        && row.eligible
        && job.package == row.app
        && job.token == row.token
        && job.target == row.next
}
pub fn matches_install(job: &Job, hits: &[Package]) -> bool {
    job.action == "Install"
        && hits.len() == 1
        && job.package.source == WINGET
        && hits[0] == job.package
        && hits[0].version.is_empty()
        && !hits[0].manual
        && valid_id(&job.target)
        && job.target == hits[0].next
}
pub fn matches_removal(job: &Job, row: &Entry, snap: &Snapshot, prefs: &Settings) -> bool {
    job.action == "Uninstall"
        && job.package == row.app
        && job.target == row.app.version
        && job.token == row.token
        && job.removal.is_some()
        && uninstall::plan(row, snap, prefs) == job.removal
}
pub fn verify(job: &Job, snap: &Snapshot) -> bool {
    if job.action == "Uninstall" {
        return job
            .removal
            .as_ref()
            .is_some_and(|target| uninstall::absent(snap, &job.package, target));
    }
    let mut matches = snap
        .reports
        .iter()
        .flat_map(|r| r.items.iter())
        .filter(|p| {
            !p.stale
                && if job.action == "Install" {
                    p.source == WINGET && p.id == job.package.id
                } else {
                    p.key == job.package.key
                }
        });
    matches
        .next()
        .is_some_and(|p| same(&p.version, &job.target))
        && matches.next().is_none()
}
pub fn recover(db: &Db) -> Result<()> {
    let _lease = db.lease()?;
    portable_swap::recover_all(db)?;
    for mut e in db.list::<Event>("event", -1)? {
        if matches!(e.state.as_str(), "Running" | "Queued" | "Checking") {
            e.state = "Interrupted".into();
            e.detail =
                "Check the installed version before retrying. No commands were replayed.".into();
            db.log(&e)?;
        }
    }
    Ok(())
}
pub fn run(db: &Db, jobs: Vec<Job>, stop: &AtomicBool, progress: impl Fn(&Event)) -> Result<()> {
    let _lease = db.lease()?;
    ensure!(!jobs.is_empty(), "Select an item first.");
    ensure!(
        jobs.iter().all(|j| if j.action == "Uninstall" {
            jobs.len() == 1 && j.removal.is_some()
        } else {
            j.removal.is_none()
        }),
        "Review exactly one uninstall at a time."
    );
    let mut seen = HashSet::new();
    let mut queue = vec![];
    for j in jobs {
        ensure!(
            matches!(
                j.action.as_str(),
                "Install" | "Update" | "Restore" | "Uninstall"
            ) && !j.sources().is_empty(),
            "Unsupported action."
        );
        if !seen.insert(j.package.key.to_lowercase()) {
            continue;
        }
        let e = Event {
            id: new_id(),
            key: j.package.key.clone(),
            name: j.package.name.clone(),
            state: "Queued".into(),
            action: j.action.clone(),
            time: now(),
            detail: format!("Target version {}", j.target),
            request: Some(serde_json::to_value(&j)?),
        };
        db.log(&e)?;
        queue.push((j, e));
    }
    for (j, mut event) in queue {
        let mut log = |state: &str, detail: &str| -> Result<()> {
            event.time = now();
            event.state = state.into();
            event.detail = detail.into();
            db.log(&event)?;
            progress(&event);
            Ok(())
        };
        if stop.load(Ordering::SeqCst) {
            log("Cancelled", "Stopped before execution.")?;
            continue;
        }
        let mut started = false;
        let sources = j.sources();
        let result = (|| -> Result<()> {
            log("Checking", "Rechecking the exact target and release.")?;
            let before = refresh(db, &sources, |_, _| {})?;
            let settings = db.settings()?;
            let rows = merge(&before, &settings);
            let row = rows.iter().find(|r| r.app.key == j.package.key);
            let mut fresh = None;
            let mut backup = None;
            match j.action.as_str() {
                "Uninstall" => {
                    if !row.is_some_and(|r| matches_removal(&j, r, &before, &settings)) {
                        return log(
                            "Skipped",
                            "The installation, provider or scope changed. Review removal again.",
                        );
                    }
                }
                "Install" => {
                    ensure!(valid_id(&j.package.id), "Invalid package identifier.");
                    let hits = catalog::search(&j.package.id, true)?;
                    if !matches_install(&j, &hits)
                        || before.reports.iter().any(|r| {
                            r.source == WINGET
                                && (!r.error.is_empty()
                                    || r.items.iter().any(|p| p.id == j.package.id))
                        })
                    {
                        return log(
                            "Skipped",
                            "Already installed or the WinGet catalog entry changed.",
                        );
                    }
                    fresh = Some(hits[0].clone());
                }
                "Restore" => {
                    backup = db.get::<Backup>("backup", &j.package.key)?;
                    if !row.is_some_and(|r| {
                        r.app == j.package && !r.app.stale && r.app.source == PORTABLE
                    }) || !backup
                        .as_ref()
                        .is_some_and(|b| b.digest == j.token && b.version == j.target)
                    {
                        return log("Skipped", "The selected executable or backup changed.");
                    }
                }
                _ => {
                    if !row.is_some_and(|r| matches_job(&j, r)) {
                        return log(
                            "Skipped",
                            "The installation, target or eligibility changed. Review again.",
                        );
                    }
                    fresh = row.and_then(|r| r.feed.clone());
                }
            }
            if stop.load(Ordering::SeqCst) {
                return log("Cancelled", "Stopped before execution.");
            }
            log("Running", &format!("Target version {}", j.target))?;
            started = true;
            if let Some(target) = &j.removal {
                uninstall::execute(&j.package, target)?;
            } else if let Some(b) = backup {
                portable_swap::restore(db, &j.package, &b)?;
            } else if j.package.source == PORTABLE {
                portable_swap::update(db, row.context("Missing portable row")?)?;
            } else {
                execute(&fresh.context("Missing target")?, j.action == "Install")?;
            }
            let after = refresh(db, &sources, |_, _| {})?;
            if j.action == "Uninstall" {
                if verify(&j, &after) {
                    log(
                        "Verified",
                        "The selected installation is no longer present.",
                    )
                } else {
                    log(
                        "Pending verification",
                        "Removal could not be confirmed. Check the package manager before retrying.",
                    )
                }
            } else if verify(&j, &after) {
                log("Verified", &format!("Version {} confirmed.", j.target))
            } else {
                log(
                    "Pending verification",
                    &format!("Request finished. Check again to confirm {}.", j.target),
                )
            }
        })();
        if let Err(err) = result {
            log("Failed", &err.to_string())?;
            if started {
                let _ = refresh(db, &sources, |_, _| {});
            }
        }
    }
    Ok(())
}
