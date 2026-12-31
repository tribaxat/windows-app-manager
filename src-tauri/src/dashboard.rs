use super::{queue, queue::Job, schedule, uninstall};
use anyhow::{Context, Result, bail, ensure};
use inventory::*;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
#[derive(Clone)]
pub struct Control {
    db: Db,
    active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    recovery: String,
    smoke: bool,
    smoke_search: bool,
}

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}
fn view(db: &Db, snap: &Snapshot) -> Result<Value> {
    let prefs = db.settings()?;
    let entries = merge(snap, &prefs);
    let removals: std::collections::BTreeMap<_, _> = entries
        .iter()
        .filter_map(|row| uninstall::plan(row, snap, &prefs).map(|target| (&row.app.key, target)))
        .collect();
    let reports:Vec<_>=snap.reports.iter().map(|r|json!({"source":r.source,"error":r.error,"count":r.items.len(),"time":r.last_success,"ms":r.elapsed_ms})).collect();
    Ok(
        json!({"entries":entries,"removals":removals,"reports":reports,"checked":snap.checked,"settings":prefs}),
    )
}
#[tauri::command]
async fn dashboard(state: State<'_, Control>) -> Result<Value, String> {
    let c = state.inner().clone();
    blocking(move || {
        let db = &c.db;
        let mut data = view(db, &db.snapshot()?)?;
        data["notices"] = json!(db.list::<Notice>("notice", -1)?);
        data["history"] = json!(db.list::<Event>("event", 250)?);
        data["backups"] = json!(db.list::<Backup>("backup", -1)?);
        data["root"] = json!(db.root.display().to_string());
        data["recovery"] = json!(c.recovery);
        data["smoke"] = json!(c.smoke);
        data["smokeSearch"] = json!(c.smoke_search);
        data["theme"] = json!(db.get::<Appearance>("ui", "theme")?.unwrap_or_default());
        Ok(data)
    })
    .await
}
#[tauri::command]
async fn check(app: AppHandle, state: State<'_, Control>) -> Result<(), String> {
    let db = state.db.clone();
    blocking(move || {
        let initial = db.snapshot()?.checked == 0;
        scan(&db, |report, partial| {
            let rows = if initial {
                view(&db, partial).ok()
            } else {
                None
            };
            let _ = app.emit(
                "source-read",
                json!({"source":report.source,"partial":rows}),
            );
        })?;
        Ok(())
    })
    .await
}
#[tauri::command]
async fn search(query: String, exact: bool) -> Result<Vec<Package>, String> {
    blocking(move || catalog::search(query.trim(), exact)).await
}
#[tauri::command]
async fn schedule_status() -> Result<bool, String> {
    blocking(schedule::enabled).await
}
#[tauri::command]
async fn set_daily(on: bool, state: State<'_, Control>) -> Result<(), String> {
    if state.smoke {
        return Err("Preview is read-only.".into());
    }
    blocking(move || schedule::set(on)).await
}
#[tauri::command]
async fn mark_read(state: State<'_, Control>) -> Result<(), String> {
    let db = state.db.clone();
    blocking(move || db.mark_read()).await
}
#[tauri::command]
async fn configure(
    state: State<'_, Control>,
    action: String,
    key: String,
    link: Option<Link>,
) -> Result<bool, String> {
    if state.smoke {
        return Err("Preview is read-only.".into());
    }
    let db = state.db.clone();
    blocking(move || {
        let path = match action.as_str() {
            "file" => rfd::FileDialog::new()
                .add_filter("Application", &["exe"])
                .pick_file(),
            "folder" => rfd::FileDialog::new().pick_folder(),
            _ => None,
        };
        let _lease = db.lease()?;
        let mut opts = db.settings()?;
        match action.as_str() {
            "file" | "folder" => {
                let Some(p) = path else { return Ok(false) };
                ensure!(
                    p.is_absolute()
                        && p.parent().is_some()
                        && !portable::is_link(&p)
                        && !p.starts_with(&db.root),
                    "Select a specific folder or file outside App Manager data."
                );
                if action == "file" {
                    portable::describe(&p)?;
                }
                let list = if action == "file" {
                    &mut opts.files
                } else {
                    &mut opts.folders
                };
                let path = p.display().to_string();
                if !list.iter().any(|s| s.eq_ignore_ascii_case(&path)) {
                    list.push(path);
                }
            }
            "remove" => {
                opts.folders.retain(|s| s != &key);
                opts.files.retain(|s| s != &key);
            }
            "unlink" => {
                opts.links.remove(&key);
            }
            "ignore" => {
                opts.ignored.insert(key);
            }
            "include" => {
                opts.ignored.remove(&key);
            }
            "link" => {
                let mut link = link.context("Missing link")?;
                let row = merge(&db.snapshot()?, &opts)
                    .into_iter()
                    .find(|r| r.app.key == key)
                    .context("Installation no longer found")?;
                ensure!(
                    matches!(row.app.source.as_str(), WINDOWS | APPX | PORTABLE),
                    "This source manages its own update channel."
                );
                if row.app.source != PORTABLE || link.source != RELEASES {
                    link.asset.clear();
                }
                match link.source.as_str() {
                    WEB => ensure!(https(&link.target), "Enter an HTTPS address."),
                    RELEASES => {
                        ensure!(repo(&link.target), "Enter the repository as owner/project.");
                        ensure!(
                            link.asset.is_empty()
                                || (link.asset.to_lowercase().ends_with(".zip")
                                    && valid_id(&link.asset.replace("{version}", "1.0"))),
                            "Use a ZIP filename, optionally including {version}.",
                            version = "{version}"
                        );
                    }
                    WINGET if row.app.source == WINDOWS => {
                        ensure!(valid_id(&link.target), "Use an exact WinGet ID.");
                        let hits = catalog::search(&link.target, true)?;
                        ensure!(hits.len() == 1, "No unique WinGet target was found.");
                        link.target = hits[0].id.clone();
                    }
                    _ => bail!("Unsupported link for this installation."),
                }
                opts.links.insert(key, link);
            }
            _ => bail!("Unknown setting"),
        }
        db.put("settings", "user", &opts)?;
        Ok(true)
    })
    .await
}
#[derive(Default, Clone, Copy, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}
impl Appearance {
    fn native(self) -> Option<tauri::Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(tauri::Theme::Light),
            Self::Dark => Some(tauri::Theme::Dark),
        }
    }
}
#[tauri::command]
fn change_theme(
    window: tauri::Window,
    state: State<Control>,
    theme: Appearance,
) -> Result<(), String> {
    window
        .set_theme(theme.native())
        .map_err(|e| e.to_string())?;
    state
        .db
        .put("ui", "theme", &theme)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn installed_apps(state: State<Control>) -> Result<(), String> {
    if state.smoke {
        return Err("Preview is read-only.".into());
    }
    open_uri("ms-settings:appsfeatures").map_err(|e| e.to_string())
}
fn launch_link(url: &str) -> Result<()> {
    ensure!(
        https(url) || url == "ms-windows-store://downloadsandupdates",
        "Only HTTPS and the Store updates page can be opened."
    );
    open_uri(url)
}
fn open_uri(url: &str) -> Result<()> {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            verb: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    let target: Vec<u16> = url.encode_utf16().chain([0]).collect();
    let verb: Vec<u16> = "open".encode_utf16().chain([0]).collect();
    // Only open the validated URI in its default handler. No command line is constructed.
    let code = unsafe {
        ShellExecuteW(
            0,
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    ensure!(code > 32, "Windows could not open the link.");
    Ok(())
}
#[tauri::command]
async fn open_publisher(state: State<'_, Control>, key: String) -> Result<(), String> {
    let db = state.db.clone();
    blocking(move || {
        let row = merge(&db.snapshot()?, &db.settings()?)
            .into_iter()
            .find(|r| r.app.key == key)
            .context("Installation no longer found")?;
        let url = match &row.feed {
            Some(f) if f.source == RELEASES => {
                format!("https://github.com/{}/releases/latest", f.id)
            }
            Some(f) if !f.url.is_empty() => f.url.clone(),
            _ => row.app.url,
        };
        launch_link(&url)
    })
    .await
}
struct Running(Arc<AtomicBool>);
impl Drop for Running {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}
#[tauri::command]
async fn change(state: State<'_, Control>, app: AppHandle, jobs: Vec<Job>) -> Result<(), String> {
    let control = state.inner().clone();
    if control.smoke {
        return Err("Preview is read-only.".into());
    }
    if control.active.swap(true, Ordering::SeqCst) {
        return Err("A queue is already running.".into());
    }
    let guard = Running(control.active.clone());
    control.stop.store(false, Ordering::SeqCst);
    blocking(move || {
        let _guard = guard;
        queue::run(&control.db, jobs, &control.stop, |event| {
            let _ = app.emit("job", event);
        })
    })
    .await
}
#[tauri::command]
fn stop(state: State<Control>) {
    state.stop.store(true, Ordering::SeqCst);
}
#[tauri::command]
fn smoke_done(state: State<Control>, app: AppHandle, pages: Vec<String>) -> Result<(), String> {
    if !state.smoke {
        return Err("Unavailable outside a test run.".into());
    }
    std::fs::write(state.db.root.join("views.txt"), pages.join("\n")).map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}
pub fn start() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() == 1 && matches!(args[0].as_str(), "--enable-check" | "--disable-check") {
        if schedule::set(args[0] == "--enable-check").is_err() {
            std::process::exit(1)
        }
        return;
    }
    let smoke = args.len() == 2
        && matches!(args[0].as_str(), "--smoke" | "--smoke-search")
        && Path::new(&args[1]).is_absolute();
    let db = if smoke {
        Db::open(PathBuf::from(&args[1]))
    } else {
        Db::local()
    };
    let db = match db {
        Ok(db) => db,
        Err(e) => {
            rfd::MessageDialog::new()
                .set_title("Windows App Manager")
                .set_description(e.to_string())
                .show();
            return;
        }
    };
    let recovery = if smoke {
        String::new()
    } else {
        queue::recover(&db)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    let control = Control {
        db,
        recovery,
        smoke,
        smoke_search: smoke && args[0] == "--smoke-search",
        active: Arc::new(AtomicBool::new(false)),
        stop: Arc::new(AtomicBool::new(false)),
    };
    tauri::Builder::default()
        .manage(control)
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let theme = app
                    .state::<Control>()
                    .db
                    .get::<Appearance>("ui", "theme")?
                    .unwrap_or_default();
                window.set_theme(theme.native())?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            change_theme,
            installed_apps,
            dashboard,
            check,
            search,
            schedule_status,
            set_daily,
            mark_read,
            configure,
            open_publisher,
            change,
            stop,
            smoke_done
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.state::<Control>().active.load(Ordering::SeqCst)
            {
                api.prevent_close();
                let _ = window.emit("queue-active", ());
            }
        })
        .run(tauri::generate_context!())
        .expect("Could not start Windows App Manager");
}
