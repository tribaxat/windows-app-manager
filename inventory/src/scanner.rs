use crate::*;
use anyhow::{Result, bail};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub fn read_source(source: &str, settings: &Settings) -> Result<Vec<Package>> {
    match source {
        WINDOWS => windows_sources::registry(),
        WINGET => catalog::installed(),
        STORE => windows_sources::store(),
        NPM => managers::npm(),
        CHOCO => managers::choco(),
        SCOOP => managers::scoop(),
        PORTABLE => portable::files(settings),
        RELEASES => portable::releases(settings),
        _ => bail!("Unknown inventory source"),
    }
}

pub fn combine(
    source: &str,
    previous: Option<&Report>,
    read: Result<Vec<Package>>,
    elapsed_ms: u64,
) -> Report {
    match read {
        Ok(items) => Report {
            source: source.into(),
            items,
            last_success: now(),
            elapsed_ms,
            error: String::new(),
        },
        Err(e) => {
            let mut report = previous.cloned().unwrap_or_default();
            report.source = source.into();
            report.error = e.to_string();
            report.elapsed_ms = elapsed_ms;
            for p in &mut report.items {
                p.stale = true;
            }
            report
        }
    }
}
pub fn scan(db: &Db, progress: impl Fn(&Report, &Snapshot)) -> Result<Snapshot> {
    let _lease = db.lease()?;
    refresh(db, &[], progress)
}
// The foreground queue owns the same cross-process lease across reads and changes.
pub fn refresh(
    db: &Db,
    selected: &[&str],
    progress: impl Fn(&Report, &Snapshot),
) -> Result<Snapshot> {
    let settings = db.settings()?;
    let mut snap = db.snapshot()?;
    let mut pending: Vec<_> = SOURCES
        .into_iter()
        .filter(|s| selected.is_empty() || selected.contains(s))
        .collect();
    let start = Instant::now();
    let (tx, rx) = mpsc::channel();
    for &source in &pending {
        let tx = tx.clone();
        let opts = settings.clone();
        std::thread::spawn(move || {
            let _apartment = Apartment::enter();
            let time = Instant::now();
            let result = std::panic::catch_unwind(|| read_source(source, &opts))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("The provider stopped unexpectedly.")));
            let _ = tx.send((source, result, time.elapsed().as_millis() as u64));
        });
    }
    drop(tx);
    while !pending.is_empty() {
        let (source, read, ms) = rx
            .recv_timeout(Duration::from_secs(185).saturating_sub(start.elapsed()))
            .unwrap_or_else(|_| {
                (
                    pending[0],
                    Err(anyhow::anyhow!("This source did not finish in time.")),
                    start.elapsed().as_millis() as u64,
                )
            });
        pending.retain(|s| *s != source);
        let report = combine(
            source,
            snap.reports.iter().find(|r| r.source == source),
            read,
            ms,
        );
        snap.reports.retain(|r| r.source != source);
        snap.reports.push(report);
        progress(snap.reports.last().unwrap(), &snap);
    }
    snap.reports.sort_by_key(|r| r.source.clone());
    if selected.is_empty() {
        snap.checked = now();
    }
    db.commit(&snap, &merge(&snap, &settings))?;
    Ok(snap)
}

use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
pub struct Apartment(bool);
impl Apartment {
    pub fn enter() -> Self {
        // Balance only successful WinRT initializations on this thread.
        Self(unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok())
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { RoUninitialize() }
        }
    }
}
