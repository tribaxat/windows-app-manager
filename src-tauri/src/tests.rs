use super::uninstall;
use super::{portable_swap as swap, queue::*, schedule};
use inventory::*;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
use tempfile::{TempDir, tempdir};

fn pkg() -> Package {
    let mut p = Package::new("wg:a".into(), WINGET, "Vendor.App", "App", "1.0");
    p.next = "2.0".into();
    p
}
fn sample(p: Package) -> Snapshot {
    Snapshot {
        reports: vec![Report {
            items: vec![p],
            ..Default::default()
        }],
        checked: now(),
    }
}
#[test]
#[ignore = "Runs the installed npm CLI on two generated dummy packages in a disposable prefix"]
fn npm_fixture_uninstall_isolated_prefix() {
    let tmp = tempfile::Builder::new()
        .prefix("App Manager npm test ")
        .tempdir_in(std::env::current_dir().unwrap())
        .unwrap();
    let path = tmp.path().to_str().unwrap();
    let id = format!("app-manager-fixture-{}", new_id());
    let sibling = format!("{id}-keep");
    let dir = tmp.path().join("node_modules");
    for name in [&id, &sibling] {
        fs::create_dir_all(dir.join(name)).unwrap();
        fs::write(
            dir.join(name).join("package.json"),
            serde_json::to_vec(&serde_json::json!({"name":name,"version":"1.0.0"})).unwrap(),
        )
        .unwrap();
    }
    let npm = |args: &[&str]| {
        let output = commands::tool(NPM)
            .unwrap()
            .env("NPM_CONFIG_OFFLINE", "true")
            .env("NPM_CONFIG_IGNORE_SCRIPTS", "true")
            .env("NPM_CONFIG_CACHE", tmp.path().join("cache"))
            .env("NPM_CONFIG_PREFIX", tmp.path())
            .args(args)
            .stdout(std::process::Stdio::piped())
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    assert_eq!(
        Path::new(npm(&["prefix", "--global", "--prefix", path]).trim()),
        tmp.path()
    );
    let scan = || {
        managers::parse_npm(
            path,
            &npm(&["ls", "--global", "--depth=0", "--prefix", path, "--json"]),
            Some("{}"),
        )
        .unwrap()
    };
    let rows = scan();
    assert_eq!(rows.len(), 2);
    let snap = Snapshot {
        reports: vec![report(NPM, rows)],
        checked: now(),
    };
    let row = merge(&snap, &Settings::default())
        .into_iter()
        .find(|r| r.app.id == id)
        .unwrap();
    let target = uninstall::plan(&row, &snap, &Settings::default()).unwrap();
    let args = uninstall::arguments(&row.app, &target).unwrap();
    assert_eq!(
        args,
        [
            "uninstall",
            "--global",
            "--prefix",
            path,
            "--no-audit",
            "--no-fund",
            &id
        ]
    );
    npm(&args.iter().map(String::as_str).collect::<Vec<_>>());
    let after = scan();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].id, sibling);
    assert!(dir.join(sibling).join("package.json").is_file());
    assert!(!dir.join(id).exists());
}
fn report(source: &str, items: Vec<Package>) -> Report {
    Report {
        source: source.into(),
        items,
        last_success: 1,
        ..Default::default()
    }
}
fn installation() -> Snapshot {
    let mut feed = pkg();
    feed.codes = vec!["Product".into()];
    feed.scope = "User".into();
    let mut app = Package::new("reg:1".into(), WINDOWS, "Product", "App", "1.0");
    app.scope = "User".into();
    Snapshot {
        reports: vec![
            report(WINGET, vec![feed]),
            report(WINDOWS, vec![app]),
            report(STORE, vec![]),
        ],
        checked: now(),
    }
}
fn removal(snap: &Snapshot) -> Job {
    let row = merge(snap, &Settings::default()).remove(0);
    let target = uninstall::plan(&row, snap, &Settings::default()).unwrap();
    Job {
        action: "Uninstall".into(),
        target: row.app.version.clone(),
        package: row.app,
        token: row.token,
        removal: Some(target),
    }
}
#[test]
fn uninstall_needs_exact_version_id_and_scope() {
    let snap = installation();
    let settings = Settings::default();
    let row = merge(&snap, &settings).remove(0);
    let mut j = removal(&snap);
    assert!(matches_removal(&j, &row, &snap, &settings));
    let args = uninstall::arguments(&j.package, j.removal.as_ref().unwrap()).unwrap();
    assert_eq!(
        args,
        [
            "uninstall",
            "--id",
            "Vendor.App",
            "--exact",
            "--source",
            "winget",
            "--version",
            "1.0",
            "--scope",
            "user",
            "--disable-interactivity"
        ]
    );
    j.removal.as_mut().unwrap().id = "Another.App".into();
    assert!(!matches_removal(&j, &row, &snap, &settings));
    let j = removal(&snap);
    for key in [
        "scope",
        "version",
        "held",
        "duplicate",
        "stale",
        "code",
        "offline",
        "redirected",
        "appx",
    ] {
        let mut changed = snap.clone();
        let p = &mut changed.reports[0].items[0];
        let mut prefs = Settings::default();
        match key {
            "scope" => p.scope = "Machine".into(),
            "version" => p.version = "9".into(),
            "held" => p.held = true,
            "duplicate" => {
                let other = p.clone();
                changed.reports[0].items.push(other)
            }
            "stale" => p.stale = true,
            "code" => p.codes = vec!["Other".into()],
            "offline" => changed.reports[0].error = "No scan".into(),
            "redirected" => {
                prefs.links.insert(
                    j.package.key.clone(),
                    Link {
                        source: WINGET.into(),
                        target: p.id.clone(),
                        asset: String::new(),
                    },
                );
            }
            "appx" => {
                let mut other = p.clone();
                other.source = APPX.into();
                changed.reports[2].items.push(other)
            }
            _ => unreachable!(),
        }
        assert!(
            !merge(&changed, &prefs)
                .iter()
                .any(|r| matches_removal(&j, r, &changed, &prefs)),
            "{key}"
        );
    }
}
#[test]
fn uninstall_verification_requires_successful_absence() {
    let mut snap = installation();
    let j = removal(&snap);
    assert!(!verify(&j, &snap));
    snap.reports[0].items.clear();
    assert!(!verify(&j, &snap));
    snap.reports[1].items.clear();
    assert!(verify(&j, &snap));
    snap.reports[0].error = "read failed".into();
    assert!(!verify(&j, &snap));
    snap.reports.clear();
    assert!(!verify(&j, &snap));
}
#[test]
fn uninstall_is_single_item_only() {
    let dir = tempdir().unwrap();
    let db = Db::open(dir.path()).unwrap();
    let j = removal(&installation());
    assert!(
        run(
            &db,
            vec![j.clone(), job(pkg())],
            &AtomicBool::new(true),
            |_| {}
        )
        .is_err()
    );
    assert!(
        run(
            &db,
            vec![j.clone(), j.clone()],
            &AtomicBool::new(true),
            |_| {}
        )
        .is_err()
    );
    run(&db, vec![j], &AtomicBool::new(true), |_| {}).unwrap();
    let items = db.list::<Event>("event", -1).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].state, "Cancelled");
}
#[test]
fn uninstall_never_purges_or_touches_project_dependencies() {
    for (provider, name, scope) in [
        (NPM, "@org/tool", "Global"),
        (CHOCO, "example", "Machine"),
        (SCOOP, "example", "User"),
        (SCOOP, "example", "Machine"),
    ] {
        let mut p = Package::new("key".into(), provider, name, name, "1.2.3");
        p.path = r"C:\Tools with spaces".into();
        p.scope = scope.into();
        let mut snap = Snapshot {
            reports: vec![report(provider, vec![p.clone()])],
            checked: now(),
        };
        let j = removal(&snap);
        let args = uninstall::arguments(&j.package, j.removal.as_ref().unwrap()).unwrap();
        assert!(!args.iter().any(|v| matches!(
            v.as_str(),
            "--all" | "--force" | "--purge" | "--remove-dependencies"
        )));
        match provider {
            NPM => assert_eq!(
                args,
                [
                    "uninstall",
                    "--global",
                    "--prefix",
                    r"C:\Tools with spaces",
                    "--no-audit",
                    "--no-fund",
                    "@org/tool"
                ]
            ),
            CHOCO => assert_eq!(
                args,
                [
                    "uninstall",
                    "example",
                    "--version",
                    "1.2.3",
                    "--yes",
                    "--no-progress"
                ]
            ),
            _ => assert_eq!(args.contains(&"--global".to_string()), scope == "Machine"),
        }
        snap.reports[0].items[0].path = r"C:\Another".into();
        assert!(!matches_removal(
            &j,
            &merge(&snap, &Settings::default())[0],
            &snap,
            &Settings::default()
        ));
    }
}
#[test]
fn uninstall_avoids_unmanaged_files_and_reserved_names() {
    for (source, name) in [
        (PORTABLE, "tool"),
        (STORE, "Store.App"),
        (WINDOWS, "unlinked"),
        (CHOCO, "all"),
        (SCOOP, "scoop"),
        (NPM, "npm"),
        (NPM, "--force"),
    ] {
        let mut p = Package::new("one".into(), source, name, name, "1");
        p.scope = if source == NPM { "Global" } else { "Machine" }.into();
        p.path = r"C:\Tools".into();
        let snap = Snapshot {
            reports: vec![report(source, vec![p])],
            checked: now(),
        };
        let prefs = Settings::default();
        assert!(uninstall::plan(&merge(&snap, &prefs)[0], &snap, &prefs).is_none());
    }
}
#[test]
fn theme_roundtrips_without_updating_inventory() {
    use super::dashboard::Appearance;
    let dir = tempdir().unwrap();
    let db = Db::open(dir.path()).unwrap();
    assert_eq!(
        serde_json::to_string(&Appearance::default()).unwrap(),
        r#""system""#
    );
    for value in ["light", "dark", "system"] {
        db.put(
            "ui",
            "theme",
            &serde_json::from_value::<Appearance>(value.into()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            Db::open(dir.path())
                .unwrap()
                .get::<String>("ui", "theme")
                .unwrap()
                .unwrap(),
            value
        );
    }
    assert_eq!(db.snapshot().unwrap().checked, 0);
    assert!(serde_json::from_value::<Appearance>("other".into()).is_err());
}
fn job(p: Package) -> Job {
    Job {
        action: "Update".into(),
        target: p.next.clone(),
        package: p,
        token: String::new(),
        removal: None,
    }
}

#[test]
fn confirmed_target_must_be_unchanged() {
    let mut p = pkg();
    let mut j = job(p.clone());
    let entry = merge(&sample(p.clone()), &Settings::default()).remove(0);
    j.token = entry.token.clone();
    assert!(matches_job(&j, &entry));
    p.next = "3.0".into();
    assert!(!matches_job(
        &j,
        &merge(&sample(p), &Settings::default())[0]
    ));
}
#[test]
fn verify_requires_readback() {
    let j = job(pkg());
    assert!(!verify(&j, &sample(pkg())));
    let mut changed = pkg();
    changed.version = "2.0".into();
    assert!(verify(&j, &sample(changed.clone())));
    changed.stale = true;
    assert!(!verify(&j, &sample(changed)));
}
#[test]
fn install_cannot_upgrade() {
    let mut p = pkg();
    p.version.clear();
    let mut j = job(p.clone());
    j.action = "Install".into();
    assert!(matches_install(&j, &[p.clone()]));
    assert!(!matches_install(&j, &[pkg()]));
    let args = arguments(&p, true).unwrap();
    assert!(args.contains(&"--no-upgrade".into()) && args.contains(&"--exact".into()));
    assert!(!args.contains(&"--force".into()));
}
#[test]
fn install_rejects_publisher_change() {
    let mut p = pkg();
    p.version.clear();
    let mut j = job(p.clone());
    j.action = "Install".into();
    p.publisher = "Another publisher".into();
    assert!(!matches_install(&j, &[p]));
}
#[test]
fn bad_ids_are_rejected() {
    let mut p = pkg();
    p.id = "--all".into();
    assert!(arguments(&p, false).is_err());
    p.id = "p".into();
    p.next = "& cmd".into();
    assert!(arguments(&p, false).is_err());
}
#[test]
fn npm_explicit_prefix() {
    let mut p = pkg();
    p.source = NPM.into();
    p.id = "@org/cli".into();
    p.path = r"C:\Tools".into();
    let a = arguments(&p, false).unwrap();
    assert!(a.contains(&"--global".into()));
    assert!(a.contains(&p.path));
    assert_eq!(a.last().unwrap(), "@org/cli@2.0");
}
#[test]
fn store_rejects_display_names() {
    let mut p = pkg();
    p.source = STORE.into();
    assert!(arguments(&p, false).is_err());
    p.id = "9ABCD1234567".into();
    assert_eq!(
        arguments(&p, false).unwrap(),
        ["update", "9ABCD1234567", "--apply", "true"]
    );
}
#[test]
fn choco_removed_package_is_skipped() {
    let mut p = pkg();
    p.source = CHOCO.into();
    assert!(
        arguments(&p, false)
            .unwrap()
            .contains(&"--skip-if-not-installed".into())
    );
}
#[test]
fn scoop_scope() {
    let mut p = pkg();
    p.source = SCOOP.into();
    p.scope = "Machine".into();
    assert!(arguments(&p, false).unwrap().contains(&"--global".into()));
    p.scope = "User".into();
    assert_eq!(arguments(&p, false).unwrap().len(), 2);
}
#[test]
fn queue_stop_deduplicates_and_skips() {
    let tmp = tempdir().unwrap();
    let db = Db::open(tmp.path()).unwrap();
    let j = job(pkg());
    run(&db, vec![j.clone(), j], &AtomicBool::new(true), |_| {}).unwrap();
    let events = db.list::<Event>("event", -1).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].state, "Cancelled");
}
#[test]
fn recovery_never_replays() {
    let tmp = tempdir().unwrap();
    let db = Db::open(tmp.path()).unwrap();
    db.log(&Event {
        id: "job".into(),
        state: "Running".into(),
        action: "Update".into(),
        ..Default::default()
    })
    .unwrap();
    recover(&db).unwrap();
    assert_eq!(
        db.get::<Event>("event", "job").unwrap().unwrap().state,
        "Interrupted"
    );
}
#[test]
fn daily_task_has_only_checker() {
    let xml = schedule::xml(
        Path::new(r"C:\App & Tools\app-manager-checker.exe"),
        "S-1-5-21-42",
    );
    assert!(
        xml.contains("LeastPrivilege")
            && xml.contains("StartWhenAvailable")
            && xml.contains("InteractiveToken")
            && xml.contains("&amp;")
    );
    assert!(!xml.contains("app-manager-rust.exe"));
    assert_eq!(xml.matches("<Exec>").count(), 1);
}

struct Fixture {
    dir: TempDir,
    db: Db,
    exe: PathBuf,
    zip: PathBuf,
    row: Entry,
    original: Vec<u8>,
}
fn fixture(name: &str) -> Fixture {
    let dir = tempdir().unwrap();
    let db = Db::open(dir.path().join("db")).unwrap();
    let exe = dir.path().join("sample.exe");
    // A copy of a real PE supplies resource metadata. Nothing is ever launched.
    let original =
        fs::read(PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/where.exe"))
            .unwrap();
    fs::write(&exe, &original).unwrap();
    let app = portable::describe(&exe).unwrap();
    assert!(numeric(&app.version).is_some());
    let zip = dir.path().join("test.zip");
    let mut writer = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
    writer
        .start_file(name, zip::write::SimpleFileOptions::default())
        .unwrap();
    writer.write_all(&original).unwrap();
    writer.write_all(&[33]).unwrap();
    writer.finish().unwrap();
    let mut feed = pkg();
    feed.digest = format!("{:x}", Sha256::digest(fs::read(&zip).unwrap()));
    let mut row = merge(&sample(app.clone()), &Settings::default()).remove(0);
    row.feed = Some(feed);
    row.next = app.version;
    Fixture {
        dir,
        db,
        exe,
        zip,
        row,
        original,
    }
}
#[test]
fn replace_and_restore_preserve_settings() {
    let f = fixture("sample.exe");
    let settings = f.dir.path().join("preferences.ini");
    fs::write(&settings, "before").unwrap();
    swap::from_archive(&f.db, &f.row, &f.zip, |_| Ok(())).unwrap();
    assert_ne!(fs::read(&f.exe).unwrap(), f.original);
    fs::write(&settings, "after").unwrap();
    let b = f.db.list::<Backup>("backup", -1).unwrap().remove(0);
    swap::restore(&f.db, &f.row.app, &b).unwrap();
    assert_eq!(fs::read(&f.exe).unwrap(), f.original);
    assert_eq!(fs::read_to_string(settings).unwrap(), "after");
}
#[test]
fn failures_at_both_stages_recover() {
    for at in ["prepared", "replaced"] {
        let f = fixture("sample.exe");
        let err = swap::from_archive(&f.db, &f.row, &f.zip, |stage| {
            anyhow::ensure!(stage != at, "simulated failure");
            Ok(())
        })
        .unwrap_err();
        assert!(err.to_string().contains("simulated failure"), "{err:?}");
        assert_eq!(fs::read(&f.exe).unwrap(), f.original);
        assert!(f.db.list::<Backup>("pending", -1).unwrap().is_empty());
    }
}
#[test]
fn interrupted_swap_recovers_after_restart() {
    let f = fixture("sample.exe");
    swap::from_archive(&f.db, &f.row, &f.zip, |_| Ok(())).unwrap();
    let b = f.db.list::<Backup>("backup", -1).unwrap().remove(0);
    f.db.put("pending", &b.key, &b).unwrap();
    let new_db = Db::open(&f.db.root).unwrap();
    swap::recover_all(&new_db).unwrap();
    assert_eq!(fs::read(&f.exe).unwrap(), f.original);
    assert!(new_db.list::<Backup>("pending", -1).unwrap().is_empty());
}
#[test]
fn corrupted_backup_stops_restore() {
    let f = fixture("sample.exe");
    swap::from_archive(&f.db, &f.row, &f.zip, |_| Ok(())).unwrap();
    let b = f.db.list::<Backup>("backup", -1).unwrap().remove(0);
    fs::write(&b.copy, "corrupt").unwrap();
    assert!(swap::restore(&f.db, &f.row.app, &b).is_err());
    assert_ne!(fs::read(&f.exe).unwrap(), f.original);
}
#[test]
fn changed_executable_stops_restore() {
    let f = fixture("sample.exe");
    swap::from_archive(&f.db, &f.row, &f.zip, |_| Ok(())).unwrap();
    let b = f.db.list::<Backup>("backup", -1).unwrap().remove(0);
    fs::write(&f.exe, "newer user copy").unwrap();
    assert!(swap::restore(&f.db, &f.row.app, &b).is_err());
    assert_eq!(fs::read_to_string(&f.exe).unwrap(), "newer user copy");
}
#[test]
fn zip_hash_mismatch() {
    let f = fixture("sample.exe");
    fs::write(&f.zip, b"corrupt").unwrap();
    assert!(swap::from_archive(&f.db, &f.row, &f.zip, |_| Ok(())).is_err());
    assert_eq!(fs::read(&f.exe).unwrap(), f.original);
}
#[test]
fn locked_executable_remains_untouched() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = fixture("sample.exe");
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&f.exe)
        .unwrap();
    assert!(swap::from_archive(&f.db, &f.row, &f.zip, |_| Ok(())).is_err());
    drop(lock);
    assert_eq!(fs::read(&f.exe).unwrap(), f.original);
}
#[test]
fn zip_layout_and_traversal() {
    for file in ["../sample.exe", "sub/sample.exe", "another.exe"] {
        let f = fixture(file);
        assert!(swap::from_archive(&f.db, &f.row, &f.zip, |_| Ok(())).is_err());
        assert_eq!(fs::read(&f.exe).unwrap(), f.original);
    }
}
