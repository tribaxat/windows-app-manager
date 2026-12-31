use crate::*;
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn new_id() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}
#[derive(Clone)]
pub struct Db {
    pub root: PathBuf,
}
impl Db {
    pub fn local() -> Result<Self> {
        let home = std::env::var_os("LOCALAPPDATA").context("No Windows user profile available")?;
        Self::open(PathBuf::from(home).join("AppManagerRust").join("Data"))
    }
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let db = Self {
            root: root.as_ref().to_owned(),
        };
        let c = db.connect()?;
        let v: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if v > 1 {
            bail!("This database requires a newer build of Windows App Manager.")
        }
        if v == 0 {
            c.execute_batch("PRAGMA journal_mode=WAL;
            BEGIN IMMEDIATE;
            CREATE TABLE IF NOT EXISTS records(kind TEXT NOT NULL, id TEXT NOT NULL, changed INTEGER NOT NULL, body TEXT NOT NULL, PRIMARY KEY(kind,id));
            CREATE INDEX IF NOT EXISTS by_time ON records(kind,changed DESC);
            PRAGMA user_version=1;
            COMMIT;")?;
        }
        Ok(db)
    }
    fn connect(&self) -> Result<Connection> {
        let c = Connection::open(self.root.join("inventory.db"))?;
        c.busy_timeout(Duration::from_secs(5))?;
        Ok(c)
    }
    pub fn lease(&self) -> Result<File> {
        let f = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join("work.lock"))?;
        f.try_lock()
            .context("Another check or change is already running. Try again when it finishes.")?;
        Ok(f)
    }
    pub fn get<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Result<Option<T>> {
        let s: Option<String> = self
            .connect()?
            .query_row(
                "SELECT body FROM records WHERE kind=? AND id=?",
                params![kind, id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(s.map(|v| serde_json::from_str(&v)).transpose()?)
    }
    pub fn list<T: DeserializeOwned>(&self, kind: &str, limit: i64) -> Result<Vec<T>> {
        let c = self.connect()?;
        let mut stmt = c.prepare(
            "SELECT body FROM records WHERE kind=? ORDER BY changed DESC,id DESC LIMIT ?",
        )?;
        let entries = stmt.query_map(params![kind, limit], |r| r.get::<_, String>(0))?;
        entries.map(|e| Ok(serde_json::from_str(&e?)?)).collect()
    }
    pub fn put<T: Serialize>(&self, kind: &str, id: &str, v: &T) -> Result<()> {
        self.connect()?.execute(
            "INSERT OR REPLACE INTO records VALUES(?,?,?,?)",
            params![kind, id, now(), serde_json::to_string(v)?],
        )?;
        Ok(())
    }
    pub fn remove(&self, kind: &str, id: &str) -> Result<()> {
        self.connect()?.execute(
            "DELETE FROM records WHERE kind=? AND id=?",
            params![kind, id],
        )?;
        Ok(())
    }
    pub fn settings(&self) -> Result<Settings> {
        Ok(self.get("settings", "user")?.unwrap_or_default())
    }
    pub fn snapshot(&self) -> Result<Snapshot> {
        Ok(self.get("inventory", "latest")?.unwrap_or_default())
    }
    pub fn mark_read(&self) -> Result<()> {
        let mut c = self.connect()?;
        let tx = c.transaction()?;
        for mut n in self.list::<Notice>("notice", -1)? {
            if !n.read {
                n.read = true;
                tx.execute(
                    "UPDATE records SET body=? WHERE kind='notice' AND id=?",
                    params![serde_json::to_string(&n)?, n.id],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    pub fn commit(&self, snapshot: &Snapshot, rows: &[Entry]) -> Result<()> {
        let mut c = self.connect()?;
        let tx = c.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO records VALUES('inventory','latest',?,?)",
            params![now(), serde_json::to_string(snapshot)?],
        )?;
        for r in rows.iter().filter(|r| r.outdated && !r.ignored) {
            let f = r.feed.as_ref().context("Missing update source")?;
            let n = Notice {
                id: serde_json::to_string(&(&r.app.key, &f.source, &f.id, &r.next))?,
                time: now(),
                key: r.app.key.clone(),
                name: r.app.name.clone(),
                message: format!("{} → {} via {}", r.app.version, r.next, f.source),
                read: false,
            };
            tx.execute(
                "INSERT OR IGNORE INTO records VALUES('notice',?,?,?)",
                params![n.id, n.time, serde_json::to_string(&n)?],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn commit_backup(&self, b: &Backup) -> Result<()> {
        let mut c = self.connect()?;
        let tx = c.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO records VALUES('backup',?,?,?)",
            params![b.key, now(), serde_json::to_string(b)?],
        )?;
        tx.execute(
            "DELETE FROM records WHERE kind='pending' AND id=?",
            [&b.key],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn log(&self, a: &Event) -> Result<()> {
        self.put("event", &a.id, a)
    }
}
