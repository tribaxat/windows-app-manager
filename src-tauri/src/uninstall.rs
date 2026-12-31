use anyhow::{Result, bail, ensure};
use inventory::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub source: String,
    pub id: String,
    pub scope: String,
    pub version: String,
}

fn report<'a>(snap: &'a Snapshot, provider: &str) -> Option<&'a Report> {
    snap.reports
        .iter()
        .find(|r| r.source == provider && r.error.is_empty() && r.last_success != 0)
}

// An update relationship alone never grants permission to remove software.
// Only match Windows records to the unique product code returned by WinGet.
pub fn plan(row: &Entry, snap: &Snapshot, settings: &Settings) -> Option<Target> {
    let app = &row.app;
    let manager = row.feed.as_ref()?;
    if app.stale
        || app.held
        || app.manual
        || manager.stale
        || manager.held
        || manager.manual
        || !valid_id(&app.version)
        || app.version.eq_ignore_ascii_case("unknown")
        || !same(&app.version, &manager.version)
        || !valid_id(&manager.version)
        || settings.links.contains_key(&app.key)
        || row.status == "Review"
    {
        return None;
    }
    let id = manager.id.to_ascii_lowercase();
    if matches!(
        id.as_str(),
        "all"
            | "chocolatey"
            | "scoop"
            | "npm"
            | "microsoft.appinstaller"
            | "microsoft.winget"
            | "microsoft.desktopappinstaller"
    ) {
        return None;
    }
    let source = manager.source.as_str();
    let observed = &report(snap, source)?.items;
    if observed
        .iter()
        .filter(|p| p.id.eq_ignore_ascii_case(&id))
        .count()
        != 1
        || !observed.contains(manager)
    {
        return None;
    }
    match (app.source.as_str(), source) {
        (WINDOWS | WINGET, WINGET) => {
            if !valid_id(&id)
                || !matches!(manager.scope.as_str(), "User" | "Machine")
                || manager.scope != app.scope
                || manager.codes.len() != 1
            {
                return None;
            }
            let code = &manager.codes[0];
            if code.is_empty()
                || observed
                    .iter()
                    .filter(|p| p.codes.iter().any(|c| c.eq_ignore_ascii_case(code)))
                    .count()
                    != 1
            {
                return None;
            }
            let registry = report(snap, WINDOWS)?;
            let store = report(snap, STORE)?;
            if store
                .items
                .iter()
                .any(|p| p.codes.iter().any(|c| c.eq_ignore_ascii_case(code)))
            {
                return None;
            }
            let mut matches = registry
                .items
                .iter()
                .filter(|p| p.id.eq_ignore_ascii_case(code));
            if app.source == WINDOWS {
                if matches.next() != Some(app) || matches.next().is_some() {
                    return None;
                }
            } else if matches.next().is_some() || app != manager {
                return None;
            }
        }
        (NPM, NPM)
            if app == manager
                && valid_npm(&app.id)
                && app.scope == "Global"
                && Path::new(&app.path).is_absolute() =>
        {
            ()
        }
        (SCOOP, SCOOP)
            if app == manager
                && valid_id(&id)
                && matches!(app.scope.as_str(), "User" | "Machine") =>
        {
            ()
        }
        (CHOCO, CHOCO) if app == manager && valid_id(&id) && app.scope == "Machine" => (),
        _ => return None,
    }
    Some(Target {
        source: source.into(),
        id: manager.id.clone(),
        scope: manager.scope.clone(),
        version: manager.version.clone(),
    })
}

pub fn arguments(p: &Package, target: &Target) -> Result<Vec<String>> {
    let id = target.id.as_str();
    let version = target.version.as_str();
    ensure!(
        valid_id(version) && same(version, &p.version) && target.scope == p.scope,
        "Removal target changed."
    );
    ensure!(
        if target.source == NPM {
            valid_npm(id)
        } else {
            valid_id(id)
        },
        "Invalid removal ID."
    );
    let args = match target.source.as_str() {
        WINGET if matches!(target.scope.as_str(), "User" | "Machine") => vec![
            "uninstall",
            "--id",
            id,
            "--exact",
            "--source",
            "winget",
            "--version",
            version,
            "--scope",
            if target.scope == "Machine" {
                "machine"
            } else {
                "user"
            },
            "--disable-interactivity",
        ],
        NPM if p.scope == "Global" && Path::new(&p.path).is_absolute() => vec![
            "uninstall",
            "--global",
            "--prefix",
            &p.path,
            "--no-audit",
            "--no-fund",
            id,
        ],
        CHOCO if p.scope == "Machine" => vec![
            "uninstall",
            id,
            "--version",
            version,
            "--yes",
            "--no-progress",
        ],
        SCOOP if p.scope == "User" => vec!["uninstall", id],
        SCOOP if p.scope == "Machine" => vec!["uninstall", id, "--global"],
        _ => bail!("No exact uninstall command for this installation."),
    };
    Ok(args.into_iter().map(str::to_owned).collect())
}

pub fn execute(p: &Package, target: &Target) -> Result<()> {
    let args = arguments(p, target)?;
    let status = commands::tool(&target.source)?.args(args).status()?;
    ensure!(
        status.success(),
        "{} could not uninstall this package (exit {}). Check permissions and the installation in its manager.",
        target.source,
        status.code().unwrap_or(-1)
    );
    Ok(())
}

pub fn absent(snap: &Snapshot, app: &Package, target: &Target) -> bool {
    let Some(provider) = report(snap, &target.source) else {
        return false;
    };
    if provider
        .items
        .iter()
        .any(|p| p.key == app.key || p.id.eq_ignore_ascii_case(&target.id))
    {
        return false;
    }
    if target.source == WINGET {
        let Some(registry) = report(snap, WINDOWS) else {
            return false;
        };
        if registry.items.iter().any(|p| {
            p.key == app.key
                || (app.source == WINDOWS && p.id.eq_ignore_ascii_case(&app.id))
                || app
                    .codes
                    .iter()
                    .any(|code| code.eq_ignore_ascii_case(&p.id))
        }) {
            return false;
        }
    }
    if target.source == NPM {
        return commands::read(NPM, &["prefix", "--global"])
            .is_ok_and(|s| s.eq_ignore_ascii_case(&app.path));
    }
    true
}
