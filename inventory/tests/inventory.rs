use inventory::*;
use serde_json::json;
use std::fs;
use tempfile::tempdir;
fn app() -> Package {
    let mut p = Package::new("reg:a".into(), WINDOWS, "{code}", "Editor", "1.0");
    p.scope = "Machine".into();
    p.publisher = "Publisher".into();
    p
}
fn wg() -> Package {
    let mut p = Package::new("wg:a".into(), WINGET, "Publisher.Editor", "Editor", "1.0");
    p.scope = "Machine".into();
    p.next = "1.2".into();
    p.codes = vec!["{code}".into()];
    p
}
fn snap(items: Vec<Package>) -> Snapshot {
    Snapshot {
        reports: vec![Report {
            source: WINGET.into(),
            items,
            last_success: now(),
            ..Default::default()
        }],
        checked: now(),
    }
}
fn rows(items: Vec<Package>) -> Vec<Entry> {
    merge(&snap(items), &Settings::default())
}
#[test]
fn match_by_code() {
    let r = rows(vec![app(), wg()]);
    assert_eq!(r.len(), 1);
    assert!(r[0].eligible);
    assert_eq!(r[0].app.key, "reg:a");
}
#[test]
fn same_name_is_not_enough() {
    let mut w = wg();
    w.codes.clear();
    let r = rows(vec![app(), w]);
    assert_eq!(r.len(), 2);
    assert!(!r.iter().any(|r| r.eligible));
}
#[test]
fn version_conflict() {
    let mut w = wg();
    w.version = "1.1".into();
    assert_eq!(rows(vec![app(), w])[0].status, "Review");
}
#[test]
fn scope_is_preserved() {
    let mut a = app();
    a.scope = "User".into();
    a.key = "two".into();
    let r = rows(vec![app(), wg(), a]);
    assert_eq!(r.len(), 2);
    assert_eq!(r.iter().filter(|r| r.eligible).count(), 1);
}
#[test]
fn arch_ambiguity() {
    let mut a = app();
    a.arch = "x86".into();
    a.key = "b".into();
    let r = rows(vec![app(), wg(), a]);
    assert!(!r.iter().any(|r| r.eligible));
}
#[test]
fn multiple_winget_targets() {
    let mut w = wg();
    w.key = "second".into();
    w.scope = "User".into();
    assert!(!rows(vec![app(), wg(), w]).iter().any(|r| r.eligible));
}
#[test]
fn pinned() {
    let mut w = wg();
    w.held = true;
    let r = rows(vec![app(), w]);
    assert_eq!(r[0].status, "Pinned");
    assert!(!r[0].eligible);
}
#[test]
fn ignored_items_are_excluded() {
    let mut s = Settings::default();
    s.ignored.insert(app().key);
    let r = merge(&snap(vec![app(), wg()]), &s);
    assert!(r[0].ignored);
    assert!(!r[0].eligible);
}
#[test]
fn appx_joins_winget() {
    let mut a = app();
    a.source = APPX.into();
    let r = rows(vec![a, wg()]);
    assert_eq!(r.len(), 1);
    assert!(r[0].eligible);
}
#[test]
fn store_keeps_ownership() {
    let mut a = app();
    a.source = STORE.into();
    let r = rows(vec![a, wg()]);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].feed.as_ref().unwrap().source, STORE);
}
#[test]
fn known_offer_needs_three_exact_fields() {
    let line = "Product name  Publisher.Editor 1.0 1.2";
    assert!(catalog::confirms(line, "Publisher.Editor", "1.0", "1.2"));
    assert!(!catalog::confirms(line, "Editor", "1.0", "1.2"));
    assert!(!catalog::confirms(line, "Publisher.Editor", "1.1", "1.2"));
    assert!(!catalog::confirms(
        &format!("{line}\n{line}"),
        "Publisher.Editor",
        "1.0",
        "1.2"
    ));
}
#[test]
fn website_link_overrides_without_duplicate() {
    let mut s = Settings::default();
    s.links.insert(
        app().key,
        Link {
            source: WEB.into(),
            target: "https://example.org".into(),
            ..Default::default()
        },
    );
    let r = merge(&snap(vec![app(), wg()]), &s);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].status, "Manual");
}
#[test]
fn manual_binding_persists() {
    let tmp = tempdir().unwrap();
    let db = Db::open(tmp.path()).unwrap();
    let mut s = Settings::default();
    s.links.insert(
        app().key,
        Link {
            source: WINGET.into(),
            target: wg().id,
            ..Default::default()
        },
    );
    db.put("settings", "user", &s).unwrap();
    let saved = Db::open(tmp.path()).unwrap().settings().unwrap();
    let mut w = wg();
    w.codes.clear();
    assert!(merge(&snap(vec![app(), w]), &saved)[0].eligible);
    assert!(!merge(&snap(vec![app()]), &saved)[0].eligible);
}
#[test]
fn manual_binding_cannot_hijack_another_copy() {
    let mut b = app();
    b.key = "reg:other".into();
    b.id = "other".into();
    b.name = "Other".into();
    let mut s = Settings::default();
    s.links.insert(
        b.key.clone(),
        Link {
            source: WINGET.into(),
            target: wg().id,
            ..Default::default()
        },
    );
    let rows = merge(&snap(vec![app(), wg(), b]), &s);
    assert!(!rows.iter().find(|r| r.app.id == "other").unwrap().eligible);
}
#[test]
fn versions() {
    assert!(newer("1.2", "v1.2.0.1"));
    assert!(same("v1.2", "1.2.0.0"));
    assert!(!newer("2", "1"));
    assert!(!newer("nightly", "3"));
    assert!(!newer("1.2", "1.3-rc.1"));
}
#[test]
fn reject_untrusted_input() {
    assert!(!https("file:///c:/test"));
    assert!(!https("https://user@host.org"));
    assert!(!repo("a/../b"));
    assert!(!valid_id("--all"));
    assert!(!valid_npm("a && cmd"));
    assert!(valid_npm("@scope/cli"));
}
#[test]
fn npm_only_top_level() {
    let p = managers::parse_npm(
        r"C:\tools",
        r#"{"dependencies":{"@org/cli":{"version":"1","dependencies":{"inner":{}}}}}"#,
        Some(r#"{"@org/cli":{"current":"1","latest":"2"},"inner":{"latest":"3"}}"#),
    )
    .unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].next, "2");
    assert_eq!(p[0].scope, "Global");
}
#[test]
fn npm_no_downgrade() {
    let p = managers::parse_npm(
        r"C:\tools",
        r#"{"dependencies":{"cli":{"version":"3"}}}"#,
        Some(r#"{"cli":{"current":"3","latest":"2"}}"#),
    )
    .unwrap();
    assert!(p[0].manual);
    assert_eq!(p[0].next, "");
}
#[test]
fn npm_offline() {
    let p = managers::parse_npm(
        r"C:\tools",
        r#"{"dependencies":{"cli":{"version":"1"}}}"#,
        Some(r#"{"error":{}}"#),
    )
    .unwrap();
    assert!(p[0].stale);
}
#[test]
fn npm_local_link() {
    let p = managers::parse_npm(
        "a",
        r#"{"dependencies":{"cli":{"version":"1","link":true}}}"#,
        Some("{}"),
    )
    .unwrap();
    assert!(p[0].manual);
}
#[test]
fn choco_pins() {
    let r = rows(managers::parse_choco("a|1\nb|1", Some("a|1|2|true\nb|1|2|false")).unwrap());
    assert_eq!(r[0].status, "Pinned");
    assert!(r[1].eligible);
}
#[test]
fn malformed_untouched() {
    assert!(managers::parse_choco("not recognized", None).is_err());
    let rows = managers::parse_choco("a|1", Some("unknown")).unwrap();
    assert!(rows[0].manual);
}
#[test]
fn scoop_bucket_and_holds() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let app = root.join("apps/editor/current");
    let bucket = root.join("buckets/main/bucket");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&bucket).unwrap();
    fs::write(app.join("manifest.json"), r#"{"version":"1"}"#).unwrap();
    fs::write(app.join("install.json"), r#"{"bucket":"main","hold":true}"#).unwrap();
    fs::write(bucket.join("editor.json"), r#"{"version":"2"}"#).unwrap();
    let get = |fresh| {
        managers::scoop_at(root, &root.join("global"), fresh)
            .unwrap()
            .remove(0)
    };
    assert!(get(true).held);
    assert!(get(false).stale);
    assert_eq!(get(true).next, "2");
    fs::write(
        app.join("manifest.json"),
        r#"{"version":"1","persist":"settings"}"#,
    )
    .unwrap();
    assert!(get(true).manual);
}
#[test]
fn store_needs_exact_product() {
    let mut p = app();
    p.source = STORE.into();
    p.manual = true;
    let mut apps = vec![p.clone()];
    windows_sources::apply_store_output(&mut apps, "│Editor│1.0│2.0│");
    assert!(apps[0].manual);
    windows_sources::apply_store_output(&mut apps, "│Editor│1.0│2.0│9ABCD1234567│");
    assert!(!apps[0].manual);
    let mut ambiguous = vec![p.clone(), p];
    windows_sources::apply_store_output(&mut ambiguous, "│Editor│1.0│2.0│9ABCD1234567│");
    assert!(ambiguous[0].manual);
}
#[test]
fn store_unknown_reply() {
    let mut p = app();
    p.source = STORE.into();
    p.manual = true;
    let mut a = vec![p];
    windows_sources::apply_store_output(&mut a, "error");
    assert!(a[0].manual);
    windows_sources::apply_store_output(&mut a, "No updates found.");
    assert!(!a[0].manual);
}
#[test]
fn failure_keeps_last_success() {
    let old = combine(WINGET, None, Ok(vec![wg()]), 5);
    let r = combine(WINGET, Some(&old), Err(anyhow::anyhow!("offline")), 5);
    assert_eq!(old.last_success, r.last_success);
    let entries = rows(r.items);
    assert!(!entries[0].eligible);
    assert_eq!(entries[0].status, "Last known");
}
#[test]
fn notice_stays_read() {
    let tmp = tempdir().unwrap();
    let db = Db::open(tmp.path()).unwrap();
    let s = snap(vec![app(), wg()]);
    let save = |s: &Snapshot| db.commit(s, &merge(s, &Settings::default())).unwrap();
    save(&s);
    db.mark_read().unwrap();
    save(&s);
    let notices = db.list::<Notice>("notice", -1).unwrap();
    assert_eq!(notices.len(), 1);
    assert!(notices[0].read);
    let mut w = wg();
    w.next = "1.3".into();
    save(&snap(vec![app(), w]));
    assert_eq!(db.list::<Notice>("notice", -1).unwrap().len(), 2);
}
#[test]
fn lock_excludes_overlapping_changes() {
    let d = tempdir().unwrap();
    let db = Db::open(d.path()).unwrap();
    let l = db.lease().unwrap();
    assert!(db.lease().is_err());
    drop(l);
    assert!(db.lease().is_ok());
}
#[test]
fn newer_db_refused() {
    let d = tempdir().unwrap();
    let c = rusqlite::Connection::open(d.path().join("inventory.db")).unwrap();
    c.execute_batch("pragma user_version=2").unwrap();
    assert!(Db::open(d.path()).is_err());
}
#[test]
fn zip_requires_digest_and_source() {
    let l = Link {
        source: RELEASES.into(),
        target: "owner/editor".into(),
        asset: "tool-{version}.zip".into(),
    };
    let mut json = json!({"tag_name":"v2","assets":[{"name":"tool-2.zip","browser_download_url":"https://github.com/owner/editor/releases/download/v2/tool-2.zip"}]});
    assert!(portable::release("a", &l, &json).unwrap().manual);
    json["assets"][0]["digest"] = json!(format!("sha256:{}", "1".repeat(64)));
    assert!(!portable::release("a", &l, &json).unwrap().manual);
    json["assets"][0]["browser_download_url"] = json!("https://example.org/tool-2.zip");
    assert!(portable::release("a", &l, &json).unwrap().manual);
}
#[test]
fn portable_dedup() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("tool.exe");
    fs::copy(std::env::current_exe().unwrap(), &file).unwrap();
    fs::copy(&file, dir.path().join("other.exe")).unwrap();
    let s = Settings {
        folders: vec![dir.path().display().to_string()],
        files: vec![file.display().to_string()],
        ..Default::default()
    };
    assert_eq!(portable::files(&s).unwrap().len(), 2);
}
#[test]
fn portable_missing() {
    let s = Settings {
        files: vec![r"C:\does_not_exist\example.exe".into()],
        ..Default::default()
    };
    assert!(portable::files(&s).unwrap()[0].stale);
}
fn speed(count: usize) {
    let d = tempdir().unwrap();
    let db = Db::open(d.path()).unwrap();
    let snapshot = snap(
        (0..count)
            .map(|i| Package {
                key: i.to_string(),
                name: format!("Editor {i}"),
                ..app()
            })
            .collect(),
    );
    db.commit(&snapshot, &[]).unwrap();
    let start = std::time::Instant::now();
    let result = merge(&db.snapshot().unwrap(), &Settings::default());
    assert_eq!(
        result
            .iter()
            .filter(|r| r.app.name.contains("Editor"))
            .count(),
        count
    );
    println!(
        "{count} rows loaded, merged and filtered in {:?}",
        start.elapsed()
    );
    assert!(start.elapsed().as_secs() < 4);
}
#[test]
fn cached_100() {
    speed(100)
}
#[test]
fn cached_1000() {
    speed(1000)
}
