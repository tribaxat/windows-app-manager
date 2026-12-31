use crate::commands::read;
use crate::*;
use anyhow::{Result, bail, ensure};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
pub fn npm() -> Result<Vec<Package>> {
    let root = read(NPM, &["prefix", "--global"])?;
    ensure!(
        Path::new(&root).is_absolute() && Path::new(&root).is_dir(),
        "Cannot confirm the active global npm prefix."
    );
    let list = read(
        NPM,
        &["ls", "--global", "--depth=0", "--json", "--prefix", &root],
    )?;
    let updates = read(
        NPM,
        &[
            "outdated",
            "--global",
            "--depth=0",
            "--json",
            "--prefix",
            &root,
        ],
    )
    .ok();
    parse_npm(&root, &list, updates.as_deref())
}
pub fn parse_npm(prefix: &str, list: &str, outdated: Option<&str>) -> Result<Vec<Package>> {
    let data: Value = serde_json::from_str(list)?;
    ensure!(
        data.is_object() && data.get("error").is_none(),
        "Invalid npm inventory."
    );
    let updates: Value = outdated
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or(Value::Null);
    let mut rows = vec![];
    if let Some(deps) = data.get("dependencies").and_then(Value::as_object) {
        for (id, pkg) in deps {
            let version = field(pkg, "version");
            let mut p = Package::new(
                format!("npm:{}:{id}", prefix.to_lowercase()),
                NPM,
                id,
                id,
                version,
            );
            p.path = prefix.into();
            p.scope = "Global".into();
            let resolved = field(pkg, "resolved");
            if !valid_npm(id)
                || pkg["link"] == true
                || (!resolved.is_empty() && !resolved.starts_with("https://"))
            {
                p.manual("Linked or non-registry package. Check this tool in npm.");
            } else if !updates.is_object() || updates.get("error").is_some() {
                p.manual("The npm registry is unavailable.");
                p.stale = true;
            } else if let Some(u) = updates.get(id) {
                if same(version, field(u, "current")) && newer(version, field(u, "latest")) {
                    p.next = field(u, "latest").into()
                } else {
                    p.manual("Unverified version or possible downgrade. Check in npm.");
                }
            }
            rows.push(p)
        }
    }
    Ok(rows)
}
pub fn choco() -> Result<Vec<Package>> {
    if !read(CHOCO, &["--version"])?.starts_with("2.") {
        bail!("Chocolatey CLI 2 is required.")
    }
    let list = read(CHOCO, &["list", "--limit-output"])?;
    let offers = read(CHOCO, &["outdated", "--limit-output"]).ok();
    parse_choco(&list, offers.as_deref())
}
pub fn parse_choco(list: &str, offers: Option<&str>) -> Result<Vec<Package>> {
    let lines = |s: &str| {
        s.lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|x| x.split('|').map(str::to_string).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let updates = lines(offers.unwrap_or_default());
    let valid = offers.is_some()
        && updates
            .iter()
            .all(|f| f.len() == 4 && matches!(f[3].to_lowercase().as_str(), "true" | "false"));
    let mut rows = vec![];
    for item in lines(list) {
        ensure!(
            item.len() == 2 && valid_id(&item[0]),
            "Unexpected Chocolatey output."
        );
        let id = &item[0];
        let version = &item[1];
        let mut p = Package::new(format!("choco:{id}"), CHOCO, id, id, version);
        p.scope = "Machine".into();
        let matching: Vec<_> = updates
            .iter()
            .filter(|f| f[0].eq_ignore_ascii_case(id))
            .collect();
        if !valid || matching.len() > 1 {
            p.manual("Cannot verify Chocolatey offers.");
            p.stale = true;
        } else if let Some(hit) = matching.first() {
            p.held = hit[3].eq_ignore_ascii_case("true");
            if *version == hit[1] && newer(version, &hit[2]) {
                p.next = hit[2].clone();
            } else {
                p.manual("Review this package version in Chocolatey.");
            }
        }
        rows.push(p)
    }
    Ok(rows)
}

pub fn scoop() -> Result<Vec<Package>> {
    let root = |key: &str, base: &str| {
        env::var_os(key)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env::var_os(base).unwrap_or_default()).join("scoop"))
    };
    let user = root("SCOOP", "USERPROFILE");
    let global = root("SCOOP_GLOBAL", "ProgramData");
    ensure!(
        user.join("apps").is_dir(),
        "Scoop is not installed for this account."
    );
    let fresh =
        read(SCOOP, &["status"]).is_ok_and(|s| s.to_lowercase().contains("scoop is up to date."));
    scoop_at(&user, &global, fresh)
}
pub fn scoop_at(user: &Path, global: &Path, fresh: bool) -> Result<Vec<Package>> {
    fn json(file: &Path) -> Result<Value> {
        Ok(serde_json::from_slice(&fs::read(file)?)?)
    }
    let mut rows = vec![];
    for (root, scope) in [(user, "User"), (global, "Machine")] {
        if !root.join("apps").is_dir() {
            continue;
        }
        for entry in fs::read_dir(root.join("apps"))? {
            let dir = entry?.path();
            let id = dir.file_name().unwrap().to_string_lossy();
            let current = dir.join("current");
            let meta = current.join("install.json");
            let local = current.join("manifest.json");
            if !valid_id(&id) || !meta.is_file() || !local.is_file() {
                continue;
            }
            let info = json(&meta)?;
            let installed = json(&local)?;
            let bucket = field(&info, "bucket");
            let mut p = Package::new(
                format!("scoop:{}:{bucket}/{id}", root.display()),
                SCOOP,
                &id,
                &id,
                field(&installed, "version"),
            );
            p.scope = scope.into();
            p.publisher = bucket.into();
            p.path = dir.display().to_string();
            p.arch = field(&info, "architecture").into();
            p.held = info["hold"] == true || field(&info, "hold").eq_ignore_ascii_case("true");
            let remote = user
                .join("buckets")
                .join(bucket)
                .join("bucket")
                .join(format!("{id}.json"));
            if valid_id(bucket) && remote.is_file() {
                let release = json(&remote)?;
                let next = field(&release, "version");
                if newer(&p.version, next) {
                    p.next = next.into();
                } else if !same(&p.version, next) {
                    p.manual("Cannot compare these bucket versions.");
                }
                if release.get("installer").is_some() || release.get("persist").is_some() {
                    p.manual("Use Scoop to handle installer scripts or persistent data.");
                }
            } else {
                p.manual("Local bucket missing. Check in Scoop.");
            }
            if installed.get("installer").is_some() || installed.get("persist").is_some() {
                p.manual("Back up persistent files and update in Scoop.");
            }
            if !fresh {
                p.stale = true;
                p.manual("Bucket freshness is unknown. Refresh Scoop and check again.");
            }
            rows.push(p);
        }
    }
    Ok(rows)
}
